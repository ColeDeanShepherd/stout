use super::{Interpreter, Value};
use crate::integer;

pub(super) fn bindings() -> impl Iterator<Item = (String, Value)> {
    [
        ("read_line", Value::ReadLine),
        ("ok", Value::OkConstructor),
        ("error", Value::ErrorConstructor),
        ("std_in", Value::StdIn),
        ("write_line", Value::WriteLine),
        ("std_out", Value::StdOut),
        ("parse_int", Value::ParseInt),
        ("random_int", Value::RandomInt),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_owned(), value))
}

impl Interpreter<'_> {
    pub(super) fn builtin_call(&mut self, function: Value, args: Vec<Value>) -> Result<Value, String> {
        match function {
            Value::ReadLine => {
                if args.len() != 1 {
                    return Err(format!("read_line expects 1 argument, got {}", args.len()));
                }
                if !matches!(args[0], Value::StdIn) {
                    return Err("read_line expects std_in".to_owned());
                }
                let mut line = String::new();
                let count = match self.stdin.read_line(&mut line) {
                    Ok(count) => count,
                    Err(error) => return Ok(Value::Result(Err(format!("failed to read from std_in: {error}")))),
                };
                if count == 0 {
                    return Ok(Value::Result(Ok(Box::new(Value::Option(None)))));
                }
                if line.ends_with('\n') {
                    line.pop();
                    if line.ends_with('\r') {
                        line.pop();
                    }
                }
                Ok(Value::Result(Ok(Box::new(Value::Option(Some(Box::new(Value::String(line))))))))
            }
            Value::WriteLine => {
                if args.len() != 2 {
                    return Err(format!("write_line expects 2 arguments, got {}", args.len()));
                }
                match (&args[0], &args[1]) {
                    (Value::StdOut, Value::String(text)) => {
                        if let Err(error) = writeln!(self.stdout, "{text}") {
                            return Ok(Value::Result(Err(format!("failed to write to std_out: {error}"))));
                        }
                        if let Err(error) = self.stdout.flush() {
                            return Ok(Value::Result(Err(format!("failed to flush std_out: {error}"))));
                        }
                        Ok(Value::Result(Ok(Box::new(Value::Unit))))
                    }
                    _ => Err("write_line expects std_out and a string".to_owned()),
                }
            }
            Value::ParseInt => match args.as_slice() {
                [Value::String(text)] => Ok(Value::Result(
                    integer::parse(text.trim())
                        .map(|value| Box::new(Value::Integer(value)))
                        .ok_or_else(|| format!("'{text}' is not a valid whole number")),
                )),
                _ => Err("parse_int expects a string".to_owned()),
            },
            Value::RandomInt => match args.as_slice() {
                [Value::Integer(low), Value::Integer(high)] if low <= high => {
                    Ok(Value::Integer((self.random)(low, high)))
                }
                [Value::Integer(low), Value::Integer(high)] => {
                    Err(format!("random_int range is empty: {low} to {high}"))
                }
                _ => Err("random_int expects two integers".to_owned()),
            },
            Value::OkConstructor => match args.as_slice() {
                [] => Ok(Value::Result(Ok(Box::new(Value::Unit)))),
                [value] => Ok(Value::Result(Ok(Box::new(value.clone())))),
                _ => Err(format!("ok expects 0 or 1 argument, got {}", args.len())),
            },
            Value::ErrorConstructor => match args.as_slice() {
                [Value::String(error)] => Ok(Value::Result(Err(error.clone()))),
                [_] => Err("error expects a string".to_owned()),
                _ => Err(format!("error expects 1 argument, got {}", args.len())),
            },
            _ => Err("value is not a function".to_owned()),
        }
    }
}
