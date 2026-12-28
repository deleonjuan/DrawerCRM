use dioxus::prelude::*;

use super::use_current_base;
use crate::components::button::{Button, ButtonVariant};
use crate::components::page_container::PageContainer;
use crate::modules::layout::Page;
use crate::modules::sidebar::use_node_tree;

/// `/base/:base_id`: a base with no table open yet.
#[component]
pub fn BaseHome(base_id: String) -> Element {
    let _ = base_id; // loaded by the layout
    let base = use_current_base();
    let tree = use_node_tree();
    let title = match &*base.0.read() {
        Some(Ok(b)) => b.name.clone(),
        Some(Err(_)) => "Base not found".to_string(),
        None => String::new(),
    };
    let error = match &*base.0.read() {
        Some(Err(e)) => Some(e.to_string()),
        _ => None,
    };

    rsx! {
        Page { title,
            PageContainer {
                div { class: "empty-state",
                    if let Some(err) = error {
                        p { class: "empty-state-text", "{err}" }
                    } else {
                        span { class: "empty-state-icon", icons::Table2 { class: "icon-svg".to_string() } }
                        h2 { "No table open" }
                        p { class: "empty-state-text", "Pick a table in the sidebar, or create a new one." }
                        Button { variant: ButtonVariant::Primary, onclick: move |_| tree.new_table(None), "New table" }
                    }
                }
            }
        }
    }
}
