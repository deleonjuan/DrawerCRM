use rusqlite::{params, Connection, OptionalExtension};

use crate::models::{NodeDto, NodeKind};
use crate::server::ids::{new_id, NODE};

pub const FOLDER: &str = "folder";
pub const TABLE: &str = "table";

pub struct NodeRow {
    pub id: String,
    pub base_id: String,
    pub resource_type: String,
}

pub fn insert(
    c: &Connection,
    base_id: &str,
    parent_id: Option<&str>,
    resource_type: &str,
    resource_id: &str,
    order: f64,
) -> rusqlite::Result<String> {
    let id = new_id(NODE);
    c.execute(
        r#"INSERT INTO base_node (id, base_id, parent_id, resource_type, resource_id, "order") VALUES (?1, ?2, ?3, ?4, ?5, ?6)"#,
        params![id, base_id, parent_id, resource_type, resource_id, order],
    )?;
    Ok(id)
}

pub fn get(c: &Connection, id: &str) -> rusqlite::Result<Option<NodeRow>> {
    c.query_row(
        "SELECT id, base_id, resource_type FROM base_node WHERE id = ?1",
        [id],
        |r| {
            Ok(NodeRow { id: r.get(0)?, base_id: r.get(1)?, resource_type: r.get(2)? })
        },
    )
    .optional()
}

/// Siblings under `parent_id` (NULL = root) in order, leaving out `except_id`.
pub fn sibling_orders(
    c: &Connection,
    base_id: &str,
    parent_id: Option<&str>,
    except_id: &str,
) -> rusqlite::Result<Vec<(String, f64)>> {
    let mut st = c.prepare(
        r#"SELECT id, "order" FROM base_node WHERE base_id = ?1 AND parent_id IS ?2 AND id != ?3 ORDER BY "order""#,
    )?;
    let rows = st.query_map(params![base_id, parent_id, except_id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect();
    rows
}

pub fn max_order(c: &Connection, base_id: &str, parent_id: Option<&str>) -> rusqlite::Result<Option<f64>> {
    c.query_row(
        r#"SELECT MAX("order") FROM base_node WHERE base_id = ?1 AND parent_id IS ?2"#,
        params![base_id, parent_id],
        |r| r.get(0),
    )
}

pub fn set_position(c: &Connection, id: &str, parent_id: Option<&str>, order: f64) -> rusqlite::Result<usize> {
    c.execute(r#"UPDATE base_node SET parent_id = ?1, "order" = ?2 WHERE id = ?3"#, params![parent_id, order, id])
}

/// Every node in the base with its display name, flat and in order. Unknown kinds are skipped.
pub fn list_named(c: &Connection, base_id: &str) -> rusqlite::Result<Vec<NodeDto>> {
    let mut st = c.prepare(
        r#"SELECT n.id, n.parent_id, n.resource_type, n.resource_id, n."order",
                  COALESCE(t.name, f.name, ''), t.plugin_id
           FROM base_node n
           LEFT JOIN table_meta t ON n.resource_type = 'table' AND t.id = n.resource_id
           LEFT JOIN base_node_folder f ON n.resource_type = 'folder' AND f.id = n.resource_id
           WHERE n.base_id = ?1
             AND (n.resource_type != 'table' OR t.deleted_time IS NULL)
             AND (n.resource_type != 'folder' OR f.deleted_time IS NULL)
           ORDER BY n."order""#,
    )?;
    let rows = st.query_map([base_id], |r| {
        let resource_type: String = r.get(2)?;
        let kind = match resource_type.as_str() {
            FOLDER => Some(NodeKind::Folder),
            TABLE => Some(NodeKind::Table { plugin_id: r.get(6)? }),
            _ => None,
        };
        Ok(kind.map(|kind| NodeDto {
            id: r.get(0).unwrap_or_default(),
            parent_id: r.get(1).unwrap_or_default(),
            kind,
            resource_id: r.get(3).unwrap_or_default(),
            name: r.get(5).unwrap_or_default(),
            order: r.get(4).unwrap_or_default(),
            children: Vec::new(),
        }))
    })?;
    rows.filter_map(|r| r.transpose()).collect()
}

/// Where a table or folder sits: `(node id, parent node id, order)`.
pub fn position_of(c: &Connection, resource_type: &str, resource_id: &str) -> rusqlite::Result<Option<(String, Option<String>, f64)>> {
    c.query_row(
        r#"SELECT id, parent_id, "order" FROM base_node WHERE resource_type = ?1 AND resource_id = ?2"#,
        params![resource_type, resource_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .optional()
}

/// The smallest order after `after` among the siblings under `parent_id`.
pub fn next_order(c: &Connection, base_id: &str, parent_id: Option<&str>, after: f64) -> rusqlite::Result<Option<f64>> {
    c.query_row(
        r#"SELECT MIN("order") FROM base_node WHERE base_id = ?1 AND parent_id IS ?2 AND "order" > ?3"#,
        params![base_id, parent_id, after],
        |r| r.get(0),
    )
}

pub fn has_children(c: &Connection, node_id: &str) -> rusqlite::Result<bool> {
    // Tables in the trash don't count: they come back to the folder when restored.
    c.query_row(
        "SELECT 1 FROM base_node n JOIN table_meta t ON n.resource_type = 'table' AND t.id = n.resource_id
         WHERE n.parent_id = ?1 AND t.deleted_time IS NULL LIMIT 1",
        [node_id],
        |_| Ok(()),
    )
    .optional()
    .map(|r| r.is_some())
}

pub fn delete_resource(c: &Connection, resource_type: &str, resource_id: &str) -> rusqlite::Result<usize> {
    c.execute("DELETE FROM base_node WHERE resource_type = ?1 AND resource_id = ?2", params![resource_type, resource_id])
}

pub fn delete_for_base(c: &Connection, base_id: &str) -> rusqlite::Result<usize> {
    c.execute("DELETE FROM base_node WHERE base_id = ?1", [base_id])
}
