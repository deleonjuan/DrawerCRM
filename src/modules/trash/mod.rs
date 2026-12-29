//! The trash: its own window, with Restore and Delete forever.
pub mod queries;
mod trash_page;
mod trash_row;

pub use trash_page::{trash_window, TrashWindowProps};
