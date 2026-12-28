use dioxus::prelude::*;

use super::PageHeader;
use crate::components::icon_button::IconButton;

#[derive(Clone, PartialEq)]
struct DrawerContent {
    title: String,
    actions: Option<Element>,
    body: Element,
}

/// Handle to the right-side drawer. Any page can open it with its own title, header toolbar and body:
///
/// ```ignore
/// let drawer = use_drawer();
/// drawer.open("Details", Some(rsx! { IconButton { … } }), rsx! { DetailsBody { id } });
/// drawer.close();
/// ```
///
/// The body is a snapshot of the element; for live data pass a component that reads its own signals.
#[derive(Clone, Copy)]
pub struct DrawerCtl(Signal<Option<DrawerContent>>);

impl DrawerCtl {
    pub fn open(mut self, title: impl Into<String>, actions: Option<Element>, body: Element) {
        self.0.set(Some(DrawerContent { title: title.into(), actions, body }));
    }
    pub fn close(mut self) {
        self.0.set(None);
    }
}

pub fn provide_drawer() -> DrawerCtl {
    let signal = use_signal(|| None);
    use_context_provider(|| DrawerCtl(signal))
}

pub fn use_drawer() -> DrawerCtl {
    use_context::<DrawerCtl>()
}

/// Renders the drawer as a flex sibling of `#content`, so opening it pushes the whole main column.
#[component]
pub fn DrawerHost() -> Element {
    let ctl = use_drawer();
    let Some(DrawerContent { title, actions, body }) = ctl.0.read().clone() else {
        return rsx! {};
    };
    let actions = rsx! {
        {actions}
        IconButton {
            icon: rsx! { icons::X { class: "icon-svg".to_string() } },
            label: "Close",
            onclick: move |_| ctl.close(),
        }
    };
    rsx! {
        aside { id: "drawer",
            PageHeader { title, actions }
            div { class: "page-body drawer-body", {body} }
        }
    }
}
