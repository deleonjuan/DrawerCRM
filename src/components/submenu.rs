use dioxus::prelude::*;

/// Which side of its row a submenu opens on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlyoutSide {
    #[default]
    Right,
    /// For a menu against the right edge of the window.
    Left,
}

/// A menu row with a `›` that opens a second panel beside it, like a context menu's submenus.
/// It opens on hover or click; whatever is picked inside should close the whole menu itself.
/// Put it inside a menu panel that doesn't clip its overflow (`.view-menu-panel` and friends).
#[component]
pub fn SubMenu(
    #[props(into)] label: String,
    icon: Option<Element>,
    #[props(default)] side: FlyoutSide,
    children: Element,
) -> Element {
    let mut open = use_signal(|| false);
    rsx! {
        div {
            class: "submenu",
            onmouseenter: move |_| open.set(true),
            onmouseleave: move |_| open.set(false),
            button {
                class: "tb-option",
                r#type: "button",
                aria_haspopup: "menu",
                aria_expanded: "{open()}",
                onclick: move |_| open.toggle(),
                span { class: "tb-btn-icon", {icon} }
                span { class: "tb-option-label", "{label}" }
                span { class: "tb-option-more", icons::ChevronRight { class: "icon-svg".to_string() } }
            }
            if open() {
                div { class: if side == FlyoutSide::Left { "submenu-flyout left" } else { "submenu-flyout" }, role: "menu", {children} }
            }
        }
    }
}
