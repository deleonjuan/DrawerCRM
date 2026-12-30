use dioxus::prelude::*;

use crate::components::icon_button::IconButton;
use crate::components::popover::Popover;
use crate::models::{RowHeight, ViewOptions};
use crate::modules::tables::hooks::use_table_state;

/// "Row height": Short, Medium, Tall or Extra tall for the view, with a check on the current one.
#[component]
pub fn RowHeightMenu() -> Element {
    let state = use_table_state();
    let mut open = use_signal(|| false);
    let Some(options) = (state.data)().map(|d| d.view.options) else { return rsx! {} };

    rsx! {
        Popover {
            open: open(),
            on_close: move |_| open.set(false),
            class: "tb-menu",
            trigger: rsx! {
                IconButton {
                    icon: rsx! { icons::Rows3 { class: "icon-svg".to_string() } },
                    label: "Row height",
                    active: options.row_height != RowHeight::Short,
                    onclick: move |_| open.toggle(),
                }
            },
            h4 { class: "tb-menu-title", "Row height" }
            ul { class: "tb-list",
                for h in RowHeight::ALL {
                    li { key: "{h.label()}",
                        button {
                            class: "tb-option",
                            onclick: move |_| {
                                open.set(false);
                                state.set_options(ViewOptions { row_height: h, ..options });
                            },
                            span { class: "tb-btn-icon",
                                if h == options.row_height {
                                    icons::Check { class: "icon-svg".to_string() }
                                }
                            }
                            "{h.label()}"
                        }
                    }
                }
            }
        }
    }
}
