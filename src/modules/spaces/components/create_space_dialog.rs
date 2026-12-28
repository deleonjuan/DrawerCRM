use dioxus::prelude::*;

use crate::components::button::{Button, ButtonVariant};
use crate::components::dialog::Dialog;
use crate::models::SpaceDto;
use crate::modules::spaces::queries::create_space;

/// Name a new space. `on_close: None` makes it mandatory (no Cancel, no ✕): the first space.
#[component]
pub fn CreateSpaceDialog(
    #[props(into)] title: String,
    on_close: Option<EventHandler>,
    on_created: EventHandler<SpaceDto>,
) -> Element {
    let mut name = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    let submit = use_callback(move |_: ()| {
        let value = name().trim().to_string();
        if value.is_empty() || busy() {
            return;
        }
        busy.set(true);
        error.set(None);
        // Runs in this dialog's scope; the dialog stays until `on_created` closes it.
        spawn(async move {
            match create_space(value).await {
                Ok(space) => on_created.call(space),
                Err(e) => {
                    busy.set(false);
                    error.set(Some(e.to_string()));
                }
            }
        });
    });

    rsx! {
        Dialog { title, on_close,
            form {
                class: "dialog-form",
                onsubmit: move |e| {
                    e.prevent_default();
                    submit.call(());
                },
                label { class: "dialog-label", r#for: "space-name", "Space name" }
                input {
                    id: "space-name",
                    class: "dialog-input",
                    placeholder: "e.g. Clínica",
                    autocomplete: "off",
                    value: "{name}",
                    onmounted: move |e| async move {
                        let _ = e.set_focus(true).await;
                    },
                    oninput: move |e| name.set(e.value()),
                }
                if let Some(e) = error() {
                    p { class: "form-error", role: "alert", "{e}" }
                }
                div { class: "dialog-actions",
                    if let Some(close) = on_close {
                        Button { variant: ButtonVariant::Ghost, r#type: "button", onclick: move |_| close.call(()), "Cancel" }
                    }
                    Button {
                        variant: ButtonVariant::Primary,
                        r#type: "submit",
                        disabled: name().trim().is_empty() || busy(),
                        if busy() { "Creating…" } else { "Create" }
                    }
                }
            }
        }
    }
}
