use std::collections::HashMap;
use std::io::{BufRead, Write};

use num_bigint::BigInt;

use crate::builtins::Builtin;
use crate::random::Random;
use crate::{checker, parser};
use value::{Locals, Value};

mod arithmetic;
mod builtins;
mod evaluate;
mod files;
mod lists;
mod loops;
mod value;

/// Returns an integer in an inclusive, non-empty range.
pub(crate) type RandomSource<'a> = dyn FnMut(&BigInt, &BigInt) -> BigInt + 'a;

struct Interpreter<'a> {
    globals: HashMap<String, Value>,
    stdin: &'a mut dyn BufRead,
    stdout: &'a mut dyn Write,
    random: &'a mut RandomSource<'a>,
    /// Whether the innermost loop is in tail position, making its `break` value one too.
    break_is_tail: bool,
}

pub(crate) fn run(source: &str, stdin: &mut dyn BufRead, stdout: &mut dyn Write) -> Result<(), String> {
    let mut random = Random::new();
    run_with_random(source, stdin, stdout, &mut |low, high| random.between(low, high))
}

pub(crate) fn run_with_random<'a>(
    source: &str,
    stdin: &'a mut dyn BufRead,
    stdout: &'a mut dyn Write,
    random: &'a mut RandomSource<'a>,
) -> Result<(), String> {
    let bindings = parser::parse(source)?;
    checker::check(&bindings)?;
    let mut interpreter = Interpreter {
        globals: Builtin::ALL
            .into_iter()
            .map(|builtin| (builtin.name().to_owned(), Value::from(builtin)))
            .collect(),
        stdin,
        stdout,
        random,
        break_is_tail: false,
    };
    for (name, expression) in bindings {
        let value = interpreter.evaluate(&expression, &Locals::new())?;
        interpreter.globals.insert(name, value);
    }
    let main = interpreter
        .globals
        .get("main")
        .cloned()
        .ok_or_else(|| "missing 'main' binding".to_owned())?;
    match interpreter.call(main, Vec::new())? {
        Value::Result(Err(error)) => Err(error),
        _ => Ok(()),
    }
}
