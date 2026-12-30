use dioxus::prelude::*;

use crate::components::button_group::ButtonGroup;
use crate::components::icon_button::IconButton;
use crate::modules::tables::hooks::use_table_state;

/// Undo and redo for cell edits, pastes and record deletes (Cmd+Z / Cmd+Shift+Z in the grid).
#[component]
pub fn UndoBar() -> Element {
    let state = use_table_state();
    rsx! {
        ButtonGroup { label: "Undo and redo",
            IconButton {
                icon: rsx! { icons::Undo2 { class: "icon-svg".to_string() } },
                label: "Undo",
                disabled: !state.can_undo(),
                onclick: move |_| state.undo_last(),
            }
            IconButton {
                icon: rsx! { icons::Redo2 { class: "icon-svg".to_string() } },
                label: "Redo",
                disabled: !state.can_redo(),
                onclick: move |_| state.redo_last(),
            }
        }
    }
}
