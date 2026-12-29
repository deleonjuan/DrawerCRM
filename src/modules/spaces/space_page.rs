use dioxus::prelude::*;

use super::components::{BasesList, CreateSpaceDialog, SpaceSwitcher};
use super::hooks::use_spaces;
use super::queries::visit_space;
use crate::components::button::{Button, ButtonVariant};
use crate::components::toast::use_toasts;
use crate::modules::bases::queries::{create_base, list_bases};
use crate::modules::layout::Page;
use crate::routes::Route;

/// `/space/:space_id`: the Bases screen. Keyed by space, so switching spaces reloads everything.
#[component]
pub fn SpacePage(space_id: String) -> Element {
    rsx! {
        for id in [space_id] {
            SpaceView { key: "{id}", space_id: id }
        }
    }
}

#[component]
fn SpaceView(space_id: String) -> Element {
    let nav = navigator();
    let mut spaces = use_spaces();
    let sid = space_id.clone();
    let toasts = use_toasts();
    let mut bases = use_resource(move || {
        let _ = toasts.version();
        list_bases(sid.clone())
    });
    let mut creating_space = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    // Remember this space as the one to reopen after login.
    let visit_id = space_id.clone();
    use_hook(move || {
        spawn(async move {
            let _ = visit_space(visit_id).await;
        })
    });

    let new_base_space = space_id.clone();
    rsx! {
        main { id: "content", class: "space-screen",
            Page {
                title_slot: rsx! {
                    SpaceSwitcher {
                        spaces: spaces.read().clone().and_then(Result::ok).unwrap_or_default(),
                        current: space_id.clone(),
                        on_create: move |_| creating_space.set(true),
                        on_deleted: move |_| {
                            spaces.restart();
                            nav.push(Route::Spaces {});
                        },
                    }
                },
                actions: rsx! {
                    Button {
                        variant: ButtonVariant::Ghost,
                        onclick: move |_| {
                            nav.push(Route::Trash {});
                        },
                        "Trash"
                    }
                    Button {
                        variant: ButtonVariant::Outline,
                        onclick: move |_| creating_space.set(true),
                        "New space"
                    }
                    Button {
                        variant: ButtonVariant::Primary,
                        onclick: move |_| {
                            let space_id = new_base_space.clone();
                            async move {
                                match create_base(space_id).await {
                                    Ok(_) => bases.restart(),
                                    Err(e) => error.set(Some(e.to_string())),
                                }
                            }
                        },
                        "New base"
                    }
                },
                div { class: "page-pad",
                    if let Some(e) = error() {
                        p { class: "form-error", role: "alert", "{e}" }
                    }
                    match &*bases.read() {
                        Some(Ok(items)) => rsx! { BasesList { items: items.clone(), on_deleted: move |_| bases.restart() } },
                        Some(Err(e)) => rsx! { p { class: "form-error", role: "alert", "Couldn't load bases: {e}" } },
                        None => rsx! {},
                    }
                }
            }
            if creating_space() {
                CreateSpaceDialog {
                    title: "Create a space",
                    on_close: Some(EventHandler::new(move |_| creating_space.set(false))),
                    on_created: move |space: crate::models::SpaceDto| {
                        creating_space.set(false);
                        spaces.restart();
                        nav.push(Route::SpacePage { space_id: space.id });
                    },
                }
            }
        }
    }
}
