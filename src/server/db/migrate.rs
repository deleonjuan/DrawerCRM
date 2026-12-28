use rusqlite::Connection;

use crate::server::AppResult;

/// Applied in order; `PRAGMA user_version` records how many have run. Only ever append.
const MIGRATIONS: &[&str] = &[
    include_str!("migrations/0001_init.sql"),
    include_str!("migrations/0002_view.sql"),
    include_str!("migrations/0003_spaces_bases.sql"),
    include_str!("migrations/0004_link_edge.sql"),
];

pub fn run(c: &mut Connection) -> AppResult<()> {
    let done: i64 = c.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(done as usize) {
        let tx = c.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}
