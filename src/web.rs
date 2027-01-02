//! Runs a program for a web page, where `main` returns the view to show.

use crate::ast::Effect;
use crate::random::Random;
use crate::{checker, interpreter, parser};

/// Returns the HTML for the view that a program's `main` produces.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn render(source: &str, seed: u64) -> Result<String, String> {
    const NO_VIEW: &str = "a web program's 'main' must be a function returning a View";

    let bindings = parser::parse(source)?;
    let main = checker::check(&bindings)?.filter(|main| main.returns_view).ok_or(NO_VIEW)?;
    // A page has no terminal or file system.
    if let Some(effect) = main.effects.iter().find(|effect| **effect != Effect::Random) {
        return Err(format!("effect '{}' is not available on the web", effect.name()));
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
