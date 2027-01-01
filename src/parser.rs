use num_bigint::BigInt;

use crate::lexer::{self, Token, TokenKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Effect {
    ReadStdin,
    WriteStdout,
    Random,
}

impl Effect {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Effect::ReadStdin => "read_stdin",
            Effect::WriteStdout => "write_stdout",
            Effect::Random => "random",
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Expr {
    Ident(String),
    String(String),
    Interpolated(Vec<StringPart>),
    Function { effects: Vec<Effect>, body: Box<Expr> },
    Call(Box<Expr>, Vec<Expr>),
    Block { statements: Vec<Statement>, result: Box<Expr> },
    Try(Box<Expr>),
    Match { value: Box<Expr>, arms: Vec<MatchArm> },
    Integer(BigInt),
    Compare(Comparison, Box<Expr>, Box<Expr>),
    If { condition: Box<Expr>, then: Box<Expr>, otherwise: Box<Expr> },
    Loop(Box<Expr>),
    Break(Option<Box<Expr>>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Comparison {
    Less,
    Greater,
    Equal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Variant {
    Ok,
    Error,
    Some,
    None,
}

#[derive(Debug, Clone)]
pub(crate) struct MatchArm {
    pub(crate) variant: Variant,
    pub(crate) binding: Option<String>,
    pub(crate) expression: Expr,
}

#[derive(Debug, Clone)]
pub(crate) enum Statement {
    Binding(String, Expr),
    Expression(Expr),
}

#[derive(Debug, Clone)]
pub(crate) enum StringPart {
    Text(String),
    Binding(String),
}

struct Parser {
    tokens: Vec<Token>,
    position: usize,
}

pub(crate) fn parse(source: &str) -> Result<Vec<(String, Expr)>, String> {
    Parser {
        tokens: lexer::tokenize(source)?,
        position: 0,
    }
    .program()
}

impl Parser {
    fn current(&self) -> &TokenKind {
        &self.tokens[self.position].kind
    }

    fn take(&mut self) -> Token {
        let token = self.tokens[self.position].clone();
        if token.kind != TokenKind::End {
            self.position += 1;
        }
        token
    }

    fn expect(&mut self, expected: TokenKind) -> Result<(), String> {
        let actual = self.take();
        if actual.kind == expected {
            Ok(())
        } else {
            Err(format!("expected {expected:?}, found {:?} at {}", actual.kind, actual.span))
        }
    }

    fn program(&mut self) -> Result<Vec<(String, Expr)>, String> {
        let mut bindings = Vec::new();
        while *self.current() != TokenKind::End {
            let token = self.take();
            let name = match token.kind {
                TokenKind::Ident(name) => name,
                kind => return Err(format!("expected binding name, found {kind:?} at {}", token.span)),
            };
            self.expect(TokenKind::Equals)?;
            let value = self.expression()?;
            self.expect(TokenKind::Semicolon)?;
            bindings.push((name, value));
        }
        Ok(bindings)
    }

    fn expression(&mut self) -> Result<Expr, String> {
        let left = self.term()?;
        let comparison = match self.current() {
            TokenKind::Less => Comparison::Less,
            TokenKind::Greater => Comparison::Greater,
            TokenKind::EqualEqual => Comparison::Equal,
            _ => return Ok(left),
        };
        self.take();
        let right = self.term()?;
        Ok(Expr::Compare(comparison, Box::new(left), Box::new(right)))
    }

    fn term(&mut self) -> Result<Expr, String> {
        let token = self.take();
        let mut expression = match token.kind {
            TokenKind::Ident(name) => Expr::Ident(name),
            TokenKind::String(value) => parse_string(&value, token.span)?,
            TokenKind::LeftBrace => self.block()?,
            TokenKind::Try => Expr::Try(Box::new(self.term()?)),
            TokenKind::Match => self.match_expression()?,
            TokenKind::Integer(value) => Expr::Integer(value),
            TokenKind::If => self.if_expression()?,
            TokenKind::Loop => {
                self.expect(TokenKind::LeftBrace)?;
                Expr::Loop(Box::new(self.block()?))
            }
            TokenKind::Break => match self.current() {
                TokenKind::Semicolon
                | TokenKind::Comma
                | TokenKind::RightBrace
                | TokenKind::RightParen
                | TokenKind::End => Expr::Break(None),
                _ => Expr::Break(Some(Box::new(self.expression()?))),
            },
            TokenKind::Fn => {
                self.expect(TokenKind::LeftParen)?;
                self.expect(TokenKind::RightParen)?;
                let effects = self.effects()?;
                self.expect(TokenKind::Arrow)?;
                Expr::Function {
                    effects,
                    body: Box::new(self.expression()?),
                }
            }
            kind => return Err(format!("expected expression, found {kind:?} at {}", token.span)),
        };

        while *self.current() == TokenKind::LeftParen {
            self.take();
            let mut args = Vec::new();
            if *self.current() != TokenKind::RightParen {
                loop {
                    args.push(self.expression()?);
                    if *self.current() != TokenKind::Comma {
                        break;
                    }
                    self.take();
                }
            }
            self.expect(TokenKind::RightParen)?;
            expression = Expr::Call(Box::new(expression), args);
        }
        Ok(expression)
    }

    fn if_expression(&mut self) -> Result<Expr, String> {
        let condition = self.expression()?;
        self.expect(TokenKind::LeftBrace)?;
        let then = self.block()?;
        self.expect(TokenKind::Else)?;
        let otherwise = if *self.current() == TokenKind::If {
            self.take();
            self.if_expression()?
        } else {
            self.expect(TokenKind::LeftBrace)?;
            self.block()?
        };
        Ok(Expr::If {
            condition: Box::new(condition),
            then: Box::new(then),
            otherwise: Box::new(otherwise),
        })
    }

    fn match_expression(&mut self) -> Result<Expr, String> {
        let value = self.expression()?;
        self.expect(TokenKind::LeftBrace)?;
        let mut arms: Vec<MatchArm> = Vec::new();
        while *self.current() != TokenKind::RightBrace {
            let token = self.take();
            let variant = match token.kind {
                TokenKind::Ident(name) if name == "ok" => Variant::Ok,
                TokenKind::Ident(name) if name == "error" => Variant::Error,
                TokenKind::Ident(name) if name == "some" => Variant::Some,
                TokenKind::Ident(name) if name == "none" => Variant::None,
                kind => return Err(format!("expected match variant, found {kind:?} at {}", token.span)),
            };
            if arms.iter().any(|arm| arm.variant == variant) {
                return Err(format!("duplicate match variant at {}", token.span));
            }
            let binding = if variant == Variant::None {
                None
            } else {
                self.expect(TokenKind::LeftParen)?;
                let token = self.take();
                let name = match token.kind {
                    TokenKind::Ident(name) => name,
                    kind => return Err(format!("expected match binding, found {kind:?} at {}", token.span)),
                };
                self.expect(TokenKind::RightParen)?;
                Some(name)
            };
            self.expect(TokenKind::Arrow)?;
            let expression = self.expression()?;
            arms.push(MatchArm { variant, binding, expression });
            if *self.current() != TokenKind::Comma {
                break;
            }
            self.take();
        }
        self.expect(TokenKind::RightBrace)?;
        Ok(Expr::Match { value: Box::new(value), arms })
    }

    fn block(&mut self) -> Result<Expr, String> {
        let mut statements = Vec::new();
        loop {
            if matches!(self.current(), TokenKind::Ident(_))
                && self.tokens.get(self.position + 1).is_some_and(|token| token.kind == TokenKind::Equals)
            {
                let TokenKind::Ident(name) = self.take().kind else { unreachable!() };
                self.expect(TokenKind::Equals)?;
                let value = self.expression()?;
                self.expect(TokenKind::Semicolon)?;
                statements.push(Statement::Binding(name, value));
                continue;
            }
            let expression = self.expression()?;
            if *self.current() == TokenKind::Semicolon {
                self.take();
                if *self.current() != TokenKind::RightBrace {
                    statements.push(Statement::Expression(expression));
                    continue;
                }
            }
            self.expect(TokenKind::RightBrace)?;
            return Ok(Expr::Block { statements, result: Box::new(expression) });
        }
    }

    fn effects(&mut self) -> Result<Vec<Effect>, String> {
        if !matches!(self.current(), TokenKind::Ident(name) if name == "effects") {
            return Ok(Vec::new());
        }
        self.take();
        self.expect(TokenKind::LeftParen)?;
        let mut effects = Vec::new();
        if *self.current() != TokenKind::RightParen {
            loop {
                let token = self.take();
                let effect = match token.kind {
                    TokenKind::Ident(name) if name == "read_stdin" => Effect::ReadStdin,
                    TokenKind::Ident(name) if name == "write_stdout" => Effect::WriteStdout,
                    TokenKind::Ident(name) if name == "random" => Effect::Random,
                    TokenKind::Ident(name) => return Err(format!("unknown effect '{name}' at {}", token.span)),
                    kind => return Err(format!("expected effect name, found {kind:?} at {}", token.span)),
                };
                if effects.contains(&effect) {
                    return Err(format!("duplicate effect '{}' at {}", effect.name(), token.span));
                }
                effects.push(effect);
                if *self.current() != TokenKind::Comma {
                    break;
                }
                self.take();
            }
        }
        self.expect(TokenKind::RightParen)?;
        Ok(effects)
    }
}

fn parse_string(value: &str, span: lexer::Span) -> Result<Expr, String> {
    let mut chars = value.chars().peekable();
    let mut text = String::new();
    let mut parts = Vec::new();
    while let Some(ch) = chars.next() {
        match ch {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                text.push('{');
            }
            '{' => {
                let mut name = String::new();
                while let Some(&next) = chars.peek() {
                    if next == '}' {
                        break;
                    }
                    name.push(next);
                    chars.next();
                }
                if chars.next() != Some('}') {
                    return Err(format!("unterminated string interpolation at {span}"));
                }
                let mut identifier = name.chars();
                if !matches!(identifier.next(), Some(ch) if ch.is_ascii_alphabetic() || ch == '_')
                    || !identifier.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
                {
                    return Err(format!("invalid interpolation binding '{name}' at {span}"));
                }
                if !text.is_empty() {
                    parts.push(StringPart::Text(std::mem::take(&mut text)));
                }
                parts.push(StringPart::Binding(name));
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                text.push('}');
            }
            '}' => return Err(format!("unmatched '}}' in string at {span}")),
            ch => text.push(ch),
        }
    }
    if parts.is_empty() {
        Ok(Expr::String(text))
    } else {
        if !text.is_empty() {
            parts.push(StringPart::Text(text));
        }
        Ok(Expr::Interpolated(parts))
    }
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn parse_errors_report_token_and_eof_positions() {
        let error = parse("main = fn () ->\n  ;").unwrap_err();
        assert!(error.contains("line 2, column 3"), "{error}");

        let error = parse("main = fn () -> \"x\"\n").unwrap_err();
        assert!(error.contains("line 2, column 1"), "{error}");

        let error = parse("main = fn () effects(other) -> \"x\";").unwrap_err();
        assert!(error.contains("line 1, column 22"), "{error}");
    }
}
