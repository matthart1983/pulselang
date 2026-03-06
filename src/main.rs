use std::io::{self, Write};
use pulselang::interpreter::{eval_str_with_env, Env};

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.len() > 1 {
        let filename = &args[1];
        let source = match std::fs::read_to_string(filename) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("error reading {filename}: {e}");
                std::process::exit(1);
            }
        };
        let mut env = Env::new();
        for line in source.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('/') {
                continue;
            }
            match eval_str_with_env(line, &mut env) {
                Ok(val) => println!("{val}"),
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            }
        }
        return;
    }

    println!("PulseLang v0.1.0 — APL-inspired array language");
    println!("Type expressions to evaluate. Ctrl+D to exit.\n");

    let mut rl = match rustyline::DefaultEditor::new() {
        Ok(rl) => rl,
        Err(_) => {
            basic_repl();
            return;
        }
    };

    let mut env = Env::new();
    loop {
        match rl.readline("  ) ") {
            Ok(line) => {
                let line = line.trim();
                if line.is_empty() || line.starts_with('/') {
                    continue;
                }
                let _ = rl.add_history_entry(line);
                match eval_str_with_env(line, &mut env) {
                    Ok(val) => println!("{val}"),
                    Err(e) => eprintln!("error: {e}"),
                }
            }
            Err(rustyline::error::ReadlineError::Interrupted) => continue,
            Err(rustyline::error::ReadlineError::Eof) => break,
            Err(e) => {
                eprintln!("error: {e}");
                break;
            }
        }
    }
}

fn basic_repl() {
    let mut env = Env::new();
    loop {
        print!("  ) ");
        io::stdout().flush().unwrap();
        let mut line = String::new();
        match io::stdin().read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                let line = line.trim();
                if line.is_empty() || line.starts_with('/') {
                    continue;
                }
                match eval_str_with_env(line, &mut env) {
                    Ok(val) => println!("{val}"),
                    Err(e) => eprintln!("error: {e}"),
                }
            }
            Err(e) => {
                eprintln!("error: {e}");
                break;
            }
        }
    }
}
