use std::collections::HashSet;

use dioxus::core::{current_scope_id, Runtime, ScopeId};
use dioxus::prelude::*;

use crate::components::toast::use_toasts;
use crate::models::{CellValue, FieldDto, FilterGroup, GroupItem, RecordDto, SortItem, TableDto, ViewDto, ViewOptions};
use crate::modules::tables::helpers::groups::{all_group_keys, build_rows, GridRow};
use crate::modules::tables::constants::PAGE_SIZE;
use crate::utils::today::today;
use crate::utils::save_queue::{use_save_queue, SaveQueue};
use crate::modules::tables::queries::{
    get_last_view, get_table, get_view, list_records, set_column_width, set_fields_hidden, set_view_filter, set_view_group, set_view_options, set_view_sort,
};

#[derive(Clone, PartialEq)]
pub struct TableData {
    pub table: TableDto,
    pub view: ViewDto,
    /// Already filtered and sorted by the server, as the view says.
    pub records: Vec<RecordDto>,
}

impl TableData {
    /// The fields the view groups by, outermost first.
    pub fn group_fields(&self) -> Vec<FieldDto> {
        self.view.group.iter().filter_map(|g| self.table.fields.iter().find(|f| f.id == g.field_id).cloned()).collect()
    }

    /// What the grid shows: group headers and the records of groups that aren't collapsed.
    pub fn grid_rows(&self, collapsed: &HashSet<String>) -> Vec<GridRow> {
        build_rows(&self.records, &self.group_fields(), collapsed)
    }

    /// Columns the grid shows: every field the view doesn't hide (the primary is never hidden).
    pub fn visible_fields(&self) -> Vec<FieldDto> {
        self.table.fields.iter().filter(|f| f.is_primary || !self.view.is_hidden(&f.id)).cloned().collect()
    }
}

/// The open table, kept locally so edits show at once; each edit is saved through a server fn
/// and only applied here once the server accepted it.
#[derive(Clone, Copy)]
pub struct TableState {
    pub data: Signal<Option<TableData>>,
    /// The record open in the side panel (highlighted in the grid).
    pub expanded: Signal<Option<String>>,
    /// What can be undone and redone in the grid (see `use_undo`).
    pub undo: Signal<Vec<super::use_undo::Action>>,
    pub redo: Signal<Vec<super::use_undo::Action>>,
    pub error: Signal<Option<String>>,
    /// Ids of the records ticked in the grid.
    pub selected: Signal<HashSet<String>>,
    /// Header search text; not saved (like Teable's search).
    pub search: Signal<String>,
    /// Bumped per reload so only the latest reload's rows are applied (fast typing in search).
    reload_seq: Signal<u64>,
    /// Filter and sort replace the whole setting, so they're saved in order, newest wins.
    filter_saves: SaveQueue<Option<FilterGroup>>,
    sort_saves: SaveQueue<Vec<SortItem>>,
    group_saves: SaveQueue<Vec<GroupItem>>,
    options_saves: SaveQueue<ViewOptions>,
    /// Keys of the collapsed groups (not saved).
    pub collapsed: Signal<HashSet<String>>,
    /// Last column resized wins (resizes are one at a time, at mouse-up).
    width_saves: SaveQueue<(String, u32)>,
    /// The table page's scope: background work runs here, so it isn't cancelled when the
    /// component that started it (a row, a menu item) unmounts.
    owner: ScopeId,
}

/// `view_id` None opens the table on the view it was last on.
async fn load_table(table_id: String, view_id: Option<String>) -> Result<TableData, ServerFnError> {
    let table = get_table(table_id.clone()).await?;
    let view = match view_id {
        Some(v) => get_view(v).await?,
        None => get_last_view(table_id.clone()).await?,
    };
    let records = list_records(table_id, view.id.clone(), 0, PAGE_SIZE, None, today().await).await?;
    Ok(TableData { table, view, records })
}

/// Loads `table_id` as `view_id` shows it and provides the state to the grid and header. The page is
/// keyed by table and view, so another table or view gets a fresh state.
pub fn use_table(table_id: String, view_id: Option<String>) -> TableState {
    let mut data = use_signal(|| None);
    let mut error = use_signal(|| None);
    let toasts = use_toasts();
    let loaded = use_resource(move || {
        let _ = toasts.version(); // reload after an undo or a restore
        load_table(table_id.clone(), view_id.clone())
    });
    use_effect(move || match &*loaded.read() {
        Some(Ok(d)) => {
            data.set(Some(d.clone()));
            error.set(None);
        }
        Some(Err(e)) => error.set(Some(e.to_string())),
        None => {}
    });
    let selected = use_signal(HashSet::new);
    let expanded = use_signal(|| None);
    let undo = use_signal(Vec::new);
    let redo = use_signal(Vec::new);
    let search = use_signal(String::new);
    let reload_seq = use_signal(|| 0);
    let filter_saves = use_save_queue();
    let sort_saves = use_save_queue();
    let width_saves = use_save_queue();
    let group_saves = use_save_queue();
    let options_saves = use_save_queue();
    let collapsed = use_signal(HashSet::new);
    let owner = current_scope_id();
    use_context_provider(|| TableState { data, expanded, undo, redo, error, selected, search, reload_seq, filter_saves, sort_saves, group_saves, options_saves, collapsed, width_saves, owner })
}

