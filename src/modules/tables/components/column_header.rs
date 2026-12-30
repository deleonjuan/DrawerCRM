use dioxus::prelude::*;

use super::add_field_form::AddFieldForm;
use crate::components::inline_edit::EditableText;
use crate::components::popover::Popover;
use crate::components::ui::table::TableHead;
use crate::components::item_menu::DeleteDialog;
use crate::models::{DeleteKind, FieldDto, SortItem, SortOrder, MAX_COLUMN_PX, MIN_COLUMN_PX};
use crate::modules::layout::use_drawer;
use crate::modules::tables::helpers::{field_type_glyph, field_type_label};
use crate::modules::tables::hooks::use_table_state;
use crate::modules::tables::queries::{duplicate_field, move_field, rename_field};

/// Which header is being dragged and which one it's over (shared by all headers of the grid).
#[derive(Clone, Copy)]
pub struct HeaderDrag {
    dragging: Signal<Option<String>>,
    over: Signal<Option<String>>,
}

pub fn provide_header_drag() {
    let dragging = use_signal(|| None);
    let over = use_signal(|| None);
    use_context_provider(|| HeaderDrag { dragging, over });
}

/// Column header: type glyph + name (double-click to rename), a menu (chevron or right click),
/// drag to reorder and a handle on the right edge to resize. Long names are cut with "…".
#[component]
pub fn ColumnHeader(field: FieldDto, #[props(default)] frozen: String, style: Option<String>) -> Element {
    let state = use_table_state();
    let drag = use_context::<HeaderDrag>();
    let mut menu_open = use_signal(|| false);
    let id = field.id.clone();
    let mut class = format!("tg-col{frozen}");
    if menu_open() {
        class.push_str(" tg-col-open");
    }
    if drag.over.read().as_deref() == Some(field.id.as_str()) && drag.dragging.read().as_deref() != Some(field.id.as_str()) {
        class.push_str(" tg-drop-target");
    }

    // These live here, not in the menu: the drawer keeps them after the menu has closed.
    let this = field.id.clone();
    let next_of = {
        let this = this.clone();
        move || {
            let data = state.data.peek();
            let fields = &data.as_ref()?.table.fields;
            let i = fields.iter().position(|f| f.id == this)?;
            fields.get(i + 1).map(|f| f.id.clone())
        }
    };
    let insert_left = use_callback({
        let this = this.clone();
        move |f: FieldDto| place_field(state, f, Some(this.clone()))
    });
    let insert_right = use_callback(move |f: FieldDto| place_field(state, f, next_of()));
    let edited = use_callback(move |f: FieldDto| {
        state.replace_field(f);
        state.reload();
    });

    let mut confirm_delete = use_signal(|| false);
    let duplicate = use_callback({
        let id = field.id.clone();
        move |_: ()| {
            let id = id.clone();
            state.spawn(async move {
                match duplicate_field(id, true).await {
                    Ok(_) => state.reload_all(),
                    Err(e) => state.report(e),
                }
            });
        }
    });

    let (own, drop_id) = (field.id.clone(), field.id.clone());
    rsx! {
        TableHead { class, style,
          div {
            class: "tg-col-inner",
            title: "{field.name}",
            draggable: !field.is_primary,
            oncontextmenu: move |e: Event<MouseData>| {
                e.prevent_default();
                menu_open.set(true);
            },
            ondragstart: move |e: Event<DragData>| {
                // WebKit only starts a drag when something is put on the data transfer.
                let _ = e.data_transfer().set_data("text/plain", &own);
                let mut d = drag.dragging;
                d.set(Some(own.clone()));
            },
            ondragover: {
                let id = field.id.clone();
                move |e: Event<DragData>| {
                    if drag.dragging.read().is_some() {
                        e.prevent_default();
                        let mut o = drag.over;
                        if o.read().as_deref() != Some(id.as_str()) {
                            o.set(Some(id.clone()));
                        }
                    }
                }
            },
            ondragend: move |_| {
                let (mut d, mut o) = (drag.dragging, drag.over);
                d.set(None);
                o.set(None);
            },
            ondrop: move |e: Event<DragData>| {
                e.prevent_default();
                let (mut d, mut o) = (drag.dragging, drag.over);
                let from = d.write().take();
                o.set(None);
                let Some(from) = from else { return };
                if from == drop_id {
                    return;
                }
                // Dragging right puts it after the column dropped on; dragging left, before it.
                let before = state.data.peek().as_ref().and_then(|data| {
                    let ids: Vec<&String> = data.table.fields.iter().map(|f| &f.id).collect();
                    let (i, j) = (ids.iter().position(|x| **x == from)?, ids.iter().position(|x| **x == drop_id)?);
                    Some(if i < j { ids.get(j + 1).map(|s| (*s).clone()) } else { Some(drop_id.clone()) })
                });
                let Some(before) = before else { return };
                state.spawn(async move {
                    match move_field(from, before).await {
                        Ok(f) => state.replace_field(f),
                        Err(e) => state.report(e),
                    }
                });
            },
                span { class: "tg-type", title: field_type_label(field.field_type), {field_type_glyph(field.field_type)} }
                if field.has_error {
                    span { class: "tg-warn", title: "The link or field this one depends on is missing", "⚠" }
                }
                EditableText {
                    value: field.name.clone(),
                    on_commit: move |name| {
                        let id = id.clone();
                        async move {
                            match rename_field(id, name).await {
                                Ok(f) => state.replace_field(f),
                                Err(e) => state.report(e),
                            }
                        }
                    },
                }
                Popover {
                    open: menu_open(),
                    on_close: move |_| menu_open.set(false),
                    class: "tb-menu tg-col-popover",
                    trigger: rsx! {
                        button {
                            class: "tg-col-menu",
                            aria_label: "Field menu",
                            onclick: move |_| menu_open.toggle(),
                            icons::ChevronDown { class: "icon-svg".to_string() }
                        }
                    },
                    ColumnMenu {
                        field: field.clone(),
                        on_done: move |_| menu_open.set(false),
                        edited,
                        insert_left,
                        insert_right,
                        duplicate,
                        on_delete: move |_| confirm_delete.set(true),
                    }
                }
          }
            ResizeHandle { field_id: field.id.clone() }
            if confirm_delete() {
                DeleteDialog {
                    kind: DeleteKind::Field,
                    id: field.id.clone(),
                    name: field.name.clone(),
                    on_close: move |_| confirm_delete.set(false),
                    on_deleted: move |_| {
                        confirm_delete.set(false);
                        state.reload_all();
                    },
                }
            }
        }
    }
}

