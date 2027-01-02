use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::{cell::RefCell, process, rc::Rc};

use super::value::Value;
use crate::builtins::Builtin;

/// Runs a file built-in. Failures become Stout errors rather than faults.
pub(super) fn call(builtin: Builtin, args: &[Value]) -> Result<Value, String> {
    match (builtin, args) {
        (Builtin::ReadLines, [Value::String(path)]) => {
            Ok(Value::Result(read_lines(path).map(|lines| Box::new(Value::Option(lines)))))
        }
        (Builtin::WriteLines, [Value::String(path), Value::List(list)]) => {
            let written = write_lines(path, &list.borrow());
            Ok(Value::Result(written.map(|()| Box::new(Value::Nothing))))
        }
        _ => Err(format!("invalid arguments for {}", builtin.name())),
    }
}

/// Returns `None` if the file does not exist.
fn read_lines(path: &str) -> Result<Option<Box<Value>>, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("failed to read '{path}': {error}")),
    };
    let lines = text.lines().map(|line| Value::String(line.to_owned())).collect();
    Ok(Some(Box::new(Value::List(Rc::new(RefCell::new(lines))))))
}

fn write_lines(path: &str, lines: &[Value]) -> Result<(), String> {
    let mut text = String::new();
    for line in lines {
        match line {
            // A line break would read back as two lines.
            Value::String(line) if !line.contains(['\n', '\r']) => {
                text.push_str(line);
                text.push('\n');
            }
            _ => return Err(format!("failed to write '{path}': a line contains a line break")),
        }
    }
    replace(Path::new(path), &text).map_err(|error| format!("failed to write '{path}': {error}"))
}

/// Writes a temporary file and renames it into place, so a failure keeps the old contents.
fn replace(path: &Path, text: &str) -> io::Result<()> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(format!(".{}.tmp", process::id()));
    let mut file = OpenOptions::new().write(true).create_new(true).open(&temporary)?;
    let written = file
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
        .and_then(|()| fs::rename(&temporary, path));
    if written.is_err() {
        // The original error matters more than a failure to clean up.
        let _ = fs::remove_file(&temporary);
    }
    written
}
