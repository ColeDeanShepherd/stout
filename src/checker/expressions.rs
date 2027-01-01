use std::collections::HashSet;

use num_bigint::BigInt;

use super::types::{Local, Locals, Type};
use super::Checker;
use crate::ast::{Comparison, Effect, Expr, Statement, StringPart};

impl<'a> Checker<'a> {
    pub(super) fn expression(
        &mut self,
        expression: &'a Expr,
        allowed: &[Effect],
        locals: &Locals<'a>,
    ) -> Result<Type<'a>, String> {
        match expression {
            Expr::Ident(name) => self.lookup(name, locals),
            Expr::String(_) => Ok(Type::String),
            Expr::Integer(value) if *value == BigInt::ZERO => Ok(Type::Integer),
            Expr::Integer(_) => Ok(Type::NonZero),
            Expr::Arithmetic(operator, left, right) => {
                self.arithmetic(*operator, left, right, allowed, locals)
            }
            Expr::Negate(value) => self.negate(value, allowed, locals),
            Expr::Interpolated(parts) => self.interpolation(parts, locals),
            Expr::Function(function) => {
                self.pending.push((function, locals.clone()));
                Ok(Type::Function { function, locals: locals.clone() })
            }
            Expr::Call(callee, args) => self.call(callee, args, allowed, locals),
            Expr::Block { statements, result } => self.block(statements, result, allowed, locals),
            Expr::NewList(element) => {
                Ok(Type::List { element: Box::new(Type::from(element)), mutable: true })
            }
            Expr::Compare(comparison, left, right) => {
                let left = self.expression(left, allowed, locals)?;
                let right = self.expression(right, allowed, locals)?;
                let integers = left.is_integer() && right.is_integer();
                let strings = *comparison == Comparison::Equal
                    && left.fits(&Type::String)
                    && right.fits(&Type::String);
                if integers || strings {
                    Ok(Type::Boolean)
                } else if *comparison == Comparison::Equal {
                    Err("'==' expects two integers or two strings".to_owned())
                } else {
                    Err("comparison expects two integers".to_owned())
                }
            }
            Expr::Or(left, right) => self.or_expression(left, right, allowed, locals),
            Expr::If { condition, then, otherwise } => {
                self.if_expression(condition, then, otherwise, allowed, locals)
            }
            Expr::Match { value, arms } => self.match_expression(value, arms, allowed, locals),
            Expr::Loop(body) => self.loop_expression(body, allowed, locals),
            Expr::For { index, item, list, body } => {
                self.for_expression(index.as_deref(), item, list, body, allowed, locals)
            }
            Expr::Break(value) => self.break_expression(value.as_deref(), allowed, locals),
            Expr::Try(value) => self.try_expression(value, allowed, locals),
        }
    }

    fn lookup(&mut self, name: &'a str, locals: &Locals<'a>) -> Result<Type<'a>, String> {
        let Some(local) = locals.get(name) else {
            return self.global(name);
        };
        if let Some(id) = local.result_id {
            self.results.consume(id, name)?;
        }
        Ok(local.found.clone())
    }

    pub(super) fn local(&mut self, name: &'a str, found: Type<'a>) -> Local<'a> {
        let result_id = matches!(found, Type::Result(_)).then(|| self.results.track(name));
        Local { found, result_id }
    }

    fn interpolation(
        &mut self,
        parts: &'a [StringPart],
        locals: &Locals<'a>,
    ) -> Result<Type<'a>, String> {
        for part in parts {
            let StringPart::Binding(name) = part else {
                continue;
            };
            match self.lookup(name, locals)? {
                Type::String => {}
                found if found.is_integer() => {}
                _ => {
                    return Err(format!("interpolation binding '{name}' is not a string or integer"));
                }
            }
        }
        Ok(Type::String)
    }

    fn block(
        &mut self,
        statements: &'a [Statement],
        result: &'a Expr,
        allowed: &[Effect],
        locals: &Locals<'a>,
    ) -> Result<Type<'a>, String> {
        let mut scope = locals.clone();
        let mut names = HashSet::new();
        let mut result_ids = Vec::new();
        for statement in statements {
            match statement {
                Statement::Binding(name, value) => {
                    if !names.insert(name) {
                        return Err(format!("duplicate binding '{name}'"));
                    }
                    let found = self.expression(value, allowed, &scope)?;
                    let local = self.local(name, found);
                    result_ids.extend(local.result_id);
                    scope.insert(name, local);
                }
                Statement::Expression(expression) => {
                    let found = self.expression(expression, allowed, &scope)?;
                    Self::require_discardable(&found)?;
                }
            }
        }
        let found = self.expression(result, allowed, &scope)?;
        for id in result_ids {
            self.results.close(id)?;
        }
        Ok(found)
    }

    /// Rejects discarding a value that is, or might be, a result.
    pub(super) fn require_discardable(found: &Type) -> Result<(), String> {
        match found {
            Type::Result(_) => Err("result must be handled or propagated".to_owned()),
            _ => Ok(()),
        }
    }
}
