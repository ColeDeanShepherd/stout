use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use num_bigint::BigInt;

use crate::ast::Function;
use crate::builtins::Builtin;
use crate::view::View;

pub(super) type Locals = HashMap<String, Value>;

/// Copies of a list share its items, so changes are visible through each.
pub(super) type List = Rc<RefCell<Vec<Value>>>;

#[derive(Clone)]
pub(super) enum Value {
    String(String),
    Integer(BigInt),
    Boolean(bool),
    Nothing,
    StdIn,
    StdOut,
    View(View),
    Result(Result<Box<Value>, String>),
    Option(Option<Box<Value>>),
    List(List),
    Builtin(Builtin),
    Function { function: Rc<Function>, locals: Locals },
}

impl From<Builtin> for Value {
    fn from(builtin: Builtin) -> Self {
        match builtin {
            Builtin::StdIn => Value::StdIn,
            Builtin::StdOut => Value::StdOut,
            function => Value::Builtin(function),
        }
    }
}

/// Why evaluation left an expression without producing a value.
pub(super) enum Exit {
    /// The program cannot continue.
    Fault(String),
    /// `try` is returning an error from the current function.
    Propagate(String),
    /// `break` is leaving the current loop.
    Break(Value),
    /// A call in tail position, made after the current function's frame is gone.
    TailCall(Value, Vec<Value>),
}

impl From<String> for Exit {
    fn from(message: String) -> Self {
        Exit::Fault(message)
    }
}

impl From<Exit> for String {
    fn from(exit: Exit) -> Self {
        match exit {
            Exit::Fault(message) | Exit::Propagate(message) => message,
            Exit::Break(_) => "break is only allowed inside a loop".to_owned(),
            Exit::TailCall(..) => "tail call outside a function".to_owned(),
        }
    }
}
