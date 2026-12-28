use serde::{Deserialize, Serialize};

/// What a sidebar node points at. Plugin tables are tables with `plugin_id` set; new kinds
/// (dashboards, plugin resources…) become new variants.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum NodeKind {
    Folder,
    Table { plugin_id: Option<String> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NodeDto {
    pub id: String,
    pub parent_id: Option<String>,
    pub kind: NodeKind,
    /// Folder id (`bnf…`) or table id (`tbl…`).
    pub resource_id: String,
    pub name: String,
    pub order: f64,
    pub children: Vec<NodeDto>,
}

impl NodeDto {
    pub fn is_folder(&self) -> bool {
        matches!(self.kind, NodeKind::Folder)
    }
}
