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

pub(crate) fn check(bindings: &[(String, Expr)]) -> Result<(), String> {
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
    Ok(())
}

impl<'a> Checker<'a> {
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
            return Err(format!("top-level binding '{name}' cannot hold a mutable list"));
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
