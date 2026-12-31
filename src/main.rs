mod effects;
#[cfg(test)]
mod effects_tests;
mod interpreter;
mod lexer;
mod parser;

use std::env;
use std::fs;
use std::io::{self, Write};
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
    if let Err(error) = interpreter::run(&source, &mut stdin, &mut stdout).and_then(|()| {
        stdout
            .flush()
            .map_err(|error| format!("failed to flush std_out: {error}"))
    }) {
        eprintln!("error: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
