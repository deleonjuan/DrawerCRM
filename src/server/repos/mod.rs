//! Plain SQL, one file per table. No transactions or rules here; services own those.
pub mod base_repo;
pub mod entry_repo;
pub mod field_repo;
pub mod folder_repo;
pub mod link_repo;
pub mod node_repo;
pub mod record_repo;
pub mod table_repo;
pub mod trash_repo;
pub mod view_repo;
pub mod space_repo;
pub mod visit_repo;
