use dioxus::prelude::*;

use super::components::{BasesList, CreateSpaceDialog, SpaceSwitcher};
use super::hooks::use_spaces;
use super::queries::visit_space;
use crate::components::button::{Button, ButtonVariant};
use crate::components::icon_button::IconButton;
use crate::components::item_menu::DeleteDialog;
use crate::components::popover::Popover;
use crate::components::toast::use_toasts;
use crate::models::{DeleteKind, TrashScope};
use crate::modules::auth::use_auth;
use crate::modules::bases::queries::{create_base, list_bases};
use crate::modules::layout::Page;
use crate::routes::Route;
use crate::utils::window::open_trash;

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
    let auth = use_auth();
    let mut spaces = use_spaces();
    let sid = space_id.clone();
    let toasts = use_toasts();
    let mut bases = use_resource(move || {
        let _ = toasts.version();
        list_bases(sid.clone())
    });
    let mut error = use_signal(|| None::<String>);
    let mut menu_open = use_signal(|| false);
    let mut creating_space = use_signal(|| false);
    let mut confirm_delete = use_signal(|| false);

    // Remember this space as the one to reopen after login.
    let visit_id = space_id.clone();
    use_hook(move || {
        spawn(async move {
            let _ = visit_space(visit_id).await;
        })
    });

    let name = spaces
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .and_then(|l| l.iter().find(|s| s.id == space_id).map(|s| s.name.clone()))
        .unwrap_or_default();
    // Back to the workspaces screen.
    let exit = move || {
        auth.logout();
        nav.replace(Route::Login {});
    };
    let (new_base_space, trash_space) = (space_id.clone(), space_id.clone());

    rsx! {
        main { id: "content", class: "space-screen",
            Page {
                title_slot: rsx! {
                    SpaceSwitcher {
                        spaces: spaces.read().clone().and_then(Result::ok).unwrap_or_default(),
                        current: space_id.clone(),
                        on_create: move |_| creating_space.set(true),
                    }
                },
                actions: rsx! {
                    Button {
                        variant: ButtonVariant::Primary,
                        class: "pill",
                        onclick: move |_| {
                            let space_id = new_base_space.clone();
                            async move {
                                match create_base(space_id).await {
                                    Ok(_) => bases.restart(),
                                    Err(e) => error.set(Some(e.to_string())),
                                }
                            }
                        },
                        icons::Plus { class: "pill-icon".to_string() }
                        "New base"
                    }
                    Popover {
                        open: menu_open(),
                        on_close: move |_| menu_open.set(false),
                        class: "tb-menu item-menu-panel",
                        trigger: rsx! {
                            IconButton {
                                icon: rsx! { icons::Ellipsis { class: "icon-svg".to_string() } },
                                label: "Workspace options",
                                onclick: move |_| menu_open.toggle(),
                            }
                        },
                        ul { class: "tb-list",
                            li {
                                button {
                                    class: "tb-option",
                                    onclick: move |_| {
                                        menu_open.set(false);
                                        exit();
                                    },
                                    span { class: "tb-btn-icon", icons::LogOut { class: "icon-svg".to_string() } }
                                    "Exit"
                                }
                            }
                            li {
                                button {
                                    class: "tb-option danger",
                                    onclick: move |_| {
                                        menu_open.set(false);
                                        confirm_delete.set(true);
                                    },
                                    span { class: "tb-btn-icon", icons::Trash2 { class: "icon-svg".to_string() } }
                                    "Delete workspace"
                                }
                            }
                        }
                    }
                    IconButton {
                        icon: rsx! { icons::Trash2 { class: "icon-svg".to_string() } },
                        label: "Trash",
                        onclick: move |_| open_trash(TrashScope::Space(trash_space.clone())),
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
            if confirm_delete() {
                DeleteDialog {
                    kind: DeleteKind::Space,
                    id: space_id.clone(),
                    name: name.clone(),
                    on_close: move |_| confirm_delete.set(false),
                    on_deleted: move |_| {
                        confirm_delete.set(false);
                        exit();
                    },
                }
            }
        }
    }
}
