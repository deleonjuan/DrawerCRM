//! Backend: SQLite storage and the services the server functions call. Server feature only.
mod constants;
pub mod db;
mod error;
mod ids;
mod repos;
pub mod services;
mod validate;

pub use error::{AppError, AppResult};

#[cfg(test)]
mod tests;
