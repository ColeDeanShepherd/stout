use std::collections::{HashMap, HashSet};

use crate::parser::{Effect, Expr, Statement, StringPart, Variant};
use builtins::BUILTINS;

mod builtins;

type Locals<'a> = HashMap<&'a str, Binding<'a>>;

#[derive(Clone)]
struct Binding<'a> {
    value: Value<'a>,
    result_id: Option<usize>,
}

#[derive(Clone)]
enum Value<'a> {
    String,
    StdIn,
    StdOut,
    Unit,
    ReadLine,
    WriteLine,
    OkConstructor,
    ErrorConstructor,
    Integer,
    Boolean,
    ParseInt,
    RandomInt,
    Result(Box<Value<'a>>),
    Option(Box<Value<'a>>),
    Never,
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
    try_used: Vec<bool>,
    captured_results: Vec<HashSet<usize>>,
    unhandled: HashMap<usize, &'a str>,
    next_result_id: usize,
    loops: Vec<Option<Value<'a>>>,
}

pub(crate) fn check(bindings: &[(String, Expr)]) -> Result<(), String> {
    let mut checker = Checker {
        bindings: HashMap::new(),
        values: HashMap::from(BUILTINS),
        loops: Vec::new(),
        resolving: HashSet::new(),
        functions: HashMap::new(),
        pending: Vec::new(),
        try_used: Vec::new(),
        captured_results: Vec::new(),
        unhandled: HashMap::new(),
        next_result_id: 0,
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
        if matches!(value, Value::Result(_)) {
            return Err("top-level bindings cannot hold a result".to_owned());
        }
        if matches!(value, Value::Unknown) {
            return Err(format!("cannot determine type of binding '{name}'"));
        }
        self.resolving.remove(name);
        self.values.insert(name, value.clone());
        Ok(value)
    }

    fn lookup(&mut self, name: &'a str, locals: &Locals<'a>) -> Result<Value<'a>, String> {
        match locals.get(name) {
            Some(binding) => {
                if let Some(id) = binding.result_id {
                    if self.unhandled.remove(&id).is_none() {
                        if self.captured_results.last().is_some_and(|ids| ids.contains(&id)) {
                            return Err(format!("result binding '{name}' cannot be captured by a function"));
                        }
                        return Err(format!("result binding '{name}' was already used"));
                    }
                }
                Ok(binding.value.clone())
            }
            None => self.binding(name),
        }
    }

    fn local_binding(&mut self, name: &'a str, value: Value<'a>) -> Binding<'a> {
        let result_id = if matches!(value, Value::Result(_)) {
            let id = self.next_result_id;
            self.next_result_id += 1;
            self.unhandled.insert(id, name);
            Some(id)
        } else {
            None
        };
        Binding { value, result_id }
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
                let mut result_ids = Vec::new();
                for statement in statements {
                    match statement {
                        Statement::Binding(name, value) => {
                            if !names.insert(name.as_str()) {
                                return Err(format!("duplicate binding '{name}'"));
                            }
                            let value = self.expression(value, allowed, &scope)?;
                            if matches!(value, Value::Unknown) {
                                return Err(format!("cannot determine type of binding '{name}'"));
                            }
                            let binding = self.local_binding(name, value);
                            if let Some(id) = binding.result_id {
                                result_ids.push(id);
                            }
                            scope.insert(name, binding);
                        }
                        Statement::Expression(expression) => {
                            match self.expression(expression, allowed, &scope)? {
                                Value::Result(_) => return Err("result must be handled or propagated".to_owned()),
                                Value::Unknown => return Err("cannot determine whether expression returns a result".to_owned()),
                                _ => {}
                            }
                        }
                    }
                }
                let result = self.expression(result, allowed, &scope)?;
                for id in result_ids {
                    if let Some(name) = self.unhandled.remove(&id) {
                        return Err(format!("result binding '{name}' must be handled or propagated"));
                    }
                }
                Ok(result)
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
                    builtin => Self::builtin_call(builtin, &args, allowed),
                }
            }
            Expr::Integer(_) => Ok(Value::Integer),
            Expr::Compare(_, left, right) => {
                let left = self.expression(left, allowed, locals)?;
                let right = self.expression(right, allowed, locals)?;
                match (left, right) {
                    (Value::Integer, Value::Integer) => Ok(Value::Boolean),
                    _ => Err("comparison expects two integers".to_owned()),
                }
            }
            Expr::If { condition, then, otherwise } => {
                if !matches!(self.expression(condition, allowed, locals)?, Value::Boolean) {
                    return Err("if condition must be a comparison".to_owned());
                }
                let before = self.unhandled.clone();
                let then = self.expression(then, allowed, locals)?;
                let after_then = std::mem::replace(&mut self.unhandled, before);
                let otherwise = self.expression(otherwise, allowed, locals)?;
                self.unhandled.extend(after_then);
                Self::merge(then, otherwise)
                    .map_err(|_| "if branches must return compatible values".to_owned())
            }
            Expr::Loop(body) => {
                // A loop repeats, so it must not consume a single-use result from outside.
                self.require_handled("loop")?;
                self.loops.push(None);
                let body = self.expression(body, allowed, locals);
                let breaks = self.loops.pop().expect("loop context");
                match body? {
                    Value::Result(_) => return Err("result must be handled or propagated".to_owned()),
                    Value::Unknown => return Err("cannot determine whether expression returns a result".to_owned()),
                    _ => {}
                }
                Ok(breaks.unwrap_or(Value::Never))
            }
            Expr::Break(value) => {
                if self.loops.is_empty() {
                    return Err("break is only allowed inside a loop".to_owned());
                }
                let value = match value {
                    Some(value) => self.expression(value, allowed, locals)?,
                    None => Value::Unit,
                };
                self.require_handled("break")?;
                let breaks = self.loops.last_mut().expect("loop context");
                *breaks = Some(match breaks.take() {
                    Some(previous) => Self::merge(previous, value)
                        .map_err(|_| "break values must be compatible".to_owned())?,
                    None => value,
                });
                Ok(Value::Never)
            }
            Expr::Try(expression) => {
                let value = self.expression(expression, allowed, locals)?;
                let used = self.try_used.last_mut()
                    .ok_or_else(|| "try is only allowed inside a function".to_owned())?;
                *used = true;
                match value {
                    Value::Result(value) => {
                        self.require_handled("try")?;
                        Ok(*value)
                    }
                    _ => Err("try expects a result".to_owned()),
                }
            }
            Expr::Match { value, arms } => {
                let value = self.expression(value, allowed, locals)?;
                let (first, second, first_payload) = match value {
                    Value::Result(value) => (Variant::Ok, Variant::Error, *value),
                    Value::Option(value) => (Variant::Some, Variant::None, *value),
                    _ => return Err("match expects a result or option".to_owned()),
                };
                if arms.len() != 2 || !arms.iter().any(|arm| arm.variant == first)
                    || !arms.iter().any(|arm| arm.variant == second)
                {
                    return Err("match must cover both variants".to_owned());
                }
                let mut values = Vec::new();
                let before = self.unhandled.clone();
                let mut after = HashMap::new();
                for arm in arms {
                    self.unhandled = before.clone();
                    let mut scope = locals.clone();
                    let mut arm_result_id = None;
                    if let Some(name) = &arm.binding {
                        let payload = if arm.variant == first { first_payload.clone() } else { Value::String };
                        let binding = self.local_binding(name, payload);
                        arm_result_id = binding.result_id;
                        scope.insert(name, binding);
                    }
                    values.push(self.expression(&arm.expression, allowed, &scope)?);
                    if let Some(id) = arm_result_id {
                        if let Some(name) = self.unhandled.remove(&id) {
                            return Err(format!("result binding '{name}' must be handled or propagated"));
                        }
                    }
                    after.extend(self.unhandled.iter().map(|(id, name)| (*id, *name)));
                }
                self.unhandled = after;
                Self::merge(values.remove(0), values.remove(0))
            }
        }
    }

    fn merge(left: Value<'a>, right: Value<'a>) -> Result<Value<'a>, String> {
        match (left, right) {
            (Value::Never, value) | (value, Value::Never) => Ok(value),
            (Value::String, Value::String) => Ok(Value::String),
            (Value::Unit, Value::Unit) => Ok(Value::Unit),
            (Value::Integer, Value::Integer) => Ok(Value::Integer),
            (Value::Boolean, Value::Boolean) => Ok(Value::Boolean),
            (Value::ParseInt, Value::ParseInt) => Ok(Value::ParseInt),
            (Value::RandomInt, Value::RandomInt) => Ok(Value::RandomInt),
            (Value::StdIn, Value::StdIn) => Ok(Value::StdIn),
            (Value::StdOut, Value::StdOut) => Ok(Value::StdOut),
            (Value::Result(left), Value::Result(right)) => Ok(Value::Result(Box::new(Self::merge(*left, *right)?))),
            (Value::Option(left), Value::Option(right)) => Ok(Value::Option(Box::new(Self::merge(*left, *right)?))),
            (Value::ReadLine, Value::ReadLine) => Ok(Value::ReadLine),
            (Value::WriteLine, Value::WriteLine) => Ok(Value::WriteLine),
            (Value::OkConstructor, Value::OkConstructor) => Ok(Value::OkConstructor),
            (Value::ErrorConstructor, Value::ErrorConstructor) => Ok(Value::ErrorConstructor),
            (Value::Function { expression: left, locals }, Value::Function { expression: right, .. })
                if std::ptr::eq(left, right) => Ok(Value::Function { expression: left, locals }),
            (Value::Unknown, _) | (_, Value::Unknown) => Ok(Value::Unknown),
            _ => Err("match arms must return compatible values".to_owned()),
        }
    }

    fn require_handled(&self, operation: &str) -> Result<(), String> {
        match self.unhandled.values().next() {
            Some(name) => Err(format!("result binding '{name}' must be handled before {operation}")),
            None => Ok(()),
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
        let outer_unhandled = std::mem::take(&mut self.unhandled);
        self.try_used.push(false);
        self.captured_results.push(locals.values().filter_map(|binding| binding.result_id).collect());
        let outer_loops = std::mem::take(&mut self.loops);
        let result = self.expression(body, effects, locals);
        self.loops = outer_loops;
        self.captured_results.pop();
        let used = self.try_used.pop().expect("function try context");
        self.unhandled = outer_unhandled;
        let result = result?;
        if used && !matches!(result, Value::Result(_) | Value::Never) {
            return Err("function using try must return a result".to_owned());
        }
        self.functions.insert(key, FunctionState::Checked(result.clone()));
        Ok(result)
    }
}
