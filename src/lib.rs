//! The Stout language, shared by the command-line and web builds.

mod ast;
mod builtins;
mod checker;
mod integer;
mod interpreter;
mod lexer;
mod parser;
mod random;
#[cfg(test)]
mod tests;
mod view;
mod web;

pub use interpreter::run;
pub use web::{interactive, render, render_state, replace_view_source, update_state, view_source};
