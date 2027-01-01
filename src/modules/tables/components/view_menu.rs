//! The table's views, in the page header: the title is a dropdown to switch views or add one, and a
//! "more" menu (in the record buttons' group) holds row height and create / rename / delete view.
use dioxus::prelude::*;
use dioxus::router::Navigator;

use crate::components::button::{Button, ButtonVariant};
use crate::components::confirm_dialog::ConfirmDialog;
use crate::components::dialog::Dialog;
use crate::components::icon_button::IconButton;
use crate::components::popover::Popover;
use crate::components::submenu::{FlyoutSide, SubMenu};
use crate::models::{FieldType, RowHeight, ViewOptions, ViewSummary, ViewType};
use crate::modules::tables::hooks::use_table_state;
use super::duplicates::DuplicatesDialog;
use super::import_csv::{ImportCsvDialog, PENDING_IMPORT};
use crate::components::toast::use_toasts;
use crate::modules::tables::queries::{create_view, delete_view, export_csv, list_views, rename_view};
use crate::utils::today::today;
use crate::routes::Route;

/// The open table and view, and the table's list of views; shared by the title and the more menu.
#[derive(Clone)]
pub struct ViewsCtl {
    base_id: String,
    table_id: String,
    view_id: String,
    views: Resource<Result<Vec<ViewSummary>, ServerFnError>>,
}

pub fn provide_views(base_id: String, table_id: String, view_id: String) -> ViewsCtl {
    let t = table_id.clone();
    let views = use_resource(move || list_views(t.clone()));
    use_context_provider(|| ViewsCtl { base_id, table_id, view_id, views })
}

impl ViewsCtl {
    fn list(&self) -> Vec<ViewSummary> {
        self.views.read().as_ref().and_then(|r| r.as_ref().ok()).cloned().unwrap_or_default()
    }

    fn current(&self) -> Option<ViewSummary> {
        self.list().into_iter().find(|v| v.id == self.view_id)
    }

    fn open(&self, nav: Navigator, id: String) {
        nav.push(Route::TableViewPage { base_id: self.base_id.clone(), table_id: self.table_id.clone(), view_id: id });
    }

    /// Makes a view of that type and goes to it.
    async fn create_and_open(mut self, nav: Navigator, view_type: ViewType) -> Result<(), ServerFnError> {
        let v = create_view(self.table_id.clone(), view_type).await?;
        self.views.restart();
        self.open(nav, v.id);
        Ok(())
    }
}

fn view_icon(t: ViewType) -> Element {
    match t {
        ViewType::Grid => rsx! { icons::Table2 { class: "icon-svg".to_string() } },
        ViewType::Kanban => rsx! { icons::SquareKanban { class: "icon-svg".to_string() } },
        ViewType::Calendar => rsx! { icons::CalendarDays { class: "icon-svg".to_string() } },
    }
}

/// The kinds of view you can add: grid, Kanban and calendar.
/// (There is no form view: it is out of scope.)
#[component]
fn NewViewTypes(on_pick: EventHandler<ViewType>) -> Element {
    rsx! {
        ul { class: "tb-list",
            li {
                button { class: "tb-option", onclick: move |_| on_pick.call(ViewType::Grid),
                    span { class: "tb-btn-icon", {view_icon(ViewType::Grid)} }
                    "Grid"
                }
            }
            li {
                button { class: "tb-option", onclick: move |_| on_pick.call(ViewType::Kanban),
                    span { class: "tb-btn-icon", {view_icon(ViewType::Kanban)} }
                    "Kanban"
                }
            }
            li {
                button { class: "tb-option", onclick: move |_| on_pick.call(ViewType::Calendar),
                    span { class: "tb-btn-icon", {view_icon(ViewType::Calendar)} }
                    "Calendar"
                }
            }
        }
    }
}

