//! Types arithmetic, requiring divisors that cannot be zero.

use super::types::{Locals, Type};
use super::Checker;
use crate::ast::{Effect, Expr, Operator};

impl<'a> Checker<'a> {
    pub(super) fn arithmetic(
        &mut self,
        operator: Operator,
        left: &'a Expr,
        right: &'a Expr,
        allowed: &[Effect],
        locals: &Locals<'a>,
    ) -> Result<Type<'a>, String> {
        let left = self.expression(left, allowed, locals)?;
        let right = self.expression(right, allowed, locals)?;
        if !left.is_integer() || !right.is_integer() {
            return Err(format!("'{}' expects two integers", operator.symbol()));
        }
        match operator {
            Operator::Divide | Operator::Remainder if right == Type::Integer => Err(format!(
                "'{}' requires a NonZero divisor; compare it with 0 first",
                operator.symbol()
            )),
            Operator::Multiply if left.is_nonzero() && right.is_nonzero() => Ok(Type::NonZero),
            _ => Ok(Type::Integer),
        }
    }

    pub(super) fn negate(
        &mut self,
        value: &'a Expr,
        allowed: &[Effect],
        locals: &Locals<'a>,
    ) -> Result<Type<'a>, String> {
        let found = self.expression(value, allowed, locals)?;
        if !found.is_integer() {
            return Err("'-' expects an integer".to_owned());
        }
        Ok(found)
    }
}
