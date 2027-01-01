use crate::interpreter::run;

fn output(source: &str) -> String {
    let mut stdout = Vec::new();
    run(source, &mut std::io::empty(), &mut stdout).unwrap();
    String::from_utf8(stdout).unwrap()
}

#[test]
fn for_visits_the_items_present_when_it_starts() {
    let source = r#"
        main = fn () effects(write_stdout) -> {
            names = MutableList<String>();
            append(names, "a");
            append(names, "b");
            for index, name in names {
                append(names, name);
                try write_line(std_out, "{index} {name}")
            };
            for name in names {
                if name == "b" { break } else { try write_line(std_out, name) }
            };
            size = length(names);
            write_line(std_out, "{size}")
        };
    "#;
    assert_eq!(output(source), "0 a\n1 b\na\n4\n");
}

#[test]
fn try_in_a_for_body_leaves_the_function() {
    let source = r#"
        check = fn (names: List<String>) effects(write_stdout) -> {
            for name in names {
                try write_line(std_out, name);
                try error("stop")
            };
            ok()
        };
        main = fn () effects(write_stdout) -> {
            names = MutableList<String>();
            append(names, "a");
            append(names, "b");
            match check(names) {
                ok(done) -> write_line(std_out, "finished"),
                error(message) -> write_line(std_out, message)
            }
        };
    "#;
    assert_eq!(output(source), "a\nstop\n");
}

#[test]
fn rejects_invalid_for_loops() {
    for (body, expected) in [
        ("for x in 1 { x }", "for expects a list"),
        ("for x, x in MutableList<Int>() { x }", "duplicate loop binding 'x'"),
        ("for x in MutableList<Int>() { break x }", "break values must be compatible"),
        (r#"for x in MutableList<Int>() { error("x") }"#, "result must be handled"),
        (
            r#"{ r = error("x"); for x in MutableList<Int>() { try r }; ok() }"#,
            "must be handled before loop",
        ),
    ] {
        let source = format!("main = fn () -> {body};");
        let error = run(&source, &mut std::io::empty(), &mut Vec::new()).unwrap_err();
        assert!(error.contains(expected), "{body}: {error}");
    }
}
