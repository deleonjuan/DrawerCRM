//! Formula fields: text -> tokens -> tree -> checked SQLite expression (see docs/plans/04).
//! A formula is stored with field ids (`{fldAbc}`) and shown with names.
mod lexer;
mod parser;
mod sql;

use std::collections::HashMap;

use rusqlite::Connection;

use super::computed::Computed;
use crate::models::{FormulaCheck, FormulaError, ResultType};
use crate::server::repos::field_repo::FieldRow;
use crate::server::repos::record_repo;
use crate::server::AppResult;
use lexer::{err, Tok};
use sql::{Gen, Ty};

pub const MAX_FORMULA_CHARS: usize = 2000;

/// What a formula can see: the table's fields and its already-resolved lookups and rollups.
pub struct Scope<'a> {
    pub fields: &'a [FieldRow],
    pub computed: &'a HashMap<String, Computed>,
}

pub struct Compiled {
    /// Parenthesised SQLite expression.
    pub sql: String,
    pub result_type: ResultType,
    /// The text with every `{Name}` turned into `{fieldId}`.
    pub canonical: String,
}

fn result_type(t: Ty) -> ResultType {
    match t {
        Ty::Num => ResultType::Number,
        Ty::Bool => ResultType::Bool,
        Ty::Date => ResultType::Date,
        Ty::Text | Ty::Null => ResultType::Text,
    }
}

/// Field a `{…}` points at: by id, else by name (exactly, else ignoring case when unambiguous).
fn resolve(scope: &Scope, name: &str, pos: usize) -> Result<String, FormulaError> {
    if let Some(f) = scope.fields.iter().find(|f| f.dto.id == name) {
        return Ok(f.dto.id.clone());
    }
    let by = |eq: &dyn Fn(&str) -> bool| scope.fields.iter().filter(|f| eq(&f.dto.name)).map(|f| f.dto.id.clone()).collect::<Vec<_>>();
    let exact = by(&|n| n == name);
    let found = if exact.is_empty() { by(&|n| n.eq_ignore_ascii_case(name)) } else { exact };
    match found.as_slice() {
        [id] => Ok(id.clone()),
        [] => Err(err(pos, format!("There's no field called \"{name}\""))),
        _ => Err(err(pos, format!("Several fields are called \"{name}\""))),
    }
}

/// Lex, resolve field references, parse and generate. Used for the field being written and, with
/// the stored ids, for every formula it refers to.
fn inner(src: &str, g: &mut Gen) -> Result<(String, Ty), FormulaError> {
    let (toks, _) = resolved_tokens(src, g.scope)?;
    parser::parse(&toks, src.chars().count()).and_then(|n| g.gen(&n))
}

fn resolved_tokens(src: &str, scope: &Scope) -> Result<(Vec<lexer::Token>, Vec<(usize, usize, String)>), FormulaError> {
    if src.chars().count() > MAX_FORMULA_CHARS {
        return Err(err(MAX_FORMULA_CHARS, format!("A formula can be at most {MAX_FORMULA_CHARS} characters")));
    }
    let mut toks = lexer::lex(src)?;
    let mut spans = Vec::new();
    for t in &mut toks {
        if let Tok::Field(name) = &t.tok {
            let id = resolve(scope, name, t.start)?;
            spans.push((t.start, t.end, id.clone()));
            t.tok = Tok::Field(id);
        }
    }
    Ok((toks, spans))
}

/// `own_id`: the field being (re)compiled, so it can't refer to itself.
pub fn compile(src: &str, scope: &Scope, own_id: Option<&str>) -> Result<Compiled, FormulaError> {
    let (toks, spans) = resolved_tokens(src, scope)?;
    let mut g = Gen { scope, stack: own_id.map(String::from).into_iter().collect() };
    let (sql, ty) = parser::parse(&toks, src.chars().count()).and_then(|n| g.gen(&n))?;
    let chars: Vec<char> = src.chars().collect();
    let mut canonical = String::new();
    let mut at = 0;
    for (s, e, id) in spans {
        canonical.extend(&chars[at..s]);
        canonical.push_str(&format!("{{{id}}}"));
        at = e;
    }
    canonical.extend(&chars[at..]);
    Ok(Compiled { sql: format!("({sql})"), result_type: result_type(ty), canonical })
}

/// The editor's live check: type and the value for the table's first record, or the error.
pub fn check(c: &Connection, table: &str, fields: &[FieldRow], computed: &HashMap<String, Computed>, src: &str) -> AppResult<FormulaCheck> {
    match compile(src, &Scope { fields, computed }, None) {
        Err(error) => Ok(FormulaCheck { result_type: None, preview: None, error: Some(error) }),
        Ok(done) => {
            let raw = record_repo::eval_first(c, table, &done.sql)?;
            let kind = super::computed::Kind::Formula(done.result_type);
            let preview = raw.map(|v| super::computed::finish(&Computed { sql: done.sql.clone(), kind }, v));
            Ok(FormulaCheck { result_type: Some(done.result_type), preview, error: None })
        }
    }
}

#[cfg(test)]
mod tests;
