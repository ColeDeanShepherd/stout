use std::cell::RefCell;
use std::rc::Rc;

use num_bigint::BigInt;

use super::{Value, initialize};
use crate::ast::Expr;
use crate::view::View;

pub(crate) fn execute_web(
    bindings: Vec<(String, Expr)>,
    state: Vec<String>,
    event: Option<(String, String)>,
) -> Result<(Option<View>, Vec<String>), String> {
    let mut stdin = std::io::empty();
    let mut stdout = std::io::sink();
    let mut random =
        |_: &BigInt, _: &BigInt| panic!("random is unavailable in interactive web functions");
    let mut interpreter = initialize(bindings, &mut stdin, &mut stdout, &mut random)?;
    let list = Rc::new(RefCell::new(state.into_iter().map(Value::String).collect()));
    let (name, args) = match event {
        Some((action, value)) => (
            "update",
            vec![
                Value::List(list.clone()),
                Value::String(action),
                Value::String(value),
            ],
        ),
        None => ("view", vec![Value::List(list.clone())]),
    };
    let function = interpreter
        .globals
        .get(name)
        .cloned()
        .ok_or_else(|| format!("missing '{name}'"))?;
    let result = interpreter.call(function, args)?;
    let (view, list) = match result {
        Value::View(view) if name == "view" => (Some(view), list),
        Value::List(list) if name == "update" => (None, list),
        _ => return Err(format!("invalid return value from '{name}'")),
    };
    let state = list
        .borrow()
        .iter()
        .map(|value| match value {
            Value::String(value) => Ok(value.clone()),
            _ => Err("web state must contain strings".to_owned()),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok((view, state))
}
