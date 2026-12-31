use crate::interpreter::{run, run_with_random};

const GAME: &str = include_str!("../examples/guess.stout");

fn play(input: &str) -> (Result<(), String>, String) {
    let mut stdin = input.as_bytes();
    let mut stdout = Vec::new();
    let result = run_with_random(GAME, &mut stdin, &mut stdout, &mut |low, high| {
        assert_eq!((low, high), (1, 100));
        42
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
        (r#""a" == "a""#, "comparison expects two integers"),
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
