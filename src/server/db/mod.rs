pub(crate) mod migrate;

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use dioxus::prelude::ServerFnError;
use rusqlite::Connection;

use super::constants::DB_PATH_ENV;
use super::AppResult;

// ponytail: one connection behind a Mutex serialises every request; switch to an r2d2 pool if
// writes start to contend.
static DB: OnceLock<Mutex<Connection>> = OnceLock::new();

/// Open (or create) a database and migrate it. A new database has no space: the UI asks for one.
pub fn open(path: &str) -> AppResult<Connection> {
    let mut c = Connection::open(path)?;
    c.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))?;
    c.pragma_update(None, "foreign_keys", true)?;
    migrate::run(&mut c)?;
    // What has been in the trash too long goes for good.
    super::services::trash_service::purge_expired(&mut c)?;
    Ok(c)
}

fn db_path() -> String {
    if let Ok(p) = std::env::var(DB_PATH_ENV) {
        return p;
    }
    let dir = dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("dioxus_app");
    std::fs::create_dir_all(&dir).expect("create the app data folder");
    dir.join("app.db").to_string_lossy().into_owned()
}

/// Run blocking database work off the async runtime.
pub async fn run<T, F>(f: F) -> Result<T, ServerFnError>
where
    T: Send + 'static,
    F: FnOnce(&mut Connection) -> AppResult<T> + Send + 'static,
{
    tokio::task::spawn_blocking(move || {
        let db = DB.get_or_init(|| Mutex::new(open(&db_path()).expect("open the database")));
        let mut c = db.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut c)
    })
    .await
    .map_err(ServerFnError::new)?
    .map_err(Into::into)
}
