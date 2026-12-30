use serde::{Deserialize, Serialize};

/// What a timeline entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EntryKind {
    Note,
    Call,
    Meeting,
    Comment,
}

impl EntryKind {
    /// The kinds shown on the Activity tab (a comment has its own tab).
    pub const ACTIVITY: [EntryKind; 3] = [EntryKind::Note, EntryKind::Call, EntryKind::Meeting];

    pub fn as_str(self) -> &'static str {
        match self {
            EntryKind::Note => "note",
            EntryKind::Call => "call",
            EntryKind::Meeting => "meeting",
            EntryKind::Comment => "comment",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        [Self::Note, Self::Call, Self::Meeting, Self::Comment].into_iter().find(|k| k.as_str() == s)
    }

    pub fn label(self) -> &'static str {
        match self {
            EntryKind::Note => "Note",
            EntryKind::Call => "Call",
            EntryKind::Meeting => "Meeting",
            EntryKind::Comment => "Comment",
        }
    }
}

/// One line of a record's timeline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EntryDto {
    pub id: String,
    pub record_id: String,
    pub kind: EntryKind,
    pub title: Option<String>,
    pub body: String,
    /// When it happened, as the user entered it (`YYYY-MM-DDTHH:MM`).
    pub occurred_time: String,
    pub created_time: String,
    /// Changed after it was written.
    pub edited: bool,
}
