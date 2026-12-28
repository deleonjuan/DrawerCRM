use dioxus::prelude::*;

use super::constants::{APP_NAME, LOGIN_LABEL};
use super::use_auth;
use crate::components::button::Button;
use crate::utils::window::drag_window;
use crate::routes::Route;

#[component]
pub fn Login() -> Element {
    let auth = use_auth();
    let nav = navigator();

    rsx! {
        div { class: "login", onmousedown: |_| drag_window(),
            div { class: "login-card", onmousedown: |e| e.stop_propagation(),
                h1 { "{APP_NAME}" }
                Button {
                    onclick: move |_| {
                        auth.login();
                        nav.replace(Route::Spaces {});
                    },
                    "{LOGIN_LABEL}"
                }
            }
        }
    }
}
