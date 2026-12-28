use dioxus::prelude::*;

use super::popover::Popover;

#[derive(Clone, PartialEq)]
pub struct DropdownItem {
    pub id: String,
    pub label: String,
}

/// A trigger showing `label` + ▾ that opens a list; the `selected` item has a check (like
/// basekit's tenant switcher). `action_label` adds a last entry such as "+ Create a space".
#[component]
pub fn Dropdown(
    #[props(into)] label: String,
    /// Accessible name of the trigger, e.g. "Switch space".
    #[props(into)]
    aria_label: String,
    items: Vec<DropdownItem>,
    selected: Option<String>,
    on_select: EventHandler<String>,
    #[props(into, optional)] action_label: Option<String>,
    on_action: Option<EventHandler>,
    #[props(default)] class: String,
) -> Element {
    let mut open = use_signal(|| false);

    rsx! {
        Popover {
            open: open(),
            on_close: move |_| open.set(false),
            class: "dropdown-menu",
            trigger: rsx! {
                button {
                    class: "dropdown-trigger {class}",
                    r#type: "button",
                    aria_label: "{aria_label}",
                    aria_haspopup: "listbox",
                    aria_expanded: "{open}",
                    onclick: move |_| open.toggle(),
                    span { class: "dropdown-label", "{label}" }
                    span { class: "dropdown-chevron", icons::ChevronDown { class: "icon-svg".to_string() } }
                }
            },
            ul { class: "dropdown-list", role: "listbox", aria_label: "{aria_label}",
                for item in items {
                    li { key: "{item.id}",
                        button {
                            class: "dropdown-item",
                            role: "option",
                            aria_selected: "{selected.as_deref() == Some(item.id.as_str())}",
                            onclick: {
                                let id = item.id.clone();
                                move |_| {
                                    open.set(false);
                                    on_select.call(id.clone());
                                }
                            },
                            span { class: "dropdown-item-label", "{item.label}" }
                            if selected.as_deref() == Some(item.id.as_str()) {
                                span { class: "dropdown-check", icons::Check { class: "icon-svg".to_string() } }
                            }
                        }
                    }
                }
            }
            if let (Some(text), Some(action)) = (action_label.clone(), on_action) {
                button {
                    class: "dropdown-action",
                    onclick: move |_| {
                        open.set(false);
                        action.call(());
                    },
                    span { class: "dropdown-check", icons::Plus { class: "icon-svg".to_string() } }
                    "{text}"
                }
            }
        }
    }
}
