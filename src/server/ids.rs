use rand::distr::{Alphanumeric, SampleString};

// Teable's prefixes: a type prefix + 16 random alphanumerics.
pub const SPACE: &str = "spc";
pub const BASE: &str = "bse";
pub const NODE: &str = "bno";
pub const FOLDER: &str = "bnf";
pub const TABLE: &str = "tbl";
pub const FIELD: &str = "fld";
pub const RECORD: &str = "rec";
pub const VIEW: &str = "viw";
pub const TRASH: &str = "trs";
pub const ENTRY: &str = "ent";

pub fn new_id(prefix: &str) -> String {
    format!("{prefix}{}", Alphanumeric.sample_string(&mut rand::rng(), 16))
}
