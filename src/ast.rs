use std::rc::Rc;

use num_bigint::BigInt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Effect {
    ReadStdin,
    WriteStdout,
    Random,
    ReadFile,
    WriteFile,
}

impl Effect {
    pub(crate) const ALL: [Effect; 5] = [
        Effect::ReadStdin,
        Effect::WriteStdout,
        Effect::Random,
        Effect::ReadFile,
        Effect::WriteFile,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Effect::ReadStdin => "read_stdin",
            Effect::WriteStdout => "write_stdout",
            Effect::Random => "random",
            Effect::ReadFile => "read_file",
            Effect::WriteFile => "write_file",
        }
    }
}

#[derive(Debug)]
pub(crate) enum Expr {
    Ident(String),
    String(String),
    Interpolated(Vec<StringPart>),
    Integer(BigInt),
    Function(Rc<Function>),
    Call(Box<Expr>, Vec<Expr>),
    Block { statements: Vec<Statement>, result: Box<Expr> },
    Compare(Comparison, Box<Expr>, Box<Expr>),
    /// Evaluates the right side only if the left side is false.
    Or(Box<Expr>, Box<Expr>),
    If { condition: Box<Expr>, then: Box<Expr>, otherwise: Box<Expr> },
    Match { value: Box<Expr>, arms: Vec<MatchArm> },
    Loop(Box<Expr>),
    /// Runs the body once for each item of a list.
    For { index: Option<String>, item: String, list: Box<Expr>, body: Box<Expr> },
    Break(Option<Box<Expr>>),
    Try(Box<Expr>),
    Arithmetic(Operator, Box<Expr>, Box<Expr>),
    Negate(Box<Expr>),
    /// An empty mutable list of the given element type.
    NewList(TypeName),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}

impl Operator {
    pub(crate) fn symbol(self) -> char {
        match self {
            Operator::Add => '+',
            Operator::Subtract => '-',
            Operator::Multiply => '*',
            Operator::Divide => '/',
            Operator::Remainder => '%',
        }
    }
}

#[derive(Debug)]
pub(crate) struct Function {
    pub(crate) parameters: Vec<Parameter>,
    /// Inferred from the body when omitted.
    pub(crate) return_type: Option<TypeName>,
    pub(crate) effects: Vec<Effect>,
    pub(crate) body: Expr,
}

#[derive(Debug)]
pub(crate) struct Parameter {
    pub(crate) name: String,
    pub(crate) type_name: TypeName,
}

/// A type as written in source.
#[derive(Debug)]
pub(crate) enum TypeName {
    Int,
    NonZero,
    String,
    Bool,
    Nothing,
    View,
    Result(Box<TypeName>),
    Option(Box<TypeName>),
    /// A view of a list that cannot change it.
    List(Box<TypeName>),
    MutableList(Box<TypeName>),
}

impl TypeName {
    pub(crate) fn contains_result(&self) -> bool {
        match self {
            TypeName::Result(_) => true,
            TypeName::Option(inner) | TypeName::List(inner) | TypeName::MutableList(inner) => {
                inner.contains_result()
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Comparison {
    Less,
    Greater,
    Equal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Variant {
    Ok,
    Error,
    Some,
    None,
}

#[derive(Debug)]
pub(crate) struct MatchArm {
    pub(crate) variant: Variant,
    pub(crate) binding: Option<String>,
    pub(crate) expression: Expr,
}

#[derive(Debug)]
pub(crate) enum Statement {
    Binding(String, Expr),
    Expression(Expr),
}

#[derive(Debug)]
pub(crate) enum StringPart {
    Text(String),
    Binding(String),
}
