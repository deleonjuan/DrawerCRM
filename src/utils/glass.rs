/// Native frosted glass: NSVisualEffectView on macOS, Mica/Acrylic on Windows 10/11.
/// No-op elsewhere.
pub fn apply_native_glass() {
    #[cfg(all(feature = "desktop", any(target_os = "macos", target_os = "windows")))]
    {
        let win = &dioxus::desktop::window().window;
        #[cfg(target_os = "macos")]
        {
            use window_vibrancy::{apply_vibrancy, NSVisualEffectMaterial};
            let _ = apply_vibrancy(win, NSVisualEffectMaterial::HudWindow, None, Some(12.0));
        }
        #[cfg(target_os = "windows")]
        {
            use window_vibrancy::{apply_acrylic, apply_mica};
            // Mica is Win11 only; acrylic works on Win10 1809+ and Win11.
            if apply_mica(win, Some(true)).is_err() {
                let _ = apply_acrylic(win, Some((18, 18, 18, 125)));
            }
        }
    }
}
