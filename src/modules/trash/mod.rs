//! The trash page: what was deleted, with Restore and Delete forever.
pub mod queries;
mod trash_page;
mod trash_row;

pub use trash_page::{BaseTrash, Trash};
