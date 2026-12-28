// Copied from Rust/UI (https://github.com/rust-ui/ui, commit 18f4247), MIT License,
// Copyright (c) 2026 Max Wells. Local changes: controlled (`checked` + `on_change`), `disabled`,
// and styled with plain CSS (assets/styles/base.css, `.ui-switch`) instead of Tailwind classes,
// so it renders even when the Tailwind output is stale.
use dioxus::prelude::*;

#[component]
pub fn Switch(
    checked: bool,
    on_change: EventHandler<bool>,
    #[props(default)] disabled: bool,
    #[props(into, optional)] aria_label: Option<String>,
) -> Element {
    let state = if checked { "checked" } else { "unchecked" };

    rsx! {
        button {
            "data-name": "Switch",
            class: "ui-switch",
            r#type: "button",
            role: "switch",
            disabled,
            aria_checked: "{checked}",
            aria_label: aria_label.as_deref().unwrap_or("Toggle switch"),
            "data-state": "{state}",
            onclick: move |_| on_change.call(!checked),
            span { class: "ui-switch-thumb", "data-state": "{state}" }
        }
    }
}
