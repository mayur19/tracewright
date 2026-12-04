//! Tokenizer for TWB (SPEC §3.1). This part is done; the parser is not.

use crate::FormatError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tok {
    Open,
    Close,
    /// A bare word: keyword, identifier or number.
    Atom(String),
    /// A double-quoted string with escapes resolved.
    Str(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub tok: Tok,
    pub line: usize,
    pub col: usize,
}

fn err(line: usize, col: usize, m: &str) -> FormatError {
    FormatError { line, col, message: m.to_string() }
}

/// Split a document into tokens. Lines and columns count from 1; columns
/// count Unicode scalar values.
pub fn tokens(src: &str) -> Result<Vec<Token>, FormatError> {
    let mut out = Vec::new();
    let mut it = src.chars().peekable();
    let (mut line, mut col) = (1usize, 1usize);
    while let Some(&c) = it.peek() {
        let (l0, c0) = (line, col);
        match c {
            '\n' => {
                it.next();
                line += 1;
                col = 1;
            }
            ' ' | '\t' | '\r' => {
                it.next();
                col += 1;
            }
            '#' => {
                while let Some(&d) = it.peek() {
                    if d == '\n' {
                        break;
                    }
                    it.next();
                    col += 1;
                }
            }
            '(' | ')' => {
                it.next();
                col += 1;
                out.push(Token { tok: if c == '(' { Tok::Open } else { Tok::Close }, line: l0, col: c0 });
            }
            '"' => {
                it.next();
                col += 1;
                let mut s = String::new();
                loop {
                    match it.next() {
                        None | Some('\n') => return Err(err(l0, c0, "unterminated string")),
                        Some('"') => {
                            col += 1;
                            break;
                        }
                        Some('\\') => {
                            col += 1;
                            match it.next() {
                                Some('"') => s.push('"'),
                                Some('\\') => s.push('\\'),
                                Some('n') => s.push('\n'),
                                _ => return Err(err(line, col, "bad escape")),
                            }
                            col += 1;
                        }
                        Some(d) => {
                            s.push(d);
                            col += 1;
                        }
                    }
                }
                out.push(Token { tok: Tok::Str(s), line: l0, col: c0 });
            }
            _ => {
                let mut s = String::new();
                while let Some(&d) = it.peek() {
                    if d.is_whitespace() || d == '(' || d == ')' || d == '"' || d == '#' {
                        break;
                    }
                    if !(d.is_ascii_alphanumeric() || "-_.+:/".contains(d)) {
                        return Err(err(line, col, &format!("unexpected character {d:?}")));
                    }
                    s.push(d);
                    it.next();
                    col += 1;
                }
                out.push(Token { tok: Tok::Atom(s), line: l0, col: c0 });
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic() {
        let t = tokens("(twb 1\n  (name \"a \\\"b\\\"\") # note\n)").unwrap();
        assert_eq!(t[0].tok, Tok::Open);
        assert_eq!(t[1].tok, Tok::Atom("twb".into()));
        assert_eq!(t[4].tok, Tok::Atom("name".into()));
        assert_eq!((t[4].line, t[4].col), (2, 4));
        assert_eq!(t[5].tok, Tok::Str("a \"b\"".into()));
        assert_eq!(t.last().unwrap().tok, Tok::Close);
    }

    #[test]
    fn errors_have_positions() {
        let e = tokens("(a\n \"open").unwrap_err();
        assert_eq!((e.line, e.col), (2, 2));
        let e = tokens("(a $)").unwrap_err();
        assert_eq!((e.line, e.col), (1, 4));
    }
}
