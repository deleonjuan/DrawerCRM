use dioxus::prelude::*;

use super::constants::APP_NAME;
use super::use_auth;
use crate::models::{SpaceDto, TrashScope};
use crate::modules::spaces::queries::list_spaces;
use crate::modules::spaces::CreateSpaceDialog;
use crate::routes::Route;
use crate::utils::window::{drag_window, open_trash};

/// First two letters of the name, uppercase ("Clínica" -> "CL"); "?" for a name without letters.
fn initials(name: &str) -> String {
    let s: String = name.chars().filter(|c| c.is_alphanumeric()).take(2).flat_map(char::to_uppercase).collect();
    if s.is_empty() { "?".into() } else { s }
}

/// One of 8 avatar colors, the same for the same name.
fn tone(name: &str) -> usize {
    name.bytes().fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)) % 8
}

/// "Who's working?": every space as a card, like a browser's profile picker. Picking one signs in
/// and opens its Bases screen. "Add" makes a new space; the trash is at the bottom right.
#[component]
pub fn Login() -> Element {
    let auth = use_auth();
    let nav = navigator();
    let mut spaces = use_resource(list_spaces);
    let mut creating = use_signal(|| false);

    rsx! {
        div { class: "login", onmousedown: |_| drag_window(),
            header { class: "picker-head",
                h1 { "{APP_NAME}" }
                p { "Choose a space to open its bases." }
            }
            div { class: "picker-scroll", onmousedown: |e| e.stop_propagation(),
                match &*spaces.read() {
                    None => rsx! { p { class: "picker-note", "Loading spaces…" } },
                    Some(Err(e)) => rsx! {
                        p { class: "picker-note form-error", role: "alert", "Couldn't load the spaces: {e}" }
                    },
                    Some(Ok(list)) => rsx! {
                        ul { class: "picker-grid", aria_label: "Spaces",
                            for space in list.iter().cloned() {
                                SpaceCard {
                                    key: "{space.id}",
                                    space: space.clone(),
                                    on_open: move |id: String| {
                                        auth.login();
                                        nav.replace(Route::SpacePage { space_id: id });
                                    },
                                }
                            }
                            li {
                                button {
                                    class: "space-card space-card-add",
                                    r#type: "button",
                                    onclick: move |_| creating.set(true),
                                    span { class: "space-avatar space-avatar-add", icons::Plus { class: "icon-svg".to_string() } }
                                    span { class: "space-name", "New space" }
                                }
                            }
                        }
                    },
                }
            }
            footer { class: "picker-foot", onmousedown: |e| e.stop_propagation(),
                button {
                    class: "picker-trash",
                    r#type: "button",
                    title: "Trash",
                    aria_label: "Trash",
                    onclick: move |_| open_trash(TrashScope::Spaces),
                    icons::Trash2 { class: "icon-svg".to_string() }
                    "Trash"
                }
            }
            if creating() {
                CreateSpaceDialog {
                    title: "Create a space",
                    on_close: Some(EventHandler::new(move |_| creating.set(false))),
                    on_created: move |_: SpaceDto| {
                        creating.set(false);
                        spaces.restart();
                    },
                }
            }
        }
    }
}

#[component]
fn SpaceCard(space: SpaceDto, on_open: EventHandler<String>) -> Element {
    let id = space.id.clone();
    rsx! {
        li {
            button {
                class: "space-card",
                r#type: "button",
                title: "Open {space.name}",
                onclick: move |_| on_open.call(id.clone()),
                span { class: "space-avatar tone-{tone(&space.name)}", aria_hidden: "true", "{initials(&space.name)}" }
                span { class: "space-name", "{space.name}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_and_tone() {
        assert_eq!(initials("clínica sur"), "CL");
        assert_eq!(initials("  a"), "A");
        assert_eq!(initials("--"), "?");
        assert_eq!(initials("Ñandú"), "ÑA");
        assert!(tone("Space") < 8 && tone("Space") == tone("Space"));
    }
}
