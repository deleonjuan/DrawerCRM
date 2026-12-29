use dioxus::prelude::*;

use crate::utils::glass::apply_native_glass;
use crate::components::toast::{provide_toasts, ToastHost};
use crate::modules::auth::provide_auth;
use crate::routes::Route;

const FAVICON: Asset = asset!("/assets/favicon.ico");
const TAILWIND_CSS: Asset = asset!("/assets/tailwind.css");
const THEME_CSS: Asset = asset!("/assets/dx-components-theme.css");
const BASE_CSS: Asset = asset!("/assets/styles/base.css");
const LAYOUT_CSS: Asset = asset!("/assets/styles/layout.css");
const SIDEBAR_CSS: Asset = asset!("/assets/styles/sidebar.css");
const LOGIN_CSS: Asset = asset!("/assets/styles/login.css");
const TABLE_CSS: Asset = asset!("/assets/styles/table.css");
const VIEW_TOOLBAR_CSS: Asset = asset!("/assets/styles/view_toolbar.css");
const SPACES_CSS: Asset = asset!("/assets/styles/spaces.css");

/// The app's stylesheets and dark theme; every window (main, trash) starts with it.
#[component]
pub fn Styles() -> Element {
    // App is dark-only; the component theme keys off this attribute.
    use_hook(|| document::eval("document.documentElement.dataset.theme='dark'; document.documentElement.classList.add('dark')"));
    rsx! {
        document::Link { rel: "icon", href: FAVICON }
        // Tailwind first: its reset sits in a cascade layer, so the app's own CSS below still wins.
        for css in [TAILWIND_CSS, THEME_CSS, BASE_CSS, LAYOUT_CSS, SIDEBAR_CSS, LOGIN_CSS, TABLE_CSS, VIEW_TOOLBAR_CSS, SPACES_CSS] {
            document::Link { rel: "stylesheet", href: css }
        }
    }
}

#[component]
pub fn App() -> Element {
    use_hook(apply_native_glass);
    provide_auth();
    let toasts = provide_toasts();
    // The trash window restores things behind this window's back: reload when coming back to it.
    #[cfg(feature = "desktop")]
    {
        use dioxus::desktop::tao::event::{Event, WindowEvent};
        dioxus::desktop::use_wry_event_handler(move |event, _| {
            if let Event::WindowEvent { event: WindowEvent::Focused(true), .. } = event {
                if crate::utils::window::take_trash_changed() {
                    toasts.refresh();
                }
            }
        });
    }
    #[cfg(not(feature = "desktop"))]
    let _ = toasts;

    rsx! {
        Styles {}
        Router::<Route> {}
        ToastHost {}
    }
}
