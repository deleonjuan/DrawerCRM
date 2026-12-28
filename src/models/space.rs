use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpaceDto {
    pub id: String,
    pub name: String,
}
