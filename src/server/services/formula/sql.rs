//! Syntax tree -> type and SQLite expression. Only whitelisted functions produce SQL; user text
//! only ever appears as a quoted literal (`'` doubled) or a generated identifier.
use super::lexer::err;
use super::parser::{Kind, Node};
use super::Scope;
use crate::models::{FieldOptions, FieldType, FormulaError};
use crate::server::repos::record_repo::ident;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    Num,
    Text,
    Bool,
    Date,
    /// `BLANK()`: fits anywhere.
    Null,
}

impl Ty {
    fn name(self) -> &'static str {
        match self {
            Ty::Num => "a number",
            Ty::Text => "text",
            Ty::Bool => "true/false",
            Ty::Date => "a date",
            Ty::Null => "blank",
        }
    }
}

type R = Result<(String, Ty), FormulaError>;

pub const MAX_INLINE_DEPTH: usize = 8;

/// A quoted ISO date or date-time.
fn date_literal(n: &Node) -> Option<&str> {
    match &n.kind {
        Kind::Str(s) => crate::server::validate::iso_date(s).ok().map(|_| s.as_str()),
        _ => None,
    }
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

pub struct Gen<'a> {
    pub scope: &'a Scope<'a>,
    /// Formula fields being inlined, outermost first (cycle and depth guard).
    pub stack: Vec<String>,
}

fn want(t: (String, Ty), ty: Ty, pos: usize) -> Result<String, FormulaError> {
    if t.1 == ty || t.1 == Ty::Null {
        Ok(t.0)
    } else {
        Err(err(pos, format!("Expected {} but this is {}", ty.name(), t.1.name())))
    }
}

fn unify(a: Ty, b: Ty, pos: usize) -> Result<Ty, FormulaError> {
    match (a, b) {
        (Ty::Null, x) | (x, Ty::Null) => Ok(x),
        (x, y) if x == y => Ok(x),
        (x, y) => Err(err(pos, format!("These must be the same type, but are {} and {}", x.name(), y.name()))),
    }
}

/// Any value as text, blank as "".
fn as_text(t: (String, Ty)) -> String {
    let (s, ty) = t;
    match ty {
        Ty::Text | Ty::Date | Ty::Null => format!("COALESCE({s}, '')"),
        Ty::Num => format!("COALESCE(CASE WHEN {s} = CAST({s} AS INTEGER) THEN CAST(CAST({s} AS INTEGER) AS TEXT) ELSE CAST({s} AS TEXT) END, '')"),
        Ty::Bool => format!("CASE WHEN {s} THEN 'TRUE' ELSE 'FALSE' END"),
    }
}

