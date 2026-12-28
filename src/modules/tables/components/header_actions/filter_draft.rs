use dioxus::prelude::*;

use crate::models::FilterGroup;
use crate::modules::tables::helpers::filter_tree::to_saved;
use crate::modules::tables::hooks::TableState;

/// The filter being edited in the open menu. Every edit changes the draft; `save` ones also store
/// it on the view and reload the rows (typing a value only saves when the box loses focus).
#[derive(Clone, Copy)]
pub struct FilterDraft {
    pub draft: Signal<FilterGroup>,
    pub state: TableState,
}

impl FilterDraft {
    pub fn edit(mut self, save: bool, f: impl FnOnce(&mut FilterGroup)) {
        f(&mut self.draft.write());
        if save {
            self.state.set_filter(to_saved(&self.draft.peek()));
        }
    }
}
