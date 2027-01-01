//! Rules and transactions. Server functions call these; tests call them directly.
pub mod base_service;
pub mod computed;
pub mod csv_service;
pub mod duplicate_service;
pub mod purge;
mod convert;
pub mod entry_service;
pub mod field_service;
pub mod link_service;
mod names;
pub mod space_service;
pub mod node_service;
mod order;
pub mod record_service;
pub mod table_service;
pub mod trash_service;
mod record_query;
pub mod view_service;

use rusqlite::Connection;

use super::repos::{base_repo, table_repo};
use super::{AppError, AppResult};

fn require_base(c: &Connection, base_id: &str) -> AppResult<()> {
    base_repo::exists(c, base_id)?.then_some(()).ok_or(AppError::NotFound("base"))
}

fn require_table(c: &Connection, table_id: &str) -> AppResult<table_repo::TableRow> {
    table_repo::get(c, table_id)?.ok_or(AppError::NotFound("table"))
}
