use std::rc::Rc;

use super::value::{Exit, Locals, Value};
use super::{arithmetic, Interpreter};
use crate::ast::{Comparison, Expr, MatchArm, Statement, StringPart, Variant};

impl Interpreter<'_> {
    pub(super) fn evaluate(&mut self, expr: &Expr, locals: &Locals) -> Result<Value, Exit> {
        self.evaluate_in(expr, locals, false)
    }

    /// Evaluates an expression. In `tail` position its value is the enclosing
    /// function's, so a call is handed back to that function's caller.
    fn evaluate_in(&mut self, expr: &Expr, locals: &Locals, tail: bool) -> Result<Value, Exit> {
        match expr {
            Expr::Ident(name) => Ok(self.lookup(name, locals)?.clone()),
            Expr::String(value) => Ok(Value::String(value.clone())),
            Expr::Integer(value) => Ok(Value::Integer(value.clone())),
            Expr::NewList(_) => Ok(Value::List(Default::default())),
            Expr::Interpolated(parts) => self.interpolate(parts, locals),
            Expr::Function(function) => Ok(Value::Function {
                function: Rc::clone(function),
                locals: locals.clone(),
            }),
            Expr::Call(callee, args) => {
                let callee = self.evaluate(callee, locals)?;
                let args = args
                    .iter()
                    .map(|arg| self.evaluate(arg, locals))
                    .collect::<Result<Vec<_>, _>>()?;
                if tail {
                    Err(Exit::TailCall(callee, args))
                } else {
                    self.call(callee, args)
                }
            }
            Expr::Block { statements, result } => {
                let mut scope = locals.clone();
                for statement in statements {
                    match statement {
                        Statement::Binding(name, expression) => {
                            let value = self.evaluate(expression, &scope)?;
                            scope.insert(name.clone(), value);
                        }
                        Statement::Expression(expression) => {
                            self.evaluate(expression, &scope)?;
                        }
                    }
                }
                self.evaluate_in(result, &scope, tail)
            }
            Expr::Compare(comparison, left, right) => {
                let left = self.evaluate(left, locals)?;
                let right = self.evaluate(right, locals)?;
                Ok(Value::Boolean(match (comparison, left, right) {
                    (Comparison::Less, Value::Integer(left), Value::Integer(right)) => left < right,
                    (Comparison::Greater, Value::Integer(left), Value::Integer(right)) => {
                        left > right
                    }
                    (Comparison::Equal, Value::Integer(left), Value::Integer(right)) => {
                        left == right
                    }
                    (Comparison::Equal, Value::String(left), Value::String(right)) => left == right,
                    _ => return Err(Exit::Fault("values cannot be compared".to_owned())),
                }))
            }
            Expr::Arithmetic(operator, left, right) => {
                let left = self.evaluate(left, locals)?;
                let right = self.evaluate(right, locals)?;
                arithmetic::apply(*operator, left, right)
            }
            Expr::Negate(value) => match self.evaluate(value, locals)? {
                Value::Integer(value) => Ok(Value::Integer(-value)),
                _ => Err(Exit::Fault("'-' expects an integer".to_owned())),
            },
            Expr::Or(left, right) => match self.evaluate(left, locals)? {
                Value::Boolean(true) => Ok(Value::Boolean(true)),
                Value::Boolean(false) => self.evaluate_in(right, locals, tail),
                _ => Err(Exit::Fault("'||' expects two conditions".to_owned())),
            },
            Expr::If { condition, then, otherwise } => match self.evaluate(condition, locals)? {
                Value::Boolean(true) => self.evaluate_in(then, locals, tail),
                Value::Boolean(false) => self.evaluate_in(otherwise, locals, tail),
                _ => Err(Exit::Fault("if condition must be a comparison".to_owned())),
            },
            Expr::Match { value, arms } => {
                let value = self.evaluate(value, locals)?;
                self.evaluate_match(value, arms, locals, tail)
            }
            Expr::Loop(body) => self.evaluate_loop(body, locals, tail),
            Expr::For { index, item, list, body } => {
                self.evaluate_for(index.as_deref(), item, list, body, locals)
            }
            Expr::Break(value) => {
                let value = match value {
                    Some(value) => self.evaluate_in(value, locals, self.break_is_tail)?,
                    None => Value::Nothing,
                };
                Err(Exit::Break(value))
            }
            Expr::Try(expression) => match self.evaluate(expression, locals)? {
                Value::Result(Ok(value)) => Ok(*value),
                Value::Result(Err(error)) => Err(Exit::Propagate(error)),
                _ => Err(Exit::Fault("try expects a result".to_owned())),
            },
        }
    }

    /// Calls a function, then any chain of tail calls it makes, in constant stack.
    pub(super) fn call(
        &mut self,
        mut callee: Value,
        mut args: Vec<Value>,
    ) -> Result<Value, Exit> {
        loop {
            match callee {
                Value::Function { function, mut locals } => {
                    if args.len() != function.parameters.len() {
                        return Err(Exit::Fault(format!(
                            "function expects {} arguments, got {}",
                            function.parameters.len(),
                            args.len()
                        )));
                    }
                    let names = function.parameters.iter().map(|parameter| parameter.name.clone());
                    locals.extend(names.zip(args));
                    match self.evaluate_in(&function.body, &locals, true) {
                        Err(Exit::TailCall(next, next_args)) => {
                            callee = next;
                            args = next_args;
                        }
                        Err(Exit::Propagate(error)) => return Ok(Value::Result(Err(error))),
                        outcome => return outcome,
                    }
                }
                Value::Builtin(builtin) => return Ok(self.builtin_call(builtin, args)?),
                _ => return Err(Exit::Fault("value is not a function".to_owned())),
            }
        }
    }

    fn lookup<'s>(&'s self, name: &str, locals: &'s Locals) -> Result<&'s Value, String> {
        locals
            .get(name)
            .or_else(|| self.globals.get(name))
            .ok_or_else(|| format!("undefined binding '{name}'"))
    }

    fn interpolate(&mut self, parts: &[StringPart], locals: &Locals) -> Result<Value, Exit> {
        let mut text = String::new();
        for part in parts {
            match part {
                StringPart::Text(value) => text.push_str(value),
                StringPart::Binding(name) => match self.lookup(name, locals)? {
                    Value::String(value) => text.push_str(value),
                    Value::Integer(value) => text.push_str(&value.to_string()),
                    _ => {
                        return Err(Exit::Fault(format!(
                            "interpolation binding '{name}' is not a string or integer"
                        )));
                    }
                },
            }
        }
        Ok(Value::String(text))
    }

    fn evaluate_match(
        &mut self,
        value: Value,
        arms: &[MatchArm],
        locals: &Locals,
        tail: bool,
    ) -> Result<Value, Exit> {
        let (variant, payload) = match value {
            Value::Result(Ok(value)) => (Variant::Ok, Some(*value)),
            Value::Result(Err(error)) => (Variant::Error, Some(Value::String(error))),
            Value::Option(Some(value)) => (Variant::Some, Some(*value)),
            Value::Option(None) => (Variant::None, None),
            _ => return Err(Exit::Fault("match expects a result or option".to_owned())),
        };
        let arm = arms
            .iter()
            .find(|arm| arm.variant == variant)
            .ok_or_else(|| "non-exhaustive match".to_owned())?;
        let mut scope = locals.clone();
        if let (Some(name), Some(value)) = (&arm.binding, payload) {
            scope.insert(name.clone(), value);
        }
        self.evaluate_in(&arm.expression, &scope, tail)
    }
}
