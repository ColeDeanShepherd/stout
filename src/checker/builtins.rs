use super::types::Type;
use super::{Checker, lists};
use crate::ast::Effect;
use crate::builtins::Builtin;

impl<'a> Checker<'a> {
    pub(super) fn builtin_call(
        builtin: Builtin,
        args: &[Type<'a>],
        allowed: &[Effect],
    ) -> Result<Type<'a>, String> {
        let name = builtin.name();
        let arity = |expected: &str| Err(format!("{name} expects {expected}, got {}", args.len()));
        let result = |success| Type::Result(Box::new(success));
        // `Never` arguments come from recursive calls that are not yet typed.
        match builtin {
            Builtin::ReadLine => match args {
                [Type::StdIn | Type::Never] => {
                    Self::require(Effect::ReadStdin, allowed)?;
                    Ok(result(Type::Option(Box::new(Type::String))))
                }
                [_] => Err("read_line expects std_in".to_owned()),
                _ => arity("1 argument"),
            },
            Builtin::WriteLine => match args {
                [Type::StdOut | Type::Never, Type::String | Type::Never] => {
                    Self::require(Effect::WriteStdout, allowed)?;
                    Ok(result(Type::Nothing))
                }
                [_, _] => Err("write_line expects std_out and a string".to_owned()),
                _ => arity("2 arguments"),
            },
            Builtin::ParseInt => match args {
                [Type::String | Type::Never] => Ok(result(Type::Integer)),
                [_] => Err("parse_int expects a string".to_owned()),
                _ => arity("1 argument"),
            },
            Builtin::RandomInt => match args {
                [low, high] if low.is_integer() && high.is_integer() => {
                    Self::require(Effect::Random, allowed)?;
                    Ok(Type::Integer)
                }
                [_, _] => Err("random_int expects two integers".to_owned()),
                _ => arity("2 arguments"),
            },
            Builtin::Ok => match args {
                [] => Ok(result(Type::Nothing)),
                [Type::Result(_)] => Err("ok cannot contain an unhandled result".to_owned()),
                [value] => Ok(result(value.clone())),
                _ => arity("0 or 1 argument"),
            },
            Builtin::Error => match args {
                [Type::String | Type::Never] => Ok(result(Type::Never)),
                [_] => Err("error expects a string".to_owned()),
                _ => arity("1 argument"),
            },
            Builtin::Append | Builtin::Get | Builtin::Remove | Builtin::Length => {
                lists::builtin_call(builtin, args)
            }
            Builtin::ReadLines | Builtin::WriteLines => Self::file_call(builtin, args, allowed),
            Builtin::Text => match args {
                [Type::String | Type::Never] => Ok(Type::View),
                [_] => Err("text expects a string".to_owned()),
                _ => arity("1 argument"),
            },
            Builtin::Column => match args {
                [Type::List { element, .. }] if element.fits(&Type::View) => Ok(Type::View),
                [_] => Err("column expects a list of views".to_owned()),
                _ => arity("1 argument"),
            },
            Builtin::Button => match args {
                [Type::String, Type::String, Type::String] => Ok(Type::View),
                [_, _, _] => Err("button expects a label, action, and value as strings".to_owned()),
                _ => arity("3 arguments"),
            },
            Builtin::TextEntry => match args {
                [Type::String, Type::String, Type::String] => Ok(Type::View),
                [_, _, _] => Err(
                    "text_entry expects a label, button label, and action as strings".to_owned(),
                ),
                _ => arity("3 arguments"),
            },
            Builtin::StdIn | Builtin::StdOut => Err("value is not a function".to_owned()),
        }
    }
}
