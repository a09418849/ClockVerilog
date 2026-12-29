use crate::ast::{Diagnostic, Span};
#[derive(Clone, Debug)]
pub struct Token {
    pub text: String,
    pub span: Span,
}
pub fn lex(src: &str, errors: &mut Vec<Diagnostic>) -> Vec<Token> {
    let b = src.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    while i < b.len() {
        if b[i].is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let start = i;
        if b[i..].starts_with(b"//") {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b[i..].starts_with(b"/*") {
            i += 2;
            while i + 1 < b.len() && !b[i..].starts_with(b"*/") {
                i += 1;
            }
            if i + 1 >= b.len() {
                errors.push(Diagnostic::new(
                    "LEX",
                    Span {
                        start,
                        end: b.len(),
                    },
                    "unterminated comment",
                ));
                break;
            }
            i += 2;
            continue;
        }
        if b[i] == b'"' {
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            if b.get(i) != Some(&b'"') {
                errors.push(Diagnostic::new(
                    "GROUP_NAME",
                    Span { start, end: i },
                    "expected a quoted ASCII identifier",
                ));
                while i < b.len() && !matches!(b[i], b'"' | b'\n' | b';') {
                    i += 1;
                }
                if b.get(i) == Some(&b'"') {
                    i += 1
                }
                continue;
            }
            i += 1;
        } else if b[i].is_ascii_alphabetic() || b[i] == b'_' || b[i] == b'$' {
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'$') {
                i += 1
            }
        } else if b[i].is_ascii_digit() || b[i] == b'\'' {
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'\'') {
                i += 1;
            }
        } else if [
            "~|", "~&", "~^", "^~", "->", "==", "!=", "<=", ">=", "&&", "||", "<<", ">>",
        ]
        .iter()
        .any(|s| b[i..].starts_with(s.as_bytes()))
        {
            i += 2
        } else if b"#(){}[],:;.=@+-*/%&|^!~?<>".contains(&b[i]) {
            i += 1
        } else {
            errors.push(Diagnostic::new(
                "LEX",
                Span {
                    start,
                    end: start + src[start..].chars().next().unwrap().len_utf8(),
                },
                format!(
                    "unexpected character {:?}",
                    src[start..].chars().next().unwrap()
                ),
            ));
            i += src[start..].chars().next().unwrap().len_utf8();
            continue;
        }
        out.push(Token {
            text: src[start..i].to_string(),
            span: Span { start, end: i },
        });
    }
    out.push(Token {
        text: "<EOF>".into(),
        span: Span {
            start: b.len(),
            end: b.len(),
        },
    });
    out
}
