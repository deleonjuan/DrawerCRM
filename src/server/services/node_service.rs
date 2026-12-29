use std::collections::HashMap;

use rusqlite::Connection;

use super::{order, require_base};
use crate::models::{NodeDto, NodeKind};
use crate::server::constants::DEFAULT_FOLDER_NAME;
use crate::server::repos::{folder_repo, node_repo};
use crate::server::{validate, AppError, AppResult};

/// The sidebar tree of a base, children nested and sorted.
pub fn tree(c: &Connection, base_id: &str) -> AppResult<Vec<NodeDto>> {
    require_base(c, base_id)?;
    let mut by_parent: HashMap<Option<String>, Vec<NodeDto>> = HashMap::new();
    for n in node_repo::list_named(c, base_id)? {
        by_parent.entry(n.parent_id.clone()).or_default().push(n);
    }
    fn take(by_parent: &mut HashMap<Option<String>, Vec<NodeDto>>, parent: Option<String>) -> Vec<NodeDto> {
        let mut nodes = by_parent.remove(&parent).unwrap_or_default();
        for n in &mut nodes {
            n.children = take(by_parent, Some(n.id.clone()));
        }
        nodes
    }
    Ok(take(&mut by_parent, None))
}

/// Checks `node_id` is a folder node of `base_id`.
pub(super) fn require_folder(c: &Connection, base_id: &str, node_id: &str) -> AppResult<()> {
    match node_repo::get(c, node_id)? {
        Some(n) if n.base_id == base_id && n.resource_type == node_repo::FOLDER => Ok(()),
        Some(_) => Err(AppError::Invalid("Only folders can hold tables".into())),
        None => Err(AppError::NotFound("folder")),
    }
}

/// New folder at the root. Without a name it's "New folder", "New folder 2", …
pub fn create_folder(c: &mut Connection, base_id: &str, name: Option<String>) -> AppResult<NodeDto> {
    require_base(c, base_id)?;
    let name = match name {
        Some(n) => {
            let n = validate::name(&n)?;
            if folder_repo::name_taken(c, base_id, &n, None)? {
                return Err(AppError::Invalid(format!("A folder named \"{n}\" already exists")));
            }
            n
        }
        None => {
            let mut i = 1;
            loop {
                let n = if i == 1 { DEFAULT_FOLDER_NAME.to_string() } else { format!("{DEFAULT_FOLDER_NAME} {i}") };
                if !folder_repo::name_taken(c, base_id, &n, None)? {
                    break n;
                }
                i += 1;
            }
        }
    };
    let tx = c.transaction()?;
    let folder_id = folder_repo::insert(&tx, base_id, &name)?;
    let order = order::between(node_repo::max_order(&tx, base_id, None)?, None);
    let id = node_repo::insert(&tx, base_id, None, node_repo::FOLDER, &folder_id, order)?;
    tx.commit()?;
    Ok(NodeDto { id, parent_id: None, kind: NodeKind::Folder, resource_id: folder_id, name, order, children: vec![] })
}

pub fn rename_folder(c: &Connection, folder_id: &str, name: &str) -> AppResult<()> {
    let base_id = folder_repo::base_of(c, folder_id)?.ok_or(AppError::NotFound("folder"))?;
    let name = validate::name(name)?;
    if folder_repo::name_taken(c, &base_id, &name, Some(folder_id))? {
        return Err(AppError::Invalid(format!("A folder named \"{name}\" already exists")));
    }
    folder_repo::rename(c, folder_id, &name)?;
    Ok(())
}

/// Put `node_id` under `parent_id` (None = root), just before `before_id`, or last if None.
pub fn move_node(c: &Connection, node_id: &str, parent_id: Option<&str>, before_id: Option<&str>) -> AppResult<()> {
    let node = node_repo::get(c, node_id)?.ok_or(AppError::NotFound("node"))?;
    if let Some(p) = parent_id {
        if p == node.id {
            return Err(AppError::Invalid("A folder can't contain itself".into()));
        }
        require_folder(c, &node.base_id, p)?;
        if node.resource_type == node_repo::FOLDER {
            return Err(AppError::Invalid("Folders can only be at the top level for now".into()));
        }
    }
    let siblings = node_repo::sibling_orders(c, &node.base_id, parent_id, &node.id)?;
    let (prev, next) = match before_id {
        Some(b) => {
            let i = siblings
                .iter()
                .position(|(id, _)| id == b)
                .ok_or_else(|| AppError::Invalid("Drop target isn't in that folder".into()))?;
            (i.checked_sub(1).map(|j| siblings[j].1), Some(siblings[i].1))
        }
        None => (siblings.last().map(|s| s.1), None),
    };
    node_repo::set_position(c, &node.id, parent_id, order::between(prev, next))?;
    Ok(())
}

/// An empty folder (move or delete its tables first).
pub fn delete_folder(c: &mut Connection, folder_id: &str) -> AppResult<()> {
    folder_repo::base_of(c, folder_id)?.ok_or(AppError::NotFound("folder"))?;
    let (node_id, _, _) = node_repo::position_of(c, node_repo::FOLDER, folder_id)?.ok_or(AppError::NotFound("folder"))?;
    if node_repo::has_children(c, &node_id)? {
        return Err(AppError::Invalid("Move or delete the tables in this folder first".into()));
    }
    let tx = c.transaction()?;
    node_repo::delete_resource(&tx, node_repo::FOLDER, folder_id)?;
    folder_repo::delete(&tx, folder_id)?;
    Ok(tx.commit()?)
}
