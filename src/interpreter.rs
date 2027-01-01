use std::collections::{HashMap, HashSet};
use std::io::{BufRead, Write};

use num_bigint::BigInt;

use crate::checker;
use crate::parser::{self, Comparison, Expr, Statement, StringPart, Variant};
use crate::random::Random;

mod builtins;

type Locals = HashMap<String, Value>;

#[derive(Clone)]
enum Value {
    String(String),
    Function { body: Box<Expr>, locals: Locals },
    ReadLine,
    WriteLine,
    StdIn,
    StdOut,
    Unit,
    Result(Result<Box<Value>, String>),
    Option(Option<Box<Value>>),
    OkConstructor,
    ErrorConstructor,
    Integer(BigInt),
    Boolean(bool),
    ParseInt,
    RandomInt,
    Propagate(String),
    Break(Box<Value>),
}

// Returns early when `try` or `break` is leaving the enclosing expression.
macro_rules! evaluate {
    ($expression:expr) => {
        match $expression? {
            exit @ (Value::Propagate(_) | Value::Break(_)) => return Ok(exit),
            value => value,
        }
    };
}

/// Returns an integer in an inclusive, non-empty range.
pub(crate) type RandomSource<'a> = dyn FnMut(&BigInt, &BigInt) -> BigInt + 'a;

struct Interpreter<'a> {
    bindings: HashMap<String, Value>,
    stdin: &'a mut dyn BufRead,
    stdout: &'a mut dyn Write,
    random: &'a mut RandomSource<'a>,
}

impl Interpreter<'_> {
    fn evaluate(&mut self, expr: &Expr, locals: &Locals) -> Result<Value, String> {
        match expr {
            Expr::Ident(name) => locals
                .get(name)
                .or_else(|| self.bindings.get(name))
                .cloned()
                .ok_or_else(|| format!("undefined binding '{name}'")),
            Expr::String(value) => Ok(Value::String(value.clone())),
            Expr::Interpolated(parts) => {
                let mut text = String::new();
                for part in parts {
                    match part {
                        StringPart::Text(value) => text.push_str(value),
                        StringPart::Binding(name) => {
                            match locals.get(name).or_else(|| self.bindings.get(name)) {
                                Some(Value::String(value)) => text.push_str(value),
                                Some(_) => return Err(format!("interpolation binding '{name}' is not a string")),
                                None => return Err(format!("undefined binding '{name}'")),
                            }
                        }
                    }
                }
                Ok(Value::String(text))
            }
            Expr::Function { body, .. } => Ok(Value::Function {
                body: body.clone(),
                locals: locals.clone(),
            }),
            Expr::Call(callee, args) => {
                let function = evaluate!(self.evaluate(callee, locals));
                let mut values = Vec::new();
                for arg in args {
                    values.push(evaluate!(self.evaluate(arg, locals)));
                }
                self.call(function, values)
            }
            Expr::Block { statements, result } => {
                let mut scope = locals.clone();
                let mut names = HashSet::new();
                for statement in statements {
                    match statement {
                        Statement::Binding(name, expression) => {
                            if !names.insert(name) {
                                return Err(format!("duplicate binding '{name}'"));
                            }
                            let value = evaluate!(self.evaluate(expression, &scope));
                            scope.insert(name.clone(), value);
                        }
                        Statement::Expression(expression) => {
                            if matches!(evaluate!(self.evaluate(expression, &scope)), Value::Result(_)) {
                                return Err("result must be handled or propagated".to_owned());
                            }
                        }
                    }
                }
                self.evaluate(result, &scope)
            }
            Expr::Try(expression) => {
                match evaluate!(self.evaluate(expression, locals)) {
                    Value::Result(Ok(value)) => Ok(*value),
                    Value::Result(Err(error)) => Ok(Value::Propagate(error)),
                    _ => Err("try expects a result".to_owned()),
                }
            }
            Expr::Match { value, arms } => {
                let value = evaluate!(self.evaluate(value, locals));
                let (variant, payload) = match value {
                    Value::Result(Ok(value)) => (Variant::Ok, Some(*value)),
                    Value::Result(Err(error)) => (Variant::Error, Some(Value::String(error))),
                    Value::Option(Some(value)) => (Variant::Some, Some(*value)),
                    Value::Option(None) => (Variant::None, None),
                    _ => return Err("match expects a result or option".to_owned()),
                };
                let arm = arms.iter().find(|arm| arm.variant == variant)
                    .ok_or_else(|| "non-exhaustive match".to_owned())?;
                let mut scope = locals.clone();
                if let (Some(name), Some(value)) = (&arm.binding, payload) {
                    scope.insert(name.clone(), value);
                }
                self.evaluate(&arm.expression, &scope)
            }
            Expr::Integer(value) => Ok(Value::Integer(value.clone())),
            Expr::Compare(comparison, left, right) => {
                let left = evaluate!(self.evaluate(left, locals));
                let right = evaluate!(self.evaluate(right, locals));
                match (left, right) {
                    (Value::Integer(left), Value::Integer(right)) => Ok(Value::Boolean(match comparison {
                        Comparison::Less => left < right,
                        Comparison::Greater => left > right,
                        Comparison::Equal => left == right,
                    })),
                    _ => Err("comparison expects two integers".to_owned()),
                }
            }
            Expr::If { condition, then, otherwise } => {
                match evaluate!(self.evaluate(condition, locals)) {
                    Value::Boolean(true) => self.evaluate(then, locals),
                    Value::Boolean(false) => self.evaluate(otherwise, locals),
                    _ => Err("if condition must be a comparison".to_owned()),
                }
            }
            Expr::Loop(body) => loop {
                match self.evaluate(body, locals)? {
                    Value::Break(value) => return Ok(*value),
                    propagate @ Value::Propagate(_) => return Ok(propagate),
                    _ => {}
                }
            },
            Expr::Break(value) => {
                let value = match value {
                    Some(value) => evaluate!(self.evaluate(value, locals)),
                    None => Value::Unit,
                };
                Ok(Value::Break(Box::new(value)))
            }
        }
    }

    fn call(&mut self, function: Value, args: Vec<Value>) -> Result<Value, String> {
        match function {
            Value::Function { body, locals } => {
                if !args.is_empty() {
                    return Err(format!("function expects 0 arguments, got {}", args.len()));
                }
                match self.evaluate(&body, &locals)? {
                    Value::Propagate(error) => Ok(Value::Result(Err(error))),
                    value => Ok(value),
                }
            }
            builtin => self.builtin_call(builtin, args),
        }
    }
}

