use crate::{interactive, render, render_state, run, update_state, view_source};

const HELLO: &str = include_str!("../../examples/hello_web.stout");
const TODO: &str = include_str!("../../examples/todo_web.stout");

#[test]
fn view_source_returns_the_complete_binding() {
    let view = view_source(TODO).unwrap();
    assert!(view.starts_with("view = fn (tasks: List<String>)"));
    assert!(view.ends_with("};"));
    assert!(view.contains("append(elements, column(row))"));
    assert!(!view.contains("update = fn"));

    let source = "other = \"é view = fn () -> x;\";\nview = fn () -> { text(\"; <tag>\") };";
    assert_eq!(view_source(source).unwrap(), "view = fn () -> { text(\"; <tag>\") };");
    assert!(view_source("view = \"not a function\";").is_err());
    assert!(view_source("main = fn () -> text(\"hi\");").is_err());
}

#[test]
fn interactive_todo_updates_and_renders_persisted_state() {
    assert_eq!(interactive(TODO), Ok(true));
    assert_eq!(interactive(HELLO), Ok(false));
    let empty = render_state(TODO, "[]").unwrap();
    assert!(empty.contains("No tasks yet"), "{empty}");
    let state = update_state(TODO, "[]", "add", "<script>\"'&").unwrap();
    let state = update_state(TODO, &state, "add", "Second task").unwrap();
    let html = render_state(TODO, &state).unwrap();
    assert!(html.contains("&lt;script&gt;&quot;&#39;&amp;"), "{html}");
    assert!(html.contains("Second task"), "{html}");
    let state = update_state(TODO, &state, "remove", "0").unwrap();
    assert_eq!(state, "[\"Second task\"]");
    assert_eq!(update_state(TODO, &state, "remove", "99").unwrap(), state);
    assert_eq!(update_state(TODO, &state, "add", "").unwrap(), state);
    assert!(render_state(TODO, "[42]").is_err());
    let injected = TODO.replace(
        "\"remove\", \"{index}\"",
        "\"remove\\\" onmouseover=\\\"bad\", \"{index}\"",
    );
    let html = render_state(&injected, "[\"Task\"]").unwrap();
    assert!(
        html.contains("data-action=\"remove&quot; onmouseover=&quot;bad\""),
        "{html}"
    );
}

#[test]
fn interactive_protocol_checks_signatures_and_effects() {
    let invalid = TODO.replace("action: String", "action: Int");
    assert!(interactive(&invalid).is_err());
    let invalid = TODO.replace(
        "view = fn (tasks: List<String>)",
        "view = fn (tasks: MutableList<String>)",
    );
    assert!(interactive(&invalid).is_err());
    let invalid = TODO.replace(
        "update = fn (tasks: MutableList<String>, action: String, value: String)",
        "update = fn (tasks: MutableList<String>, action: String, value: String) effects(random)",
    );
    assert!(interactive(&invalid).is_err());
    let invalid = TODO.replace("web_app = \"state_update\";", "web_app = \"other\";");
    assert!(interactive(&invalid).is_err());
}

#[test]
fn renders_the_view_that_main_returns() {
    assert_eq!(render(HELLO, 0), Ok("<p>Hello, world!</p>".to_owned()));
    let source = r#"main = fn () effects(random) -> {
        number = random_int(7, 7);
        text("{number}")
    };"#;
    assert_eq!(render(source, 0), Ok("<p>7</p>".to_owned()));
    let source = r#"main = fn () -> { n = try parse_int("x"); ok(text("{n}")) };"#;
    assert!(
        render(source, 0)
            .unwrap_err()
            .contains("not a valid whole number")
    );
}

#[test]
fn rejects_what_a_page_cannot_do() {
    for (source, expected) in [
        (
            r#"main = fn () effects(write_stdout) -> text("a");"#,
            "'write_stdout' is not available",
        ),
        (r#"main = fn () -> "a";"#, "returning a View"),
        (r#"view = text("a");"#, "returning a View"),
        ("main = fn () -> text(1);", "text expects a string"),
    ] {
        let error = render(source, 0).unwrap_err();
        assert!(error.contains(expected), "{source}: {error}");
    }

    let error = run(HELLO, &mut std::io::empty(), &mut Vec::new()).unwrap_err();
    assert!(error.contains("only the web build"), "{error}");
}
