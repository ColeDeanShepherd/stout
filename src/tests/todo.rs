use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use crate::interpreter::run;

const TODO: &str = include_str!("../../examples/todo.stout");

/// An empty directory, removed when dropped.
struct Directory(PathBuf);

impl Directory {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("stout-{name}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Directory(path)
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Runs the todo app against a chosen file, returning what it printed besides prompts.
fn session(file: &Path, input: &str) -> Result<Vec<String>, String> {
    let source = TODO.replace("\"todo.txt\"", &format!("\"{}\"", file.display()));
    let mut stdout = Vec::new();
    run(&source, &mut Cursor::new(input), &mut stdout)?;
    Ok(String::from_utf8(stdout)
        .unwrap()
        .lines()
        .filter(|line| !line.ends_with(':') || line.starts_with("Completed"))
        .map(str::to_owned)
        .collect())
}

#[test]
fn saves_tasks_between_sessions() {
    let directory = Directory::new("saves");
    let file = directory.0.join("todo.txt");

    session(&file, "add\nmilk\nadd\neggs\n").unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "milk\neggs\n");

    assert_eq!(session(&file, "done\n1\n").unwrap(), ["Completed: milk"]);
    assert_eq!(session(&file, "list\n").unwrap(), ["1. eggs"]);
    assert_eq!(fs::read_dir(&directory.0).unwrap().count(), 1, "temporary files remain");
}

#[test]
fn reports_file_failures() {
    let directory = Directory::new("failures");

    let error = session(&directory.0, "list\n").unwrap_err();
    assert!(error.contains("failed to read"), "{error}");

    let replies = session(&directory.0.join("missing/todo.txt"), "add\nmilk\n").unwrap();
    assert!(replies[0].starts_with("failed to write"), "{replies:?}");
}

#[test]
fn adds_lists_and_completes_tasks() {
    let input = "list\nadd\nmilk\nadd\n\nadd\neggs\ndone\n0\ndone\nx\ndone\n1\nlist\nnope\nquit\n";
    let directory = Directory::new("session");
    assert_eq!(
        session(&directory.0.join("todo.txt"), input).unwrap(),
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
