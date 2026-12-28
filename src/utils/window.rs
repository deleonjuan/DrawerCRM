use dioxus::prelude::*;

/// Launch the app in a transparent window so the native blur shows through.
/// On macOS the title bar is hidden so content runs under the traffic lights.
pub fn launch(app: fn() -> Element) {
    #[cfg(feature = "desktop")]
    {
        use dioxus::desktop::{Config, WindowBuilder};
        let wb = WindowBuilder::new().with_transparent(true);
        #[cfg(target_os = "macos")]
        let wb = {
            use dioxus::desktop::tao::platform::macos::WindowBuilderExtMacOS;
            wb.with_titlebar_transparent(true)
                .with_fullsize_content_view(true)
                .with_title_hidden(true)
        };
        dioxus::LaunchBuilder::desktop()
            .with_cfg(Config::new().with_window(wb).with_background_color((0, 0, 0, 0)))
            .launch(app);
    }
    #[cfg(not(feature = "desktop"))]
    dioxus::launch(app);
}

/// Start dragging the window (used by title-bar-like regions).
pub fn drag_window() {
    #[cfg(feature = "desktop")]
    dioxus::desktop::window().drag();
}
