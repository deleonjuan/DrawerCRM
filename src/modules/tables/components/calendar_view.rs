//! Calendar view (plan 26): a month of days, records placed by one date field. Dragging a record to
//! another day moves its date (keeping the time), "+" on a day adds a record on it. The month asks
//! the server for its own range, so it doesn't depend on the table's first page of rows.
use std::collections::HashMap;

use dioxus::prelude::*;

use super::record_panel::open_record;
use crate::components::popover::Popover;
use crate::models::{display, CellChange, CellValue, FieldDto, FieldOptions, FieldType, RecordDto, ViewOptions};
use crate::modules::layout::use_drawer;
use crate::modules::tables::helpers::calendar::{add_days, add_months, day_label, day_of, month_grid, month_of, move_to_day, MONTH_NAMES, WEEKDAYS};
use crate::modules::tables::hooks::{use_table_state, Action, TableState};
use crate::modules::tables::queries::{create_record_with, list_records_by_date, update_cell};
use crate::utils::today::{today, TODAY};

/// Records a day shows before "+N more".
const DAY_LIMIT: usize = 3;

/// Shared by the days: what is being dragged and where it would land.
#[derive(Clone, Copy)]
struct Cal {
    dragging: Signal<Option<RecordDto>>,
    over: Signal<Option<String>>,
    /// The day that has the keyboard (one tab stop for the whole grid).
    focus: Signal<String>,
}

/// What every day needs to draw and change its records.
#[derive(Clone, PartialEq)]
struct Ctx {
    table_id: String,
    field: FieldDto,
    primary: Option<FieldDto>,
    /// The first single select the view shows: its choice colours the chips.
    color_by: Option<FieldDto>,
    today: String,
}

