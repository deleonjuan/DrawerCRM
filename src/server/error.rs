use std::fmt;

use dioxus::prelude::ServerFnError;

#[derive(Debug)]
pub enum AppError {
    NotFound(&'static str),
    Invalid(String),
    Db(rusqlite::Error),
}

pub type AppResult<T> = Result<T, AppError>;

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::NotFound(what) => write!(f, "{what} not found"),
            AppError::Invalid(msg) => f.write_str(msg),
            AppError::Db(e) => write!(f, "database error: {e}"),
        }
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        AppError::Db(e)
    }
}

impl From<AppError> for ServerFnError {
    fn from(e: AppError) -> Self {
        ServerFnError::new(e)
    }
}
