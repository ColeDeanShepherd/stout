use std::iter::Peekable;
use std::str::Chars;

use crate::ast::{Expr, StringPart};
use crate::lexer::Span;

/// Splits a string literal into text and `{name}` interpolations.
pub(super) fn parse_string(value: &str, span: Span) -> Result<Expr, String> {
    let mut chars = value.chars().peekable();
    let mut text = String::new();
    let mut parts = Vec::new();
    while let Some(ch) = chars.next() {
        match ch {
            '{' | '}' if chars.peek() == Some(&ch) => {
                chars.next();
                text.push(ch);
            }
            '{' => {
                let name = interpolation_name(&mut chars, span)?;
                if !text.is_empty() {
                    parts.push(StringPart::Text(std::mem::take(&mut text)));
                }
                parts.push(StringPart::Binding(name));
            }
            '}' => return Err(format!("unmatched '}}' in string at {span}")),
            ch => text.push(ch),
        }
    }
    if parts.is_empty() {
        return Ok(Expr::String(text));
    }
    if !text.is_empty() {
        parts.push(StringPart::Text(text));
    }
    Ok(Expr::Interpolated(parts))
}

fn interpolation_name(chars: &mut Peekable<Chars>, span: Span) -> Result<String, String> {
    let mut name = String::new();
    loop {
        match chars.next() {
            Some('}') => break,
            Some(ch) => name.push(ch),
            None => return Err(format!("unterminated string interpolation at {span}")),
        }
    }
    let mut identifier = name.chars();
    if !matches!(identifier.next(), Some(ch) if ch.is_ascii_alphabetic() || ch == '_')
        || !identifier.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return Err(format!("invalid interpolation binding '{name}' at {span}"));
    }
    Ok(name)
}
