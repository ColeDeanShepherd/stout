//! Runs a program for a web page, where `main` returns the view to show.

use crate::ast::Effect;
use crate::random::Random;
use crate::{checker, interpreter, parser};

/// Returns the source of the interactive program's view function.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn view_source(source: &str) -> Result<String, String> {
    parser::function_source(source, "view").map(str::to_owned)
}

/// Replaces only the view binding; the caller checks and renders the result.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn replace_view_source(source: &str, replacement: &str) -> Result<String, String> {
    let bindings = parser::parse(replacement)?;
    if !matches!(bindings.as_slice(), [(name, crate::ast::Expr::Function(_))] if name == "view") {
        return Err("the editor must contain exactly one 'view' function binding".to_owned());
    }
    let range = parser::function_range(source, "view")?;
    let mut result = source.to_owned();
    result.replace_range(range, replacement);
    Ok(result)
}

/// Returns the HTML for the view that a program's `main` produces.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn render(source: &str, seed: u64) -> Result<String, String> {
    const NO_VIEW: &str = "a web program's 'main' must be a function returning a View";

    let bindings = parser::parse(source)?;
    let main = checker::check(&bindings)?
        .filter(|main| main.returns_view)
        .ok_or(NO_VIEW)?;
    // A page has no terminal or file system.
    if let Some(effect) = main
        .effects
        .iter()
        .find(|effect| **effect != Effect::Random)
    {
        return Err(format!(
            "effect '{}' is not available on the web",
            effect.name()
        ));
    }

    let mut random = Random::seeded(seed);
    let view = interpreter::execute(
        bindings,
        &mut std::io::empty(),
        &mut std::io::sink(),
        &mut |low, high| random.between(low, high),
    )?;
    Ok(view.ok_or(NO_VIEW)?.to_html())
}

/// Detects the state/update web protocol and checks it before any events run.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn interactive(source: &str) -> Result<bool, String> {
    let bindings = parser::parse(source)?;
    match bindings.iter().find(|(name, _)| name == "web_app") {
        None => Ok(false),
        Some((_, crate::ast::Expr::String(mode))) if mode == "state_update" => {
            checker::check_interactive(&bindings)?;
            Ok(true)
        }
        Some(_) => Err("web_app must be \"state_update\"".to_owned()),
    }
}

fn checked_state(
    source: &str,
    state: &str,
) -> Result<(Vec<(String, crate::ast::Expr)>, Vec<String>), String> {
    let bindings = parser::parse(source)?;
    if !matches!(
        bindings.iter().find(|(name, _)| name == "web_app"),
        Some((_, crate::ast::Expr::String(mode))) if mode == "state_update"
    ) {
        return Err("web_app must be \"state_update\"".to_owned());
    }
    checker::check_interactive(&bindings)?;
    let state =
        serde_json::from_str(state).map_err(|error| format!("invalid web state: {error}"))?;
    Ok((bindings, state))
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn render_state(source: &str, state: &str) -> Result<String, String> {
    let (bindings, state) = checked_state(source, state)?;
    let (view, _) = interpreter::execute_web(bindings, state, None)?;
    Ok(view.ok_or("view did not return a View")?.to_html())
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn update_state(
    source: &str,
    state: &str,
    action: &str,
    value: &str,
) -> Result<String, String> {
    let (bindings, state) = checked_state(source, state)?;
    let (_, state) =
        interpreter::execute_web(bindings, state, Some((action.to_owned(), value.to_owned())))?;
    serde_json::to_string(&state).map_err(|error| format!("cannot encode web state: {error}"))
}
