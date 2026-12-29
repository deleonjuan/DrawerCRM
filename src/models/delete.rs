use serde::{Deserialize, Serialize};

/// What can be deleted from a confirmation dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DeleteKind {
    Space,
    Base,
    Table,
    Folder,
    Field,
}

impl DeleteKind {
    pub fn label(self) -> &'static str {
        match self {
            DeleteKind::Space => "space",
            DeleteKind::Base => "base",
            DeleteKind::Table => "table",
            DeleteKind::Folder => "folder",
            DeleteKind::Field => "field",
        }
    }
}

/// What a delete would remove, for the confirmation text.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DeleteSummary {
    pub bases: usize,
    pub tables: usize,
    pub fields: usize,
    pub records: usize,
    /// Other fields (lookups, rollups…) that use a field being deleted and would stop working.
    pub dependents: usize,
}

impl DeleteSummary {
    /// "This deletes 3 tables and 120 records." (only the parts that are not zero).
    pub fn describe(&self) -> String {
        let plural = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
        let mut parts = Vec::new();
        if self.bases > 0 {
            parts.push(plural(self.bases, "base"));
        }
        if self.tables > 0 {
            parts.push(plural(self.tables, "table"));
        }
        if self.fields > 1 {
            parts.push(plural(self.fields, "field"));
        }
        if self.records > 0 {
            parts.push(plural(self.records, "record"));
        }
        let mut s = match parts.as_slice() {
            [] => String::new(),
            [one] => format!("This deletes {one}."),
            [rest @ .., last] => format!("This deletes {} and {last}.", rest.join(", ")),
        };
        if self.dependents > 0 {
            s.push_str(&format!(" {} other field(s) use it and will stop working.", self.dependents));
        }
        s
    }
}
