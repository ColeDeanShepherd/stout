mod checker;
#[cfg(test)]
mod effects_tests;
#[cfg(test)]
mod guess_tests;
mod integer;
mod interpreter;
mod lexer;
mod parser;
mod random;
#[cfg(test)]
mod results_tests;

use std::env;
use std::fs;
use std::io;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = env::args_os();
    let program = args.next().unwrap_or_default();
    let path = match (args.next(), args.next()) {
        (Some(path), None) => path,
        _ => {
            eprintln!("usage: {} <source-file>", program.to_string_lossy());
            return ExitCode::from(2);
        }
    };
    let source = match fs::read_to_string(&path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("failed to read {}: {error}", path.to_string_lossy());
            return ExitCode::FAILURE;
        }
    };
    let mut stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();
    if let Err(error) = interpreter::run(&source, &mut stdin, &mut stdout) {
        eprintln!("error: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
