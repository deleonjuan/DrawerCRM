use dioxus::prelude::*;

use super::button::{Button, ButtonVariant};
use super::dialog::Dialog;

/// "Are you sure?" with a destructive button. Closing (✕, Escape, Cancel, click outside) cancels.
#[component]
pub fn ConfirmDialog(
    #[props(into)] title: String,
    #[props(into)] message: String,
    #[props(into)] confirm_label: String,
    on_confirm: EventHandler,
    on_close: EventHandler,
    #[props(default)] busy: bool,
    #[props(default)] error: Option<String>,
) -> Element {
    rsx! {
        Dialog { title, on_close,
            div { class: "dialog-form",
                p { class: "dialog-text", "{message}" }
                if let Some(e) = error {
                    p { class: "form-error", role: "alert", "{e}" }
                }
                div { class: "dialog-actions",
                    Button { variant: ButtonVariant::Ghost, onclick: move |_| on_close.call(()), "Cancel" }
                    Button { variant: ButtonVariant::Destructive, disabled: busy, onclick: move |_| on_confirm.call(()), "{confirm_label}" }
                }
            }
        }
    }
}
