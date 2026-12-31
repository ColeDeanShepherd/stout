use crate::interpreter::run;
use std::io::{self, BufRead, Read};

struct BrokenInput;

impl Read for BrokenInput {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("broken input"))
    }
}

impl BufRead for BrokenInput {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        Err(io::Error::other("broken input"))
    }

    fn consume(&mut self, _: usize) {}
}

#[test]
fn match_handles_input_errors_and_eof() {
    let source = r#"
        main = fn () effects(read_stdin, write_stdout) ->
            match read_line(std_in) {
                ok(input) -> match input {
                    some(name) -> write_line(std_out, "Name: {name}"),
                    none -> write_line(std_out, "End of input")
                },
                error(problem) -> write_line(std_out, "Input error: {problem}")
            };
    "#;
    for (input, expected) in [
        ("Ada\n", "Name: Ada\n"),
        ("", "End of input\n"),
    ] {
        let mut output = Vec::new();
        run(source, &mut input.as_bytes(), &mut output).unwrap();
        assert_eq!(output, expected.as_bytes());
    }
    let mut output = Vec::new();
    run(source, &mut BrokenInput, &mut output).unwrap();
    assert_eq!(output, b"Input error: failed to read from std_in: broken input\n");
}

#[test]
fn match_can_recover_from_a_write_error() {
    struct BrokenOutput;
    impl io::Write for BrokenOutput {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("broken output"))
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let source = r#"
        main = fn () effects(write_stdout) ->
            match write_line(std_out, "hello") {
                ok(value) -> ok(value),
                error(problem) -> ok(problem)
            };
    "#;
    // Both branches must return compatible success types.
    let error = run(source, &mut io::empty(), &mut BrokenOutput).unwrap_err();
    assert!(error.contains("match arms must return compatible values"), "{error}");
    let source = r#"
        main = fn () effects(write_stdout) ->
            match write_line(std_out, "hello") {
                ok(value) -> ok(),
                error(problem) -> ok()
            };
    "#;
    run(source, &mut io::empty(), &mut BrokenOutput).unwrap();
}

#[test]
fn try_propagates_through_function_boundaries() {
    let source = r#"
        fail = fn () -> error("failure");
        inner = fn () -> { try fail(); ok("unreachable") };
        main = fn () effects(write_stdout) -> {
            try inner();
            write_line(std_out, "unreachable")
        };
    "#;
    let mut output = Vec::new();
    let error = run(source, &mut io::empty(), &mut output).unwrap_err();
    assert_eq!(error, "failure");
    assert!(output.is_empty());
}

#[test]
fn try_in_an_argument_returns_before_the_call() {
    let source = r#"
        name = fn () -> match error("failure") {
            ok(value) -> ok("unreachable"),
            error(problem) -> error(problem)
        };
        main = fn () effects(write_stdout) ->
            write_line(std_out, try name());
    "#;
    let mut output = Vec::new();
    let error = run(source, &mut io::empty(), &mut output).unwrap_err();
    assert_eq!(error, "failure");
    assert!(output.is_empty());
}

#[test]
fn bound_results_can_be_matched_or_forwarded() {
    let source = r#"
        main = fn () effects(write_stdout) -> {
            result = write_line(std_out, "hello");
            moved = result;
            match moved {
                ok(value) -> ok(value),
                error(problem) -> error(problem)
            }
        };
    "#;
    let mut output = Vec::new();
    run(source, &mut io::empty(), &mut output).unwrap();
    assert_eq!(output, b"hello\n");
}

#[test]
fn independent_functions_can_be_created_while_a_result_is_pending() {
    let source = r#"
        main = fn () effects(write_stdout) -> {
            result = write_line(std_out, "hello");
            greeting = fn () -> "world";
            try result;
            write_line(std_out, greeting())
        };
    "#;
    let mut output = Vec::new();
    run(source, &mut io::empty(), &mut output).unwrap();
    assert_eq!(output, b"hello\nworld\n");
}

#[test]
fn invalid_result_handling_is_rejected_before_io() {
    for (source, expected) in [
        (
            r#"main = fn () effects(write_stdout) -> { write_line(std_out, "hello"); ok() };"#,
            "result must be handled or propagated",
        ),
        (
            r#"main = fn () effects(write_stdout) -> { result = write_line(std_out, "hello"); ok() };"#,
            "result binding 'result' must be handled or propagated",
        ),
        (
            r#"main = fn () effects(write_stdout) -> { try write_line(std_out, "hello"); "not a result" };"#,
            "function using try must return a result",
        ),
        (r#"main = fn () -> try "not a result";"#, "try expects a result"),
        (r#"value = try error("x"); main = fn () -> ok();"#, "try is only allowed inside a function"),
        (
            r#"main = fn () effects(write_stdout) -> { pending = write_line(std_out, "one"); try write_line(std_out, "two"); pending };"#,
            "result binding 'pending' must be handled before try",
        ),
        (
            r#"main = fn () effects(write_stdout) -> { pending = write_line(std_out, "one"); next = pending; pending };"#,
            "result binding 'pending' was already used",
        ),
        (
            r#"main = fn () effects(write_stdout) -> {
                pending = write_line(std_out, "one");
                later = fn () -> pending;
                try pending;
                later()
            };"#,
            "result binding 'pending' cannot be captured by a function",
        ),
        (
            r#"main = fn () effects(read_stdin, write_stdout) -> {
                pending = write_line(std_out, "hello");
                match read_line(std_in) {
                    ok(value) -> pending,
                    error(problem) -> error(problem)
                }
            };"#,
            "result binding 'pending' must be handled or propagated",
        ),
        (
            r#"main = fn () effects(read_stdin) -> match read_line(std_in) { ok(value) -> ok() };"#,
            "match must cover both variants",
        ),
        (
            r#"main = fn () effects(read_stdin) -> match read_line(std_in) {
                ok(value) -> ok(),
                error(problem) -> write_line(std_out, problem)
            };"#,
            "effect 'write_stdout' is not declared",
        ),
        (
            r#"main = fn () effects(read_stdin) -> match read_line(std_in) {
                ok(value) -> ok(), ok(other) -> ok()
            };"#,
            "duplicate match variant",
        ),
        (
            r#"again = fn () effects(read_stdin) -> match try read_line(std_in) {
                some(name) -> { again(); ok() },
                none -> error("end")
            };
            main = fn () effects(read_stdin) -> again();"#,
            "cannot determine whether expression returns a result",
        ),
    ] {
        let mut input = io::Cursor::new(b"Ada\n");
        let mut output = Vec::new();
        let error = run(source, &mut input, &mut output).unwrap_err();
        assert!(error.contains(expected), "{source}: {error}");
        assert_eq!(input.position(), 0, "{source}");
        assert!(output.is_empty(), "{source}");
    }
}
