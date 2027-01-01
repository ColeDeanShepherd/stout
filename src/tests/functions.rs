use crate::interpreter::run;

fn output(source: &str) -> Result<String, String> {
    let mut stdout = Vec::new();
    run(source, &mut std::io::empty(), &mut stdout)?;
    Ok(String::from_utf8(stdout).unwrap())
}

#[test]
fn passes_arguments_and_supports_recursion() {
    let source = r#"
        label = "limit";
        reach = fn (from: Int, to: Int): Result<Nothing> effects(write_stdout) ->
            if from == to {
                write_line(std_out, "{label} {to}")
            } else {
                reach(to, to)
            };
        main = fn () effects(write_stdout) -> reach(1, 123456789012345678901);
    "#;
    assert_eq!(output(source).unwrap(), "limit 123456789012345678901\n");
}

#[test]
fn result_parameters_can_be_handled_by_the_callee() {
    let source = r#"
        report = fn (outcome: Result<Int>): Result<Nothing> effects(write_stdout) ->
            match outcome {
                ok(value) -> write_line(std_out, "{value}"),
                error(problem) -> write_line(std_out, problem)
            };
        main = fn () effects(write_stdout) -> {
            try report(parse_int("7"));
            report(error("bad"))
        };
    "#;
    assert_eq!(output(source).unwrap(), "7\nbad\n");
}

#[test]
fn infers_return_types_of_recursive_functions() {
    let source = r#"
        first = fn (n: Int) -> if n == 0 { "done" } else { second(n) };
        second = fn (n: Int) -> if n == 1 { first(0) } else { first(1) };
        digits = fn (n: Int) -> match parse_int("{n}") {
            ok(value) -> if value == 0 { ok(value) } else {
                inner = try digits(0);
                ok(inner)
            },
            error(problem) -> error(problem)
        };
        main = fn () effects(write_stdout) -> {
            text = second(5);
            number = try digits(3);
            write_line(std_out, "{text} {number}")
        };
    "#;
    assert_eq!(output(source).unwrap(), "done 0\n");
}

#[test]
fn tail_calls_do_not_grow_the_stack() {
    let source = r#"
        even = fn (line: String) effects(read_stdin) -> match try read_line(std_in) {
            some(next) -> odd(next),
            none -> ok(line)
        };
        odd = fn (line: String) effects(read_stdin) -> {
            ignored = line;
            loop {
                break match try read_line(std_in) {
                    some(next) -> even(next),
                    none -> ok(line)
                }
            }
        };
        main = fn () effects(read_stdin, write_stdout) -> {
            last = try even("none");
            write_line(std_out, last)
        };
    "#;
    let mut input = std::io::Cursor::new("more\n".repeat(100_000) + "last\n");
    let mut stdout = Vec::new();
    run(source, &mut input, &mut stdout).unwrap();
    assert_eq!(stdout, b"last\n");
}

#[test]
fn checks_signatures_before_running() {
    for (definition, call, expected) in [
        ("fn (x: Int) -> ok(f(x))", "f(1)", "ok cannot contain an unhandled result"),
        ("fn (x: Int) -> if x == 0 { x } else { f(\"1\") }", "f(1)", "argument 'x' does not match"),
        (
            "fn (x: Int) -> if x == 0 { \"done\" } else { if f(0) == 1 { \"a\" } else { \"b\" } }",
            "f(1)",
            "'==' expects two integers or two strings",
        ),
        ("fn (x: Int, x: Int): Int -> x", "f(1, 2)", "duplicate parameter 'x'"),
        ("fn (x: Number): Int -> x", "f(1)", "unknown type 'Number'"),
        ("fn (x: Int): Int -> x", "f()", "expects 1 arguments, got 0"),
        ("fn (x: Int): Int -> x", r#"f("1")"#, "argument 'x' does not match"),
        ("fn (x: Int): String -> x", "f(1)", "does not match its declared return type"),
        ("fn (x: Result<Int>): Int -> 1", "f(ok(1))", "result binding 'x' must be handled"),
        (
            r#"fn (x: Int): Result<Nothing> effects(write_stdout) -> write_line(std_out, "{x}")"#,
            "f(1)",
            "effect 'write_stdout' is not declared",
        ),
    ] {
        let source = format!("f = {definition}; main = fn () -> {call};");
        let error = output(&source).unwrap_err();
        assert!(error.contains(expected), "{source}: {error}");
    }
}
