//! Tokens -> syntax tree (Pratt parser).
use super::lexer::{err, Tok, Token};
use crate::models::FormulaError;

#[derive(Clone, Debug)]
pub struct Node {
    pub pos: usize,
    pub kind: Kind,
}

#[derive(Clone, Debug)]
pub enum Kind {
    Num(f64),
    Str(String),
    Bool(bool),
    /// A field id (names are resolved before parsing).
    Field(String),
    Neg(Box<Node>),
    Not(Box<Node>),
    Bin(&'static str, Box<Node>, Box<Node>),
    Call(String, Vec<Node>),
}

const MAX_DEPTH: usize = 48;
const MAX_NODES: usize = 500;

struct P<'a> {
    toks: &'a [Token],
    i: usize,
    nodes: usize,
    end: usize,
}

pub fn parse(toks: &[Token], src_len: usize) -> Result<Node, FormulaError> {
    if toks.is_empty() {
        return Err(err(0, "The formula is empty"));
    }
    let mut p = P { toks, i: 0, nodes: 0, end: src_len };
    let n = p.expr(0, 0)?;
    match p.toks.get(p.i) {
        None => Ok(n),
        Some(t) => Err(err(t.start, "Unexpected text after the end of the formula")),
    }
}

/// Binding power of an infix operator, if the token is one.
fn infix(t: &Tok) -> Option<(&'static str, u8)> {
    Some(match t {
        Tok::Ident(w) if w.eq_ignore_ascii_case("or") => ("OR", 1),
        Tok::Ident(w) if w.eq_ignore_ascii_case("and") => ("AND", 2),
        Tok::Sym(s @ ("=" | "!=" | "<" | "<=" | ">" | ">=")) => (s, 4),
        Tok::Sym("&") => ("&", 5),
        Tok::Sym(s @ ("+" | "-")) => (s, 6),
        Tok::Sym(s @ ("*" | "/" | "%")) => (s, 7),
        _ => return None,
    })
}

impl P<'_> {
    fn peek(&self) -> Option<&Token> {
        self.toks.get(self.i)
    }

    fn eat(&mut self, sym: &'static str) -> bool {
        if self.peek().is_some_and(|t| t.tok == Tok::Sym(sym)) {
            self.i += 1;
            return true;
        }
        false
    }

    fn node(&mut self, pos: usize, kind: Kind) -> Result<Node, FormulaError> {
        self.nodes += 1;
        if self.nodes > MAX_NODES {
            return Err(err(pos, "The formula is too long"));
        }
        Ok(Node { pos, kind })
    }

    fn expr(&mut self, min_bp: u8, depth: usize) -> Result<Node, FormulaError> {
        if depth > MAX_DEPTH {
            return Err(err(self.peek().map_or(self.end, |t| t.start), "The formula is nested too deeply"));
        }
        let mut left = self.prefix(depth)?;
        while let Some((op, bp)) = self.peek().and_then(|t| infix(&t.tok)) {
            if bp < min_bp {
                break;
            }
            let pos = self.peek().map_or(0, |t| t.start);
            self.i += 1;
            let right = self.expr(bp + 1, depth + 1)?;
            left = self.node(pos, Kind::Bin(op, Box::new(left), Box::new(right)))?;
        }
        Ok(left)
    }

    fn prefix(&mut self, depth: usize) -> Result<Node, FormulaError> {
        let Some(t) = self.peek().cloned() else {
            return Err(err(self.end, "The formula ends too soon"));
        };
        self.i += 1;
        match t.tok {
            Tok::Num(n) => self.node(t.start, Kind::Num(n)),
            Tok::Str(s) => self.node(t.start, Kind::Str(s)),
            Tok::Field(f) => self.node(t.start, Kind::Field(f)),
            Tok::Sym("-") => {
                let e = self.expr(8, depth + 1)?;
                self.node(t.start, Kind::Neg(Box::new(e)))
            }
            Tok::Sym("(") => {
                let e = self.expr(0, depth + 1)?;
                if !self.eat(")") {
                    return Err(err(self.peek().map_or(self.end, |t| t.start), "Missing )"));
                }
                Ok(e)
            }
            Tok::Ident(w) => {
                let upper = w.to_ascii_uppercase();
                let call = self.peek().is_some_and(|n| n.tok == Tok::Sym("("));
                if call {
                    self.i += 1;
                    let mut args = Vec::new();
                    if !self.eat(")") {
                        loop {
                            args.push(self.expr(0, depth + 1)?);
                            if self.eat(")") {
                                break;
                            }
                            if !self.eat(",") {
                                return Err(err(self.peek().map_or(self.end, |t| t.start), "Expected , or )"));
                            }
                        }
                    }
                    return self.node(t.start, Kind::Call(upper, args));
                }
                match upper.as_str() {
                    "TRUE" => self.node(t.start, Kind::Bool(true)),
                    "FALSE" => self.node(t.start, Kind::Bool(false)),
                    "NOT" => {
                        let e = self.expr(3, depth + 1)?;
                        self.node(t.start, Kind::Not(Box::new(e)))
                    }
                    _ => Err(err(t.start, format!("\"{w}\" isn't a function, a field ({{{w}}}) or a value"))),
                }
            }
            Tok::Sym(s) => Err(err(t.start, format!("Unexpected \"{s}\""))),
        }
    }
}
