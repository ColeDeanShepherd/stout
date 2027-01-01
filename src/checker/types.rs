use std::collections::HashMap;

use crate::ast::{Function, TypeName};
use crate::builtins::Builtin;

pub(super) type Locals<'a> = HashMap<&'a str, Local<'a>>;

#[derive(Clone)]
pub(super) struct Local<'a> {
    pub(super) found: Type<'a>,
    /// Identifies a result that must be handled exactly once.
    pub(super) result_id: Option<usize>,
}

#[derive(Clone)]
pub(super) enum Type<'a> {
    String,
    Integer,
    /// An integer known not to be zero, usable wherever an integer is.
    NonZero,
    Boolean,
    Nothing,
    StdIn,
    StdOut,
    Result(Box<Type<'a>>),
    Option(Box<Type<'a>>),
    Builtin(Builtin),
    Function { function: &'a Function, locals: Locals<'a> },
    /// An expression that never produces a value, such as `break`.
    Never,
}

impl PartialEq for Type<'_> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Type::Result(left), Type::Result(right))
            | (Type::Option(left), Type::Option(right)) => left == right,
            (Type::Builtin(left), Type::Builtin(right)) => left == right,
            (Type::Function { function, .. }, Type::Function { function: other, .. }) => {
                std::ptr::eq(*function, *other)
            }
            _ => std::mem::discriminant(self) == std::mem::discriminant(other),
        }
    }
}

impl<'a> From<Builtin> for Type<'a> {
    fn from(builtin: Builtin) -> Self {
        match builtin {
            Builtin::StdIn => Type::StdIn,
            Builtin::StdOut => Type::StdOut,
            function => Type::Builtin(function),
        }
    }
}

impl<'a> From<&TypeName> for Type<'a> {
    fn from(name: &TypeName) -> Self {
        match name {
            TypeName::Int => Type::Integer,
            TypeName::NonZero => Type::NonZero,
            TypeName::String => Type::String,
            TypeName::Bool => Type::Boolean,
            TypeName::Nothing => Type::Nothing,
            TypeName::Result(success) => Type::Result(Box::new(Type::from(success.as_ref()))),
            TypeName::Option(value) => Type::Option(Box::new(Type::from(value.as_ref()))),
        }
    }
}

impl<'a> Type<'a> {
    pub(super) fn is_integer(&self) -> bool {
        matches!(self, Type::Integer | Type::NonZero | Type::Never)
    }

    pub(super) fn is_nonzero(&self) -> bool {
        matches!(self, Type::NonZero | Type::Never)
    }

    /// Whether a value of this type can be used where `expected` is declared.
    pub(super) fn fits(&self, expected: &TypeName) -> bool {
        match (self, expected) {
            (Type::Never, _)
            | (Type::Integer | Type::NonZero, TypeName::Int)
            | (Type::NonZero, TypeName::NonZero)
            | (Type::String, TypeName::String)
            | (Type::Boolean, TypeName::Bool)
            | (Type::Nothing, TypeName::Nothing) => true,
            (Type::Result(found), TypeName::Result(expected))
            | (Type::Option(found), TypeName::Option(expected)) => found.fits(expected),
            _ => false,
        }
    }

    /// Combines the types of two paths, or returns `None` if they are incompatible.
    pub(super) fn merge(self, other: Self) -> Option<Self> {
        match (self, other) {
            (Type::Never, found) | (found, Type::Never) => Some(found),
            (Type::String, Type::String) => Some(Type::String),
            (Type::NonZero, Type::NonZero) => Some(Type::NonZero),
            (Type::Integer | Type::NonZero, Type::Integer | Type::NonZero) => Some(Type::Integer),
            (Type::Boolean, Type::Boolean) => Some(Type::Boolean),
            (Type::Nothing, Type::Nothing) => Some(Type::Nothing),
            (Type::StdIn, Type::StdIn) => Some(Type::StdIn),
            (Type::StdOut, Type::StdOut) => Some(Type::StdOut),
            (Type::Result(left), Type::Result(right)) => {
                Some(Type::Result(Box::new(left.merge(*right)?)))
            }
            (Type::Option(left), Type::Option(right)) => {
                Some(Type::Option(Box::new(left.merge(*right)?)))
            }
            (Type::Builtin(left), Type::Builtin(right)) if left == right => {
                Some(Type::Builtin(left))
            }
            (Type::Function { function, locals }, Type::Function { function: other, .. })
                if std::ptr::eq(function, other) =>
            {
                Some(Type::Function { function, locals })
            }
            _ => None,
        }
    }
}
