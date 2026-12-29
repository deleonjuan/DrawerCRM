use dioxus::prelude::*;

/// Text that turns into an input on double-click. Enter or leaving the field commits, Escape
/// cancels, and an empty or unchanged value commits nothing.
#[component]
pub fn EditableText(
    value: ReadSignal<String>,
    on_commit: EventHandler<String>,
    /// Open in edit mode (e.g. right after creating the item).
    #[props(default)]
    start_editing: bool,
    /// Set it to true from outside (a "Rename" menu item) to start editing; it is reset at once.
    #[props(default)]
    edit_request: Option<Signal<bool>>,
) -> Element {
    let mut editing = use_signal(|| start_editing);
    let mut draft = use_signal(|| value());
    use_effect(move || {
        if let Some(mut request) = edit_request {
            if request() {
                request.set(false);
                draft.set(value());
                editing.set(true);
            }
        }
    });

    let mut commit = move || {
        if !editing() {
            return;
        }
        editing.set(false);
        let next = draft().trim().to_string();
        if !next.is_empty() && next != value() {
            on_commit.call(next);
        }
    };

    if editing() {
        rsx! {
            input {
                class: "inline-edit",
                value: "{draft}",
                onmounted: move |e| async move {
                    let _ = e.set_focus(true).await;
                },
                oninput: move |e| draft.set(e.value()),
                onkeydown: move |e| match e.key() {
                    Key::Enter => commit(),
                    Key::Escape => editing.set(false),
                    _ => {}
                },
                onblur: move |_| commit(),
                onclick: |e| e.stop_propagation(),
                ondoubleclick: |e| e.stop_propagation(),
            }
        }
    } else {
        rsx! {
            span {
                class: "inline-text",
                ondoubleclick: move |e| {
                    e.stop_propagation();
                    draft.set(value());
                    editing.set(true);
                },
                "{value}"
            }
        }
    }
}
