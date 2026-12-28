use dioxus::prelude::*;

use crate::utils::window::drag_window;

/// Header shared by every page: the title on the left, the page's own controls on the right.
/// The empty part of the header drags the window.
#[component]
pub fn PageHeader(title: String, title_slot: Option<Element>, actions: Option<Element>) -> Element {
    rsx! {
        header { class: "page-header", onmousedown: |_| drag_window(),
            if let Some(slot) = title_slot {
                div { class: "page-header-title", onmousedown: |e| e.stop_propagation(), {slot} }
                span { class: "page-header-spacer" }
            } else {
                h1 { "{title}" }
            }
            if let Some(actions) = actions {
                // Clicks on controls (and their menus) must not start a window drag.
                div { class: "page-header-actions", onmousedown: |e| e.stop_propagation(), {actions} }
            }
        }
    }
}
