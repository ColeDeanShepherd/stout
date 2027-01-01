//! Learns from conditions which integers cannot be zero.

use std::collections::HashSet;

use num_bigint::BigInt;

use super::types::{Local, Locals, Type};
use super::Checker;
use crate::ast::{Comparison, Expr};

impl<'a> Checker<'a> {
    /// The scope that applies once `condition` is known to be `outcome`.
    pub(super) fn narrow(
        &mut self,
        condition: &'a Expr,
        outcome: bool,
        locals: &Locals<'a>,
    ) -> Result<Locals<'a>, String> {
        let mut scope = locals.clone();
        for name in proven_nonzero(condition, outcome) {
            let found = match locals.get(name) {
                Some(local) => local.found.clone(),
                None => self.global(name)?,
            };
            if found == Type::Integer {
                scope.insert(name, Local { found: Type::NonZero, result_id: None });
            }
        }
        Ok(scope)
    }
}

fn proven_nonzero(condition: &Expr, outcome: bool) -> HashSet<&str> {
    match condition {
        Expr::Compare(comparison, left, right) => {
            let (name, when_zero) = match (left.as_ref(), right.as_ref()) {
                (Expr::Ident(name), other) => match literal(other) {
                    Some(other) => (name, compare(*comparison, &BigInt::ZERO, &other)),
                    None => return HashSet::new(),
                },
                (other, Expr::Ident(name)) => match literal(other) {
                    Some(other) => (name, compare(*comparison, &other, &BigInt::ZERO)),
                    None => return HashSet::new(),
                },
                _ => return HashSet::new(),
            };
            // If zero would have given the other answer, the name is not zero.
            (when_zero != outcome).then_some(name.as_str()).into_iter().collect()
        }
        Expr::Or(left, right) => {
            let left = proven_nonzero(left, outcome);
            let right = proven_nonzero(right, outcome);
            if outcome {
                // Either side may be the true one, so both must prove it.
                left.intersection(&right).copied().collect()
            } else {
                left.union(&right).copied().collect()
            }
        }
        _ => HashSet::new(),
    }
}

fn literal(expression: &Expr) -> Option<BigInt> {
    match expression {
        Expr::Integer(value) => Some(value.clone()),
        Expr::Negate(value) => literal(value).map(|value| -value),
        _ => None,
    }
}

fn compare(comparison: Comparison, left: &BigInt, right: &BigInt) -> bool {
    match comparison {
        Comparison::Less => left < right,
        Comparison::Greater => left > right,
        Comparison::Equal => left == right,
    }
}
