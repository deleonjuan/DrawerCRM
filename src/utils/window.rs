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

/// Set by the trash window when it restored or deleted something; the other windows reload when
/// they next get focus (see `App`).
static TRASH_CHANGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn mark_trash_changed() {
    TRASH_CHANGED.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub fn take_trash_changed() -> bool {
    TRASH_CHANGED.swap(false, std::sync::atomic::Ordering::Relaxed)
}

/// 10 cm in CSS pixels (96 per inch).
pub const TRASH_MAX_WIDTH_PX: f64 = 10.0 / 2.54 * 96.0;

/// Opens the trash in a window of its own (not a dialog), showing only what `scope` covers.
pub fn open_trash(scope: crate::models::TrashScope) {
    #[cfg(feature = "desktop")]
    {
        use dioxus::desktop::tao::dpi::LogicalSize;
        use dioxus::desktop::{Config, WindowBuilder};
        let wb = WindowBuilder::new()
            .with_title("Trash")
            .with_inner_size(LogicalSize::new(TRASH_MAX_WIDTH_PX, 620.0))
            .with_min_inner_size(LogicalSize::new(300.0, 320.0))
            .with_max_inner_size(LogicalSize::new(TRASH_MAX_WIDTH_PX, 10_000.0));
        #[cfg(target_os = "macos")]
        let wb = {
            use dioxus::desktop::tao::platform::macos::WindowBuilderExtMacOS;
            wb.with_titlebar_transparent(true).with_fullsize_content_view(true).with_title_hidden(true)
        };
        let dom = dioxus::prelude::VirtualDom::new_with_props(
            crate::modules::trash::trash_window,
            crate::modules::trash::TrashWindowProps { scope },
        );
        // Opaque, unlike the main window: nothing shows through behind the list.
        let _ = dioxus::desktop::window().new_window(dom, Config::new().with_window(wb).with_background_color((30, 30, 30, 255)));
    }
    #[cfg(not(feature = "desktop"))]
    let _ = scope;
}