/// Two handles are the same table's state when they share its data (lets it be a component prop).
impl PartialEq for TableState {
    fn eq(&self, other: &Self) -> bool {
        self.data == other.data
    }
}

pub fn use_table_state() -> TableState {
    use_context::<TableState>()
}

impl TableState {
    pub fn report(mut self, e: ServerFnError) {
        self.error.set(Some(e.to_string()));
    }

    pub fn clear_error(mut self) {
        self.error.set(None);
    }

    pub(super) fn view_id(&self) -> Option<String> {
        self.data.peek().as_ref().map(|d| d.view.id.clone())
    }

    pub(super) fn table_id(&self) -> Option<String> {
        self.data.peek().as_ref().map(|d| d.table.id.clone())
    }

    /// Store the saved view and, when `refetch`, reload the rows it selects.
    async fn apply_view(mut self, result: Result<ViewDto, ServerFnError>, refetch: bool) {
        let view = match result {
            Ok(v) => v,
            Err(e) => return self.report(e),
        };
        if let Some(d) = self.data.write().as_mut() {
            d.view = view;
        }
        if refetch {
            self.reload_records().await;
        }
    }

    /// Fetch the rows again for the current view and search.
    async fn reload_records(mut self) {
        let (Some(table_id), Some(view_id)) = (self.table_id(), self.view_id()) else { return };
        let seq = *self.reload_seq.peek() + 1;
        self.reload_seq.set(seq);
        let q = self.search.peek().trim().to_string();
        let result = list_records(table_id, view_id, 0, PAGE_SIZE, (!q.is_empty()).then_some(q), today().await).await;
        if *self.reload_seq.peek() != seq {
            return; // a newer reload started while this one ran
        }
        match result {
            Ok(records) => {
                if let Some(d) = self.data.write().as_mut() {
                    d.records = records;
                }
            }
            Err(e) => self.report(e),
        }
    }

    pub fn set_search(mut self, text: String) {
        if *self.search.peek() == text {
            return;
        }
        self.search.set(text);
        self.spawn(async move { self.reload_records().await });
    }

    /// Run `fut` in the table page's scope (see `owner`).
    pub fn spawn(self, fut: impl std::future::Future<Output = ()> + 'static) {
        Runtime::current().spawn(self.owner, fut);
    }

    /// Save the filter (queued: see `filter_saves`) and reload the rows.
    pub fn set_filter(self, filter: Option<FilterGroup>) {
        let Some(view_id) = self.view_id() else { return };
        self.filter_saves.save(filter, move |f| {
            let view_id = view_id.clone();
            async move { self.apply_view(set_view_filter(view_id, f).await, true).await }
        });
    }

    /// Save the grouping (queued like the sort) and reload the rows.
    pub fn set_group(self, group: Vec<GroupItem>) {
        let Some(view_id) = self.view_id() else { return };
        self.group_saves.save(group, move |g| {
            let view_id = view_id.clone();
            async move { self.apply_view(set_view_group(view_id, g).await, true).await }
        });
    }

    /// Save the row height and frozen columns (queued: the newest wins). Nothing to reload.
    pub fn set_options(self, options: ViewOptions) {
        let Some(view_id) = self.view_id() else { return };
        // Show it at once; the saved view replaces it.
        let mut data = self.data;
        if let Some(d) = data.write().as_mut() {
            d.view.options = options.clone();
        }
        self.options_saves.save(options, move |o| {
            let view_id = view_id.clone();
            async move { self.apply_view(set_view_options(view_id, o).await, false).await }
        });
    }

    pub fn toggle_collapsed(mut self, key: &str) {
        let mut c = self.collapsed.write();
        if !c.remove(key) {
            c.insert(key.to_string());
        }
    }

    /// Collapse every group, or open them all.
    pub fn collapse_all(mut self, collapse: bool) {
        let keys = self.data.peek().as_ref().map(|d| all_group_keys(&d.records, &d.group_fields())).unwrap_or_default();
        let mut c = self.collapsed.write();
        if collapse {
            c.extend(keys);
        } else {
            c.clear();
        }
    }

