use crate::lexer::{self, Token, TokenKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Effect {
    WriteStdout,
}

impl Effect {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Effect::WriteStdout => "write_stdout",
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Expr {
    Ident(String),
    String(String),
    Function { effects: Vec<Effect>, body: Box<Expr> },
    Call(Box<Expr>, Vec<Expr>),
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
        let token = self.take();
        let mut expression = match token.kind {
            TokenKind::Ident(name) => Expr::Ident(name),
            TokenKind::String(value) => Expr::String(value),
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
                    TokenKind::Ident(name) if name == "write_stdout" => Effect::WriteStdout,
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
