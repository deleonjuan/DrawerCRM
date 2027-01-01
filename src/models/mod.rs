//! DTOs shared by the client and the server (serde only, no server deps).
mod base;
mod delete;
mod display;
mod entry;
mod field;
mod node;
mod record;
mod space;
mod table;
mod view;

pub use display::display;
pub use entry::{EntryDto, EntryKind};
pub use delete::{DeleteKind, DeleteSummary, TrashItem, TrashKind, TrashScope, Trashed};
pub use base::{BaseDto, BaseListItem};
pub use field::{Choice, FieldChangePreview, FieldDto, FieldOptions, FieldType, Relationship, RollupExpr, CHOICE_COLORS, choice_color, MAX_COLUMN_PX, MAX_PRECISION, MAX_RATING, MIN_COLUMN_PX};
pub use node::{NodeDto, NodeKind};
pub use record::{CellChange, CellEdit, CellValue, DuplicateGroup, LinkRef, PasteResult, RecordDetailDto, RecordDto};
pub use space::SpaceDto;
pub use table::{TableDto, TableRef};
pub use view::{Conjunction, FilterCondition, FilterGroup, FilterItem, FilterOperator, GroupItem, SortItem, MAX_FROZEN, MAX_GROUP_LEVELS, RowHeight, ViewOptions, SortOrder, ViewDto, ViewSummary, ViewType};
