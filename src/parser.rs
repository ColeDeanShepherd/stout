use crate::lexer::{self, Token};

#[derive(Debug, Clone)]
pub(crate) enum Expr {
    Ident(String),
    String(String),
    Function(Box<Expr>),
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
    fn current(&self) -> &Token {
        &self.tokens[self.position]
    }

    fn take(&mut self) -> Token {
        let token = self.current().clone();
        if token != Token::End {
            self.position += 1;
        }
        token
    }

    fn expect(&mut self, expected: Token) -> Result<(), String> {
        let actual = self.take();
        if actual == expected {
            Ok(())
        } else {
            Err(format!("expected {expected:?}, found {actual:?}"))
        }
    }

    fn program(&mut self) -> Result<Vec<(String, Expr)>, String> {
        let mut bindings = Vec::new();
        while *self.current() != Token::End {
            let name = match self.take() {
                Token::Ident(name) => name,
                token => return Err(format!("expected binding name, found {token:?}")),
            };
            self.expect(Token::Equals)?;
            let value = self.expression()?;
            self.expect(Token::Semicolon)?;
            bindings.push((name, value));
        }
        Ok(bindings)
    }

    fn expression(&mut self) -> Result<Expr, String> {
        let mut expression = match self.take() {
            Token::Ident(name) => Expr::Ident(name),
            Token::String(value) => Expr::String(value),
            Token::Fn => {
                self.expect(Token::LeftParen)?;
                self.expect(Token::RightParen)?;
                self.expect(Token::Arrow)?;
                Expr::Function(Box::new(self.expression()?))
            }
            token => return Err(format!("expected expression, found {token:?}")),
        };

        while *self.current() == Token::LeftParen {
            self.take();
            let mut args = Vec::new();
            if *self.current() != Token::RightParen {
                loop {
                    args.push(self.expression()?);
                    if *self.current() != Token::Comma {
                        break;
                    }
                    self.take();
                }
            }
            self.expect(Token::RightParen)?;
            expression = Expr::Call(Box::new(expression), args);
        }
        Ok(expression)
    }
}