impl Gen<'_> {
    pub fn gen(&mut self, n: &Node) -> R {
        let pos = n.pos;
        Ok(match &n.kind {
            Kind::Num(v) => {
                if !v.is_finite() {
                    return Err(err(pos, "That number is too large"));
                }
                (format!("{v}"), Ty::Num)
            }
            Kind::Str(s) => (quote(s), Ty::Text),
            Kind::Bool(b) => ((if *b { "1" } else { "0" }).into(), Ty::Bool),
            Kind::Field(id) => self.field(id, pos)?,
            Kind::Neg(e) => {
                let s = want(self.gen(e)?, Ty::Num, e.pos)?;
                (format!("(-{s})"), Ty::Num)
            }
            Kind::Not(e) => {
                let s = want(self.gen(e)?, Ty::Bool, e.pos)?;
                (format!("(NOT COALESCE({s}, 0))"), Ty::Bool)
            }
            Kind::Bin(op, a, b) => self.bin(op, a, b, pos)?,
            Kind::Call(name, args) => self.call(name, args, pos)?,
        })
    }

    fn bin(&mut self, op: &str, a: &Node, b: &Node, pos: usize) -> R {
        let (mut x, mut y) = (self.gen(a)?, self.gen(b)?);
        // `{Day} > "2024-03-05"`: text written like a date is a date next to a date.
        if x.1 == Ty::Date && date_literal(b).is_some() {
            y.1 = Ty::Date;
        } else if y.1 == Ty::Date && date_literal(a).is_some() {
            x.1 = Ty::Date;
        }
        Ok(match op {
            "+" | "-" | "*" | "/" | "%" => {
                let (x, y) = (want(x, Ty::Num, a.pos)?, want(y, Ty::Num, b.pos)?);
                // `/` on two integers would truncate in SQLite.
                let sql = if op == "/" { format!("(CAST({x} AS REAL) / {y})") } else { format!("({x} {op} {y})") };
                (sql, Ty::Num)
            }
            "&" => (format!("({} || {})", as_text(x), as_text(y)), Ty::Text),
            "AND" | "OR" => {
                let (x, y) = (want(x, Ty::Bool, a.pos)?, want(y, Ty::Bool, b.pos)?);
                (format!("(COALESCE({x}, 0) {op} COALESCE({y}, 0))"), Ty::Bool)
            }
            _ => {
                let t = unify(x.1, y.1, pos)?;
                if t == Ty::Bool && !matches!(op, "=" | "!=") {
                    return Err(err(pos, "true/false values can only be compared with = and !="));
                }
                (format!("({} {op} {})", x.0, y.0), Ty::Bool)
            }
        })
    }

    /// A field's value in the formula. Blank text is "", blank checkbox is false, blank numbers stay blank.
    fn field(&mut self, id: &str, pos: usize) -> R {
        let f = self.scope.fields.iter().find(|f| f.dto.id == id).expect("resolved before parsing");
        let col = ident(&f.db_field_name);
        use FieldType::*;
        Ok(match f.dto.field_type {
            t if t.is_text() => (format!("COALESCE({col}, '')"), Ty::Text),
            Number | Currency | Rating => (col, Ty::Num),
            Checkbox => (format!("COALESCE({col}, 0)"), Ty::Bool),
            Date => (col, Ty::Date),
            SingleSelect => {
                let Some(FieldOptions::Select { choices }) = &f.dto.options else { unreachable!() };
                let whens: String = choices.iter().map(|c| format!(" WHEN {} THEN {}", quote(&c.id), quote(&c.name))).collect();
                (format!("COALESCE(CASE {col}{whens} END, '')"), Ty::Text)
            }
            Rollup | Lookup => match self.scope.computed.get(id) {
                Some(c) if f.dto.field_type == Rollup => {
                    let ty = match c.value_type() {
                        FieldType::SingleLineText => Ty::Text,
                        FieldType::Date => Ty::Date,
                        _ => Ty::Num,
                    };
                    (format!("({})", c.sql), ty)
                }
                Some(_) => return Err(err(pos, format!("Lookup field \"{}\" has several values and can't be used in a formula", f.dto.name))),
                None => return Err(err(pos, format!("\"{}\" has a problem and can't be used", f.dto.name))),
            },
            Formula => {
                if self.stack.iter().any(|s| s == id) {
                    return Err(err(pos, format!("\"{}\" refers back to itself", f.dto.name)));
                }
                if self.stack.len() >= MAX_INLINE_DEPTH {
                    return Err(err(pos, "Formulas refer to each other too deeply"));
                }
                let Some(FieldOptions::Formula { expression, .. }) = &f.dto.options else { unreachable!() };
                self.stack.push(id.to_string());
                let r = super::inner(expression, self);
                self.stack.pop();
                let (sql, ty) = r.map_err(|e| err(pos, format!("In \"{}\": {}", f.dto.name, e.message)))?;
                (format!("({sql})"), ty)
            }
            MultipleSelect | Link | SingleLineText | LongText | Email | Phone | Url => {
                return Err(err(pos, format!("\"{}\" can't be used in a formula", f.dto.name)))
            }
        })
    }

    fn call(&mut self, name: &str, args: &[Node], pos: usize) -> R {
        let n = args.len();
        let arity = |lo: usize, hi: usize| {
            if n < lo || n > hi {
                let expected = if lo == hi { format!("{lo}") } else if hi == usize::MAX { format!("at least {lo}") } else { format!("{lo} to {hi}") };
                Err(err(pos, format!("{name} takes {expected} argument(s), not {n}")))
            } else {
                Ok(())
            }
        };
        let mut vals = Vec::with_capacity(n);
        // Units are words in quotes, not values.
        let literal_unit = matches!(name, "DATETIME_DIFF" | "DATEADD");
        for (i, a) in args.iter().enumerate() {
            vals.push(if literal_unit && i == 2 { (String::new(), Ty::Text) } else { self.gen(a)? });
        }
        let num = |i: usize| want(vals[i].clone(), Ty::Num, args[i].pos);
        let text = |i: usize| want(vals[i].clone(), Ty::Text, args[i].pos);
        let date = |i: usize| match date_literal(&args[i]) {
            Some(_) => Ok(vals[i].0.clone()),
            None => want(vals[i].clone(), Ty::Date, args[i].pos),
        };
        let unit = |i: usize| match &args[i].kind {
            Kind::Str(u) => Ok(u.to_lowercase()),
            _ => Err(err(args[i].pos, "The unit must be written in quotes, like \"day\"")),
        };
        let join = |sep: &str, parts: Vec<String>| format!("({})", parts.join(sep));
        Ok(match name {
            "IF" => {
                arity(2, 3)?;
                let c = want(vals[0].clone(), Ty::Bool, args[0].pos)?;
                let other = vals.get(2).cloned().unwrap_or(("NULL".into(), Ty::Null));
                let ty = unify(vals[1].1, other.1, pos)?;
                (format!("CASE WHEN {c} THEN {} ELSE {} END", vals[1].0, other.0), ty)
            }
            "SWITCH" => {
                arity(3, usize::MAX)?;
                let mut ty = Ty::Null;
                let mut whens = String::new();
                let mut i = 1;
                while i + 1 < n {
                    unify(vals[0].1, vals[i].1, args[i].pos)?;
                    ty = unify(ty, vals[i + 1].1, args[i + 1].pos)?;
                    whens.push_str(&format!(" WHEN {} THEN {}", vals[i].0, vals[i + 1].0));
                    i += 2;
                }
                let default = if i < n {
                    ty = unify(ty, vals[i].1, args[i].pos)?;
                    vals[i].0.clone()
                } else {
                    "NULL".into()
                };
                (format!("CASE {}{whens} ELSE {default} END", vals[0].0), ty)
            }
            "AND" | "OR" => {
                arity(1, usize::MAX)?;
                let parts = (0..n).map(|i| want(vals[i].clone(), Ty::Bool, args[i].pos).map(|s| format!("COALESCE({s}, 0)"))).collect::<Result<Vec<_>, _>>()?;
                (join(&format!(" {name} "), parts), Ty::Bool)
            }
            "NOT" => {
                arity(1, 1)?;
                (format!("(NOT COALESCE({}, 0))", want(vals[0].clone(), Ty::Bool, args[0].pos)?), Ty::Bool)
            }
            "BLANK" => {
                arity(0, 0)?;
                ("NULL".into(), Ty::Null)
            }
            "IS_ERROR" => {
                arity(1, 1)?;
                // SQLite has no errors: a failed calculation (like dividing by zero) is blank.
                (format!("({} IS NULL)", vals[0].0), Ty::Bool)
            }
            "SUM" => {
                arity(1, usize::MAX)?;
                let parts = (0..n).map(|i| num(i).map(|s| format!("COALESCE({s}, 0)"))).collect::<Result<Vec<_>, _>>()?;
                (join(" + ", parts), Ty::Num)
            }
            "AVERAGE" => {
                arity(1, usize::MAX)?;
                let xs = (0..n).map(&num).collect::<Result<Vec<_>, _>>()?;
                let sum = join(" + ", xs.iter().map(|s| format!("COALESCE({s}, 0)")).collect());
                let count = join(" + ", xs.iter().map(|s| format!("({s} IS NOT NULL)")).collect());
                (format!("(CASE {count} WHEN 0 THEN NULL ELSE CAST({sum} AS REAL) / {count} END)"), Ty::Num)
            }
            "MIN" | "MAX" => {
                arity(1, usize::MAX)?;
                let xs = (0..n).map(&num).collect::<Result<Vec<_>, _>>()?;
                // ponytail: a blank argument makes the result blank (SQLite's scalar min/max).
                (if n == 1 { xs[0].clone() } else { format!("{}({})", name.to_lowercase(), xs.join(", ")) }, Ty::Num)
            }
            "ROUND" => {
                arity(1, 2)?;
                let p = if n == 2 { num(1)? } else { "0".into() };
                (format!("round({}, {p})", num(0)?), Ty::Num)
            }
            "CEILING" => {
                arity(1, 1)?;
                let x = num(0)?;
                (format!("(CAST({x} AS INTEGER) + ({x} > CAST({x} AS INTEGER)))"), Ty::Num)
            }
            "FLOOR" => {
                arity(1, 1)?;
                let x = num(0)?;
                (format!("(CAST({x} AS INTEGER) - ({x} < CAST({x} AS INTEGER)))"), Ty::Num)
            }
            "ABS" => {
                arity(1, 1)?;
                (format!("abs({})", num(0)?), Ty::Num)
            }
            "VALUE" => {
                arity(1, 1)?;
                let t = text(0)?;
                (format!("(CASE WHEN {t} GLOB '*[0-9]*' THEN CAST({t} AS REAL) END)"), Ty::Num)
            }
            "CONCATENATE" => {
                arity(1, usize::MAX)?;
                (join(" || ", vals.iter().cloned().map(as_text).collect()), Ty::Text)
            }
            "LEN" => {
                arity(1, 1)?;
                (format!("length({})", text(0)?), Ty::Num)
            }
            "UPPER" | "LOWER" | "TRIM" => {
                arity(1, 1)?;
                (format!("{}({})", name.to_lowercase(), text(0)?), Ty::Text)
            }
            "LEFT" => {
                arity(2, 2)?;
                (format!("substr({}, 1, {})", text(0)?, num(1)?), Ty::Text)
            }
            "RIGHT" => {
                arity(2, 2)?;
                let k = num(1)?;
                (format!("(CASE WHEN {k} <= 0 THEN '' ELSE substr({}, -({k})) END)", text(0)?), Ty::Text)
            }
            "MID" => {
                arity(3, 3)?;
                (format!("substr({}, {}, {})", text(0)?, num(1)?, num(2)?), Ty::Text)
            }
            "SUBSTITUTE" => {
                arity(3, 3)?;
                (format!("replace({}, {}, {})", text(0)?, text(1)?, text(2)?), Ty::Text)
            }
            "FIND" => {
                arity(2, 2)?;
                (format!("instr({}, {})", text(1)?, text(0)?), Ty::Num)
            }
            "TODAY" => {
                arity(0, 0)?;
                ("date('now')".into(), Ty::Date)
            }
            "NOW" => {
                arity(0, 0)?;
                ("strftime('%Y-%m-%dT%H:%M:%S', 'now')".into(), Ty::Date)
            }
            "YEAR" | "MONTH" | "DAY" => {
                arity(1, 1)?;
                let f = match name { "YEAR" => "%Y", "MONTH" => "%m", _ => "%d" };
                (format!("CAST(strftime('{f}', {}) AS INTEGER)", date(0)?), Ty::Num)
            }
            "DATETIME_DIFF" => {
                arity(3, 3)?;
                let k = match unit(2)?.as_str() {
                    "day" | "days" => "1.0",
                    "week" | "weeks" => "(1.0 / 7)",
                    "hour" | "hours" => "24.0",
                    "minute" | "minutes" => "1440.0",
                    "second" | "seconds" => "86400.0",
                    u => return Err(err(args[2].pos, format!("Unit \"{u}\" isn't supported (use day, week, hour, minute or second)"))),
                };
                (format!("((julianday({}) - julianday({})) * {k})", date(0)?, date(1)?), Ty::Num)
            }
            "DATEADD" => {
                arity(3, 3)?;
                let n_ = num(1)?;
                let m = match unit(2)?.as_str() {
                    "day" | "days" => format!("({n_}) || ' days'"),
                    "week" | "weeks" => format!("(({n_}) * 7) || ' days'"),
                    "hour" | "hours" => format!("({n_}) || ' hours'"),
                    "minute" | "minutes" => format!("({n_}) || ' minutes'"),
                    "second" | "seconds" => format!("({n_}) || ' seconds'"),
                    "month" | "months" => format!("({n_}) || ' months'"),
                    "year" | "years" => format!("({n_}) || ' years'"),
                    u => return Err(err(args[2].pos, format!("Unit \"{u}\" isn't supported"))),
                };
                (format!("strftime('%Y-%m-%dT%H:%M:%S', {}, {m})", date(0)?), Ty::Date)
            }
            _ => return Err(err(pos, format!("Unknown function {name}"))),
        })
    }
}
