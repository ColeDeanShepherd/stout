use std::io::Cursor;

use crate::interpreter::run;

const TODO: &str = include_str!("../../examples/todo.stout");

#[test]
fn adds_lists_and_completes_tasks() {
    let input = "list\nadd\nmilk\nadd\n\nadd\neggs\ndone\n0\ndone\nx\ndone\n1\nlist\nnope\nquit\n";
    let mut stdout = Vec::new();
    run(TODO, &mut Cursor::new(input), &mut stdout).unwrap();
    let output = String::from_utf8(stdout).unwrap();
    let replies: Vec<_> = output
        .lines()
        .filter(|line| !line.ends_with(':') || line.starts_with("Completed"))
        .collect();
    assert_eq!(
        replies,
        [
            "No tasks",
            "Added: milk",
            "A task cannot be empty",
            "Added: eggs",
            "There is no task with that number",
            "'x' is not a valid whole number",
            "Completed: milk",
            "1. eggs",
            "Unknown command",
        ]
    );
}

#[test]
fn checks_list_types_before_running() {
    for (source, expected) in [
        (
            "main = fn () -> { a = MutableList<Int>(); append(a, \"x\") };",
            "does not match the list's element type",
        ),
        (
            "f = fn (a: List<Int>) -> append(a, 1); main = fn () -> f(MutableList<Int>());",
            "append expects a MutableList",
        ),
        (
            "f = fn (a: MutableList<Int>) -> append(a, 0);
             main = fn () -> f(MutableList<NonZero>());",
            "argument 'a' does not match",
        ),
        ("main = fn () -> MutableList<Result<Int>>();", "lists cannot hold results"),
        ("shared = MutableList<Int>(); main = fn () -> 1;", "cannot hold a mutable list"),
        (
            "add = { a = MutableList<Int>(); fn () -> append(a, 1) }; main = fn () -> add();",
            "cannot hold a mutable list",
        ),
    ] {
        let error = run(source, &mut std::io::empty(), &mut Vec::new()).unwrap_err();
        assert!(error.contains(expected), "{source}: {error}");
    }
}
