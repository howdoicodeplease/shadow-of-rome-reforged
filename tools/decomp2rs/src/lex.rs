//! Tokens of the C++ subset the decomp uses.

use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Ident(String),
    /// Value, `u` suffix, number of `l` suffixes, written in hex/octal.
    Int(u64, bool, u8, bool),
    /// Literal text, `f` suffix.
    Float(String, bool),
    Str(Vec<u8>),
    Char(i64),
    Punct(&'static str),
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Tok::Ident(s) => write!(f, "{s}"),
            Tok::Int(v, ..) => write!(f, "{v}"),
            Tok::Float(s, _) => write!(f, "{s}"),
            Tok::Str(s) => write!(f, "{:?}", String::from_utf8_lossy(s)),
            Tok::Char(c) => write!(f, "'{c}'"),
            Tok::Punct(p) => write!(f, "{p}"),
        }
    }
}

const PUNCTS: &[&str] = &[
    "<<=", ">>=", "...", "->*", ".*", "::", "->", "++", "--", "<<", ">>", "<=", ">=", "==", "!=",
    "&&", "||", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "##", "+", "-", "*", "/", "%", "&",
    "|", "^", "~", "!", "<", ">", "=", "?", ":", ";", ",", ".", "(", ")", "[", "]", "{", "}", "#",
];

#[derive(Debug)]
pub struct LexError(pub String);

/// Removes comments and joins continued lines; keeps line breaks.
pub fn clean(src: &str) -> String {
    let src = src.replace("\r\n", "\n").replace("\\\n", " ");
    let b = src.as_bytes();
    let mut out = String::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == b'/' && b.get(i + 1) == Some(&b'/') {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if c == b'/' && b.get(i + 1) == Some(&b'*') {
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                if b[i] == b'\n' {
                    out.push('\n');
                }
                i += 1;
            }
            i += 2;
            out.push(' ');
        } else if c == b'"' || c == b'\'' {
            let start = i;
            i += 1;
            while i < b.len() && b[i] != c {
                if b[i] == b'\\' {
                    i += 1;
                }
                i += 1;
            }
            i += 1;
            out.push_str(&src[start..i.min(b.len())]);
        } else {
            out.push(c as char);
            i += 1;
        }
    }
    out
}

fn escape(b: &[u8], i: &mut usize) -> u8 {
    let c = b[*i];
    *i += 1;
    match c {
        b'n' => b'\n',
        b't' => b'\t',
        b'r' => b'\r',
        b'0'..=b'7' => {
            let mut v = (c - b'0') as u32;
            let mut n = 1;
            while n < 3 && *i < b.len() && (b'0'..=b'7').contains(&b[*i]) {
                v = v * 8 + (b[*i] - b'0') as u32;
                *i += 1;
                n += 1;
            }
            v as u8
        }
        b'x' => {
            let mut v = 0u32;
            while *i < b.len() && b[*i].is_ascii_hexdigit() {
                v = v * 16 + (b[*i] as char).to_digit(16).unwrap();
                *i += 1;
            }
            v as u8
        }
        other => other,
    }
}

/// Tokenizes one cleaned line.
pub fn lex_line(line: &str) -> Result<Vec<Tok>, LexError> {
    let b = line.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    'outer: while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_alphabetic() || c == b'_' {
            let s = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.push(Tok::Ident(line[s..i].to_string()));
            continue;
        }
        if c.is_ascii_digit() || (c == b'.' && b.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let s = i;
            let hex = c == b'0' && matches!(b.get(i + 1), Some(b'x' | b'X'));
            if hex {
                i += 2;
                while i < b.len() && b[i].is_ascii_hexdigit() {
                    i += 1;
                }
            } else {
                while i < b.len()
                    && (b[i].is_ascii_digit()
                        || b[i] == b'.'
                        || ((b[i] == b'e' || b[i] == b'E')
                            && b.get(i + 1)
                                .is_some_and(|d| d.is_ascii_digit() || *d == b'-' || *d == b'+')))
                {
                    if b[i] == b'e' || b[i] == b'E' {
                        i += 1;
                    }
                    i += 1;
                }
            }
            let body = &line[s..i];
            let is_float = !hex && (body.contains('.') || body.contains('e') || body.contains('E'));
            let mut u = false;
            let mut l = 0u8;
            let mut fsuf = false;
            while i < b.len() && matches!(b[i], b'u' | b'U' | b'l' | b'L' | b'f' | b'F') {
                match b[i] {
                    b'u' | b'U' => u = true,
                    b'l' | b'L' => l += 1,
                    _ => fsuf = true,
                }
                i += 1;
            }
            if is_float || (fsuf && !hex) {
                out.push(Tok::Float(body.to_string(), fsuf));
            } else {
                let v = if hex {
                    u64::from_str_radix(&body[2..], 16)
                } else if body.len() > 1 && body.starts_with('0') {
                    u64::from_str_radix(&body[1..], 8)
                } else {
                    body.parse()
                }
                .map_err(|e| LexError(format!("bad number {body}: {e}")))?;
                out.push(Tok::Int(
                    v,
                    u,
                    l,
                    hex || body.starts_with('0') && body.len() > 1,
                ));
            }
            continue;
        }
        if c == b'"' {
            i += 1;
            let mut s = Vec::new();
            while i < b.len() && b[i] != b'"' {
                if b[i] == b'\\' {
                    i += 1;
                    s.push(escape(b, &mut i));
                } else {
                    s.push(b[i]);
                    i += 1;
                }
            }
            i += 1;
            // Adjacent string literals concatenate.
            if let Some(Tok::Str(prev)) = out.last_mut() {
                prev.extend(s);
            } else {
                out.push(Tok::Str(s));
            }
            continue;
        }
        if c == b'\'' {
            i += 1;
            let mut v: i64 = 0;
            while i < b.len() && b[i] != b'\'' {
                let ch = if b[i] == b'\\' {
                    i += 1;
                    escape(b, &mut i)
                } else {
                    i += 1;
                    b[i - 1]
                };
                v = (v << 8) | ch as i8 as i64;
            }
            i += 1;
            out.push(Tok::Char(v));
            continue;
        }
        for p in PUNCTS {
            if line[i..].starts_with(p) {
                out.push(Tok::Punct(p));
                i += p.len();
                continue 'outer;
            }
        }
        return Err(LexError(format!("unexpected character {:?}", c as char)));
    }
    Ok(out)
}
