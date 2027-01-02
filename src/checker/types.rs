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
    /// Something that can be shown in a window.
    View,
    Result(Box<Type<'a>>),
    Option(Box<Type<'a>>),
    List { element: Box<Type<'a>>, mutable: bool },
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
            (
                Type::List { element: left, mutable: left_mutable },
                Type::List { element: right, mutable: right_mutable },
            ) => left_mutable == right_mutable && left == right,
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
            TypeName::View => Type::View,
            TypeName::Result(success) => Type::Result(Box::new(Type::from(success.as_ref()))),
            TypeName::Option(value) => Type::Option(Box::new(Type::from(value.as_ref()))),
            TypeName::List(element) => {
                Type::List { element: Box::new(Type::from(element.as_ref())), mutable: false }
            }
            TypeName::MutableList(element) => {
                Type::List { element: Box::new(Type::from(element.as_ref())), mutable: true }
            }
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
    pub(super) fn fits(&self, expected: &Type) -> bool {
        match (self, expected) {
            (Type::Never, _)
            | (Type::Integer | Type::NonZero, Type::Integer)
            | (Type::NonZero, Type::NonZero)
            | (Type::String, Type::String)
            | (Type::Boolean, Type::Boolean)
            | (Type::Nothing, Type::Nothing)
            | (Type::View, Type::View) => true,
            (Type::Result(found), Type::Result(expected))
            | (Type::Option(found), Type::Option(expected)) => found.fits(expected),
            // Anything could be appended to a mutable list, so its element type must match.
            (
                Type::List { element: found, mutable: true },
                Type::List { element: expected, mutable: true },
            ) => found == expected,
            (Type::List { element: found, .. }, Type::List { element: expected, mutable: false }) => {
                found.fits(expected)
            }
            _ => false,
        }
    }

    /// Whether using a value of this type could change a list.
    pub(super) fn can_mutate(&self) -> bool {
        match self {
            Type::List { element, mutable } => *mutable || element.can_mutate(),
            Type::Option(inner) | Type::Result(inner) => inner.can_mutate(),
            Type::Function { locals, .. } => {
                locals.values().any(|local| local.found.can_mutate())
            }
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
            (Type::View, Type::View) => Some(Type::View),
            (Type::Result(left), Type::Result(right)) => {
                Some(Type::Result(Box::new(left.merge(*right)?)))
            }
            (Type::Option(left), Type::Option(right)) => {
                Some(Type::Option(Box::new(left.merge(*right)?)))
            }
            (
                Type::List { element: left, mutable: left_mutable },
                Type::List { element: right, mutable: right_mutable },
            ) => {
                if left_mutable && right_mutable && left == right {
                    Some(Type::List { element: left, mutable: true })
                } else {
                    let element = Box::new(left.merge(*right)?);
                    Some(Type::List { element, mutable: false })
                }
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
