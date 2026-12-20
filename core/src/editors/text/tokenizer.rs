use std::ops::Range;

use gearbox::glam::Vec4;

use crate::theme::Theme;

const KEYWORDS: [&str; 15] = [
    "let", "fn", "pub", "struct", "impl", "trait", "enum",
    "match", "if", "else", "for", "while", "return", "mut",
    "const"
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TokenKind {
    Keyword,
    String,
    Number,
    Comment,
    Identifier,
    Operator,
    Punctuation,
    Delimiter,
    Whitespace,
    Unknown,
    Escape
}

impl TokenKind {
    pub fn color(&self, theme: &Theme) -> Vec4 {
        match self {
            TokenKind::Keyword => theme.purple,
            TokenKind::String => theme.green,
            TokenKind::Number => theme.yellow,
            TokenKind::Comment => theme.bg_7,
            TokenKind::Identifier => theme.blue,
            TokenKind::Operator => theme.bg_8,
            _ => theme.bg_9
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub range: Range<usize>,
    pub kind: TokenKind
}

impl Token {
    /// Tokenize a string
    pub fn tokenize(text: &str) -> Vec<Token> {
        let mut tokens = Vec::new();
        let mut i = 0;

        let bytes = text.as_bytes();
        let len = text.len();

        while i < len {
            let start = i;

            // whitespace
            if bytes[i].is_ascii_whitespace() {
                while i < len && bytes[i].is_ascii_whitespace() { i += 1 }
                tokens.push(Token { range: start..i, kind: TokenKind::Whitespace });
                continue;
            }

            // line comment: // ...
            if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
                while i < len && bytes[i] != b'\n' { i += 1 }
                tokens.push(Token { range: start..i, kind: TokenKind::Comment });
                continue;
            }

            // block comment: /* ... */
            if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
                i += 2;
                while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') { i += 1 }
                if i + 1 < len { i += 2; } else { i = len; }
                tokens.push(Token { range: start..i, kind: TokenKind::Comment });
                continue;
            }

            // string literal
            if bytes[i] == b'"' {
                i += 1;
                while i < len && bytes[i] != b'"' {
                    if bytes[i] == b'\\' && i + 1 < len {
                        tokens.push(Token { range: i..i + 2, kind: TokenKind::Escape });
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                if i < len { i += 1; } // closing quote
                tokens.push(Token { range: start..i, kind: TokenKind::String });
                continue;
            }

            // number
            if bytes[i].is_ascii_digit() {
                while i < len && (bytes[i].is_ascii_digit() || bytes[i] == b'.' || bytes[i] == b'_') { i += 1 }
                tokens.push(Token { range: start..i, kind: TokenKind::Number });
                continue;
            }

            // identifier / keyword
            if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') { i += 1 }

                let word = &text[start..i];
                let kind = if KEYWORDS.contains(&word) { TokenKind::Keyword } else { TokenKind::Identifier };
                // let kind = TokenKind::Identifier;
                tokens.push(Token { range: start..i, kind });
                continue;
            }

            // operator / punctuation: single char
            i += 1;
            tokens.push(Token { range: start..i, kind: TokenKind::Operator });
        }

        return tokens;
    }
}