/// A field just added from the menu goes before `before` (last when None).
fn place_field(state: crate::modules::tables::hooks::TableState, f: FieldDto, before: Option<String>) {
    state.push_field(f.clone());
    state.spawn(async move {
        match move_field(f.id, before).await {
            Ok(f) => state.replace_field(f),
            Err(e) => state.report(e),
        }
    });
}

/// Edit, insert left/right, sort and hide.
#[component]
fn ColumnMenu(
    field: FieldDto,
    on_done: EventHandler,
    edited: Callback<FieldDto>,
    insert_left: Callback<FieldDto>,
    insert_right: Callback<FieldDto>,
    duplicate: Callback<()>,
    on_delete: EventHandler,
) -> Element {
    let state = use_table_state();
    let drawer = use_drawer();
    let (table_id, base_id, fields) = state
        .data
        .peek()
        .as_ref()
        .map(|d| (d.table.id.clone(), d.table.base_id.clone(), d.table.fields.clone()))
        .unwrap_or_default();
    let open_form = {
        let (table_id, base_id, fields) = (table_id.clone(), base_id.clone(), fields.clone());
        move |title: &'static str, edit: Option<FieldDto>, cb: Callback<FieldDto>| {
            on_done.call(());
            drawer.open(
                title,
                None,
                rsx! { AddFieldForm { table_id: table_id.clone(), base_id: base_id.clone(), fields: fields.clone(), on_created: cb, edit } },
            );
        }
    };
    let sort = |order: SortOrder| {
        let item = SortItem { field_id: field.id.clone(), order };
        move |_| {
            on_done.call(());
            state.set_sort(vec![item.clone()]);
        }
    };
    let hide = {
        let id = field.id.clone();
        move |_| {
            on_done.call(());
            let id = id.clone();
            state.spawn(async move { state.set_hidden(vec![id], true).await });
        }
    };

    let ft = field.field_type;
    // Freezing: this column and those before it stay put when the grid scrolls sideways.
    let (pos, frozen) = state
        .data
        .peek()
        .as_ref()
        .map(|d| (d.visible_fields().iter().position(|f| f.id == field.id).unwrap_or(0), d.view.options.frozen_count as usize))
        .unwrap_or((0, 1));
    let options = state.data.peek().as_ref().map(|d| d.view.options.clone()).unwrap_or_default();
    // "Unfreeze" on the last frozen column; "Freeze up to this field" on any other that can be.
    let freeze_to = if pos + 1 == frozen {
        (frozen > 1).then_some((1u8, "Unfreeze columns"))
    } else {
        (pos < crate::models::MAX_FROZEN as usize).then_some((pos as u8 + 1, "Freeze up to this field"))
    };
    rsx! {
        ul { class: "tb-list",
            li {
                button {
                    class: "tb-option",
                    onclick: {
                        let (o, f) = (open_form.clone(), field.clone());
                        move |_| o("Edit field", Some(f.clone()), edited)
                    },
                    span { class: "tb-btn-icon", icons::Pencil { class: "icon-svg".to_string() } }
                    "Edit field"
                }
            }
            li {
                button {
                    class: "tb-option",
                    onclick: move |_| {
                        on_done.call(());
                        duplicate.call(());
                    },
                    span { class: "tb-btn-icon", icons::Copy { class: "icon-svg".to_string() } }
                    "Duplicate field"
                }
            }
            li {
                button {
                    class: "tb-option",
                    onclick: {
                        let o = open_form.clone();
                        move |_| o("Add field", None, insert_left)
                    },
                    span { class: "tb-btn-icon", icons::ArrowLeftToLine { class: "icon-svg".to_string() } }
                    "Insert left"
                }
            }
            li {
                button {
                    class: "tb-option",
                    onclick: {
                        let o = open_form.clone();
                        move |_| o("Add field", None, insert_right)
                    },
                    span { class: "tb-btn-icon", icons::ArrowRightToLine { class: "icon-svg".to_string() } }
                    "Insert right"
                }
            }
            li {
                button { class: "tb-option", onclick: sort(SortOrder::Asc),
                    span { class: "tb-btn-icon", icons::ArrowUp { class: "icon-svg".to_string() } }
                    "Sort {SortOrder::Asc.label(ft)}"
                }
            }
            li {
                button { class: "tb-option", onclick: sort(SortOrder::Desc),
                    span { class: "tb-btn-icon", icons::ArrowDown { class: "icon-svg".to_string() } }
                    "Sort {SortOrder::Desc.label(ft)}"
                }
            }
            if let Some((count, label)) = freeze_to {
                li {
                    button {
                        class: "tb-option",
                        onclick: move |_| {
                            on_done.call(());
                            state.set_options(crate::models::ViewOptions { frozen_count: count, ..options.clone() });
                        },
                        span { class: "tb-btn-icon",
                            if count == 1 {
                                icons::PinOff { class: "icon-svg".to_string() }
                            } else {
                                icons::Pin { class: "icon-svg".to_string() }
                            }
                        }
                        "{label}"
                    }
                }
            }
            if !field.is_primary {
                li {
                    button { class: "tb-option", onclick: hide,
                        span { class: "tb-btn-icon", icons::EyeOff { class: "icon-svg".to_string() } }
                        "Hide field"
                    }
                }
            }
            li {
                button {
                    class: "tb-option danger",
                    disabled: field.is_primary,
                    title: if field.is_primary { "The primary field can't be deleted" } else { "" },
                    onclick: move |_| {
                        on_done.call(());
                        on_delete.call(());
                    },
                    span { class: "tb-btn-icon", icons::Trash2 { class: "icon-svg".to_string() } }
                    "Delete field"
                }
            }
        }
    }
}

