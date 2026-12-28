//! DTOs shared by the client and the server (serde only, no server deps).
mod base;
mod field;
mod node;
mod record;
mod space;
mod table;
mod view;

pub use base::{BaseDto, BaseListItem};
pub use field::{Choice, FieldDto, FieldOptions, FieldType, FormulaCheck, FormulaError, Relationship, ResultType, RollupExpr, CHOICE_COLORS, MAX_PRECISION, MAX_RATING};
pub use node::{NodeDto, NodeKind};
pub use record::{CellValue, LinkRef, RecordDto};
pub use space::SpaceDto;
pub use table::{TableDto, TableRef};
pub use view::{Conjunction, FilterCondition, FilterGroup, FilterItem, FilterOperator, SortItem, SortOrder, ViewDto};
