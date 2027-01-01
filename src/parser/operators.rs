//! Operator precedence, from `||` down to unary minus.

use super::Parser;
use crate::ast::{Comparison, Expr, Operator};
use crate::lexer::TokenKind;

impl Parser {
    pub(super) fn expression(&mut self) -> Result<Expr, String> {
        let mut expression = self.comparison()?;
        while self.take_if(TokenKind::OrOr) {
            expression = Expr::Or(Box::new(expression), Box::new(self.comparison()?));
        }
        Ok(expression)
    }

    fn comparison(&mut self) -> Result<Expr, String> {
        let left = self.sum()?;
        let comparison = match self.current() {
            TokenKind::Less => Comparison::Less,
            TokenKind::Greater => Comparison::Greater,
            TokenKind::EqualEqual => Comparison::Equal,
            _ => return Ok(left),
        };
        self.take();
        let right = self.sum()?;
        Ok(Expr::Compare(comparison, Box::new(left), Box::new(right)))
    }

    fn sum(&mut self) -> Result<Expr, String> {
        let mut expression = self.product()?;
        loop {
            let operator = match self.current() {
                TokenKind::Plus => Operator::Add,
                TokenKind::Minus => Operator::Subtract,
                _ => return Ok(expression),
            };
            self.take();
            let right = self.product()?;
            expression = Expr::Arithmetic(operator, Box::new(expression), Box::new(right));
        }
    }

    fn product(&mut self) -> Result<Expr, String> {
        let mut expression = self.unary()?;
        loop {
            let operator = match self.current() {
                TokenKind::Star => Operator::Multiply,
                TokenKind::Slash => Operator::Divide,
                TokenKind::Percent => Operator::Remainder,
                _ => return Ok(expression),
            };
            self.take();
            let right = self.unary()?;
            expression = Expr::Arithmetic(operator, Box::new(expression), Box::new(right));
        }
    }

    fn unary(&mut self) -> Result<Expr, String> {
        if self.take_if(TokenKind::Minus) {
            Ok(Expr::Negate(Box::new(self.unary()?)))
        } else {
            self.term()
        }
    }
}
