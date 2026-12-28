use dioxus::prelude::*;

/// Standard padded body for a page; the header comes from `AppLayout`.
#[component]
pub fn PageContainer(children: Element) -> Element {
    rsx! { div { class: "page-container", {children} } }
}
