use crate::interpreter::run;

fn rejected_without_output(source: &str, expected: &str) {
    let mut output = Vec::new();
    let error = run(source, &mut output).unwrap_err();
    assert!(error.contains(expected), "{error}");
    assert!(output.is_empty(), "program wrote output before rejection");
}

#[test]
fn pure_functions_need_no_effects() {
    let mut output = Vec::new();
    run(r#"effects = "pure"; main = fn () effects() -> effects;"#, &mut output).unwrap();
    assert!(output.is_empty());
}

#[test]
fn rejects_direct_and_indirect_undeclared_writes() {
    for source in [
        r#"main = fn () -> write_line(std_out, "hello");"#,
        r#"
            print = fn () effects(write_stdout) -> write_line(std_out, "hello");
            main = fn () -> print();
        "#,
        r#"
            print = write_line;
            main = fn () -> print(std_out, "hello");
        "#,
        r#"
            make = fn () -> fn () effects(write_stdout) -> write_line(std_out, "hello");
            main = fn () -> make()();
        "#,
        r#"
            print = fn () effects(write_stdout) -> write_line(std_out, "hello");
            main = fn () effects(write_stdout) -> print();
            unused = fn () -> print();
        "#,
        r#"
            main = fn () effects(write_stdout) -> write_line(std_out, "hello");
            startup = write_line(std_out, "too early");
        "#,
    ] {
        rejected_without_output(source, "effect 'write_stdout' is not declared");
    }
}

#[test]
fn propagates_effects_through_aliases_and_returned_functions() {
    let source = r#"
        main = fn () effects(write_stdout) -> make()();
        make = fn () -> printer;
        printer = fn () effects(write_stdout) -> output(std_out, "hello");
        output = write_line;
    "#;
    let mut output = Vec::new();
    run(source, &mut output).unwrap();
    assert_eq!(output, b"hello\n");
}

#[test]
fn rejects_invalid_effect_declarations() {
    for (source, error) in [
        (r#"main = fn () effects(other) -> "x";"#, "unknown effect 'other'"),
        (
            r#"main = fn () effects(write_stdout, write_stdout) -> "x";"#,
            "duplicate effect 'write_stdout'",
        ),
        (r#"main = fn () effects(write_stdout -> "x";"#, "expected RightParen"),
        (r#"main = fn () !{write_stdout} -> "x";"#, "unexpected character '!'"),
    ] {
        rejected_without_output(source, error);
    }
}
