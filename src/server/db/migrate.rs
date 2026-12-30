use rusqlite::Connection;

use crate::server::AppResult;

/// A migration is SQL, or Rust for what SQL can't do (here: the record tables are created at runtime).
enum Step {
    Sql(&'static str),
    Code(fn(&Connection) -> AppResult<()>),
}

/// Applied in order; `PRAGMA user_version` records how many have run. Only ever append.
const MIGRATIONS: &[Step] = &[
    Step::Sql(include_str!("migrations/0001_init.sql")),
    Step::Sql(include_str!("migrations/0002_view.sql")),
    Step::Sql(include_str!("migrations/0003_spaces_bases.sql")),
    Step::Sql(include_str!("migrations/0004_link_edge.sql")),
    Step::Sql(include_str!("migrations/0005_trash.sql")),
    Step::Code(trash_columns_on_record_tables),
    Step::Sql(include_str!("migrations/0006_view_group.sql")),
    Step::Sql(include_str!("migrations/0007_view_options.sql")),
    Step::Sql(include_str!("migrations/0008_record_entry.sql")),
];

/// Every record table gets the columns trash needs (new ones are created with them).
fn trash_columns_on_record_tables(c: &Connection) -> AppResult<()> {
    let tables: Vec<String> = c.prepare("SELECT db_table_name FROM table_meta")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    for t in tables {
        for col in ["__deleted_time", "__deleted_batch"] {
            let has: i64 = c.query_row("SELECT COUNT(*) FROM pragma_table_info(?1) WHERE name = ?2", [&t, col], |r| r.get(0))?;
            if has == 0 {
                c.execute_batch(&format!("ALTER TABLE {} ADD COLUMN {col} TEXT", crate::server::repos::record_repo::ident(&t)))?;
            }
        }
    }
    Ok(())
}

pub fn run(c: &mut Connection) -> AppResult<()> {
    let done: i64 = c.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for (i, step) in MIGRATIONS.iter().enumerate().skip(done as usize) {
        let tx = c.transaction()?;
        match step {
            Step::Sql(sql) => tx.execute_batch(sql)?,
            Step::Code(f) => f(&tx)?,
        }
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}