impl Ctx {
    fn movable(&self) -> bool {
        self.field.field_type == FieldType::Date
    }
    fn has_time(&self) -> bool {
        matches!(self.field.options, Some(FieldOptions::Date { include_time: true, .. }))
    }
    fn overdue(&self, day: &str) -> bool {
        matches!(self.field.options, Some(FieldOptions::Date { highlight_overdue: true, .. })) && !self.today.is_empty() && day < self.today.as_str()
    }
    fn date(&self, r: &RecordDto) -> Option<String> {
        match r.cells.get(&self.field.id) {
            Some(CellValue::Date(s) | CellValue::Text(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        }
    }
    fn title(&self, r: &RecordDto) -> String {
        self.primary.as_ref().and_then(|p| r.cells.get(&p.id).and_then(|v| display(p, v))).filter(|s| !s.is_empty()).unwrap_or_else(|| "Untitled".into())
    }
    fn color(&self, r: &RecordDto) -> Option<String> {
        let f = self.color_by.as_ref()?;
        let Some(CellValue::Select(ids)) = r.cells.get(&f.id) else { return None };
        f.choices().iter().find(|c| ids.first() == Some(&c.id)).map(|c| c.color.clone())
    }
}

/// Moves a record to `day` (undoable). A record with no date gets the bare day.
async fn move_record(state: TableState, ctx: Ctx, record: RecordDto, day: String) {
    let before = record.cells.get(&ctx.field.id).cloned().unwrap_or(CellValue::Null);
    let next = match ctx.date(&record) {
        Some(old) if day_of(&old) == day => return,
        Some(old) => move_to_day(&old, &day),
        None => day,
    };
    match update_cell(ctx.table_id.clone(), record.id.clone(), ctx.field.id.clone(), CellValue::Date(next)).await {
        Ok(after) => {
            state.set_cell(&record.id, &ctx.field.id, after.clone());
            state.record(Action::Cells(vec![CellChange { record_id: record.id, field_id: ctx.field.id, before, after }]));
        }
        Err(e) => state.report(e),
    }
}

/// A new record on `day`, opened in the drawer.
async fn add_on(state: TableState, drawer: crate::modules::layout::DrawerCtl, ctx: Ctx, day: String) {
    match create_record_with(ctx.table_id.clone(), vec![(ctx.field.id.clone(), CellValue::Date(day))]).await {
        Ok(r) => {
            state.record(Action::Records { ids: vec![r.id.clone()], batch: String::new(), deleted: false });
            state.reload();
            open_record(drawer, ctx.table_id, r.id, Some(state));
        }
        Err(e) => state.report(e),
    }
}

#[component]
pub fn CalendarView() -> Element {
    let state = use_table_state();
    let dragging = use_signal(|| None);
    let over = use_signal(|| None);
    let mut focus = use_signal(String::new);
    use_context_provider(|| Cal { dragging, over, focus });
    // The month shown: today's until the user moves; not saved with the view.
    let mut month = use_signal(|| month_of(&TODAY.peek()));
    let mut show_undated = use_signal(|| false);
    use_hook(move || {
        spawn(async move {
            let t = today().await;
            month.set(month_of(&t));
            focus.set(t);
        })
    });

    let data = (state.data)();
    let field_id = data.as_ref().and_then(|d| d.view.options.date_field_id.clone());
    let days = month_grid(month());

    // Reloads when the view (filter, sort, rows), the search, the month or an undo/redo changes.
    let records = use_resource(move || {
        let key = (state.data)().map(|d| (d.table.id.clone(), d.view.id.clone()));
        let (_, _) = (state.undo.read().len(), state.redo.read().len());
        let search = (state.search)().trim().to_string();
        let field = (state.data)().and_then(|d| d.view.options.date_field_id.clone());
        let grid = month_grid(month());
        async move {
            let ((t, v), Some(f)) = (key?, field) else { return None };
            let (from, to) = (grid[0].clone(), grid[grid.len() - 1].clone());
            let q = (!search.is_empty()).then_some(search);
            let day_rows = list_records_by_date(t.clone(), v.clone(), f.clone(), Some(from), Some(to), q.clone(), today().await).await;
            let undated = list_records_by_date(t, v, f, None, None, q, today().await).await;
            Some((day_rows, undated))
        }
    });

    let Some(data) = data else {
        return rsx! { p { class: "grid-loading", "Loading…" } };
    };
    let Some(field) = field_id.and_then(|id| data.table.fields.iter().find(|f| f.id == id).cloned()) else {
        return rsx! { NoDateField {} };
    };
    let ctx = Ctx {
        table_id: data.table.id.clone(),
        primary: data.table.fields.iter().find(|f| f.is_primary).cloned(),
        color_by: data.visible_fields().into_iter().find(|f| f.field_type == FieldType::SingleSelect),
        field,
        today: TODAY(),
    };

    let (in_range, undated) = match &*records.read() {
        Some(Some((Ok(a), Ok(b)))) => (a.clone(), b.clone()),
        Some(Some((Err(e), _) | (_, Err(e)))) => {
            let msg = e.to_string();
            return rsx! { p { class: "grid-loading", role: "alert", "{msg}" } };
        }
        _ => (Vec::new(), Vec::new()),
    };
    let mut by_day: HashMap<String, Vec<RecordDto>> = HashMap::new();
    for r in in_range {
        if let Some(d) = ctx.date(&r) {
            by_day.entry(day_of(&d).to_string()).or_default().push(r);
        }
    }
    let (y, m) = month();
    let month_prefix = format!("{y:04}-{m:02}");
    let label = format!("{} {y}", MONTH_NAMES[(m - 1) as usize]);

    rsx! {
        div { class: "cal",
            div { class: "cal-bar",
                button { class: "cal-nav", r#type: "button", aria_label: "Previous month", onclick: move |_| month.set(add_months(month(), -1)),
                    icons::ChevronLeft { class: "icon-svg".to_string() }
                }
                button { class: "cal-today", r#type: "button",
                    onclick: move |_| {
                        let t = TODAY();
                        month.set(month_of(&t));
                        focus.set(t);
                    },
                    "Today"
                }
                button { class: "cal-nav", r#type: "button", aria_label: "Next month", onclick: move |_| month.set(add_months(month(), 1)),
                    icons::ChevronRight { class: "icon-svg".to_string() }
                }
                h2 { class: "cal-title", aria_live: "polite", "{label}" }
                span { class: "cal-spacer" }
                button {
                    class: if show_undated() { "cal-undated-btn active" } else { "cal-undated-btn" },
                    r#type: "button",
                    aria_pressed: show_undated(),
                    onclick: move |_| show_undated.toggle(),
                    "No date · {undated.len()}"
                }
            }
            div { class: "cal-body",
                div { class: "cal-grid", role: "grid", aria_label: "{label}",
                    div { class: "cal-week cal-head", role: "row",
                        for w in WEEKDAYS {
                            span { key: "{w}", class: "cal-weekday", role: "columnheader", "{w}" }
                        }
                    }
                    for week in days.chunks(7) {
                        div { key: "{week[0]}", class: "cal-week", role: "row",
                            for d in week {
                                CalendarDay {
                                    key: "{d}",
                                    day: d.clone(),
                                    outside: !d.starts_with(&month_prefix),
                                    records: by_day.get(d).cloned().unwrap_or_default(),
                                    ctx: ctx.clone(),
                                }
                            }
                        }
                    }
                }
                // Narrow windows: the same days as a list, only the ones with records.
                div { class: "cal-agenda",
                    for d in days.iter().filter(|d| by_day.contains_key(*d)) {
                        div { key: "{d}", class: "cal-agenda-day",
                            h3 { class: if *d == ctx.today { "cal-agenda-date is-today" } else { "cal-agenda-date" }, "{day_label(d)}" }
                            for r in by_day[d].iter().cloned() {
                                CalendarChip { key: "{r.id}", record: r, ctx: ctx.clone(), day: d.clone() }
                            }
                        }
                    }
                    if by_day.is_empty() {
                        p { class: "cal-agenda-empty", "Nothing this month." }
                    }
                }
                if show_undated() {
                    aside { class: "cal-undated", aria_label: "Records with no date",
                        h3 { "No date" }
                        if ctx.movable() {
                            p { class: "cal-hint", "Drag one onto a day to give it that date." }
                        }
                        if undated.is_empty() {
                            p { class: "cal-hint", "Every record has a date." }
                        }
                        for r in undated {
                            CalendarChip { key: "{r.id}", record: r, ctx: ctx.clone(), day: String::new() }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn CalendarDay(day: String, outside: bool, records: Vec<RecordDto>, ctx: Ctx) -> Element {
    let state = use_table_state();
    let drawer = use_drawer();
    let cal = use_context::<Cal>();
    let mut more = use_signal(|| false);
    let is_over = cal.over.read().as_deref() == Some(day.as_str()) && cal.dragging.read().is_some();
    let focused = *cal.focus.read() == day;
    let mut class = String::from("cal-day");
    if outside {
        class.push_str(" outside");
    }
    if day == ctx.today {
        class.push_str(" is-today");
    }
    if is_over {
        class.push_str(" drop-over");
    }
    let n = day[8..10].trim_start_matches('0').to_string();
    let hidden = records.len().saturating_sub(DAY_LIMIT);
    let (over_day, drop_day, key_day, add_day, focus_day) = (day.clone(), day.clone(), day.clone(), day.clone(), day.clone());
    let (drop_ctx, key_ctx, add_ctx) = (ctx.clone(), ctx.clone(), ctx.clone());
    let all = records.clone();
    let count = records.len();
    let first: Vec<RecordDto> = records.into_iter().take(DAY_LIMIT).collect();

    rsx! {
        div {
            class,
            role: "gridcell",
            "data-day": "{day}",
            tabindex: if focused { "0" } else { "-1" },
            aria_label: "{day_label(&day)}, {count} records",
            ondragover: move |e: Event<DragData>| {
                if cal.dragging.read().is_some() {
                    e.prevent_default();
                    let mut o = cal.over;
                    if o.read().as_deref() != Some(over_day.as_str()) {
                        o.set(Some(over_day.clone()));
                    }
                }
            },
            ondrop: move |e: Event<DragData>| {
                e.prevent_default();
                let (mut d, mut o) = (cal.dragging, cal.over);
                o.set(None);
                let Some(record) = d.write().take() else { return };
                let (ctx, day) = (drop_ctx.clone(), drop_day.clone());
                state.spawn(async move { move_record(state, ctx, record, day).await });
            },
            onfocus: move |_| {
                let mut f = cal.focus;
                if *f.peek() != focus_day {
                    f.set(focus_day.clone());
                }
            },
            onkeydown: move |e: Event<KeyboardData>| {
                let step = match e.key() {
                    Key::ArrowLeft => -1,
                    Key::ArrowRight => 1,
                    Key::ArrowUp => -7,
                    Key::ArrowDown => 7,
                    Key::Enter if key_ctx.movable() => {
                        let (ctx, day) = (key_ctx.clone(), key_day.clone());
                        state.spawn(async move { add_on(state, drawer, ctx, day).await });
                        return;
                    }
                    _ => return,
                };
                e.prevent_default();
                let next = add_days(&key_day, step);
                let mut f = cal.focus;
                f.set(next.clone());
                // Only days of the shown weeks exist; past them the focus stays put.
                document::eval(&format!("document.querySelector('[data-day=\"{next}\"]')?.focus()"));
            },
            div { class: "cal-day-head",
                span { class: "cal-day-num", "{n}" }
                if ctx.movable() {
                    button {
                        class: "cal-add",
                        r#type: "button",
                        tabindex: "-1",
                        aria_label: "Add a record on {day}",
                        onclick: move |_| {
                            let (ctx, day) = (add_ctx.clone(), add_day.clone());
                            state.spawn(async move { add_on(state, drawer, ctx, day).await });
                        },
                        icons::Plus { class: "icon-svg".to_string() }
                    }
                }
            }
            for r in first {
                CalendarChip { key: "{r.id}", record: r, ctx: ctx.clone(), day: day.clone() }
            }
            if hidden > 0 {
                Popover {
                    open: more(),
                    on_close: move |_| more.set(false),
                    class: "tb-menu cal-more-panel",
                    trigger: rsx! {
                        button { class: "cal-more", r#type: "button", onclick: move |_| more.toggle(), "+{hidden} more" }
                    },
                    h4 { class: "tb-menu-title", "{day_label(&day)}" }
                    div { class: "cal-more-list",
                        for r in all {
                            CalendarChip { key: "{r.id}", record: r, ctx: ctx.clone(), day: day.clone() }
                        }
                    }
                }
            }
        }
    }
}

/// One record on a day (or in the "No date" list): its title, with the time when the field has one.
#[component]
fn CalendarChip(record: RecordDto, ctx: Ctx, day: String) -> Element {
    let state = use_table_state();
    let drawer = use_drawer();
    let cal = use_context::<Cal>();
    let time = if ctx.has_time() { ctx.date(&record).and_then(|d| d.get(11..16).map(String::from)) } else { None };
    let mut class = String::from("cal-chip");
    if let Some(c) = ctx.color(&record) {
        class.push_str(&format!(" tg-chip-{c}"));
    }
    if !day.is_empty() && ctx.overdue(&day) {
        class.push_str(" overdue");
    }
    if (state.expanded)().as_deref() == Some(record.id.as_str()) {
        class.push_str(" is-expanded");
    }
    let title = ctx.title(&record);
    let (drag_rec, open_id, table_id) = (record.clone(), record.id.clone(), ctx.table_id.clone());

    rsx! {
        button {
            class,
            r#type: "button",
            draggable: if ctx.movable() { "true" } else { "false" },
            title: "{title}",
            ondragstart: move |e: Event<DragData>| {
                let _ = e.data_transfer().set_data("text/plain", &drag_rec.id);
                let mut d = cal.dragging;
                d.set(Some(drag_rec.clone()));
            },
            ondragend: move |_| {
                let (mut d, mut o) = (cal.dragging, cal.over);
                d.set(None);
                o.set(None);
            },
            onclick: move |_| open_record(drawer, table_id.clone(), open_id.clone(), Some(state)),
            if let Some(t) = time {
                span { class: "cal-chip-time", "{t}" }
            }
            span { class: "cal-chip-title", "{title}" }
        }
    }
}

/// A calendar with no date field yet: pick one, or explain how to get one.
#[component]
fn NoDateField() -> Element {
    let state = use_table_state();
    let dates: Vec<FieldDto> =
        (state.data)().map(|d| d.table.fields.iter().filter(|f| f.field_type.is_date_like()).cloned().collect()).unwrap_or_default();
    let options = (state.data)().map(|d| d.view.options.clone()).unwrap_or_default();
    rsx! {
        div { class: "kb-empty",
            h2 { "Choose the date to use" }
            if dates.is_empty() {
                p { "A calendar puts each record on the day of one of its date fields, like a task's due date. This table has no date field yet: add one with the + in the grid's header, then come back." }
            } else {
                p { "Place the records by:" }
                div { class: "kb-empty-list",
                    for f in dates {
                        button {
                            key: "{f.id}",
                            class: "pill-btn",
                            r#type: "button",
                            onclick: {
                                let options = options.clone();
                                move |_| state.set_options(ViewOptions { date_field_id: Some(f.id.clone()), ..options.clone() })
                            },
                            "{f.name}"
                        }
                    }
                }
            }
        }
    }
}
