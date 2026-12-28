use dioxus::prelude::*;

/// A panel that opens under its trigger. Clicking outside or pressing Escape closes it.
/// Plain Dioxus (no injected scripts), so it behaves the same on desktop and web.
#[component]
pub fn Popover(
    open: bool,
    on_close: EventHandler,
    trigger: Element,
    children: Element,
    #[props(default)] class: String,
) -> Element {
    rsx! {
        div { class: "popover-anchor",
            {trigger}
            if open {
                div { class: "popover-backdrop", onclick: move |_| on_close.call(()) }
                div {
                    class: "popover-panel {class}",
                    role: "dialog",
                    // Focusable so Escape works after clicking inside (WebKit doesn't focus
                    // clicked buttons); focused on open unless a field inside takes focus first.
                    tabindex: "-1",
                    onmounted: move |e| async move {
                        let _ = e.set_focus(true).await;
                    },
                    onkeydown: move |e| {
                        if e.key() == Key::Escape {
                            on_close.call(());
                        }
                    },
                    {children}
                }
            }
        }
    }
}
