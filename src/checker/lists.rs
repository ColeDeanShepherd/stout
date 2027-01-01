//! Types the list built-ins.

use super::types::Type;
use crate::builtins::Builtin;

pub(super) fn builtin_call<'a>(builtin: Builtin, args: &[Type<'a>]) -> Result<Type<'a>, String> {
    let name = builtin.name();
    let option = |element: &Type<'a>| Type::Option(Box::new(element.clone()));
    match (builtin, args) {
        // A recursive call that is not yet typed.
        (_, [Type::Never, ..]) => Ok(match builtin {
            Builtin::Append => Type::Nothing,
            Builtin::Length => Type::Integer,
            _ => Type::Never,
        }),
        (Builtin::Append, [Type::List { element, mutable: true }, item]) => {
            if item.fits(element) {
                Ok(Type::Nothing)
            } else {
                Err("appended item does not match the list's element type".to_owned())
            }
        }
        (Builtin::Append, [_, _]) => Err("append expects a MutableList and an item".to_owned()),
        (Builtin::Get, [Type::List { element, .. }, index]) if index.is_integer() => {
            Ok(option(element))
        }
        (Builtin::Get, [_, _]) => Err("get expects a list and an integer".to_owned()),
        (Builtin::Remove, [Type::List { element, mutable: true }, index]) if index.is_integer() => {
            Ok(option(element))
        }
        (Builtin::Remove, [_, _]) => Err("remove expects a MutableList and an integer".to_owned()),
        (Builtin::Length, [Type::List { .. }]) => Ok(Type::Integer),
        (Builtin::Length, [_]) => Err("length expects a list".to_owned()),
        (Builtin::Length, _) => Err(format!("{name} expects 1 argument, got {}", args.len())),
        _ => Err(format!("{name} expects 2 arguments, got {}", args.len())),
    }
}
