use crate::interpreter::{run, run_with_random};

const GAME: &str = include_str!("../../examples/guess.stout");

fn play(input: &str) -> (Result<(), String>, String) {
    let mut stdin = input.as_bytes();
    let mut stdout = Vec::new();
    let result = run_with_random(GAME, &mut stdin, &mut stdout, &mut |low, high| {
        assert_eq!((low, high), (&1.into(), &100.into()));
        42.into()
    });
    (result, String::from_utf8(stdout).unwrap())
}

fn check_error(source: &str) -> String {
    run(source, &mut std::io::empty(), &mut Vec::new()).unwrap_err()
}

#[test]
fn plays_until_the_guess_is_correct() {
    let (result, output) = play("10\n90\nabc\n 42 \n7\n");
    result.unwrap();
    assert_eq!(
        output,
        "Guess a number between 1 and 100:\nToo low\nToo high\n'abc' is not a valid whole number\nCorrect!\n"
    );
}

#[test]
fn rejects_guesses_outside_the_range() {
    let (result, output) = play("0\n101\n-99999999999999999999\n99999999999999999999\n1\n100\n42\n");
    result.unwrap();
    let rejected = "Your guess must be between 1 and 100\n".repeat(4);
    assert_eq!(
        output,
        format!("Guess a number between 1 and 100:\n{rejected}Too low\nToo high\nCorrect!\n")
    );
}

#[test]
fn or_evaluates_its_right_side_only_when_needed() {
    let source = r#"
        main = fn () effects(write_stdout) -> loop {
            if 1 == 1 || break error("evaluated") { "skipped" } else { "unused" };
            if 1 == 2 || 1 == 3 || 2 == 2 { break write_line(std_out, "ok") } else { "unused" }
        };
    "#;
    let mut stdout = Vec::new();
    run(source, &mut std::io::empty(), &mut stdout).unwrap();
    assert_eq!(stdout, b"ok\n");

    let error = check_error(r#"main = fn () -> 1 == 1 || "no";"#);
    assert!(error.contains("expects two conditions"), "{error}");
    let error = check_error(
        r#"main = fn () -> { r = ok(); 1 == 1 || match r { ok(v) -> 1 == 1, error(e) -> 1 == 2 }; ok() };"#,
    );
    assert!(error.contains("must be handled or propagated"), "{error}");
}

#[test]
fn integers_have_arbitrary_precision() {
    let source = r#"
        main = fn () effects(write_stdout) -> match parse_int("+18446744073709551617") {
            ok(value) -> if value == 18446744073709551617 {
                match parse_int("1_000") {
                    ok(v) -> write_line(std_out, "accepted separator"),
                    error(message) -> write_line(std_out, message)
                }
            } else {
                error("wrong value")
            },
            error(message) -> error(message)
        };
    "#;
    let mut stdout = Vec::new();
    run(source, &mut std::io::empty(), &mut stdout).unwrap();
    assert_eq!(stdout, b"'1_000' is not a valid whole number\n");
}

#[test]
fn end_of_input_ends_the_game_with_an_error() {
    let (result, output) = play("10\n");
    assert_eq!(result.unwrap_err(), "No guess provided");
    assert_eq!(output, "Guess a number between 1 and 100:\nToo low\n");
}

#[test]
fn rejects_invalid_control_flow_and_types() {
    for (body, expected) in [
        ("random_int(1, 2)", "effect 'random' is not declared"),
        ("break", "break is only allowed inside a loop"),
        ("loop { f = fn () -> break; f() }", "break is only allowed inside a loop"),
        (r#"loop { if 1 < 2 { break "a" } else { break 1 } }"#, "break values must be compatible"),
        (r#"if 1 { "a" } else { "b" }"#, "if condition must be a comparison"),
        (r#"if 1 < 2 { "a" } else { 1 }"#, "if branches must return compatible values"),
        (r#""a" < "b""#, "comparison expects two integers"),
        (r#""a" == 1"#, "'==' expects two integers or two strings"),
        (r#"{ r = error("x"); loop { match r { ok(v) -> break, error(e) -> break } } }"#, "must be handled before loop"),
        (r#"loop { r = error("x"); break }"#, "must be handled before break"),
        (r#"loop { error("x") }"#, "result must be handled"),
    ] {
        let error = check_error(&format!("main = fn () -> {body};"));
        assert!(error.contains(expected), "{body}: {error}");
    }
}

#[test]
fn break_leaves_only_the_innermost_loop() {
    let source = r#"
        main = fn () effects(write_stdout) -> loop {
            text = loop {
                if 2 == 2 { break "inner" } else { "unreachable" }
            };
            try write_line(std_out, text);
            break write_line(std_out, "outer")
        };
    "#;
    let mut stdout = Vec::new();
    run(source, &mut std::io::empty(), &mut stdout).unwrap();
    assert_eq!(stdout, b"inner\nouter\n");
}