pub(crate) fn run(source: &str, stdin: &mut dyn BufRead, stdout: &mut dyn Write) -> Result<(), String> {
    let mut random = Random::new();
    run_with_random(source, stdin, stdout, &mut |low, high| random.between(low, high))
}

pub(crate) fn run_with_random<'a>(
    source: &str,
    stdin: &'a mut dyn BufRead,
    stdout: &'a mut dyn Write,
    random: &'a mut RandomSource<'a>,
) -> Result<(), String> {
    let bindings = parser::parse(source)?;
    checker::check(&bindings)?;
    let mut interpreter = Interpreter {
        bindings: builtins::bindings().collect(),
        stdin,
        stdout,
        random,
    };
    for (name, expression) in bindings {
        if interpreter.bindings.contains_key(&name) {
            return Err(format!("duplicate binding '{name}'"));
        }
        let value = interpreter.evaluate(&expression, &Locals::new())?;
        interpreter.bindings.insert(name, value);
    }
    let main = interpreter
        .bindings
        .get("main")
        .cloned()
        .ok_or_else(|| "missing 'main' binding".to_owned())?;
    match interpreter.call(main, Vec::new())? {
        Value::Result(Err(error)) | Value::Propagate(error) => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    fn output(source: &str) -> Result<String, String> {
        let mut stdout = Vec::new();
        run(source, &mut io::empty(), &mut stdout)?;
        Ok(String::from_utf8(stdout).unwrap())
    }

    #[test]
    fn runs_hello_world() {
        assert_eq!(
            output(r#"main = fn () effects(write_stdout) -> write_line(std_out, "Hello, world!");"#).unwrap(),
            "Hello, world!\n"
        );
    }

    #[test]
    fn evaluates_bindings_calls_and_function_results() {
        let source = r#"
            message = "Hello\nworld!";
            print = fn () effects(write_stdout) -> write_line(std_out, message);
            main = fn () effects(write_stdout) -> print();
        "#;
        assert_eq!(output(source).unwrap(), "Hello\nworld!\n");
    }

    #[test]
    fn function_results_are_passed_to_calls() {
        let source = r#"
            greeting = fn () -> "Hello";
            main = fn () effects(write_stdout) -> write_line(std_out, greeting());
        "#;
        assert_eq!(output(source).unwrap(), "Hello\n");
    }

    #[test]
    fn greets_names_from_input() {
        let source = include_str!("../examples/greet.stout");
        for (input, expected) in [
            ("Ada\n", "Enter your name:\nHello, Ada!\n"),
            ("  Zoë  \r\n", "Enter your name:\nHello,   Zoë  !\n"),
            ("{name}", "Enter your name:\nHello, {name}!\n"),
            ("\n", "Enter your name:\nHello, !\n"),
        ] {
            let mut stdout = Vec::new();
            run(source, &mut input.as_bytes(), &mut stdout).unwrap();
            assert_eq!(String::from_utf8(stdout).unwrap(), expected);
        }
    }

    #[test]
    fn blocks_scope_bindings_and_functions_capture_them() {
        let source = r#"
            name = "global";
            make = fn () -> {
                name = "Ada";
                fn () -> name
            };
            main = fn () effects(write_stdout) -> {
                greeting = make();
                name = "other";
                result = { name = "nested"; greeting() };
                write_line(std_out, "{{{result}}}, {name}!");
            };
        "#;
        assert_eq!(output(source).unwrap(), "{Ada}, other!\n");
    }

    #[test]
    fn reports_block_and_input_errors() {
        for (source, expected) in [
            (r#"main = fn () -> { name = "x"; name = "y"; name };"#, "duplicate binding 'name'"),
            (r#"main = fn () -> { unused = { name = "x"; name }; name };"#, "undefined binding 'name'"),
            (r#"main = fn () -> "{std_out}";"#, "interpolation binding 'std_out' is not a string"),
            (r#"main = fn () -> "{missing}";"#, "undefined binding 'missing'"),
            (r#"main = fn () -> "{bad name}";"#, "invalid interpolation binding"),
            (r#"main = fn () -> "{name";"#, "unterminated string interpolation"),
            (r#"main = fn () -> "}";"#, "unmatched '}'"),
        ] {
            let error = output(source).unwrap_err();
            assert!(error.contains(expected), "{source}: {error}");
        }
        let mut stdout = Vec::new();
        let error = run(include_str!("../examples/greet.stout"), &mut io::empty(), &mut stdout).unwrap_err();
        assert!(error.contains("No name provided"), "{error}");
        assert_eq!(stdout, b"Enter your name:\n");
    }

    #[test]
    fn propagates_input_errors() {
        struct Broken;
        impl io::Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("broken input"))
            }
        }
        impl io::BufRead for Broken {
            fn fill_buf(&mut self) -> io::Result<&[u8]> {
                Err(io::Error::other("broken input"))
            }
            fn consume(&mut self, _: usize) {}
        }
        let error = run(include_str!("../examples/greet.stout"), &mut Broken, &mut Vec::new()).unwrap_err();
        assert!(error.contains("broken input"), "{error}");
    }

    #[test]
    fn reports_invalid_programs() {
        for (source, error) in [
            ("", "missing 'main'"),
            ("main = fn () -> missing;", "undefined binding 'missing'"),
            ("main = \"text\";", "not a function"),
            ("main = fn () -> write_line(std_out);", "expects 2 arguments"),
            ("main = fn () -> write_line(\"x\", \"y\");", "expects std_out"),
            ("main = fn () -> \"x\"", "expected Semicolon"),
            ("main = fn () -> \"x\\q\";", "unknown escape"),
            ("main = fn () -> \"x;", "unterminated string"),
            ("main = fn () -> \"x\"; main = fn () -> \"y\";", "duplicate binding"),
            ("main = fn (x) -> x;", "expected RightParen"),
        ] {
            let actual = output(source).unwrap_err();
            assert!(actual.contains(error), "{source:?}: {actual}");
        }
    }

    #[test]
    fn propagates_output_errors() {
        struct Broken;
        impl Write for Broken {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::Error::other("broken output"))
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let error = run(
            r#"main = fn () effects(write_stdout) -> write_line(std_out, "Hello");"#,
            &mut io::empty(),
            &mut Broken,
        )
        .unwrap_err();
        assert!(error.contains("broken output"));
    }

    #[test]
    fn prompt_flush_failure_is_reported_before_reading() {
        struct BrokenFlush(Vec<u8>);
        impl Write for BrokenFlush {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.0.extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Err(io::Error::other("broken flush"))
            }
        }
        let mut stdin = io::Cursor::new(b"Ada\n");
        let mut stdout = BrokenFlush(Vec::new());
        let error = run(include_str!("../examples/greet.stout"), &mut stdin, &mut stdout).unwrap_err();
        assert!(error.contains("broken flush"), "{error}");
        assert_eq!(stdout.0, b"Enter your name:\n");
        assert_eq!(stdin.position(), 0);
    }

    #[test]
    fn block_statements_keep_order_and_return_the_last_expression() {
        let source = r#"
            main = fn () effects(write_stdout) -> {
                first = "one";
                try write_line(std_out, first);
                second = "two";
                try write_line(std_out, second);
                ok(first)
            };
        "#;
        assert_eq!(output(source).unwrap(), "one\ntwo\n");
        let source = r#"
            value = fn () -> { "discarded"; "result"; };
            main = fn () effects(write_stdout) -> write_line(std_out, value());
        "#;
        assert_eq!(output(source).unwrap(), "result\n");
    }
}
