use dioxus::core::{current_scope_id, Runtime, ScopeId};
use dioxus::prelude::*;

use super::PageHeader;
use crate::components::icon_button::IconButton;

#[derive(Clone, PartialEq)]
struct DrawerContent {
    title: String,
    actions: Option<Element>,
    body: Element,
    /// The body draws its own header (it needs live buttons), so the drawer adds none.
    bare: bool,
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
pub struct DrawerCtl {
    content: Signal<Option<DrawerContent>>,
    /// True while it slides out; the content is dropped when that ends.
    closing: Signal<bool>,
    owner: ScopeId,
}

/// How long the slide takes (keep in sync with layout.css).
const SLIDE_MS: u32 = 200;

impl DrawerCtl {
    pub fn open(mut self, title: impl Into<String>, actions: Option<Element>, body: Element) {
        self.closing.set(false);
        self.content.set(Some(DrawerContent { title: title.into(), actions, body, bare: false }));
    }

    /// Opens the drawer with just `body`, which brings its own header (a `PageHeader`).
    pub fn open_bare(mut self, body: Element) {
        self.closing.set(false);
        self.content.set(Some(DrawerContent { title: String::new(), actions: None, body, bare: true }));
    }
    /// Closes at once, without the slide: for when what the drawer shows is going away.
    pub fn close_now(mut self) {
        self.closing.set(false);
        self.content.set(None);
    }

    pub fn close(mut self) {
        if self.content.peek().is_none() || *self.closing.peek() {
            return;
        }
        self.closing.set(true);
        Runtime::current().spawn(self.owner, async move {
            let _ = document::eval(&format!("await new Promise(r => setTimeout(r, {SLIDE_MS})); dioxus.send(1);")).recv::<i32>().await;
            // Still closing (not opened again in the meantime): drop it.
            if *self.closing.peek() {
                let (mut content, mut closing) = (self.content, self.closing);
                content.set(None);
                closing.set(false);
            }
        });
    }
}

pub fn provide_drawer() -> DrawerCtl {
    let content = use_signal(|| None);
    let closing = use_signal(|| false);
    use_context_provider(|| DrawerCtl { content, closing, owner: current_scope_id() })
}

pub fn use_drawer() -> DrawerCtl {
    use_context::<DrawerCtl>()
}

/// Renders the drawer as a flex sibling of `#content`, so opening it pushes the whole main column.
#[component]
pub fn DrawerHost() -> Element {
    let ctl = use_drawer();
    let Some(DrawerContent { title, actions, body, bare }) = ctl.content.read().clone() else {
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
        aside { id: "drawer", class: if (ctl.closing)() { "closing" } else { "" },
            // A fixed-width inner box, so the text doesn't reflow while the drawer's width animates.
            div { class: "drawer-inner",
                if bare {
                    {body}
                } else {
                    PageHeader { title, actions }
                    div { class: "page-body drawer-body", {body} }
                }
            }
        }
    }
}
