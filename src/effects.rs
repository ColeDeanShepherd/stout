use std::collections::{HashMap, HashSet};

use crate::parser::{Effect, Expr};

#[derive(Clone)]
enum Value<'a> {
    String,
    StdOut,
    Unit,
    WriteLine,
    Function(&'a Expr),
    Unknown,
}

enum FunctionState<'a> {
    Checking,
    Checked(Value<'a>),
}

struct Checker<'a> {
    bindings: HashMap<&'a str, &'a Expr>,
    values: HashMap<&'a str, Value<'a>>,
    resolving: HashSet<&'a str>,
    functions: HashMap<*const Expr, FunctionState<'a>>,
}

pub(crate) fn check(bindings: &[(String, Expr)]) -> Result<(), String> {
    let mut checker = Checker {
        bindings: HashMap::new(),
        values: HashMap::from([
            ("write_line", Value::WriteLine),
            ("std_out", Value::StdOut),
        ]),
        resolving: HashSet::new(),
        functions: HashMap::new(),
    };

    for (name, expression) in bindings {
        if checker.values.contains_key(name.as_str())
            || checker.bindings.insert(name, expression).is_some()
        {
            return Err(format!("duplicate binding '{name}'"));
        }
    }

    for (name, _) in bindings {
        checker.binding(name)?;
    }
    for (_, expression) in bindings {
        checker.check_functions(expression)?;
    }
    Ok(())
}

impl<'a> Checker<'a> {
    fn binding(&mut self, name: &'a str) -> Result<Value<'a>, String> {
        if let Some(value) = self.values.get(name) {
            return Ok(value.clone());
        }
        let expression = self
            .bindings
            .get(name)
            .copied()
            .ok_or_else(|| format!("undefined binding '{name}'"))?;
        if !self.resolving.insert(name) {
            return Err(format!("cyclic binding '{name}'"));
        }
        let value = self.expression(expression, &[])?;
        self.resolving.remove(name);
        self.values.insert(name, value.clone());
        Ok(value)
    }

    fn expression(&mut self, expression: &'a Expr, allowed: &[Effect]) -> Result<Value<'a>, String> {
        match expression {
            Expr::Ident(name) => self.binding(name),
            Expr::String(_) => Ok(Value::String),
            Expr::Function { .. } => Ok(Value::Function(expression)),
            Expr::Call(callee, args) => {
                let function = self.expression(callee, allowed)?;
                let args = args
                    .iter()
                    .map(|arg| self.expression(arg, allowed))
                    .collect::<Result<Vec<_>, _>>()?;
                match function {
                    Value::Function(function) => {
                        if !args.is_empty() {
                            return Err(format!("function expects 0 arguments, got {}", args.len()));
                        }
                        let Expr::Function { effects, .. } = function else {
                            unreachable!()
                        };
                        for effect in effects {
                            Self::require(*effect, allowed)?;
                        }
                        self.function(function)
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
                        Ok(Value::Unit)
                    }
                    Value::Unknown => Err("cannot determine effects of function call".to_owned()),
                    _ => Err("value is not a function".to_owned()),
                }
            }

        }
    }

    fn require(effect: Effect, allowed: &[Effect]) -> Result<(), String> {
        if allowed.contains(&effect) {
            Ok(())
        } else {
            Err(format!("effect '{}' is not declared", effect.name()))
        }
    }

    fn function(&mut self, function: &'a Expr) -> Result<Value<'a>, String> {
        let key = function as *const Expr;
        if let Some(state) = self.functions.get(&key) {
            return Ok(match state {
                FunctionState::Checking => Value::Unknown,
                FunctionState::Checked(value) => value.clone(),
            });
        }
        let Expr::Function { effects, body } = function else {
            unreachable!()
        };
        self.functions.insert(key, FunctionState::Checking);
        let result = self.expression(body, effects)?;
        self.functions.insert(key, FunctionState::Checked(result.clone()));
        Ok(result)
    }

    fn check_functions(&mut self, expression: &'a Expr) -> Result<(), String> {
        match expression {
            Expr::Function { body, .. } => {
                self.function(expression)?;
                self.check_functions(body)?;
            }
            Expr::Call(callee, args) => {
                self.check_functions(callee)?;
                for arg in args {
                    self.check_functions(arg)?;
                }
            }
            Expr::Ident(_) | Expr::String(_) => {}
        }
        Ok(())
    }
}
