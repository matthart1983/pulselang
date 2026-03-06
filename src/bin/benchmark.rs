use std::time::{Duration, Instant};

use pulselang::ast::Expr;
use pulselang::interpreter::{eval, eval_str_with_env, Env};
use pulselang::parser::Parser;
use pulselang::value::Value;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

struct BenchResult {
    name: String,
    iterations: u32,
    _total: Duration,
    min: Duration,
    max: Duration,
    mean: Duration,
    median: Duration,
    throughput: Option<String>,
}

impl BenchResult {
    fn display(&self) {
        println!(
            "  {:.<45} {:>10.3?}  (min {:>10.3?}  max {:>10.3?}  median {:>10.3?}  {} iters{})",
            self.name,
            self.mean,
            self.min,
            self.max,
            self.median,
            self.iterations,
            self.throughput
                .as_ref()
                .map_or(String::new(), |t| format!("  {}", t)),
        );
    }
}

fn bench<F: FnMut()>(
    name: &str,
    iterations: u32,
    throughput_label: Option<&str>,
    mut f: F,
) -> BenchResult {
    // Warm-up
    for _ in 0..5 {
        f();
    }

    let mut times = Vec::with_capacity(iterations as usize);
    let start_total = Instant::now();

    for _ in 0..iterations {
        let start = Instant::now();
        f();
        times.push(start.elapsed());
    }

    let total = start_total.elapsed();
    times.sort();

    let min = *times.first().unwrap();
    let max = *times.last().unwrap();
    let mean = total / iterations;
    let median = times[times.len() / 2];

    let throughput = throughput_label.map(|l| {
        let ops_per_sec = iterations as f64 / total.as_secs_f64();
        format!("{:.0} {}/s", ops_per_sec, l)
    });

    BenchResult {
        name: name.to_string(),
        iterations,
        _total: total,
        min,
        max,
        mean,
        median,
        throughput,
    }
}

/// Parse a PulseLang expression into an AST.
fn parse(input: &str) -> Expr {
    Parser::new(input).unwrap().parse().unwrap()
}

/// Create a float vector with values 0.0, 1.0, ..., n-1.0
fn make_float_vec(n: usize) -> Value {
    Value::FloatVec((0..n).map(|i| i as f64).collect())
}

/// Create an int vector with values 0, 1, ..., n-1
fn make_int_vec(n: usize) -> Value {
    Value::IntVec((0..n).map(|i| i as i64).collect())
}

// ---------------------------------------------------------------------------
// Main
// ---------------------------------------------------------------------------

