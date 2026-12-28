use dioxus::prelude::*;

use crate::modules::auth::use_auth;
use crate::routes::Route;

/// Layout that only renders its children when logged in; otherwise sends the user to /login.
#[component]
pub fn AuthGuard() -> Element {
    let auth = use_auth();
    let nav = navigator();
    use_effect(move || {
        if !auth.is_logged_in() {
            nav.replace(Route::Login {});
        }
    });

    if !auth.is_logged_in() {
        return rsx! {};
    }
    rsx! { Outlet::<Route> {} }
}
