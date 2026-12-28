use dioxus::prelude::*;

use super::components::PageHeader;
use crate::routes::Route;

/// A page with the shared header. Every page wraps its content in this:
///
/// ```ignore
/// Page { "content" }                                   // title from Route::title()
/// Page { title: "Clientes", actions: rsx! { … }, … }   // custom title + header controls
/// ```
///
/// `actions` render on the right of the header, inside the page, so they can use the page's own
/// state and context.
#[component]
pub fn Page(
    #[props(into, optional)] title: Option<String>,
    /// A component in place of the plain title (e.g. the space switcher).
    title_slot: Option<Element>,
    actions: Option<Element>,
    children: Element,
) -> Element {
    let route = use_route::<Route>();
    let title = title.unwrap_or_else(|| route.title().to_string());

    rsx! {
        PageHeader { title, title_slot, actions }
        div { class: "page-body", {children} }
    }
}
