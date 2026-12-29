use dioxus::core::{current_scope_id, Runtime, ScopeId};
use dioxus::prelude::*;
use dioxus::router::Navigator;

use crate::components::toast::use_toasts;
use crate::models::{NodeDto, NodeKind};
use crate::modules::sidebar::queries::{create_folder, get_node_tree, move_node, rename_folder};
use crate::modules::tables::queries::{create_table, duplicate_table, rename_table};
use crate::routes::Route;

/// The node being dragged in the sidebar.
#[derive(Clone, PartialEq)]
pub struct Dragged {
    pub node_id: String,
    pub is_folder: bool,
}

/// The open base's sidebar tree, plus the actions that change it. Shared through context so the
/// sidebar and pages (e.g. a table's title) read the same data.
#[derive(Clone, Copy)]
pub struct NodeTree {
    base_id: Signal<String>,
    tree: Resource<Result<Vec<NodeDto>, ServerFnError>>,
    /// Id of the item just created (node id for folders, table id for tables), opened for rename.
    pub just_created: Signal<Option<String>>,
    pub dragging: Signal<Option<Dragged>>,
    pub error: Signal<Option<String>>,
    /// The layout's scope. Actions run here, not in the clicked component: the "New table" menu
    /// closes (unmounts) as soon as it's clicked, which used to cancel the creation halfway.
    owner: ScopeId,
    nav: Navigator,
}

/// For the base `base_id`. The base layout is keyed by base id, so another base gets a new tree.
pub fn provide_node_tree(base_id: String) -> NodeTree {
    let base_id = use_signal(|| base_id);
    let toasts = use_toasts();
    let tree = use_resource(move || {
        let _ = toasts.version(); // reload after an undo or a restore
        async move { get_node_tree(base_id()).await }
    });
    use_context_provider(|| NodeTree {
        base_id,
        tree,
        just_created: Signal::new(None),
        dragging: Signal::new(None),
        error: Signal::new(None),
        owner: current_scope_id(),
        nav: navigator(),
    })
}

pub fn use_node_tree() -> NodeTree {
    use_context::<NodeTree>()
}

fn find_table<'a>(nodes: &'a [NodeDto], table_id: &str) -> Option<&'a NodeDto> {
    nodes.iter().find_map(|n| {
        if n.resource_id == table_id {
            Some(n)
        } else {
            find_table(&n.children, table_id)
        }
    })
}

impl NodeTree {
    pub fn nodes(&self) -> Vec<NodeDto> {
        match &*self.tree.read() {
            Some(Ok(nodes)) => nodes.clone(),
            _ => Vec::new(),
        }
    }

    /// Error loading the base or the tree, or from the last action.
    pub fn error(&self) -> Option<String> {
        if let Some(Err(e)) = &*self.tree.read() {
            return Some(e.to_string());
        }
        (self.error)()
    }

    pub fn table_name(&self, table_id: &str) -> Option<String> {
        match &*self.tree.read() {
            Some(Ok(nodes)) => find_table(nodes, table_id).map(|n| n.name.clone()),
            _ => None,
        }
    }

    fn base_id(&self) -> Option<String> {
        Some(self.base_id.peek().clone())
    }

    fn done<T>(mut self, result: Result<T, ServerFnError>) -> Option<T> {
        self.tree.restart();
        match result {
            Ok(v) => {
                self.error.set(None);
                Some(v)
            }
            Err(e) => {
                self.error.set(Some(e.to_string()));
                None
            }
        }
    }

    /// Fetch the tree again (after a delete).
    pub fn reload(mut self) {
        self.tree.restart();
    }

    /// A copy of the table (with its rows) right after it.
    pub fn duplicate_table(self, table_id: String) {
        self.spawn(async move {
            self.done(duplicate_table(table_id, true).await);
        });
    }

    pub fn clear_error(mut self) {
        self.error.set(None);
    }

    fn spawn(self, fut: impl std::future::Future<Output = ()> + 'static) {
        Runtime::current().spawn(self.owner, fut);
    }

    /// Create a table (in folder node `parent`, or at the root), then open it with its name
    /// ready to edit in the sidebar.
    pub fn new_table(self, parent: Option<String>) {
        let Some(base_id) = self.base_id() else { return };
        self.spawn(async move {
            let mut tree = self;
            if let Some(table) = tree.done(create_table(base_id, parent, None).await) {
                tree.just_created.set(Some(table.id.clone()));
                tree.nav.push(Route::TablePage { base_id: table.base_id, table_id: table.id });
            }
        });
    }

    /// Create a folder at the root, with its name ready to edit.
    pub fn new_folder(self) {
        let Some(base_id) = self.base_id() else { return };
        self.spawn(async move {
            let mut tree = self;
            if let Some(node) = tree.done(create_folder(base_id, None).await) {
                tree.just_created.set(Some(node.id));
            }
        });
    }

    pub fn rename(self, node: NodeDto, name: String) {
        self.spawn(async move {
            let result = match node.kind {
                NodeKind::Folder => rename_folder(node.resource_id, name).await,
                NodeKind::Table { .. } => rename_table(node.resource_id, name).await,
            };
            self.done(result);
        });
    }

    /// Drop the dragged node under `parent` (None = root), before `before` (None = last).
    pub fn drop_on(mut self, parent: Option<String>, before: Option<String>) {
        let Some(dragged) = self.dragging.take() else { return };
        if before.as_deref() == Some(dragged.node_id.as_str()) || parent.as_deref() == Some(dragged.node_id.as_str()) {
            return;
        }
        // Folders stay at the root for now: dropped inside a folder, one goes to the end of the root.
        let (parent, before) = match (dragged.is_folder, parent) {
            (true, Some(_)) => (None, None),
            (_, parent) => (parent, before),
        };
        self.spawn(async move {
            self.done(move_node(dragged.node_id, parent, before).await);
        });
    }
}
