use std::fmt;
use std::iter::Peekable;
use std::str::Chars;

use num_bigint::BigInt;

use crate::integer;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Position {
    // Byte offsets are zero-based; line and Unicode-scalar column numbers are one-based.
    pub(crate) offset: usize,
    pub(crate) line: usize,
    pub(crate) column: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Span {
    pub(crate) start: Position,
    // The end position is exclusive.
    pub(crate) end: Position,
}

impl fmt::Display for Span {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "line {}, column {} (bytes {}..{})",
            self.start.line, self.start.column, self.start.offset, self.end.offset
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Token {
    pub(crate) kind: TokenKind,
    pub(crate) span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TokenKind {
    Ident(String),
    String(String),
    Fn,
    Try,
    Match,
    If,
    Else,
    Loop,
    For,
    In,
    Break,
    Integer(BigInt),
    Less,
    Greater,
    EqualEqual,
    OrOr,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Equals,
    Arrow,
    LeftParen,
    RightParen,
    LeftBrace,
    RightBrace,
    Comma,
    Colon,
    Semicolon,
    End,
}

struct Lexer<'a> {
    chars: Peekable<Chars<'a>>,
    position: Position,
}

impl Lexer<'_> {
    fn advance(&mut self) -> Option<char> {
        let ch = self.chars.next()?;
        self.position.offset += ch.len_utf8();
        if ch == '\n' {
            self.position.line += 1;
            self.position.column = 1;
        } else {
            self.position.column += 1;
        }
        Some(ch)
    }

    fn span(&self, start: Position) -> Span {
        Span {
            start,
            end: self.position,
        }
    }
}

pub(crate) fn tokenize(source: &str) -> Result<Vec<Token>, String> {
    let mut lexer = Lexer {
        chars: source.chars().peekable(),
        position: Position {
            offset: 0,
            line: 1,
            column: 1,
        },
    };
    let mut tokens = Vec::new();

    while let Some(&ch) = lexer.chars.peek() {
        let start = lexer.position;
        lexer.advance();
        let kind = match ch {
            ch if ch.is_whitespace() => continue,
            ch if ch.is_ascii_alphabetic() || ch == '_' => {
                let mut ident = String::from(ch);
                while let Some(&next) = lexer.chars.peek() {
                    if !next.is_ascii_alphanumeric() && next != '_' {
                        break;
                    }
                    ident.push(next);
                    lexer.advance();
                }
                match ident.as_str() {
                    "fn" => TokenKind::Fn,
                    "try" => TokenKind::Try,
                    "match" => TokenKind::Match,
                    "if" => TokenKind::If,
                    "else" => TokenKind::Else,
                    "loop" => TokenKind::Loop,
                    "for" => TokenKind::For,
                    "in" => TokenKind::In,
                    "break" => TokenKind::Break,
                    _ => TokenKind::Ident(ident),
                }
            }
            ch if ch.is_ascii_digit() => {
                let mut literal = String::from(ch);
                while let Some(&next) = lexer.chars.peek() {
                    if !next.is_ascii_alphanumeric() && next != '_' {
                        break;
                    }
                    literal.push(next);
                    lexer.advance();
                }
                let value = integer::parse(&literal).ok_or_else(|| {
                    format!("invalid integer '{literal}' at {}", lexer.span(start))
                })?;
                TokenKind::Integer(value)
            }
            '|' if matches!(lexer.chars.peek(), Some('|')) => {
                lexer.advance();
                TokenKind::OrOr
            }
            '<' => TokenKind::Less,
            '>' => TokenKind::Greater,
            '=' if matches!(lexer.chars.peek(), Some('=')) => {
                lexer.advance();
                TokenKind::EqualEqual
            }
            '"' => {
                let mut value = String::new();
                loop {
                    match lexer.advance() {
                        Some('"') => break,
                        Some('\\') => {
                            let escape_start = lexer.position;
                            match lexer.advance() {
                                Some('n') => value.push('\n'),
                                Some('r') => value.push('\r'),
                                Some('t') => value.push('\t'),
                                Some('"') => value.push('"'),
                                Some('\\') => value.push('\\'),
                                Some(other) => {
                                    return Err(format!(
                                        "unknown escape '\\{other}' at {}",
                                        lexer.span(escape_start)
                                    ));
                                }
                                None => return Err(format!("unterminated string at {}", lexer.span(start))),
                            }
                        }
                        Some(ch) => value.push(ch),
                        None => return Err(format!("unterminated string at {}", lexer.span(start))),
                    }
                }
                TokenKind::String(value)
            }
            '=' => TokenKind::Equals,
            '-' if matches!(lexer.chars.peek(), Some('>')) => {
                lexer.advance();
                TokenKind::Arrow
            }
            '+' => TokenKind::Plus,
            '-' => TokenKind::Minus,
            '*' => TokenKind::Star,
            '/' => TokenKind::Slash,
            '%' => TokenKind::Percent,
            '(' => TokenKind::LeftParen,
            ')' => TokenKind::RightParen,
            '{' => TokenKind::LeftBrace,
            '}' => TokenKind::RightBrace,
            ',' => TokenKind::Comma,
            ':' => TokenKind::Colon,
            ';' => TokenKind::Semicolon,
            _ => return Err(format!("unexpected character '{ch}' at {}", lexer.span(start))),
        };
        tokens.push(Token {
            kind,
            span: lexer.span(start),
        });
    }

    tokens.push(Token {
        kind: TokenKind::End,
        span: lexer.span(lexer.position),
    });
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_spans_track_bytes_and_character_positions() {
        let tokens = tokenize("a = \"é\\n\nx\";\nfn").unwrap();
        let spans: Vec<_> = tokens.iter().map(|token| token.span).collect();
        let position = |offset, line, column| Position { offset, line, column };
        assert_eq!(
            spans,
            vec![
                Span { start: position(0, 1, 1), end: position(1, 1, 2) },
                Span { start: position(2, 1, 3), end: position(3, 1, 4) },
                Span { start: position(4, 1, 5), end: position(12, 2, 3) },
                Span { start: position(12, 2, 3), end: position(13, 2, 4) },
                Span { start: position(14, 3, 1), end: position(16, 3, 3) },
                Span { start: position(16, 3, 3), end: position(16, 3, 3) },
            ]
        );
        assert_eq!(tokens[2].kind, TokenKind::String("é\n\nx".to_owned()));
        assert_eq!(tokens[4].kind, TokenKind::Fn);
        assert_eq!(tokens[5].kind, TokenKind::End);
    }

    #[test]
    fn reports_lexical_error_positions() {
        let error = tokenize("message = \"é\";\n@").unwrap_err();
        assert!(error.contains("line 2, column 1"), "{error}");

        let error = tokenize("\"é\\q\"").unwrap_err();
        assert!(error.contains("line 1, column 4 (bytes 4..5)"), "{error}");
    }

    #[test]
    fn empty_input_and_multi_character_tokens_have_spans() {
        let empty = tokenize("").unwrap();
        assert_eq!(empty[0].span.start, Position { offset: 0, line: 1, column: 1 });
        assert_eq!(empty[0].span.start, empty[0].span.end);

        let arrow = tokenize("\r\n->").unwrap();
        assert_eq!(arrow[0].kind, TokenKind::Arrow);
        assert_eq!(arrow[0].span.start, Position { offset: 2, line: 2, column: 1 });
        assert_eq!(arrow[0].span.end, Position { offset: 4, line: 2, column: 3 });
        assert_eq!(arrow[1].span.start, arrow[0].span.end);
    }
}