/// The page title: `[view icon]` then the table name over the view name. Opens a list: "Add new view" first, then
/// the table's views (a check on the open one).
#[component]
pub fn ViewSwitcher(table_name: String) -> Element {
    let ctl = use_context::<ViewsCtl>();
    let nav = navigator();
    let mut open = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let current = ctl.current();
    let view_type = current.as_ref().map(|v| v.view_type).unwrap_or_default();
    let view_name = current.map(|v| v.name).unwrap_or_default();
    let list = ctl.list();
    let (create_ctl, open_ctl) = (ctl.clone(), ctl.clone());

    rsx! {
        Popover {
            open: open(),
            on_close: move |_| open.set(false),
            class: "tb-menu view-menu-panel",
            trigger: rsx! {
                button { class: "view-switch", r#type: "button", aria_haspopup: "menu", aria_expanded: "{open()}", onclick: move |_| open.toggle(),
                    span { class: "view-switch-icon", {view_icon(view_type)} }
                    // Two rows: the table, then the view.
                    span { class: "view-switch-name",
                        span { class: "view-switch-table", "{table_name}" }
                        if !view_name.is_empty() {
                            span { class: "view-switch-view", "{view_name}" }
                        }
                    }
                    icons::ChevronDown { class: "view-switch-chevron".to_string() }
                }
            },
            SubMenu { label: "Add new view", icon: rsx! { icons::Plus { class: "icon-svg".to_string() } },
                NewViewTypes {
                    on_pick: move |t: ViewType| {
                        open.set(false);
                        let c = create_ctl.clone();
                        spawn(async move {
                            if let Err(e) = c.create_and_open(nav, t).await {
                                error.set(Some(e.to_string()));
                            }
                        });
                    },
                }
            }
            div { class: "tb-sep" }
            ul { class: "tb-list",
                for v in list {
                    li { key: "{v.id}",
                        button {
                            class: "tb-option",
                            onclick: {
                                let (c, id) = (open_ctl.clone(), v.id.clone());
                                move |_| {
                                    open.set(false);
                                    c.open(nav, id.clone());
                                }
                            },
                            span { class: "tb-btn-icon", {view_icon(v.view_type)} }
                            span { class: "tb-option-label", "{v.name}" }
                            if v.id == ctl.view_id {
                                span { class: "tb-option-more", icons::Check { class: "icon-svg".to_string() } }
                            }
                        }
                    }
                }
            }
            if let Some(e) = error() {
                p { class: "form-error view-menu-error", role: "alert", "{e}" }
            }
        }
    }
}

