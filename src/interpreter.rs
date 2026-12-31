use std::collections::{HashMap, HashSet};
use std::io::{BufRead, Write};

use crate::checker;
use crate::parser::{self, Expr, Statement, StringPart, Variant};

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
    Propagate(String),
}

macro_rules! evaluate {
    ($expression:expr) => {
        match $expression? {
            Value::Propagate(error) => return Ok(Value::Propagate(error)),
            value => value,
        }
    };
}

struct Interpreter<'a> {
    bindings: HashMap<String, Value>,
    stdin: &'a mut dyn BufRead,
    stdout: &'a mut dyn Write,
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
            Value::ReadLine => {
                if args.len() != 1 {
                    return Err(format!("read_line expects 1 argument, got {}", args.len()));
                }
                if !matches!(args[0], Value::StdIn) {
                    return Err("read_line expects std_in".to_owned());
                }
                let mut line = String::new();
                let count = match self.stdin.read_line(&mut line) {
                    Ok(count) => count,
                    Err(error) => return Ok(Value::Result(Err(format!("failed to read from std_in: {error}")))),
                };
                if count == 0 {
                    return Ok(Value::Result(Ok(Box::new(Value::Option(None)))));
                }
                if line.ends_with('\n') {
                    line.pop();
                    if line.ends_with('\r') {
                        line.pop();
                    }
                }
                Ok(Value::Result(Ok(Box::new(Value::Option(Some(Box::new(Value::String(line))))))))
            }
            Value::WriteLine => {
                if args.len() != 2 {
                    return Err(format!("write_line expects 2 arguments, got {}", args.len()));
                }
                match (&args[0], &args[1]) {
                    (Value::StdOut, Value::String(text)) => {
                        if let Err(error) = writeln!(self.stdout, "{text}") {
                            return Ok(Value::Result(Err(format!("failed to write to std_out: {error}"))));
                        }
                        if let Err(error) = self.stdout.flush() {
                            return Ok(Value::Result(Err(format!("failed to flush std_out: {error}"))));
                        }
                        Ok(Value::Result(Ok(Box::new(Value::Unit))))
                    }
                    _ => Err("write_line expects std_out and a string".to_owned()),
                }
            }
            Value::OkConstructor => match args.as_slice() {
                [] => Ok(Value::Result(Ok(Box::new(Value::Unit)))),
                [value] => Ok(Value::Result(Ok(Box::new(value.clone())))),
                _ => Err(format!("ok expects 0 or 1 argument, got {}", args.len())),
            },
            Value::ErrorConstructor => match args.as_slice() {
                [Value::String(error)] => Ok(Value::Result(Err(error.clone()))),
                [_] => Err("error expects a string".to_owned()),
                _ => Err(format!("error expects 1 argument, got {}", args.len())),
            },
            _ => Err("value is not a function".to_owned()),
        }
    }
}

pub(crate) fn run(source: &str, stdin: &mut dyn BufRead, stdout: &mut dyn Write) -> Result<(), String> {
    let bindings = parser::parse(source)?;
    checker::check(&bindings)?;
    let mut interpreter = Interpreter {
        bindings: HashMap::from([
            ("read_line".to_owned(), Value::ReadLine),
            ("ok".to_owned(), Value::OkConstructor),
            ("error".to_owned(), Value::ErrorConstructor),
            ("std_in".to_owned(), Value::StdIn),
            ("write_line".to_owned(), Value::WriteLine),
            ("std_out".to_owned(), Value::StdOut),
        ]),
        stdin,
        stdout,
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
