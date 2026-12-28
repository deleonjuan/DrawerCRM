use dioxus::prelude::*;

/// Modal dialog: dimmed backdrop, centred card with a title. With `on_close` it can be dismissed
/// (✕, Escape, clicking outside); without it, it stays until the page removes it (e.g. "create
/// your first space", which can't be skipped).
#[component]
pub fn Dialog(#[props(into)] title: String, on_close: Option<EventHandler>, children: Element) -> Element {
    rsx! {
        div {
            class: "dialog-backdrop",
            onclick: move |_| {
                if let Some(close) = on_close {
                    close.call(());
                }
            },
            div {
                class: "dialog",
                role: "dialog",
                aria_modal: "true",
                aria_label: "{title}",
                onclick: |e| e.stop_propagation(),
                onkeydown: move |e| {
                    if e.key() == Key::Escape {
                        if let Some(close) = on_close {
                            close.call(());
                        }
                    }
                },
                div { class: "dialog-head",
                    h2 { "{title}" }
                    if let Some(close) = on_close {
                        button {
                            class: "dialog-close",
                            title: "Close",
                            aria_label: "Close",
                            onclick: move |_| close.call(()),
                            icons::X { class: "icon-svg".to_string() }
                        }
                    }
                }
                {children}
            }
        }
    }
}
