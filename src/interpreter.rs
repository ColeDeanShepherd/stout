use std::collections::HashMap;
use std::io::Write;

use crate::effects;
use crate::parser::{self, Expr};

#[derive(Clone)]
enum Value {
    String(String),
    Function(Box<Expr>),
    WriteLine,
    StdOut,
    Unit,
}

struct Interpreter<'a> {
    bindings: HashMap<String, Value>,
    stdout: &'a mut dyn Write,
}

impl Interpreter<'_> {
    fn evaluate(&mut self, expr: &Expr) -> Result<Value, String> {
        match expr {
            Expr::Ident(name) => self
                .bindings
                .get(name)
                .cloned()
                .ok_or_else(|| format!("undefined binding '{name}'")),
            Expr::String(value) => Ok(Value::String(value.clone())),
            Expr::Function { body, .. } => Ok(Value::Function(body.clone())),
            Expr::Call(callee, args) => {
                let function = self.evaluate(callee)?;
                let args = args
                    .iter()
                    .map(|arg| self.evaluate(arg))
                    .collect::<Result<Vec<_>, _>>()?;
                self.call(function, args)
            }
        }
    }

    fn call(&mut self, function: Value, args: Vec<Value>) -> Result<Value, String> {
        match function {
            Value::Function(body) => {
                if !args.is_empty() {
                    return Err(format!("function expects 0 arguments, got {}", args.len()));
                }
                self.evaluate(&body)
            }
            Value::WriteLine => {
                if args.len() != 2 {
                    return Err(format!("write_line expects 2 arguments, got {}", args.len()));
                }
                match (&args[0], &args[1]) {
                    (Value::StdOut, Value::String(text)) => {
                        writeln!(self.stdout, "{text}")
                            .map_err(|error| format!("failed to write to std_out: {error}"))?;
                        Ok(Value::Unit)
                    }
                    _ => Err("write_line expects std_out and a string".to_owned()),
                }
            }
            _ => Err("value is not a function".to_owned()),
        }
    }
}

pub(crate) fn run(source: &str, stdout: &mut dyn Write) -> Result<(), String> {
    let bindings = parser::parse(source)?;
    effects::check(&bindings)?;
    let mut interpreter = Interpreter {
        bindings: HashMap::from([
            ("write_line".to_owned(), Value::WriteLine),
            ("std_out".to_owned(), Value::StdOut),
        ]),
        stdout,
    };
    for (name, expression) in bindings {
        if interpreter.bindings.contains_key(&name) {
            return Err(format!("duplicate binding '{name}'"));
        }
        let value = interpreter.evaluate(&expression)?;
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
        run(source, &mut stdout)?;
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
            &mut Broken,
        )
        .unwrap_err();
        assert!(error.contains("broken output"));
    }
}
