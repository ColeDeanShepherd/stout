use std::collections::{HashMap, HashSet};
use std::io::{BufRead, Write};

use crate::effects;
use crate::parser::{self, Expr, Statement, StringPart};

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
                let function = self.evaluate(callee, locals)?;
                let args = args
                    .iter()
                    .map(|arg| self.evaluate(arg, locals))
                    .collect::<Result<Vec<_>, _>>()?;
                self.call(function, args)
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
                            let value = self.evaluate(expression, &scope)?;
                            scope.insert(name.clone(), value);
                        }
                        Statement::Expression(expression) => {
                            self.evaluate(expression, &scope)?;
                        }
                    }
                }
                self.evaluate(result, &scope)
            }
        }
    }

    fn call(&mut self, function: Value, args: Vec<Value>) -> Result<Value, String> {
        match function {
            Value::Function { body, locals } => {
                if !args.is_empty() {
                    return Err(format!("function expects 0 arguments, got {}", args.len()));
                }
                self.evaluate(&body, &locals)
            }
            Value::ReadLine => {
                if args.len() != 1 {
                    return Err(format!("read_line expects 1 argument, got {}", args.len()));
                }
                if !matches!(args[0], Value::StdIn) {
                    return Err("read_line expects std_in".to_owned());
                }
                let mut line = String::new();
                let count = self.stdin.read_line(&mut line)
                    .map_err(|error| format!("failed to read from std_in: {error}"))?;
                if count == 0 {
                    return Err("end of std_in".to_owned());
                }
                if line.ends_with('\n') {
                    line.pop();
                    if line.ends_with('\r') {
                        line.pop();
                    }
                }
                Ok(Value::String(line))
            }
            Value::WriteLine => {
                if args.len() != 2 {
                    return Err(format!("write_line expects 2 arguments, got {}", args.len()));
                }
                match (&args[0], &args[1]) {
                    (Value::StdOut, Value::String(text)) => {
                        writeln!(self.stdout, "{text}")
                            .map_err(|error| format!("failed to write to std_out: {error}"))?;
                        self.stdout.flush()
                            .map_err(|error| format!("failed to flush std_out: {error}"))?;
                        Ok(Value::Unit)
                    }
                    _ => Err("write_line expects std_out and a string".to_owned()),
                }
            }
            _ => Err("value is not a function".to_owned()),
        }
    }
}

pub(crate) fn run(source: &str, stdin: &mut dyn BufRead, stdout: &mut dyn Write) -> Result<(), String> {
    let bindings = parser::parse(source)?;
    effects::check(&bindings)?;
    let mut interpreter = Interpreter {
        bindings: HashMap::from([
            ("read_line".to_owned(), Value::ReadLine),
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
    interpreter.call(main, Vec::new())?;
    Ok(())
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
        assert!(error.contains("end of std_in"), "{error}");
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
                write_line(std_out, first);
                second = "two";
                write_line(std_out, second);
                first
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
