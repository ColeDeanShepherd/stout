use num_bigint::BigInt;

use super::value::{List, Value};
use crate::builtins::Builtin;

/// Runs a list built-in. Indexes are zero-based.
pub(super) fn call(builtin: Builtin, args: &[Value]) -> Result<Value, String> {
    match (builtin, args) {
        (Builtin::Append, [Value::List(list), item]) => {
            list.borrow_mut().push(item.clone());
            Ok(Value::Nothing)
        }
        (Builtin::Get, [Value::List(list), Value::Integer(index)]) => {
            let item = position(list, index).map(|index| list.borrow()[index].clone());
            Ok(Value::Option(item.map(Box::new)))
        }
        (Builtin::Remove, [Value::List(list), Value::Integer(index)]) => {
            let item = position(list, index).map(|index| list.borrow_mut().remove(index));
            Ok(Value::Option(item.map(Box::new)))
        }
        (Builtin::Length, [Value::List(list)]) => {
            Ok(Value::Integer(BigInt::from(list.borrow().len())))
        }
        _ => Err(format!("invalid arguments for {}", builtin.name())),
    }
}

fn position(list: &List, index: &BigInt) -> Option<usize> {
    usize::try_from(index).ok().filter(|index| *index < list.borrow().len())
}
