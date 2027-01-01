use super::types::{Locals, Type};
use super::Checker;
use crate::ast::{Effect, Expr, MatchArm, Variant};

impl<'a> Checker<'a> {
    pub(super) fn if_expression(
        &mut self,
        condition: &'a Expr,
        then: &'a Expr,
        otherwise: &'a Expr,
        allowed: &[Effect],
        locals: &Locals<'a>,
    ) -> Result<Type<'a>, String> {
        let condition_expression = condition;
        let condition = self.expression(condition, allowed, locals)?;
        if !matches!(condition, Type::Boolean | Type::Never) {
            return Err("if condition must be a comparison".to_owned());
        }
        let branches = [(then, true), (otherwise, false)];
        let (then, otherwise) = self.branches(branches, |checker, (branch, outcome)| {
            let scope = checker.narrow(condition_expression, outcome, locals)?;
            checker.expression(branch, allowed, &scope)
        })?;
        then.merge(otherwise)
            .ok_or_else(|| "if branches must return compatible values".to_owned())
    }

    pub(super) fn or_expression(
        &mut self,
        left: &'a Expr,
        right: &'a Expr,
        allowed: &[Effect],
        locals: &Locals<'a>,
    ) -> Result<Type<'a>, String> {
        let left_expression = left;
        let left = self.expression(left, allowed, locals)?;
        // The right side only runs when the left is false.
        let scope = self.narrow(left_expression, false, locals)?;
        // The right side may be skipped, so results it handles remain pending.
        let skipped = self.results.snapshot();
        let right = self.expression(right, allowed, &scope)?;
        self.results.join(skipped);
        match (left, right) {
            // `Never` covers a side such as `break`, which leaves instead of answering.
            (Type::Boolean | Type::Never, Type::Boolean | Type::Never) => Ok(Type::Boolean),
            _ => Err("'||' expects two conditions".to_owned()),
        }
    }

    pub(super) fn match_expression(
        &mut self,
        value: &'a Expr,
        arms: &'a [MatchArm],
        allowed: &[Effect],
        locals: &Locals<'a>,
    ) -> Result<Type<'a>, String> {
        let (success, failure, payload) = match self.expression(value, allowed, locals)? {
            Type::Result(payload) => (Variant::Ok, Variant::Error, *payload),
            Type::Option(payload) => (Variant::Some, Variant::None, *payload),
            // Nothing is known about the value yet, so the arms decide what it is.
            Type::Never if arms.iter().any(|arm| matches!(arm.variant, Variant::Ok | Variant::Error)) => {
                (Variant::Ok, Variant::Error, Type::Never)
            }
            Type::Never => (Variant::Some, Variant::None, Type::Never),
            _ => return Err("match expects a result or option".to_owned()),
        };
        let covers = |variant| arms.iter().any(|arm| arm.variant == variant);
        let [first, second] = arms else {
            return Err("match must cover both variants".to_owned());
        };
        if !covers(success) || !covers(failure) {
            return Err("match must cover both variants".to_owned());
        }

        let (first, second) = self.branches([first, second], |checker, arm| {
            let mut scope = locals.clone();
            let mut result_id = None;
            if let Some(name) = &arm.binding {
                // Only `error` and `ok`/`some` bind a value, and errors are messages.
                let found = if arm.variant == success { payload.clone() } else { Type::String };
                let local = checker.local(name, found);
                result_id = local.result_id;
                scope.insert(name, local);
            }
            let found = checker.expression(&arm.expression, allowed, &scope)?;
            if let Some(id) = result_id {
                checker.results.close(id)?;
            }
            Ok(found)
        })?;
        first
            .merge(second)
            .ok_or_else(|| "match arms must return compatible values".to_owned())
    }

    /// Checks alternative paths, each starting with the same unhandled results.
    fn branches<B>(
        &mut self,
        [first, second]: [B; 2],
        mut check: impl FnMut(&mut Self, B) -> Result<Type<'a>, String>,
    ) -> Result<(Type<'a>, Type<'a>), String> {
        let before = self.results.snapshot();
        let first = check(self, first)?;
        let after_first = self.results.snapshot();
        self.results.restore(before);
        let second = check(self, second)?;
        self.results.join(after_first);
        Ok((first, second))
    }

    pub(super) fn loop_expression(
        &mut self,
        body: &'a Expr,
        allowed: &[Effect],
        locals: &Locals<'a>,
    ) -> Result<Type<'a>, String> {
        // A loop repeats, so it must not consume a single-use result from outside.
        self.results.require_handled("loop")?;
        self.loops.push(None);
        let body = self.expression(body, allowed, locals);
        let broken_with = self.loops.pop().expect("loop context");
        Self::require_discardable(&body?)?;
        Ok(broken_with.unwrap_or(Type::Never))
    }

    pub(super) fn for_expression(
        &mut self,
        index: Option<&'a str>,
        item: &'a str,
        list: &'a Expr,
        body: &'a Expr,
        allowed: &[Effect],
        locals: &Locals<'a>,
    ) -> Result<Type<'a>, String> {
        let element = match self.expression(list, allowed, locals)? {
            Type::List { element, .. } => *element,
            Type::Never => Type::Never,
            _ => return Err("for expects a list".to_owned()),
        };
        self.results.require_handled("loop")?;
        let mut scope = locals.clone();
        if let Some(index) = index {
            scope.insert(index, self.local(index, Type::Integer));
        }
        scope.insert(item, self.local(item, element));
        // The loop itself produces nothing, so `break` may not carry anything else.
        self.loops.push(Some(Type::Nothing));
        let body = self.expression(body, allowed, &scope);
        self.loops.pop();
        Self::require_discardable(&body?)?;
        Ok(Type::Nothing)
    }

    pub(super) fn break_expression(
        &mut self,
        value: Option<&'a Expr>,
        allowed: &[Effect],
        locals: &Locals<'a>,
    ) -> Result<Type<'a>, String> {
        if self.loops.is_empty() {
            return Err("break is only allowed inside a loop".to_owned());
        }
        let found = match value {
            Some(value) => self.expression(value, allowed, locals)?,
            None => Type::Nothing,
        };
        self.results.require_handled("break")?;
        let broken_with = self.loops.last_mut().expect("loop context");
        *broken_with = Some(match broken_with.take() {
            Some(previous) => previous
                .merge(found)
                .ok_or_else(|| "break values must be compatible".to_owned())?,
            None => found,
        });
        Ok(Type::Never)
    }

    pub(super) fn try_expression(
        &mut self,
        value: &'a Expr,
        allowed: &[Effect],
        locals: &Locals<'a>,
    ) -> Result<Type<'a>, String> {
        let found = self.expression(value, allowed, locals)?;
        let used_try = self
            .try_used
            .last_mut()
            .ok_or_else(|| "try is only allowed inside a function".to_owned())?;
        *used_try = true;
        let success = match found {
            Type::Result(success) => *success,
            Type::Never => Type::Never,
            _ => return Err("try expects a result".to_owned()),
        };
        self.results.require_handled("try")?;
        Ok(success)
    }
}
