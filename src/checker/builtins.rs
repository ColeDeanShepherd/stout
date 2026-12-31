use super::{Checker, Value};
use crate::parser::Effect;

pub(super) const BUILTINS: [(&str, Value<'static>); 8] = [
    ("read_line", Value::ReadLine),
    ("ok", Value::OkConstructor),
    ("error", Value::ErrorConstructor),
    ("std_in", Value::StdIn),
    ("write_line", Value::WriteLine),
    ("std_out", Value::StdOut),
    ("parse_int", Value::ParseInt),
    ("random_int", Value::RandomInt),
];

impl<'a> Checker<'a> {
    pub(super) fn builtin_call(
        function: Value<'a>,
        args: &[Value<'a>],
        allowed: &[Effect],
    ) -> Result<Value<'a>, String> {
        match function {
            Value::ReadLine => {
                if args.len() != 1 {
                    return Err(format!("read_line expects 1 argument, got {}", args.len()));
                }
                if !matches!(args[0], Value::StdIn) {
                    return Err("read_line expects std_in".to_owned());
                }
                Self::require(Effect::ReadStdin, allowed)?;
                Ok(Value::Result(Box::new(Value::Option(Box::new(Value::String)))))
            }
            Value::WriteLine => {
                if args.len() != 2 {
                    return Err(format!("write_line expects 2 arguments, got {}", args.len()));
                }
                if !matches!((&args[0], &args[1]), (Value::StdOut, Value::String)) {
                    if args.iter().any(|arg| matches!(arg, Value::Unknown)) {
                        return Err("cannot determine argument types for write_line".to_owned());
                    }
                    return Err("write_line expects std_out and a string".to_owned());
                }
                Self::require(Effect::WriteStdout, allowed)?;
                Ok(Value::Result(Box::new(Value::Unit)))
            }
            Value::ParseInt => match args {
                [Value::String] => Ok(Value::Result(Box::new(Value::Integer))),
                [_] => Err("parse_int expects a string".to_owned()),
                _ => Err(format!("parse_int expects 1 argument, got {}", args.len())),
            },
            Value::RandomInt => match args {
                [Value::Integer, Value::Integer] => {
                    Self::require(Effect::Random, allowed)?;
                    Ok(Value::Integer)
                }
                [_, _] => Err("random_int expects two integers".to_owned()),
                _ => Err(format!("random_int expects 2 arguments, got {}", args.len())),
            },
            Value::OkConstructor => match args {
                [] => Ok(Value::Result(Box::new(Value::Unit))),
                [Value::Result(_)] => Err("ok cannot contain an unhandled result".to_owned()),
                [Value::Unknown] => Err("cannot determine whether ok contains a result".to_owned()),
                [value] => Ok(Value::Result(Box::new(value.clone()))),
                _ => Err(format!("ok expects 0 or 1 argument, got {}", args.len())),
            },
            Value::ErrorConstructor => match args {
                [Value::String] => Ok(Value::Result(Box::new(Value::Never))),
                [_] => Err("error expects a string".to_owned()),
                _ => Err(format!("error expects 1 argument, got {}", args.len())),
            },
            Value::Unknown => Err("cannot determine effects of function call".to_owned()),
            _ => Err("value is not a function".to_owned()),
        }
    }
}