    /// Ids of the records on show (those in collapsed groups are not), in order: what the keyboard moves over.
    pub fn visible_record_ids(&self) -> Vec<String> {
        let data = self.data.peek();
        let Some(d) = data.as_ref() else { return vec![] };
        d.grid_rows(&self.collapsed.peek())
            .into_iter()
            .filter_map(|r| match r {
                GridRow::Record { record, .. } => Some(record.id),
                GridRow::Header { .. } => None,
            })
            .collect()
    }

    /// Save the sort (queued: see `sort_saves`) and reload the rows.
    pub fn set_sort(self, sort: Vec<SortItem>) {
        let Some(view_id) = self.view_id() else { return };
        self.sort_saves.save(sort, move |s| {
            let view_id = view_id.clone();
            async move { self.apply_view(set_view_sort(view_id, s).await, true).await }
        });
    }

    pub async fn set_hidden(self, field_ids: Vec<String>, hidden: bool) {
        let Some(view_id) = self.view_id() else { return };
        if field_ids.is_empty() {
            return;
        }
        self.apply_view(set_fields_hidden(view_id, field_ids, hidden).await, false).await;
    }

    pub fn push_field(mut self, field: FieldDto) {
        if let Some(d) = self.data.write().as_mut() {
            for r in &mut d.records {
                r.cells.insert(field.id.clone(), CellValue::Null);
            }
            d.table.fields.push(field);
        }
    }

    pub fn add_missing_fields(self, fields: Vec<FieldDto>) {
        let have: Vec<String> = self.data.peek().as_ref().map(|d| d.table.fields.iter().map(|f| f.id.clone()).collect()).unwrap_or_default();
        for f in fields.into_iter().filter(|f| !have.contains(&f.id)) {
            self.push_field(f);
        }
    }

    /// Swaps in the saved field; keeps the columns in `order` (a move changes it).
    pub fn replace_field(mut self, field: FieldDto) {
        if let Some(d) = self.data.write().as_mut() {
            if let Some(f) = d.table.fields.iter_mut().find(|f| f.id == field.id) {
                *f = field;
            }
            d.table.fields.sort_by(|a, b| a.order.total_cmp(&b.order));
        }
    }

    /// Fetch the rows again (a field's type changed, so its values did).
    pub fn reload(self) {
        self.spawn(async move { self.reload_records().await });
    }

    /// Width while dragging; nothing is saved until `save_width`.
    pub fn set_width_local(mut self, field_id: &str, width: u32) {
        if let Some(d) = self.data.write().as_mut() {
            d.view.column_meta.entry(field_id.to_string()).or_default().width = Some(width);
        }
    }

    pub fn save_width(self, field_id: String, width: u32) {
        let Some(view_id) = self.view_id() else { return };
        self.width_saves.save((field_id, width), move |(f, w)| {
            let view_id = view_id.clone();
            async move { self.apply_view(set_column_width(view_id, f, w).await, false).await }
        });
    }

    /// Current width of a column.
    pub fn width_of(&self, field_id: &str) -> u32 {
        self.data
            .peek()
            .as_ref()
            .and_then(|d| d.view.column_meta.get(field_id).and_then(|m| m.width))
            .unwrap_or(crate::modules::tables::constants::FIELD_COL_PX)
    }

    /// Fetch everything again (fields, view and rows), e.g. after deleting or duplicating a field.
    pub fn reload_all(self) {
        let (Some(table_id), view_id) = (self.table_id(), self.view_id()) else { return };
        self.spawn(async move {
            let mut data = self.data;
            match load_table(table_id, view_id).await {
                Ok(d) => data.set(Some(d)),
                Err(e) => self.report(e),
            }
        });
    }

    pub fn toggle_selected(mut self, record_id: &str) {
        let mut s = self.selected.write();
        if !s.remove(record_id) {
            s.insert(record_id.to_string());
        }
    }

    pub fn set_selection(mut self, ids: HashSet<String>) {
        self.selected.set(ids);
    }

    /// Takes deleted records out of the grid (and the selection).
    pub fn remove_records(mut self, ids: &[String]) {
        if let Some(d) = self.data.write().as_mut() {
            d.records.retain(|r| !ids.contains(&r.id));
        }
        self.selected.write().retain(|i| !ids.contains(i));
    }

    pub fn push_record(mut self, record: RecordDto) {
        if let Some(d) = self.data.write().as_mut() {
            d.records.push(record);
        }
    }

    pub fn set_cell(mut self, record_id: &str, field_id: &str, value: CellValue) {
        if let Some(d) = self.data.write().as_mut() {
            if let Some(r) = d.records.iter_mut().find(|r| r.id == record_id) {
                r.cells.insert(field_id.to_string(), value);
            }
        }
    }
}
