use std::ops::Range;
use std::rc::Rc;

use crate::ast::{Effect, Expr, Function, MatchArm, Parameter, Statement, TypeName, Variant};
use crate::lexer::{self, Token, TokenKind};

mod operators;
mod strings;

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

pub(crate) fn function_source<'a>(source: &'a str, binding: &str) -> Result<&'a str, String> {
    Ok(&source[function_range(source, binding)?])
}

pub(crate) fn function_range(source: &str, binding: &str) -> Result<Range<usize>, String> {
    let mut parser = Parser { tokens: lexer::tokenize(source)?, position: 0 };
    while *parser.current() != TokenKind::End {
        let start = parser.tokens[parser.position].span.start.offset;
        let name = parser.identifier("binding name")?;
        parser.expect(TokenKind::Equals)?;
        let value = parser.expression()?;
        let end = parser.tokens[parser.position].span.end.offset;
        parser.expect(TokenKind::Semicolon)?;
        if name == binding {
            return match value {
                Expr::Function(_) => Ok(start..end),
                _ => Err(format!("'{binding}' is not a function")),
            };
        }
    }
    Err(format!("missing '{binding}' binding"))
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

    fn take_if(&mut self, kind: TokenKind) -> bool {
        let matches = *self.current() == kind;
        if matches {
            self.take();
        }
        matches
    }

    fn expect(&mut self, expected: TokenKind) -> Result<(), String> {
        let actual = self.take();
        if actual.kind == expected {
            Ok(())
        } else {
            Err(format!("expected {expected:?}, found {:?} at {}", actual.kind, actual.span))
        }
    }

    fn identifier(&mut self, description: &str) -> Result<String, String> {
        let token = self.take();
        match token.kind {
            TokenKind::Ident(name) => Ok(name),
            kind => Err(format!("expected {description}, found {kind:?} at {}", token.span)),
        }
    }

    fn program(&mut self) -> Result<Vec<(String, Expr)>, String> {
        let mut bindings = Vec::new();
        while *self.current() != TokenKind::End {
            let name = self.identifier("binding name")?;
            self.expect(TokenKind::Equals)?;
            let value = self.expression()?;
            self.expect(TokenKind::Semicolon)?;
            bindings.push((name, value));
        }
        Ok(bindings)
    }

    /// A primary expression followed by any number of calls.
    fn term(&mut self) -> Result<Expr, String> {
        let mut expression = self.primary()?;
        while self.take_if(TokenKind::LeftParen) {
            let mut args = Vec::new();
            if *self.current() != TokenKind::RightParen {
                loop {
                    args.push(self.expression()?);
                    if !self.take_if(TokenKind::Comma) {
                        break;
                    }
                }
            }
            self.expect(TokenKind::RightParen)?;
            expression = Expr::Call(Box::new(expression), args);
        }
        Ok(expression)
    }

    fn primary(&mut self) -> Result<Expr, String> {
        let token = self.take();
        match token.kind {
            TokenKind::Ident(name) if name == "MutableList" => {
                let element = self.element_type()?;
                self.expect(TokenKind::LeftParen)?;
                self.expect(TokenKind::RightParen)?;
                Ok(Expr::NewList(element))
            }
            TokenKind::Ident(name) => Ok(Expr::Ident(name)),
            TokenKind::String(value) => strings::parse_string(&value, token.span),
            TokenKind::Integer(value) => Ok(Expr::Integer(value)),
            TokenKind::LeftParen => {
                let expression = self.expression()?;
                self.expect(TokenKind::RightParen)?;
                Ok(expression)
            }
            TokenKind::LeftBrace => self.block(),
            TokenKind::Fn => self.function(),
            TokenKind::If => self.if_expression(),
            TokenKind::Match => self.match_expression(),
            TokenKind::Loop => {
                self.expect(TokenKind::LeftBrace)?;
                Ok(Expr::Loop(Box::new(self.block()?)))
            }
            TokenKind::For => self.for_expression(),
            TokenKind::Break => self.break_expression(),
            TokenKind::Try => Ok(Expr::Try(Box::new(self.term()?))),
            kind => Err(format!("expected expression, found {kind:?} at {}", token.span)),
        }
    }

    fn function(&mut self) -> Result<Expr, String> {
        self.expect(TokenKind::LeftParen)?;
        let parameters = self.parameters()?;
        let return_type = if self.take_if(TokenKind::Colon) {
            Some(self.type_name()?)
        } else {
            None
        };
        let effects = self.effects()?;
        self.expect(TokenKind::Arrow)?;
        let body = self.expression()?;
        Ok(Expr::Function(Rc::new(Function { parameters, return_type, effects, body })))
    }

    /// Parses the rest of a parameter list, after its opening parenthesis.
    fn parameters(&mut self) -> Result<Vec<Parameter>, String> {
        let mut parameters: Vec<Parameter> = Vec::new();
        while !self.take_if(TokenKind::RightParen) {
            let span = self.tokens[self.position].span;
            let name = self.identifier("parameter name")?;
            if parameters.iter().any(|parameter| parameter.name == name) {
                return Err(format!("duplicate parameter '{name}' at {span}"));
            }
            self.expect(TokenKind::Colon)?;
            let type_name = self.type_name()?;
            parameters.push(Parameter { name, type_name });
            if !self.take_if(TokenKind::Comma) {
                self.expect(TokenKind::RightParen)?;
                break;
            }
        }
        Ok(parameters)
    }

    fn type_name(&mut self) -> Result<TypeName, String> {
        let span = self.tokens[self.position].span;
        let name = self.identifier("type name")?;
        match name.as_str() {
            "Int" => Ok(TypeName::Int),
            "NonZero" => Ok(TypeName::NonZero),
            "String" => Ok(TypeName::String),
            "Bool" => Ok(TypeName::Bool),
            "Nothing" => Ok(TypeName::Nothing),
            "View" => Ok(TypeName::View),
            "Result" => Ok(TypeName::Result(Box::new(self.type_argument()?))),
            "Option" => Ok(TypeName::Option(Box::new(self.type_argument()?))),
            "List" => Ok(TypeName::List(Box::new(self.element_type()?))),
            "MutableList" => Ok(TypeName::MutableList(Box::new(self.element_type()?))),
            _ => Err(format!("unknown type '{name}' at {span}")),
        }
    }

    /// A list's type argument. Results are excluded so none can go unhandled in one.
    fn element_type(&mut self) -> Result<TypeName, String> {
        let span = self.tokens[self.position].span;
        let element = self.type_argument()?;
        if element.contains_result() {
            return Err(format!("lists cannot hold results at {span}"));
        }
        Ok(element)
    }

    fn type_argument(&mut self) -> Result<TypeName, String> {
        self.expect(TokenKind::Less)?;
        let argument = self.type_name()?;
        self.expect(TokenKind::Greater)?;
        Ok(argument)
    }

    fn break_expression(&mut self) -> Result<Expr, String> {
        let value = match self.current() {
            TokenKind::Semicolon
            | TokenKind::Comma
            | TokenKind::RightBrace
            | TokenKind::RightParen
            | TokenKind::End => None,
            _ => Some(Box::new(self.expression()?)),
        };
        Ok(Expr::Break(value))
    }

    /// Parses the rest of `for item in list` or `for index, item in list`.
    fn for_expression(&mut self) -> Result<Expr, String> {
        let mut item = self.identifier("loop binding")?;
        let mut index = None;
        let span = self.tokens[self.position].span;
        if self.take_if(TokenKind::Comma) {
            let second = self.identifier("loop binding")?;
            if second == item {
                return Err(format!("duplicate loop binding '{item}' at {span}"));
            }
            index = Some(std::mem::replace(&mut item, second));
        }
        self.expect(TokenKind::In)?;
        let list = self.expression()?;
        self.expect(TokenKind::LeftBrace)?;
        let body = self.block()?;
        Ok(Expr::For { index, item, list: Box::new(list), body: Box::new(body) })
    }

    fn if_expression(&mut self) -> Result<Expr, String> {
        let condition = self.expression()?;
        self.expect(TokenKind::LeftBrace)?;
        let then = self.block()?;
        self.expect(TokenKind::Else)?;
        let otherwise = if self.take_if(TokenKind::If) {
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
            let arm = self.match_arm(&arms)?;
            arms.push(arm);
            if !self.take_if(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RightBrace)?;
        Ok(Expr::Match { value: Box::new(value), arms })
    }

    fn match_arm(&mut self, previous: &[MatchArm]) -> Result<MatchArm, String> {
        let token = self.take();
        let variant = match token.kind {
            TokenKind::Ident(name) if name == "ok" => Variant::Ok,
            TokenKind::Ident(name) if name == "error" => Variant::Error,
            TokenKind::Ident(name) if name == "some" => Variant::Some,
            TokenKind::Ident(name) if name == "none" => Variant::None,
            kind => return Err(format!("expected match variant, found {kind:?} at {}", token.span)),
        };
        if previous.iter().any(|arm| arm.variant == variant) {
            return Err(format!("duplicate match variant at {}", token.span));
        }
        let binding = if variant == Variant::None {
            None
        } else {
            self.expect(TokenKind::LeftParen)?;
            let name = self.identifier("match binding")?;
            self.expect(TokenKind::RightParen)?;
            Some(name)
        };
        self.expect(TokenKind::Arrow)?;
        let expression = self.expression()?;
        Ok(MatchArm { variant, binding, expression })
    }

    /// Parses the rest of a block, after its opening brace.
    fn block(&mut self) -> Result<Expr, String> {
        let mut statements = Vec::new();
        loop {
            if matches!(self.current(), TokenKind::Ident(_))
                && self.tokens.get(self.position + 1).is_some_and(|token| token.kind == TokenKind::Equals)
            {
                let name = self.identifier("binding name")?;
                self.expect(TokenKind::Equals)?;
                let value = self.expression()?;
                self.expect(TokenKind::Semicolon)?;
                statements.push(Statement::Binding(name, value));
                continue;
            }
            let expression = self.expression()?;
            if self.take_if(TokenKind::Semicolon) && *self.current() != TokenKind::RightBrace {
                statements.push(Statement::Expression(expression));
                continue;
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
                let TokenKind::Ident(name) = token.kind else {
                    return Err(format!("expected effect name, found {:?} at {}", token.kind, token.span));
                };
                let effect = Effect::ALL
                    .into_iter()
                    .find(|effect| effect.name() == name)
                    .ok_or_else(|| format!("unknown effect '{name}' at {}", token.span))?;
                if effects.contains(&effect) {
                    return Err(format!("duplicate effect '{name}' at {}", token.span));
                }
                effects.push(effect);
                if !self.take_if(TokenKind::Comma) {
                    break;
                }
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
