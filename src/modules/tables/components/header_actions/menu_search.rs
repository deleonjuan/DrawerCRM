use dioxus::prelude::*;

/// Search box at the top of a menu; filters its list as you type.
#[component]
pub fn MenuSearch(value: Signal<String>, placeholder: String) -> Element {
    let mut value = value;
    rsx! {
        label { class: "tb-search",
            span { class: "tb-btn-icon", icons::Search { class: "tb-svg".to_string() } }
            input {
                r#type: "search",
                placeholder: placeholder.clone(),
                aria_label: placeholder,
                value: "{value}",
                // After the panel focuses itself on open.
                onmounted: move |e| async move {
                    let _ = e.set_focus(true).await;
                },
                autofocus: true,
                oninput: move |e| value.set(e.value()),
            }
        }
    }
}
