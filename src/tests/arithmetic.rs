use crate::interpreter::run;

fn output(source: &str) -> Result<String, String> {
    let mut stdout = Vec::new();
    run(source, &mut std::io::empty(), &mut stdout)?;
    Ok(String::from_utf8(stdout).unwrap())
}

#[test]
fn follows_precedence_and_truncates_toward_zero() {
    let source = r#"
        main = fn () effects(write_stdout) -> {
            a = 2 + 3 * 4 - 10 - 1;
            b = -7 / 2;
            c = -7 % 2;
            d = 100000000000 * 100000000000 - -1;
            e = (2 + 3) * -(4 - 1);
            write_line(std_out, "{a} {b} {c} {d} {e}")
        };
    "#;
    assert_eq!(output(source).unwrap(), "3 -3 -1 10000000000000000000001 -15\n");
}

#[test]
fn comparisons_narrow_divisors_to_nonzero() {
    for body in [
        "if n == 0 { 0 } else { 100 / n }",
        "if 0 == n { 0 } else { 100 % n }",
        "if n > 0 { 100 / n } else { 0 }",
        "if n < -1 { 100 / n } else { 0 }",
        "if n < 1 { 0 } else { 100 / n }",
        "if n < 0 || n > 0 { 100 / n } else { 0 }",
        "if n == 0 || 100 / n > 1 { 1 } else { 100 / n }",
        "if n == 0 { 0 } else { divide(100, n * n) }",
        "if n == 0 { 0 } else { 100 / -n }",
    ] {
        let source = format!(
            "divide = fn (a: Int, b: NonZero) -> a / b;
             f = fn (n: Int) -> {body};
             main = fn () effects(write_stdout) -> {{
                 x = f(0); y = f(5); write_line(std_out, \"ok\")
             }};"
        );
        assert_eq!(output(&source).unwrap(), "ok\n", "{body}");
    }
}

#[test]
fn rejects_divisors_that_may_be_zero() {
    for body in [
        "100 / n",
        "100 % 0",
        "if n == 0 { 100 / n } else { 0 }",
        "if n > -1 { 100 / n } else { 0 }",
        "if n < 1 { 100 / n } else { 0 }",
        "if n > 0 || n == 0 { 100 / n } else { 0 }",
        "if n == 0 { 0 } else { 100 / (n - 1) }",
        "if n == 0 { 0 } else { m = n + 1; 100 / m }",
    ] {
        let source = format!("f = fn (n: Int) -> {body}; main = fn () -> f(1);");
        let error = output(&source).unwrap_err();
        assert!(error.contains("requires a NonZero divisor"), "{body}: {error}");
    }
}

#[test]
fn checks_nonzero_types() {
    for (source, expected) in [
        ("f = fn (n: NonZero) -> n; main = fn () -> f(0);", "argument 'n' does not match"),
        ("f = fn (n: Int): NonZero -> n; main = fn () -> f(1);", "declared return type"),
        (r#"main = fn () -> 1 + "a";"#, "'+' expects two integers"),
        (
            "f = fn (n: Int) -> if n == 0 { 1 } else { f(n - 1) - 1 };
             main = fn () -> 1 / f(1);",
            "requires a NonZero divisor",
        ),
    ] {
        let error = output(source).unwrap_err();
        assert!(error.contains(expected), "{source}: {error}");
    }
}
