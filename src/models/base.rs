use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BaseDto {
    pub id: String,
    pub space_id: String,
    pub name: String,
}

/// A base as the Bases screen lists it. Times are "seconds ago", computed by the server so the
/// client needs no clock (there's no system time in WASM).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BaseListItem {
    pub base: BaseDto,
    pub created_ago_secs: i64,
    /// None if it was never opened.
    pub opened_ago_secs: Option<i64>,
}
