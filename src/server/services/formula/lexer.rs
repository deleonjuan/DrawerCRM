//! Text -> tokens. Positions are character offsets into the text.
use crate::models::FormulaError;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Num(f64),
    Str(String),
    Ident(String),
    /// `{Name}` or `{fldId}`, braces removed.
    Field(String),
    /// Operators and punctuation: + - * / % & = != < <= > >= ( ) ,
    Sym(&'static str),
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub start: usize,
    pub end: usize,
}

pub fn err(position: usize, message: impl Into<String>) -> FormulaError {
    FormulaError { message: message.into(), position }
}

pub fn lex(src: &str) -> Result<Vec<Token>, FormulaError> {
    let cs: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let start = i;
        let c = cs[i];
        let tok = if c.is_whitespace() {
            i += 1;
            continue;
        } else if c.is_ascii_digit() || (c == '.' && cs.get(i + 1).is_some_and(char::is_ascii_digit)) {
            while i < cs.len() && (cs[i].is_ascii_digit() || cs[i] == '.') {
                i += 1;
            }
            let text: String = cs[start..i].iter().collect();
            Tok::Num(text.parse().map_err(|_| err(start, format!("\"{text}\" isn't a number")))?)
        } else if c == '"' || c == '\'' {
            i += 1;
            let mut s = String::new();
            loop {
                match cs.get(i) {
                    None => return Err(err(start, "Text is missing its closing quote")),
                    Some('\\') if i + 1 < cs.len() => {
                        s.push(cs[i + 1]);
                        i += 2;
                    }
                    Some(&q) if q == c => {
                        i += 1;
                        break;
                    }
                    Some(&ch) => {
                        s.push(ch);
                        i += 1;
                    }
                }
            }
            Tok::Str(s)
        } else if c == '{' {
            let Some(len) = cs[i..].iter().position(|&x| x == '}') else {
                return Err(err(start, "Field name is missing its closing }"));
            };
            let name: String = cs[i + 1..i + len].iter().collect();
            i += len + 1;
            Tok::Field(name.trim().to_string())
        } else if c.is_alphabetic() || c == '_' {
            while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_') {
                i += 1;
            }
            Tok::Ident(cs[start..i].iter().collect())
        } else {
            let two: String = cs[i..(i + 2).min(cs.len())].iter().collect();
            let (sym, n) = match two.as_str() {
                "!=" | "<>" => ("!=", 2),
                "<=" => ("<=", 2),
                ">=" => (">=", 2),
                _ => match c {
                    '+' => ("+", 1),
                    '-' => ("-", 1),
                    '*' => ("*", 1),
                    '/' => ("/", 1),
                    '%' => ("%", 1),
                    '&' => ("&", 1),
                    '=' => ("=", 1),
                    '<' => ("<", 1),
                    '>' => (">", 1),
                    '(' => ("(", 1),
                    ')' => (")", 1),
                    ',' => (",", 1),
                    _ => return Err(err(start, format!("Unexpected \"{c}\""))),
                },
            };
            i += n;
            Tok::Sym(sym)
        };
        out.push(Token { tok, start, end: i });
    }
    Ok(out)
}
