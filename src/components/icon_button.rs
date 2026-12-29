use dioxus::prelude::*;

/// Round icon-only button. `label` is the native tooltip and the accessible name. `badge` shows a
/// small count (e.g. filters applied); `active` tints it while its feature is on.
#[component]
pub fn IconButton(
    icon: Element,
    label: String,
    onclick: EventHandler<MouseEvent>,
    #[props(default)] active: bool,
    #[props(default)] badge: Option<usize>,
    #[props(default)] disabled: bool,
) -> Element {
    let badge = badge.filter(|n| *n > 0);
    rsx! {
        button {
            class: if active { "icon-btn active" } else { "icon-btn" },
            r#type: "button",
            disabled,
            title: "{label}",
            aria_label: "{label}",
            onclick: move |e| onclick.call(e),
            span { class: "icon-btn-svg", {icon} }
            if let Some(n) = badge {
                span { class: "icon-btn-badge", aria_hidden: "true", "{n}" }
            }
        }
    }
}