fn main() {
    let n = 10_000;

    println!("═══════════════════════════════════════════════════════════════════════════════════════════════════════");
    println!("  PulseLang — Performance Benchmark Suite");
    println!("═══════════════════════════════════════════════════════════════════════════════════════════════════════\n");

    let mut all_results: Vec<BenchResult> = Vec::new();

    // ── Lexer benchmarks ──────────────────────────────────────────────────
    println!("── Lexer ──────────────────────────────────────────────────────────────────────────────────");
    {
        // Generate a string with 1000 numbers
        let num_str: String = (0..1000)
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        let expr = format!("x + {num_str}");

        all_results.push(bench("lex: 1k token expression", 500, Some("runs"), || {
            let mut lexer = pulselang::lexer::Lexer::new(&expr);
            while lexer.next_token().unwrap() != pulselang::lexer::Token::Eof {}
        }));
        all_results.last().unwrap().display();

        // Complex expression with operators
        let complex = "avg deltas cpu.usage @ `host = `server01 |> abs |> sum";
        all_results.push(bench("lex: pipeline expression", 2000, Some("runs"), || {
            let mut lexer = pulselang::lexer::Lexer::new(complex);
            while lexer.next_token().unwrap() != pulselang::lexer::Token::Eof {}
        }));
        all_results.last().unwrap().display();

        println!();
    }

    // ── Parser benchmarks ─────────────────────────────────────────────────
    println!("── Parser ─────────────────────────────────────────────────────────────────────────────────");
    {
        let num_str: String = (0..100)
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        let expr = format!("sum {num_str}");

        all_results.push(bench("parse: sum of 100-element vector", 1000, Some("runs"), || {
            let _ = parse(&expr);
        }));
        all_results.last().unwrap().display();

        let pipeline = "x |> deltas |> abs |> sum";
        all_results.push(bench("parse: 3-stage pipeline", 2000, Some("runs"), || {
            let _ = parse(pipeline);
        }));
        all_results.last().unwrap().display();

        let lambda = "{[a;b] $[a > b; a - b; b - a]}";
        all_results.push(bench("parse: lambda with conditional", 2000, Some("runs"), || {
            let _ = parse(lambda);
        }));
        all_results.last().unwrap().display();

        let select = "select avg usage_idle, max usage_system from cpu where host = `server01";
        all_results.push(bench("parse: select expression", 2000, Some("runs"), || {
            let _ = parse(select);
        }));
        all_results.last().unwrap().display();

        println!();
    }

    // ── Interpreter: Vector Arithmetic ─────────────────────────────────────
    println!("── Interpreter: Vector Operations ({n} elements) ────────────────────────────────────────────");
    {
        // IntVec + IntVec
        let expr = parse("x + y");
        let mut env = Env::new();
        env.set("x".into(), make_int_vec(n));
        env.set("y".into(), make_int_vec(n));

        all_results.push(bench("int vec add (x + y)", 200, Some("runs"), || {
            let _ = eval(&expr, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        // FloatVec + FloatVec
        env.set("x".into(), make_float_vec(n));
        env.set("y".into(), make_float_vec(n));

        all_results.push(bench("float vec add (x + y)", 200, Some("runs"), || {
            let _ = eval(&expr, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        // IntVec * Int (scalar broadcast)
        let expr_mul = parse("x * 3");
        env.set("x".into(), make_int_vec(n));

        all_results.push(bench("int vec scalar mul (x * 3)", 200, Some("runs"), || {
            let _ = eval(&expr_mul, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        // FloatVec comparison (x > 5000.0)
        let expr_cmp = parse("x > 5000.0");
        env.set("x".into(), make_float_vec(n));

        all_results.push(bench("float vec compare (x > 5000.0)", 200, Some("runs"), || {
            let _ = eval(&expr_cmp, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        println!();
    }

    // ── Interpreter: Aggregations ──────────────────────────────────────────
    println!("── Interpreter: Aggregations ({n} elements) ──────────────────────────────────────────────");
    {
        let mut env = Env::new();
        env.set("v".into(), make_float_vec(n));

        let expr_sum = parse("sum v");
        all_results.push(bench("sum reduction", 500, Some("runs"), || {
            let _ = eval(&expr_sum, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        let expr_avg = parse("avg v");
        all_results.push(bench("avg reduction", 500, Some("runs"), || {
            let _ = eval(&expr_avg, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        let expr_min = parse("min v");
        all_results.push(bench("min reduction", 500, Some("runs"), || {
            let _ = eval(&expr_min, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        let expr_dev = parse("dev v");
        all_results.push(bench("dev (std deviation)", 200, Some("runs"), || {
            let _ = eval(&expr_dev, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        let expr_med = parse("med v");
        all_results.push(bench("med (median)", 200, Some("runs"), || {
            let _ = eval(&expr_med, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        println!();
    }

    // ── Interpreter: Scans & Time-Series ───────────────────────────────────
    println!("── Interpreter: Scans & Time-Series ({n} elements) ───────────────────────────────────────");
    {
        let mut env = Env::new();
        env.set("v".into(), make_float_vec(n));

        let expr_sums = parse("sums v");
        all_results.push(bench("running sum (sums)", 200, Some("runs"), || {
            let _ = eval(&expr_sums, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        let expr_deltas = parse("deltas v");
        all_results.push(bench("deltas", 200, Some("runs"), || {
            let _ = eval(&expr_deltas, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        let expr_mavg = parse("mavg[10; v]");
        all_results.push(bench("mavg[10]", 100, Some("runs"), || {
            let _ = eval(&expr_mavg, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        let expr_ema = parse("ema[0.1; v]");
        all_results.push(bench("ema[0.1]", 200, Some("runs"), || {
            let _ = eval(&expr_ema, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        let expr_mdev = parse("mdev[10; v]");
        all_results.push(bench("mdev[10]", 50, Some("runs"), || {
            let _ = eval(&expr_mdev, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        println!();
    }

    // ── Interpreter: Structural Operations ─────────────────────────────────
    println!("── Interpreter: Structural Operations ({n} elements) ──────────────────────────────────────");
    {
        let mut env = Env::new();
        // Shuffled int vec for sorting
        let mut shuffled: Vec<i64> = (0..n as i64).collect();
        // Simple deterministic shuffle
        for i in (1..shuffled.len()).rev() {
            let j = (i * 7 + 13) % (i + 1);
            shuffled.swap(i, j);
        }
        env.set("v".into(), Value::IntVec(shuffled));

        let expr_asc = parse("asc v");
        all_results.push(bench("sort ascending (asc)", 200, Some("runs"), || {
            let _ = eval(&expr_asc, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        let expr_rev = parse("rev v");
        all_results.push(bench("reverse (rev)", 500, Some("runs"), || {
            let _ = eval(&expr_rev, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        // Distinct on 1k elements with repeats (mod 100)
        let with_dupes: Vec<i64> = (0..1000).map(|i| i % 100).collect();
        env.set("d".into(), Value::IntVec(with_dupes));

        let expr_distinct = parse("distinct d");
        all_results.push(bench("distinct (1k, 100 unique)", 500, Some("runs"), || {
            let _ = eval(&expr_distinct, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        // Filter with boolean indexing
        env.set("v".into(), make_int_vec(n));
        let expr_filter = parse("v[v > 5000]");
        all_results.push(bench("filter (v[v > 5000])", 200, Some("runs"), || {
            let _ = eval(&expr_filter, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        // Take
        env.set("v".into(), make_int_vec(n));
        let expr_take = parse("100 # v");
        all_results.push(bench("take (100 # v)", 1000, Some("runs"), || {
            let _ = eval(&expr_take, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        // Join/concat
        let half = make_int_vec(n / 2);
        env.set("a".into(), half.clone());
        env.set("b".into(), half);
        let expr_join = parse("a , b");
        all_results.push(bench("join (a , b)", 200, Some("runs"), || {
            let _ = eval(&expr_join, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        println!();
    }

    // ── Interpreter: Functions & Pipelines ──────────────────────────────────
    println!("── Interpreter: Functions & Pipelines ─────────────────────────────────────────────────────");
    {
        // Lambda each
        let mut env = Env::new();
        env.set("v".into(), make_int_vec(1000));

        all_results.push(bench(
            "lambda each ({x * 2}' v, 1k)",
            200,
            Some("runs"),
            || {
                eval_str_with_env("{x * 2}' v", &mut env).unwrap();
            },
        ));
        all_results.last().unwrap().display();

        // Reduce (over)
        all_results.push(bench("reduce ({x + y}/ v, 1k)", 200, Some("runs"), || {
            eval_str_with_env("{x + y}/ v", &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        // Pipeline
        env.set("v".into(), make_float_vec(n));
        let expr_pipe = parse("v |> deltas |> sum");
        all_results.push(bench("pipeline (v |> deltas |> sum)", 200, Some("runs"), || {
            let _ = eval(&expr_pipe, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        // Correlation
        env.set("x".into(), make_float_vec(n));
        env.set(
            "y".into(),
            Value::FloatVec((0..n).map(|i| (i as f64) * 0.5 + 1.0).collect()),
        );
        let expr_cor = parse("cor[x; y]");
        all_results.push(bench("correlation (cor[x; y])", 200, Some("runs"), || {
            let _ = eval(&expr_cor, &mut env).unwrap();
        }));
        all_results.last().unwrap().display();

        println!();
    }

    // ── Interpreter: End-to-End (parse + eval) ─────────────────────────────
    println!("── Interpreter: End-to-End (parse + eval) ─────────────────────────────────────────────────");
    {
        let vec_str: String = (0..1000)
            .map(|i| format!("{}.0", i))
            .collect::<Vec<_>>()
            .join(" ");
        let expr_full = format!("sum {vec_str}");

        all_results.push(bench(
            "parse+eval: sum of 1k float vector",
            200,
            Some("runs"),
            || {
                pulselang::interpreter::eval_str(&expr_full).unwrap();
            },
        ));
        all_results.last().unwrap().display();

        let expr_e2e = "2 * 3 + 4";
        all_results.push(bench(
            "parse+eval: scalar arithmetic",
            5000,
            Some("runs"),
            || {
                pulselang::interpreter::eval_str(expr_e2e).unwrap();
            },
        ));
        all_results.last().unwrap().display();

        // Dict creation
        let expr_dict = "`a`b`c`d`e`f`g`h`i`j ! 0 1 2 3 4 5 6 7 8 9";
        all_results.push(bench("parse+eval: dict (10 keys)", 2000, Some("runs"), || {
            pulselang::interpreter::eval_str(expr_dict).unwrap();
        }));
        all_results.last().unwrap().display();

        // Lambda definition + call
        let mut env = Env::new();
        eval_str_with_env("f: {[a;b] $[a > b; a; b]}", &mut env).unwrap();
        all_results.push(bench(
            "eval: lambda call (f[42; 17])",
            5000,
            Some("runs"),
            || {
                eval_str_with_env("f[42; 17]", &mut env).unwrap();
            },
        ));
        all_results.last().unwrap().display();

        println!();
    }

    // ── Summary ───────────────────────────────────────────────────────────
    println!("═══════════════════════════════════════════════════════════════════════════════════════════════════════");
    println!("  Summary — Slowest benchmarks:");
    println!("───────────────────────────────────────────────────────────────────────────────────────────────────────");
    let mut sorted: Vec<&BenchResult> = all_results.iter().collect();
    sorted.sort_by(|a, b| b.mean.cmp(&a.mean));
    for r in sorted.iter().take(5) {
        r.display();
    }
    println!("═══════════════════════════════════════════════════════════════════════════════════════════════════════");
}
