use dioxus::prelude::*;

use super::components::CreateSpaceDialog;
use super::queries::get_last_space;
use crate::routes::Route;

/// `/` (right after login): opens the last space visited. With no spaces yet, asks for the first
/// one (the dialog can't be dismissed) and then opens it.
#[component]
pub fn Spaces() -> Element {
    let last = use_resource(get_last_space);
    let nav = navigator();

    use_effect(move || {
        if let Some(Ok(Some(space))) = &*last.read() {
            nav.replace(Route::SpacePage { space_id: space.id.clone() });
        }
    });

    rsx! {
        main { id: "content", class: "space-screen",
            match &*last.read() {
                Some(Ok(None)) => rsx! {
                    CreateSpaceDialog {
                        title: "Create your first space",
                        on_close: None,
                        on_created: move |space: crate::models::SpaceDto| {
                            nav.replace(Route::SpacePage { space_id: space.id });
                        },
                    }
                },
                Some(Err(e)) => rsx! { p { class: "empty-state-text page-pad", "Couldn't load spaces: {e}" } },
                _ => rsx! {},
            }
        }
    }
}
