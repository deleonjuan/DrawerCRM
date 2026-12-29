use dioxus::core::{current_scope_id, Runtime, ScopeId};
use dioxus::prelude::*;

use crate::modules::trash::queries::restore_batch;

const SHOW_MS: u32 = 8000;

#[derive(Clone, PartialEq)]
struct Toast {
    id: u64,
    message: String,
    /// Trash batch the "Undo" button restores.
    undo: Option<String>,
}

/// One message at a time at the bottom of the window, with an optional Undo that restores a trash
/// batch. After an undo `version` changes: lists that depend on it (`use_data_version`) reload.
#[derive(Clone, Copy)]
pub struct Toasts {
    current: Signal<Option<Toast>>,
    next_id: Signal<u64>,
    version: Signal<u32>,
    owner: ScopeId,
}

pub fn provide_toasts() -> Toasts {
    let current = use_signal(|| None);
    let next_id = use_signal(|| 0);
    let version = use_signal(|| 0);
    use_context_provider(|| Toasts { current, next_id, version, owner: current_scope_id() })
}

pub fn use_toasts() -> Toasts {
    use_context::<Toasts>()
}

impl Toasts {
    /// Read it inside a resource and the resource reloads after a restore (or any `refresh`).
    pub fn version(self) -> u32 {
        self.version.cloned()
    }

    /// Shows `message` for a few seconds. With `undo`, an Undo button restores that trash batch.
    pub fn show(mut self, message: impl Into<String>, undo: Option<String>) {
        let id = *self.next_id.peek() + 1;
        self.next_id.set(id);
        self.current.set(Some(Toast { id, message: message.into(), undo }));
        Runtime::current().spawn(self.owner, async move {
            let _ = document::eval(&format!("await new Promise(r => setTimeout(r, {SHOW_MS})); dioxus.send(1);")).recv::<i32>().await;
            self.hide_if(id);
        });
    }

    fn hide_if(mut self, id: u64) {
        if self.current.peek().as_ref().is_some_and(|t| t.id == id) {
            self.current.set(None);
        }
    }

    /// Tell data lists to reload (after something changed behind their back).
    pub fn refresh(mut self) {
        let v = *self.version.peek();
        self.version.set(v + 1);
    }
}

#[component]
pub fn ToastHost() -> Element {
    let toasts = use_toasts();
    let mut current = toasts.current;
    let Some(t) = current() else { return rsx! {} };
    let undo = t.undo.clone();

    rsx! {
        div { class: "toast", role: "status",
            span { class: "toast-text", "{t.message}" }
            if let Some(batch) = undo {
                button {
                    class: "toast-undo",
                    onclick: move |_| {
                        let batch = batch.clone();
                        let id = t.id;
                        Runtime::current().spawn(toasts.owner, async move {
                            match restore_batch(batch).await {
                                Ok(()) => {
                                    toasts.refresh();
                                    toasts.hide_if(id);
                                }
                                Err(e) => toasts.show(e.to_string(), None),
                            }
                        });
                    },
                    "Undo"
                }
            }
            button { class: "toast-close", aria_label: "Dismiss", onclick: move |_| current.set(None), icons::X { class: "icon-svg".to_string() } }
        }
    }
}