/// Drag the right edge of a header to change the column's width; saved when the mouse is released.
#[component]
fn ResizeHandle(field_id: String) -> Element {
    let state = use_table_state();
    rsx! {
        span {
            class: "tg-resize",
            draggable: "false",
            onmousedown: move |e: Event<MouseData>| {
                e.stop_propagation();
                e.prevent_default();
                let (start_x, start_w) = (e.client_coordinates().x, f64::from(state.width_of(&field_id)));
                let field_id = field_id.clone();
                // The page reports the pointer until it's released, even outside the handle.
                let mut feed = document::eval(
                    r#"const move = (e) => dioxus.send(e.clientX);
                       const up = () => { dioxus.send(-1); window.removeEventListener('mousemove', move); window.removeEventListener('mouseup', up); };
                       window.addEventListener('mousemove', move); window.addEventListener('mouseup', up);"#,
                );
                state.spawn(async move {
                    let mut width = start_w as u32;
                    while let Ok(x) = feed.recv::<f64>().await {
                        if x < 0.0 {
                            state.save_width(field_id.clone(), width);
                            break;
                        }
                        width = (start_w + x - start_x).clamp(f64::from(MIN_COLUMN_PX), f64::from(MAX_COLUMN_PX)) as u32;
                        state.set_width_local(&field_id, width);
                    }
                });
            },
            // Don't let the header's own click handlers see a resize.
            onclick: |e| e.stop_propagation(),
        }
    }
}
