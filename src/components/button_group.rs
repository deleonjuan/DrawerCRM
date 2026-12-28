use dioxus::prelude::*;

/// Icon buttons joined in one pill (like the toolbar groups in Apple's apps).
#[component]
pub fn ButtonGroup(#[props(into)] label: String, children: Element) -> Element {
    rsx! {
        div { class: "btn-group", role: "group", aria_label: "{label}", {children} }
    }
}
