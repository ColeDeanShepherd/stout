use std::io::{self, Write};

use crate::interpreter::run;

const GREET: &str = include_str!("../../examples/greet.stout");

fn output(source: &str) -> Result<String, String> {
    let mut stdout = Vec::new();
    run(source, &mut io::empty(), &mut stdout)?;
    Ok(String::from_utf8(stdout).unwrap())
}

#[test]
fn runs_hello_world() {
    assert_eq!(
        output(include_str!("../../examples/hello.stout")).unwrap(),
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
    for (input, expected) in [
        ("Ada\n", "Enter your name:\nHello, Ada!\n"),
        ("  Zoë  \r\n", "Enter your name:\nHello,   Zoë  !\n"),
        ("{name}", "Enter your name:\nHello, {name}!\n"),
        ("\n", "Enter your name:\nHello, !\n"),
    ] {
        let mut stdout = Vec::new();
        run(GREET, &mut input.as_bytes(), &mut stdout).unwrap();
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
    let error = run(GREET, &mut io::empty(), &mut stdout).unwrap_err();
    assert!(error.contains("No name provided"), "{error}");
    assert_eq!(stdout, b"Enter your name:\n");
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
        ("main = fn (x) -> x;", "expected Colon"),
    ] {
        let actual = output(source).unwrap_err();
        assert!(actual.contains(error), "{source:?}: {actual}");
    }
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
    let error = run(GREET, &mut Broken, &mut Vec::new()).unwrap_err();
    assert!(error.contains("broken input"), "{error}");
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
        include_str!("../../examples/hello.stout"),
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
    let error = run(GREET, &mut stdin, &mut stdout).unwrap_err();
    assert!(error.contains("broken flush"), "{error}");
    assert_eq!(stdout.0, b"Enter your name:\n");
    assert_eq!(stdin.position(), 0);
}
