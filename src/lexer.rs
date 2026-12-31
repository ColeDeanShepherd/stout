#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Token {
    Ident(String),
    String(String),
    Fn,
    Equals,
    Arrow,
    LeftParen,
    RightParen,
    Comma,
    Semicolon,
    End,
}

pub(crate) fn tokenize(source: &str) -> Result<Vec<Token>, String> {
    let mut chars = source.char_indices().peekable();
    let mut tokens = Vec::new();

    while let Some((pos, ch)) = chars.next() {
        let token = match ch {
            ch if ch.is_whitespace() => continue,
            ch if ch.is_ascii_alphabetic() || ch == '_' => {
                let mut ident = String::from(ch);
                while let Some(&(_, next)) = chars.peek() {
                    if !next.is_ascii_alphanumeric() && next != '_' {
                        break;
                    }
                    ident.push(next);
                    chars.next();
                }
                if ident == "fn" {
                    Token::Fn
                } else {
                    Token::Ident(ident)
                }
            }
            '"' => {
                let mut value = String::new();
                loop {
                    match chars.next() {
                        Some((_, '"')) => break,
                        Some((_, '\\')) => match chars.next() {
                            Some((_, 'n')) => value.push('\n'),
                            Some((_, 'r')) => value.push('\r'),
                            Some((_, 't')) => value.push('\t'),
                            Some((_, '"')) => value.push('"'),
                            Some((_, '\\')) => value.push('\\'),
                            Some((escape_pos, other)) => {
                                return Err(format!(
                                    "unknown escape '\\{other}' at byte {}",
                                    escape_pos + 1
                                ));
                            }
                            None => return Err(format!("unterminated string at byte {}", pos + 1)),
                        },
                        Some((_, ch)) => value.push(ch),
                        None => return Err(format!("unterminated string at byte {}", pos + 1)),
                    }
                }
                Token::String(value)
            }
            '=' => Token::Equals,
            '-' if matches!(chars.peek(), Some((_, '>'))) => {
                chars.next();
                Token::Arrow
            }
            '(' => Token::LeftParen,
            ')' => Token::RightParen,
            ',' => Token::Comma,
            ';' => Token::Semicolon,
            _ => return Err(format!("unexpected character '{ch}' at byte {}", pos + 1)),
        };
        tokens.push(token);
    }

    tokens.push(Token::End);
    Ok(tokens)
}
