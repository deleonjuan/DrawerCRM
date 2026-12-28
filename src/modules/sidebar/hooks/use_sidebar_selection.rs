use dioxus::prelude::*;

/// Id of the highlighted sidebar entry. Tracked separately from the route because
/// several entries can point at the same page.
pub fn provide_sidebar_selection() -> Signal<&'static str> {
    let selected = use_signal(|| "recents");
    use_context_provider(|| selected)
}

pub fn use_sidebar_selection() -> Signal<&'static str> {
    use_context::<Signal<&'static str>>()
}
