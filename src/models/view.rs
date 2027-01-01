//! A table's view (Teable: a grid view's filter, sort and per-column settings). One default grid
//! view per table for now; calendar/kanban views later are more rows of the same thing.
use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::FieldType;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Conjunction {
    #[default]
    And,
    Or,
}

impl Conjunction {
    pub const ALL: [Conjunction; 2] = [Conjunction::And, Conjunction::Or];

    pub fn label(self) -> &'static str {
        match self {
            Conjunction::And => "all conditions",
            Conjunction::Or => "any condition",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Conjunction::And => "and",
            Conjunction::Or => "or",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == s)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FilterOperator {
    Is,
    IsNot,
    Contains,
    DoesNotContain,
    IsEmpty,
    IsNotEmpty,
    Gt,
    Gte,
    Lt,
    Lte,
    IsBefore,
    IsAfter,
    IsOnOrBefore,
    IsOnOrAfter,
    IsChecked,
    IsNotChecked,
    IsAnyOf,
    IsNoneOf,
    HasAnyOf,
    HasAllOf,
    HasNoneOf,
    // Relative to the user's today (sent with every list call).
    IsToday,
    IsBeforeToday,
    IsAfterToday,
    IsWithinDays,
    IsInLastDays,
    IsThisWeek,
    IsThisMonth,
}

impl FilterOperator {
    const ALL: &'static [FilterOperator] = &[
        FilterOperator::Is,
        FilterOperator::IsNot,
        FilterOperator::Contains,
        FilterOperator::DoesNotContain,
        FilterOperator::IsEmpty,
        FilterOperator::IsNotEmpty,
        FilterOperator::Gt,
        FilterOperator::Gte,
        FilterOperator::Lt,
        FilterOperator::Lte,
        FilterOperator::IsBefore,
        FilterOperator::IsAfter,
        FilterOperator::IsOnOrBefore,
        FilterOperator::IsOnOrAfter,
        FilterOperator::IsChecked,
        FilterOperator::IsNotChecked,
        FilterOperator::IsAnyOf,
        FilterOperator::IsNoneOf,
        FilterOperator::HasAnyOf,
        FilterOperator::HasAllOf,
        FilterOperator::HasNoneOf,
        FilterOperator::IsToday,
        FilterOperator::IsBeforeToday,
        FilterOperator::IsAfterToday,
        FilterOperator::IsWithinDays,
        FilterOperator::IsInLastDays,
        FilterOperator::IsThisWeek,
        FilterOperator::IsThisMonth,
    ];
    const TEXT: &'static [FilterOperator] = &[
        FilterOperator::Is,
        FilterOperator::IsNot,
        FilterOperator::Contains,
        FilterOperator::DoesNotContain,
        FilterOperator::IsEmpty,
        FilterOperator::IsNotEmpty,
    ];
    const NUMBER: &'static [FilterOperator] = &[
        FilterOperator::Is,
        FilterOperator::IsNot,
        FilterOperator::Gt,
        FilterOperator::Gte,
        FilterOperator::Lt,
        FilterOperator::Lte,
        FilterOperator::IsEmpty,
        FilterOperator::IsNotEmpty,
    ];
    const DATE: &'static [FilterOperator] = &[
        FilterOperator::Is,
        FilterOperator::IsBefore,
        FilterOperator::IsAfter,
        FilterOperator::IsOnOrBefore,
        FilterOperator::IsOnOrAfter,
        FilterOperator::IsToday,
        FilterOperator::IsBeforeToday,
        FilterOperator::IsAfterToday,
        FilterOperator::IsWithinDays,
        FilterOperator::IsInLastDays,
        FilterOperator::IsThisWeek,
        FilterOperator::IsThisMonth,
        FilterOperator::IsEmpty,
        FilterOperator::IsNotEmpty,
    ];
    const LINK: &'static [FilterOperator] = &[
        FilterOperator::HasAnyOf,
        FilterOperator::HasNoneOf,
        FilterOperator::Contains,
        FilterOperator::IsEmpty,
        FilterOperator::IsNotEmpty,
    ];
    const LOOKUP: &'static [FilterOperator] = &[FilterOperator::Contains, FilterOperator::IsEmpty, FilterOperator::IsNotEmpty];
    const CHECKBOX: &'static [FilterOperator] = &[FilterOperator::IsChecked, FilterOperator::IsNotChecked];
    const SINGLE_SELECT: &'static [FilterOperator] = &[
        FilterOperator::Is,
        FilterOperator::IsNot,
        FilterOperator::IsAnyOf,
        FilterOperator::IsNoneOf,
        FilterOperator::IsEmpty,
        FilterOperator::IsNotEmpty,
    ];
    const MULTI_SELECT: &'static [FilterOperator] = &[
        FilterOperator::HasAnyOf,
        FilterOperator::HasAllOf,
        FilterOperator::HasNoneOf,
        FilterOperator::IsEmpty,
        FilterOperator::IsNotEmpty,
    ];

    /// Operators a field type supports. New types add an arm with their own list.
    pub fn for_type(field_type: FieldType) -> &'static [FilterOperator] {
        match field_type {
            t if t.is_text() => Self::TEXT,
            // ponytail: a rollup is offered number operators whatever it computes; text and date rollups ignore the ones they can't read.
            t if t.is_numeric() || t == FieldType::Rollup => Self::NUMBER,
            FieldType::Lookup => Self::LOOKUP,
            t if t.is_date() => Self::DATE,
            FieldType::Checkbox => Self::CHECKBOX,
            FieldType::SingleSelect => Self::SINGLE_SELECT,
            FieldType::Link => Self::LINK,
            _ => Self::MULTI_SELECT,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            FilterOperator::Is => "is",
            FilterOperator::IsNot => "is not",
            FilterOperator::Contains => "contains",
            FilterOperator::DoesNotContain => "does not contain",
            FilterOperator::IsEmpty => "is empty",
            FilterOperator::IsNotEmpty => "is not empty",
            FilterOperator::Gt => "> greater than",
            FilterOperator::Gte => "≥ at least",
            FilterOperator::Lt => "< less than",
            FilterOperator::Lte => "≤ at most",
            FilterOperator::IsBefore => "is before",
            FilterOperator::IsAfter => "is after",
            FilterOperator::IsOnOrBefore => "is on or before",
            FilterOperator::IsOnOrAfter => "is on or after",
            FilterOperator::IsChecked => "is checked",
            FilterOperator::IsNotChecked => "is not checked",
            FilterOperator::IsAnyOf => "is any of",
            FilterOperator::IsNoneOf => "is none of",
            FilterOperator::HasAnyOf => "has any of",
            FilterOperator::HasAllOf => "has all of",
            FilterOperator::HasNoneOf => "has none of",
            FilterOperator::IsToday => "is today",
            FilterOperator::IsBeforeToday => "is overdue (before today)",
            FilterOperator::IsAfterToday => "is after today",
            FilterOperator::IsWithinDays => "is within the next … days",
            FilterOperator::IsInLastDays => "is within the last … days",
            FilterOperator::IsThisWeek => "is this week",
            FilterOperator::IsThisMonth => "is this month",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            FilterOperator::Is => "is",
            FilterOperator::IsNot => "isNot",
            FilterOperator::Contains => "contains",
            FilterOperator::DoesNotContain => "doesNotContain",
            FilterOperator::IsEmpty => "isEmpty",
            FilterOperator::IsNotEmpty => "isNotEmpty",
            FilterOperator::Gt => "gt",
            FilterOperator::Gte => "gte",
            FilterOperator::Lt => "lt",
            FilterOperator::Lte => "lte",
            FilterOperator::IsBefore => "isBefore",
            FilterOperator::IsAfter => "isAfter",
            FilterOperator::IsOnOrBefore => "isOnOrBefore",
            FilterOperator::IsOnOrAfter => "isOnOrAfter",
            FilterOperator::IsChecked => "isChecked",
            FilterOperator::IsNotChecked => "isNotChecked",
            FilterOperator::IsAnyOf => "isAnyOf",
            FilterOperator::IsNoneOf => "isNoneOf",
            FilterOperator::HasAnyOf => "hasAnyOf",
            FilterOperator::HasAllOf => "hasAllOf",
            FilterOperator::HasNoneOf => "hasNoneOf",
            FilterOperator::IsToday => "isToday",
            FilterOperator::IsBeforeToday => "isBeforeToday",
            FilterOperator::IsAfterToday => "isAfterToday",
            FilterOperator::IsWithinDays => "isWithinDays",
            FilterOperator::IsInLastDays => "isInLastDays",
            FilterOperator::IsThisWeek => "isThisWeek",
            FilterOperator::IsThisMonth => "isThisMonth",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|o| o.as_str() == s)
    }

    pub fn needs_value(self) -> bool {
        !matches!(
            self,
            FilterOperator::IsEmpty
                | FilterOperator::IsNotEmpty
                | FilterOperator::IsChecked
                | FilterOperator::IsNotChecked
                | FilterOperator::IsToday
                | FilterOperator::IsBeforeToday
                | FilterOperator::IsAfterToday
                | FilterOperator::IsThisWeek
                | FilterOperator::IsThisMonth
        )
    }

    /// The value is a number of days.
    pub fn takes_days(self) -> bool {
        matches!(self, FilterOperator::IsWithinDays | FilterOperator::IsInLastDays)
    }

    /// Value is a comma-separated list of choice ids.
    pub fn takes_many(self) -> bool {
        matches!(
            self,
            FilterOperator::IsAnyOf
                | FilterOperator::IsNoneOf
                | FilterOperator::HasAnyOf
                | FilterOperator::HasAllOf
                | FilterOperator::HasNoneOf
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FilterCondition {
    pub field_id: String,
    pub operator: FilterOperator,
    pub value: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FilterItem {
    Condition(FilterCondition),
    Group(FilterGroup),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FilterGroup {
    pub conjunction: Conjunction,
    pub items: Vec<FilterItem>,
}

impl FilterGroup {
    /// Conditions in this group and every nested one.
    pub fn condition_count(&self) -> usize {
        self.items
            .iter()
            .map(|i| match i {
                FilterItem::Condition(_) => 1,
                FilterItem::Group(g) => g.condition_count(),
            })
            .sum()
    }

    /// Conditions that actually filter: ones still missing their value are ignored, as the
    /// server ignores them.
    pub fn applied_condition_count(&self) -> usize {
        self.items
            .iter()
            .map(|i| match i {
                FilterItem::Condition(c) => {
                    usize::from(!c.operator.needs_value() || c.value.as_deref().is_some_and(|v| !v.is_empty()))
                }
                FilterItem::Group(g) => g.applied_condition_count(),
            })
            .sum()
    }

    /// 1 for a flat group, 2 when it holds a group, …
    pub fn depth(&self) -> usize {
        1 + self
            .items
            .iter()
            .map(|i| match i {
                FilterItem::Group(g) => g.depth(),
                FilterItem::Condition(_) => 0,
            })
            .max()
            .unwrap_or(0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SortOrder {
    Asc,
    Desc,
}

impl SortOrder {
    pub fn as_str(self) -> &'static str {
        match self {
            SortOrder::Asc => "asc",
            SortOrder::Desc => "desc",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "asc" => Some(SortOrder::Asc),
            "desc" => Some(SortOrder::Desc),
            _ => None,
        }
    }

    /// How the direction reads for a field type.
    pub fn label(self, field_type: FieldType) -> &'static str {
        let asc = self == SortOrder::Asc;
        match field_type {
            t if t.is_numeric() || t == FieldType::Rollup => if asc { "1 → 9" } else { "9 → 1" },
            t if t.is_date() => if asc { "oldest → newest" } else { "newest → oldest" },
            FieldType::Checkbox => if asc { "unchecked → checked" } else { "checked → unchecked" },
            _ => if asc { "A → Z" } else { "Z → A" },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SortItem {
    pub field_id: String,
    pub order: SortOrder,
}

/// What a view shows its records as.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ViewType {
    #[default]
    Grid,
    Kanban,
    Calendar,
}

impl ViewType {
    /// What a new view of this type is called ("Grid view", "Kanban view"…).
    pub fn default_name(self) -> &'static str {
        match self {
            ViewType::Grid => "Grid view",
            ViewType::Kanban => "Kanban view",
            ViewType::Calendar => "Calendar view",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ViewType::Grid => "grid",
            ViewType::Kanban => "kanban",
            ViewType::Calendar => "calendar",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "grid" => Some(ViewType::Grid),
            "kanban" => Some(ViewType::Kanban),
            "calendar" => Some(ViewType::Calendar),
            _ => None,
        }
    }
}

/// A view as the tabs list it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViewSummary {
    pub id: String,
    pub name: String,
    pub view_type: ViewType,
    pub order: f64,
}

/// How tall the grid's rows are (Teable's four).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RowHeight {
    #[default]
    Short,
    Medium,
    Tall,
    ExtraTall,
}

impl RowHeight {
    pub const ALL: [RowHeight; 4] = [RowHeight::Short, RowHeight::Medium, RowHeight::Tall, RowHeight::ExtraTall];

    pub fn px(self) -> u32 {
        match self {
            RowHeight::Short => 36,
            RowHeight::Medium => 56,
            RowHeight::Tall => 84,
            RowHeight::ExtraTall => 108,
        }
    }

    /// Lines of text a cell shows before it is cut.
    pub fn lines(self) -> u32 {
        match self {
            RowHeight::Short => 1,
            RowHeight::Medium => 2,
            RowHeight::Tall => 3,
            RowHeight::ExtraTall => 4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            RowHeight::Short => "Short",
            RowHeight::Medium => "Medium",
            RowHeight::Tall => "Tall",
            RowHeight::ExtraTall => "Extra tall",
        }
    }
}

/// Most columns a view can freeze (the row number and the primary field are always frozen).
pub const MAX_FROZEN: u8 = 5;

/// View-level settings that aren't filter, sort or group (later ones: Kanban stack field…).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewOptions {
    pub row_height: RowHeight,
    /// How many of the shown fields stay in place when the grid scrolls sideways (1 = the primary).
    pub frozen_count: u8,
    /// Kanban: the single select whose choices are the columns.
    pub stack_field_id: Option<String>,
    /// Calendar: the date field that places records on days.
    pub date_field_id: Option<String>,
}

impl Default for ViewOptions {
    fn default() -> Self {
        ViewOptions { row_height: RowHeight::Short, frozen_count: 1, stack_field_id: None, date_field_id: None }
    }
}

/// Most fields a view can group by.
pub const MAX_GROUP_LEVELS: usize = 3;

/// A field the view's records are grouped by (same shape as a sort item).
pub type GroupItem = SortItem;

/// Per-column settings in a view (Teable's `columnMeta`). Width and order can join later.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ColumnMeta {
    #[serde(default)]
    pub hidden: bool,
    /// Column width in px; the default when None.
    #[serde(default)]
    pub width: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViewDto {
    pub id: String,
    pub table_id: String,
    pub name: String,
    #[serde(default)]
    pub view_type: ViewType,
    #[serde(default)]
    pub order: f64,
    pub filter: Option<FilterGroup>,
    pub sort: Vec<SortItem>,
    /// Up to `MAX_GROUPS` fields, outermost first; empty = no grouping.
    #[serde(default)]
    pub group: Vec<GroupItem>,
    #[serde(default)]
    pub options: ViewOptions,
    /// Keyed by field id.
    pub column_meta: HashMap<String, ColumnMeta>,
}

impl ViewDto {
    pub fn is_hidden(&self, field_id: &str) -> bool {
        self.column_meta.get(field_id).is_some_and(|m| m.hidden)
    }

    pub fn hidden_count(&self) -> usize {
        self.column_meta.values().filter(|m| m.hidden).count()
    }

    /// For the toolbar's "Filter (n)": conditions that are applied, not ones still being written.
    pub fn filter_count(&self) -> usize {
        self.filter.as_ref().map_or(0, FilterGroup::applied_condition_count)
    }
}
