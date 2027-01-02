//! Checks effects, types and result handling before a program runs.

use std::collections::{HashMap, HashSet};

use crate::ast::{Effect, Expr, Function};
use crate::builtins::Builtin;
use functions::FunctionState;
use results::ResultTracker;
use types::{Locals, Type};

mod arithmetic;
mod builtins;
mod control_flow;
mod expressions;
mod files;
mod functions;
mod lists;
mod narrowing;
mod results;
mod types;

struct Checker<'a> {
    globals: HashMap<&'a str, &'a Expr>,
    global_types: HashMap<&'a str, Type<'a>>,
    resolving: HashSet<&'a str>,
    functions: HashMap<*const Function, FunctionState<'a>>,
    /// Cached functions, in the order they were checked.
    checked: Vec<*const Function>,
    /// The number of function bodies currently being checked.
    depth: usize,
    /// The outermost unfinished function called recursively, by depth.
    lowest_recursion: usize,
    /// Functions still to be checked, including ones that are never called.
    pending: Vec<(&'a Function, Locals<'a>)>,
    results: ResultTracker<'a>,
    /// Whether each enclosing function uses `try`.
    try_used: Vec<bool>,
    /// The type broken with, if any, for each enclosing loop.
    loops: Vec<Option<Type<'a>>>,
}

/// What `main` needs and produces.
pub(crate) struct Main {
    pub(crate) effects: Vec<Effect>,
    pub(crate) returns_view: bool,
}

/// Checks a program, describing `main` if it is a function.
pub(crate) fn check(bindings: &[(String, Expr)]) -> Result<Option<Main>, String> {
    check_program(bindings, false)
}

pub(crate) fn check_interactive(bindings: &[(String, Expr)]) -> Result<(), String> {
    check_program(bindings, true).map(|_| ())
}

fn check_program(bindings: &[(String, Expr)], interactive: bool) -> Result<Option<Main>, String> {
    let mut checker = Checker {
        globals: HashMap::new(),
        global_types: Builtin::ALL
            .into_iter()
            .map(|builtin| (builtin.name(), Type::from(builtin)))
            .collect(),
        resolving: HashSet::new(),
        functions: HashMap::new(),
        checked: Vec::new(),
        depth: 0,
        lowest_recursion: usize::MAX,
        pending: Vec::new(),
        results: ResultTracker::default(),
        try_used: Vec::new(),
        loops: Vec::new(),
    };

    for (name, expression) in bindings {
        if checker.global_types.contains_key(name.as_str())
            || checker.globals.insert(name, expression).is_some()
        {
            return Err(format!("duplicate binding '{name}'"));
        }
    }

    for (name, _) in bindings {
        checker.global(name)?;
    }
    while let Some((function, locals)) = checker.pending.pop() {
        checker.function(function, &locals)?;
    }
    if interactive {
        checker.web_functions()?;
    }
    checker.main()
}

impl<'a> Checker<'a> {
    fn web_functions(&mut self) -> Result<(), String> {
        let list = Type::List {
            element: Box::new(Type::String),
            mutable: true,
        };
        for (name, args, expected) in [
            ("view", vec![list.clone()], Type::View),
            (
                "update",
                vec![list.clone(), Type::String, Type::String],
                list,
            ),
        ] {
            let Some(Type::Function { function, locals }) = self.global_types.get(name).cloned()
            else {
                return Err(format!(
                    "interactive web programs require a '{name}' function"
                ));
            };
            if !function.effects.is_empty() {
                return Err(format!("interactive web function '{name}' must be pure"));
            }
            if name == "view"
                && !matches!(
                    function.parameters.first().map(|p| &p.type_name),
                    Some(crate::ast::TypeName::List(element)) if matches!(element.as_ref(), crate::ast::TypeName::String)
                )
            {
                return Err("interactive web function 'view' must accept List<String>".to_owned());
            }
            if function.parameters.len() != args.len()
                || !function
                    .parameters
                    .iter()
                    .zip(&args)
                    .all(|(param, arg)| arg.fits(&Type::from(&param.type_name)))
            {
                return Err(format!(
                    "interactive web function '{name}' has an invalid signature"
                ));
            }
            let result = self.function(function, &locals)?;
            if !result.fits(&expected) {
                return Err(format!(
                    "interactive web function '{name}' has an invalid return type"
                ));
            }
        }
        Ok(())
    }

    fn main(&mut self) -> Result<Option<Main>, String> {
        let Some(Type::Function { function, locals }) = self.global_types.get("main").cloned()
        else {
            return Ok(None);
        };
        let result = match &function.return_type {
            Some(declared) => Type::from(declared),
            None => self.function(function, &locals)?,
        };
        let returns_view = match &result {
            Type::View => true,
            Type::Result(success) => matches!(**success, Type::View),
            _ => false,
        };
        Ok(Some(Main {
            effects: function.effects.clone(),
            returns_view,
        }))
    }

    fn global(&mut self, name: &'a str) -> Result<Type<'a>, String> {
        if let Some(found) = self.global_types.get(name) {
            return Ok(found.clone());
        }
        let expression = self
            .globals
            .get(name)
            .copied()
            .ok_or_else(|| format!("undefined binding '{name}'"))?;
        if !self.resolving.insert(name) {
            return Err(format!("cyclic binding '{name}'"));
        }
        // Globals are evaluated before `main`, so they may not perform effects.
        let outer_recursion = std::mem::replace(&mut self.lowest_recursion, usize::MAX);
        let found = self.expression(expression, &[], &Locals::new())?;
        // Its value cannot depend on a function that is still waiting for it.
        if self.lowest_recursion != usize::MAX {
            return Err(format!("cyclic binding '{name}'"));
        }
        self.lowest_recursion = outer_recursion;
        match found {
            Type::Result(_) => return Err("top-level bindings cannot hold a result".to_owned()),
            Type::Never => return Err(format!("cannot determine type of binding '{name}'")),
            _ => {}
        }
        // Shared mutable state would let any function change it without declaring so.
        if found.can_mutate() {
            return Err(format!(
                "top-level binding '{name}' cannot hold a mutable list"
            ));
        }
        self.resolving.remove(name);
        self.global_types.insert(name, found.clone());
        Ok(found)
    }

    fn require(effect: Effect, allowed: &[Effect]) -> Result<(), String> {
        if allowed.contains(&effect) {
            Ok(())
        } else {
            Err(format!("effect '{}' is not declared", effect.name()))
        }
    }
}
