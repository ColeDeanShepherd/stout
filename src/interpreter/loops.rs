use num_bigint::BigInt;

use super::value::{Exit, Locals, Value};
use super::Interpreter;
use crate::ast::Expr;

impl Interpreter<'_> {
    pub(super) fn evaluate_loop(
        &mut self,
        body: &Expr,
        locals: &Locals,
        tail: bool,
    ) -> Result<Value, Exit> {
        let outer = std::mem::replace(&mut self.break_is_tail, tail);
        let outcome = loop {
            match self.evaluate(body, locals) {
                Ok(_) => {}
                Err(Exit::Break(value)) => break Ok(value),
                Err(exit) => break Err(exit),
            }
        };
        self.break_is_tail = outer;
        outcome
    }

    pub(super) fn evaluate_for(
        &mut self,
        index: Option<&str>,
        item: &str,
        list: &Expr,
        body: &Expr,
        locals: &Locals,
    ) -> Result<Value, Exit> {
        let Value::List(list) = self.evaluate(list, locals)? else {
            return Err(Exit::Fault("for expects a list".to_owned()));
        };
        // Iterate over a copy, so the body may change the list.
        let items = list.borrow().clone();
        // Code after a `break` still runs here, so it is never a tail call.
        let outer = std::mem::replace(&mut self.break_is_tail, false);
        let mut scope = locals.clone();
        let mut outcome = Ok(Value::Nothing);
        for (position, value) in items.into_iter().enumerate() {
            if let Some(index) = index {
                scope.insert(index.to_owned(), Value::Integer(BigInt::from(position)));
            }
            scope.insert(item.to_owned(), value);
            match self.evaluate(body, &scope) {
                Ok(_) => {}
                Err(Exit::Break(_)) => break,
                Err(exit) => {
                    outcome = Err(exit);
                    break;
                }
            }
        }
        self.break_is_tail = outer;
        outcome
    }
}
