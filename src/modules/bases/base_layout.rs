use dioxus::prelude::*;

use super::queries::open_base;
use crate::models::BaseDto;
use crate::modules::layout::{provide_drawer, DrawerHost};
use crate::modules::sidebar::{provide_node_tree, provide_sidebar_selection, Sidebar};
use crate::routes::Route;

/// The open base (loaded once per base; opening it also records the visit).
#[derive(Clone, Copy)]
pub struct CurrentBase(pub Resource<Result<BaseDto, ServerFnError>>);

pub fn use_current_base() -> CurrentBase {
    use_context::<CurrentBase>()
}

impl CurrentBase {
    pub fn get(&self) -> Option<BaseDto> {
        self.0.read().as_ref().and_then(|r| r.as_ref().ok()).cloned()
    }
}

/// Layout for `/base/:base_id/…`: sidebar + main. Keyed by base id, so switching bases starts
/// fresh (tree, selection, menus), as basekit does when switching tenants.
#[component]
pub fn BaseLayout(base_id: String) -> Element {
    rsx! {
        for id in [base_id] {
            BaseShell { key: "{id}", base_id: id }
        }
    }
}

#[component]
fn BaseShell(base_id: String) -> Element {
    provide_sidebar_selection();
    provide_drawer();
    provide_node_tree(base_id.clone());
    let base = use_resource(move || open_base(base_id.clone()));
    use_context_provider(|| CurrentBase(base));

    rsx! {
        div { id: "layout",
            Sidebar {}
            main { id: "content", Outlet::<Route> {} }
            DrawerHost {}
        }
    }
}
