use std::collections::{HashMap, HashSet};

use crate::parser::{Effect, Expr, Statement, StringPart};

type Locals<'a> = HashMap<&'a str, Value<'a>>;

#[derive(Clone)]
enum Value<'a> {
    String,
    StdIn,
    StdOut,
    Unit,
    ReadLine,
    WriteLine,
    Function { expression: &'a Expr, locals: Locals<'a> },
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
    pending: Vec<Value<'a>>,
}

pub(crate) fn check(bindings: &[(String, Expr)]) -> Result<(), String> {
    let mut checker = Checker {
        bindings: HashMap::new(),
        values: HashMap::from([
            ("read_line", Value::ReadLine),
            ("std_in", Value::StdIn),
            ("write_line", Value::WriteLine),
            ("std_out", Value::StdOut),
        ]),
        resolving: HashSet::new(),
        functions: HashMap::new(),
        pending: Vec::new(),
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
    while let Some(Value::Function { expression, locals }) = checker.pending.pop() {
        checker.function(expression, &locals)?;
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
        let value = self.expression(expression, &[], &Locals::new())?;
        self.resolving.remove(name);
        self.values.insert(name, value.clone());
        Ok(value)
    }

    fn lookup(&mut self, name: &'a str, locals: &Locals<'a>) -> Result<Value<'a>, String> {
        match locals.get(name) {
            Some(value) => Ok(value.clone()),
            None => self.binding(name),
        }
    }

    fn expression(
        &mut self,
        expression: &'a Expr,
        allowed: &[Effect],
        locals: &Locals<'a>,
    ) -> Result<Value<'a>, String> {
        match expression {
            Expr::Ident(name) => self.lookup(name, locals),
            Expr::String(_) => Ok(Value::String),
            Expr::Interpolated(parts) => {
                for part in parts {
                    if let StringPart::Binding(name) = part {
                        match self.lookup(name, locals)? {
                            Value::String => {}
                            Value::Unknown => return Err(format!("cannot determine type of interpolation binding '{name}'")),
                            _ => return Err(format!("interpolation binding '{name}' is not a string")),
                        }
                    }
                }
                Ok(Value::String)
            }
            Expr::Function { .. } => {
                let value = Value::Function { expression, locals: locals.clone() };
                self.pending.push(value.clone());
                Ok(value)
            }
            Expr::Block { statements, result } => {
                let mut scope = locals.clone();
                let mut names = HashSet::new();
                for statement in statements {
                    match statement {
                        Statement::Binding(name, value) => {
                            if !names.insert(name.as_str()) {
                                return Err(format!("duplicate binding '{name}'"));
                            }
                            let value = self.expression(value, allowed, &scope)?;
                            scope.insert(name, value);
                        }
                        Statement::Expression(expression) => {
                            self.expression(expression, allowed, &scope)?;
                        }
                    }
                }
                self.expression(result, allowed, &scope)
            }
            Expr::Call(callee, args) => {
                let function = self.expression(callee, allowed, locals)?;
                let args = args
                    .iter()
                    .map(|arg| self.expression(arg, allowed, locals))
                    .collect::<Result<Vec<_>, _>>()?;
                match function {
                    Value::Function { expression, locals } => {
                        if !args.is_empty() {
                            return Err(format!("function expects 0 arguments, got {}", args.len()));
                        }
                        let Expr::Function { effects, .. } = expression else {
                            unreachable!()
                        };
                        for effect in effects {
                            Self::require(*effect, allowed)?;
                        }
                        self.function(expression, &locals)
                    }
                    Value::ReadLine => {
                        if args.len() != 1 {
                            return Err(format!("read_line expects 1 argument, got {}", args.len()));
                        }
                        if !matches!(args[0], Value::StdIn) {
                            return Err("read_line expects std_in".to_owned());
                        }
                        Self::require(Effect::ReadStdin, allowed)?;
                        Ok(Value::String)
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

    fn function(&mut self, function: &'a Expr, locals: &Locals<'a>) -> Result<Value<'a>, String> {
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
        let result = self.expression(body, effects, locals)?;
        self.functions.insert(key, FunctionState::Checked(result.clone()));
        Ok(result)
    }
}
