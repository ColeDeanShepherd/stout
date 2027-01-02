use super::{Interpreter, Value, files, lists};
use crate::builtins::Builtin;
use crate::integer;
use crate::view::View;

impl Interpreter<'_> {
    pub(super) fn builtin_call(
        &mut self,
        builtin: Builtin,
        args: Vec<Value>,
    ) -> Result<Value, String> {
        match (builtin, args.as_slice()) {
            (Builtin::ReadLine, [Value::StdIn]) => {
                Ok(Value::Result(self.read_line().map(|line| {
                    Box::new(Value::Option(
                        line.map(|line| Box::new(Value::String(line))),
                    ))
                })))
            }
            (Builtin::WriteLine, [Value::StdOut, Value::String(text)]) => Ok(Value::Result(
                self.write_line(text).map(|()| Box::new(Value::Nothing)),
            )),
            (Builtin::ParseInt, [Value::String(text)]) => Ok(Value::Result(
                integer::parse(text.trim())
                    .map(|value| Box::new(Value::Integer(value)))
                    .ok_or_else(|| format!("'{text}' is not a valid whole number")),
            )),
            (Builtin::RandomInt, [Value::Integer(low), Value::Integer(high)]) => {
                if low > high {
                    return Err(format!("random_int range is empty: {low} to {high}"));
                }
                Ok(Value::Integer((self.random)(low, high)))
            }
            (Builtin::Ok, []) => Ok(Value::Result(Ok(Box::new(Value::Nothing)))),
            (Builtin::Ok, [value]) => Ok(Value::Result(Ok(Box::new(value.clone())))),
            (Builtin::Error, [Value::String(error)]) => Ok(Value::Result(Err(error.clone()))),
            (Builtin::Append | Builtin::Get | Builtin::Remove | Builtin::Length, args) => {
                lists::call(builtin, args)
            }
            (Builtin::ReadLines | Builtin::WriteLines, args) => files::call(builtin, args),
            (Builtin::Text, [Value::String(text)]) => Ok(Value::View(View::Text(text.clone()))),
            (Builtin::Column, [Value::List(views)]) => {
                let views = views
                    .borrow()
                    .iter()
                    .map(|value| match value {
                        Value::View(view) => Ok(view.clone()),
                        _ => Err("column expects a list of views".to_owned()),
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(Value::View(View::Column(views)))
            }
            (
                Builtin::Button,
                [
                    Value::String(label),
                    Value::String(action),
                    Value::String(value),
                ],
            ) => Ok(Value::View(View::Button {
                label: label.clone(),
                action: action.clone(),
                value: value.clone(),
            })),
            (
                Builtin::TextEntry,
                [
                    Value::String(label),
                    Value::String(button),
                    Value::String(action),
                ],
            ) => Ok(Value::View(View::TextEntry {
                label: label.clone(),
                button: button.clone(),
                action: action.clone(),
            })),
            _ => Err(format!("invalid arguments for {}", builtin.name())),
        }
    }

    /// Returns `None` at the end of input.
    fn read_line(&mut self) -> Result<Option<String>, String> {
        let mut line = String::new();
        let count = self
            .stdin
            .read_line(&mut line)
            .map_err(|error| format!("failed to read from std_in: {error}"))?;
        if count == 0 {
            return Ok(None);
        }
        if line.ends_with('\n') {
            line.pop();
            if line.ends_with('\r') {
                line.pop();
            }
        }
        Ok(Some(line))
    }

    fn write_line(&mut self, text: &str) -> Result<(), String> {
        writeln!(self.stdout, "{text}")
            .map_err(|error| format!("failed to write to std_out: {error}"))?;
        self.stdout
            .flush()
            .map_err(|error| format!("failed to flush std_out: {error}"))
    }
}
