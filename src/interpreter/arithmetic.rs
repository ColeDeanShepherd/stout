use num_bigint::BigInt;

use super::value::{Exit, Value};
use crate::ast::Operator;

/// Applies an operator, truncating division toward zero.
pub(super) fn apply(operator: Operator, left: Value, right: Value) -> Result<Value, Exit> {
    let (Value::Integer(left), Value::Integer(right)) = (left, right) else {
        return Err(Exit::Fault(format!("'{}' expects two integers", operator.symbol())));
    };
    // The checker rules this out; avoid a panic if it is ever wrong.
    if matches!(operator, Operator::Divide | Operator::Remainder) && right == BigInt::ZERO {
        return Err(Exit::Fault("division by zero".to_owned()));
    }
    Ok(Value::Integer(match operator {
        Operator::Add => left + right,
        Operator::Subtract => left - right,
        Operator::Multiply => left * right,
        Operator::Divide => left / right,
        Operator::Remainder => left % right,
    }))
}
