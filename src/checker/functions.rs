//! Checks function bodies and calls, inferring undeclared return types.

use super::types::{Locals, Type};
use super::Checker;
use crate::ast::{Effect, Expr, Function};

/// Bounds inference for types that never settle, such as `f = fn () -> ok(f());`.
const MAX_INFERENCE_PASSES: usize = 8;

pub(super) enum FunctionState<'a> {
    Checking {
        depth: usize,
        /// The return type that recursive calls produce during this pass.
        assumed: Type<'a>,
        recursed: bool,
    },
    Checked(Type<'a>),
}

impl<'a> Checker<'a> {
    pub(super) fn call(
        &mut self,
        callee: &'a Expr,
        args: &'a [Expr],
        allowed: &[Effect],
        locals: &Locals<'a>,
    ) -> Result<Type<'a>, String> {
        let callee = self.expression(callee, allowed, locals)?;
        let args = args
            .iter()
            .map(|arg| self.expression(arg, allowed, locals))
            .collect::<Result<Vec<_>, _>>()?;
        match callee {
            Type::Function { function, locals } => {
                let parameters = &function.parameters;
                if args.len() != parameters.len() {
                    return Err(format!(
                        "function expects {} arguments, got {}",
                        parameters.len(),
                        args.len()
                    ));
                }
                for (arg, parameter) in args.iter().zip(parameters) {
                    if !arg.fits(&Type::from(&parameter.type_name)) {
                        return Err(format!(
                            "argument '{}' does not match its declared type",
                            parameter.name
                        ));
                    }
                }
                for effect in &function.effects {
                    Self::require(*effect, allowed)?;
                }
                // A declared type lets calls, including recursive ones, skip the body.
                match &function.return_type {
                    Some(declared) => Ok(Type::from(declared)),
                    None => self.function(function, &locals),
                }
            }
            Type::Builtin(builtin) => Self::builtin_call(builtin, &args, allowed),
            Type::Never => Ok(Type::Never),
            _ => Err("value is not a function".to_owned()),
        }
    }

    /// Checks a function body and returns the type it produces.
    ///
    /// A recursive call is first assumed to produce no value, so the other paths
    /// decide the type. The body is then checked again until the type is stable.
    pub(super) fn function(
        &mut self,
        function: &'a Function,
        locals: &Locals<'a>,
    ) -> Result<Type<'a>, String> {
        let key = function as *const Function;
        match self.functions.get_mut(&key) {
            Some(FunctionState::Checked(result)) => return Ok(result.clone()),
            Some(FunctionState::Checking { depth, assumed, recursed }) => {
                *recursed = true;
                self.lowest_recursion = self.lowest_recursion.min(*depth);
                return Ok(assumed.clone());
            }
            None => {}
        }

        let depth = self.depth;
        let outer_recursion = self.lowest_recursion;
        let checked_before = self.checked.len();
        let mut assumed = Type::Never;
        for _ in 0..MAX_INFERENCE_PASSES {
            self.lowest_recursion = usize::MAX;
            let state =
                FunctionState::Checking { depth, assumed: assumed.clone(), recursed: false };
            self.functions.insert(key, state);
            self.depth += 1;
            let result = self.function_body(function, locals);
            self.depth = depth;
            let result = result?;

            let recursed = matches!(
                self.functions.get(&key),
                Some(FunctionState::Checking { recursed: true, .. })
            );
            if recursed && result != assumed {
                // Anything checked during this pass may rely on the old assumption.
                for stale in self.checked.split_off(checked_before) {
                    self.functions.remove(&stale);
                }
                assumed = result;
                continue;
            }

            if self.lowest_recursion < depth {
                // Depends on an unfinished caller, so it must be checked again later.
                self.functions.remove(&key);
                self.lowest_recursion = self.lowest_recursion.min(outer_recursion);
            } else {
                self.functions.insert(key, FunctionState::Checked(result.clone()));
                self.checked.push(key);
                self.lowest_recursion = outer_recursion;
            }
            return Ok(result);
        }
        Err("cannot infer the return type of a recursive function; declare it".to_owned())
    }

    /// Checks a function body once, isolated from the caller's control flow.
    fn function_body(
        &mut self,
        function: &'a Function,
        locals: &Locals<'a>,
    ) -> Result<Type<'a>, String> {
        let captured = locals.values().filter_map(|local| local.result_id).collect();
        let outer_results = self.results.enter_function(captured);
        let outer_loops = std::mem::take(&mut self.loops);
        self.try_used.push(false);

        let result = self.parameterized_body(function, locals);

        let used_try = self.try_used.pop().expect("function try context");
        self.loops = outer_loops;
        self.results.leave_function(outer_results);

        let result = result?;
        if used_try && !matches!(result, Type::Result(_) | Type::Never) {
            return Err("function using try must return a result".to_owned());
        }
        let Some(declared) = &function.return_type else {
            return Ok(result);
        };
        let declared = Type::from(declared);
        if !result.fits(&declared) {
            return Err("function body does not match its declared return type".to_owned());
        }
        Ok(declared)
    }

    /// Checks a function body with its parameters in scope.
    fn parameterized_body(
        &mut self,
        function: &'a Function,
        locals: &Locals<'a>,
    ) -> Result<Type<'a>, String> {
        let mut scope = locals.clone();
        let mut result_ids = Vec::new();
        for parameter in &function.parameters {
            let local = self.local(&parameter.name, Type::from(&parameter.type_name));
            result_ids.extend(local.result_id);
            scope.insert(&parameter.name, local);
        }
        let found = self.expression(&function.body, &function.effects, &scope)?;
        for id in result_ids {
            self.results.close(id)?;
        }
        Ok(found)
    }
}