/// "⋯" for the view: row height, create view (by type), rename view, delete view (when there is
/// more than one). Goes last in the record buttons' group.
#[component]
pub fn ViewMoreMenu() -> Element {
    let ctl = use_context::<ViewsCtl>();
    let state = use_table_state();
    let nav = navigator();
    let mut open = use_signal(|| false);
    let mut renaming = use_signal(|| false);
    let mut confirm_delete = use_signal(|| false);
    let mut importing = use_signal(|| false);
    let mut deduping = use_signal(|| false);
    let toasts = use_toasts();
    // The sidebar's "Import CSV…" opens the table and leaves its id here for us.
    let pending_table = ctl.table_id.clone();
    use_effect(move || {
        if PENDING_IMPORT.read().as_deref() == Some(pending_table.as_str()) {
            *PENDING_IMPORT.write() = None;
            importing.set(true);
        }
    });
    let mut error = use_signal(|| None::<String>);
    let options = state.data.read().as_ref().map(|d| d.view.options.clone()).unwrap_or_default();
    let view_type = ctl.current().map(|v| v.view_type).unwrap_or_default();
    // Fields a board can be stacked by.
    let stackable: Vec<_> = state
        .data
        .read()
        .as_ref()
        .map(|d| d.table.fields.iter().filter(|f| f.field_type == FieldType::SingleSelect).cloned().collect())
        .unwrap_or_default();
    // Fields a calendar can place records by.
    let datable: Vec<_> =
        state.data.read().as_ref().map(|d| d.table.fields.iter().filter(|f| f.field_type.is_date_like()).cloned().collect()).unwrap_or_default();
    let current = ctl.current();
    let can_delete = ctl.list().len() > 1;
    let name = current.map(|v| v.name).unwrap_or_default();
    let (create_ctl, rename_ctl, delete_ctl) = (ctl.clone(), ctl.clone(), ctl.clone());

    rsx! {
        Popover {
            open: open(),
            on_close: move |_| open.set(false),
            class: "tb-menu view-more-panel",
            trigger: rsx! {
                IconButton {
                    icon: rsx! { icons::Ellipsis { class: "icon-svg".to_string() } },
                    label: "More options",
                    onclick: move |_| open.toggle(),
                }
            },
            if view_type == ViewType::Kanban {
                h4 { class: "tb-menu-title", "Stack by" }
                ul { class: "tb-list",
                    if stackable.is_empty() {
                        li { span { class: "tb-option tb-empty", "No single select field yet" } }
                    }
                    for f in stackable.iter().cloned() {
                        li { key: "{f.id}",
                            button {
                                class: "tb-option",
                                onclick: {
                                    let (options, id) = (options.clone(), f.id.clone());
                                    move |_| {
                                        open.set(false);
                                        state.set_options(ViewOptions { stack_field_id: Some(id.clone()), ..options.clone() });
                                    }
                                },
                                span { class: "tb-btn-icon",
                                    if options.stack_field_id.as_deref() == Some(f.id.as_str()) {
                                        icons::Check { class: "icon-svg".to_string() }
                                    }
                                }
                                "{f.name}"
                            }
                        }
                    }
                }
            } else if view_type == ViewType::Calendar {
                h4 { class: "tb-menu-title", "Date field" }
                ul { class: "tb-list",
                    if datable.is_empty() {
                        li { span { class: "tb-option tb-empty", "No date field yet" } }
                    }
                    for f in datable.iter().cloned() {
                        li { key: "{f.id}",
                            button {
                                class: "tb-option",
                                onclick: {
                                    let (options, id) = (options.clone(), f.id.clone());
                                    move |_| {
                                        open.set(false);
                                        state.set_options(ViewOptions { date_field_id: Some(id.clone()), ..options.clone() });
                                    }
                                },
                                span { class: "tb-btn-icon",
                                    if options.date_field_id.as_deref() == Some(f.id.as_str()) {
                                        icons::Check { class: "icon-svg".to_string() }
                                    }
                                }
                                "{f.name}"
                            }
                        }
                    }
                }
            } else {
                h4 { class: "tb-menu-title", "Row height" }
                ul { class: "tb-list",
                    for h in RowHeight::ALL {
                        li { key: "{h.label()}",
                            button {
                                class: "tb-option",
                                onclick: {
                                    let options = options.clone();
                                    move |_| {
                                        open.set(false);
                                        state.set_options(ViewOptions { row_height: h, ..options.clone() });
                                    }
                                },
                                span { class: "tb-btn-icon",
                                    if h == options.row_height {
                                        icons::Check { class: "icon-svg".to_string() }
                                    }
                                }
                                "{h.label()}"
                            }
                        }
                    }
                }
            }
            div { class: "tb-sep" }
            SubMenu { label: "Create view", side: FlyoutSide::Left, icon: rsx! { icons::Plus { class: "icon-svg".to_string() } },
                NewViewTypes {
                    on_pick: move |t: ViewType| {
                        open.set(false);
                        let c = create_ctl.clone();
                        spawn(async move {
                            if let Err(e) = c.create_and_open(nav, t).await {
                                state.report(e);
                            }
                        });
                    },
                }
            }
            ul { class: "tb-list",
                li {
                    button {
                        class: "tb-option",
                        onclick: move |_| {
                            open.set(false);
                            importing.set(true);
                        },
                        span { class: "tb-btn-icon", icons::Upload { class: "icon-svg".to_string() } }
                        "Import CSV…"
                    }
                }
                li {
                    button {
                        class: "tb-option",
                        onclick: move |_| {
                            open.set(false);
                            let (t, v) = (ctl.table_id.clone(), ctl.view_id.clone());
                            spawn(async move {
                                match export_csv(t, v, today().await).await {
                                    Ok(path) => toasts.show(format!("Saved to {path}"), None),
                                    Err(e) => state.report(e),
                                }
                            });
                        },
                        span { class: "tb-btn-icon", icons::Download { class: "icon-svg".to_string() } }
                        "Export CSV"
                    }
                }
                li {
                    button {
                        class: "tb-option",
                        onclick: move |_| {
                            open.set(false);
                            deduping.set(true);
                        },
                        span { class: "tb-btn-icon", icons::Copy { class: "icon-svg".to_string() } }
                        "Find duplicates…"
                    }
                }
            }
            div { class: "tb-sep" }
            ul { class: "tb-list",
                li {
                    button {
                        class: "tb-option",
                        onclick: move |_| {
                            open.set(false);
                            renaming.set(true);
                        },
                        span { class: "tb-btn-icon", icons::Pencil { class: "icon-svg".to_string() } }
                        "Rename view"
                    }
                }
                li {
                    button {
                        class: "tb-option danger",
                        disabled: !can_delete,
                        title: if can_delete { "" } else { "A table needs at least one view" },
                        onclick: move |_| {
                            open.set(false);
                            error.set(None);
                            confirm_delete.set(true);
                        },
                        span { class: "tb-btn-icon", icons::Trash2 { class: "icon-svg".to_string() } }
                        "Delete view"
                    }
                }
            }
        }
        if importing() {
            ImportCsvDialog { on_close: move |_| importing.set(false) }
        }
        if deduping() {
            DuplicatesDialog { on_close: move |_| deduping.set(false) }
        }
        if renaming() {
            RenameViewDialog {
                name: name.clone(),
                on_close: move |_| renaming.set(false),
                on_save: move |new: String| {
                    let c = rename_ctl.clone();
                    spawn(async move {
                        match rename_view(c.view_id.clone(), new).await {
                            Ok(_) => {
                                let mut views = c.views;
                                views.restart();
                                renaming.set(false);
                            }
                            Err(e) => state.report(e),
                        }
                    });
                },
            }
        }
        if confirm_delete() {
            ConfirmDialog {
                title: "Delete view",
                message: format!("Delete the view “{name}”? Its filter, sort, grouping and columns are lost for good. The records are not affected."),
                confirm_label: "Delete view",
                error: error(),
                on_close: move |_| confirm_delete.set(false),
                on_confirm: move |_| {
                    let c = delete_ctl.clone();
                    spawn(async move {
                        match delete_view(c.view_id.clone()).await {
                            Ok(()) => {
                                confirm_delete.set(false);
                                // The table opens on whichever view is left.
                                nav.replace(Route::TablePage { base_id: c.base_id.clone(), table_id: c.table_id.clone() });
                            }
                            Err(e) => error.set(Some(e.to_string())),
                        }
                    });
                },
            }
        }
    }
}

#[component]
fn RenameViewDialog(name: String, on_close: EventHandler, on_save: EventHandler<String>) -> Element {
    let mut draft = use_signal(|| name.clone());
    rsx! {
        Dialog { title: "Rename view", on_close,
            form {
                class: "dialog-form",
                onsubmit: move |e| {
                    e.prevent_default();
                    let n = draft().trim().to_string();
                    if !n.is_empty() {
                        on_save.call(n);
                    }
                },
                input {
                    class: "dialog-input",
                    aria_label: "View name",
                    value: "{draft}",
                    onmounted: move |e| async move {
                        let _ = e.set_focus(true).await;
                    },
                    oninput: move |e| draft.set(e.value()),
                }
                div { class: "dialog-actions",
                    Button { variant: ButtonVariant::Ghost, r#type: "button", onclick: move |_| on_close.call(()), "Cancel" }
                    Button { r#type: "submit", disabled: draft().trim().is_empty(), "Save" }
                }
            }
        }
    }
}
