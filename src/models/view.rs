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
}

impl FilterOperator {
    const TEXT: &'static [FilterOperator] = &[
        FilterOperator::Is,
        FilterOperator::IsNot,
        FilterOperator::Contains,
        FilterOperator::DoesNotContain,
        FilterOperator::IsEmpty,
        FilterOperator::IsNotEmpty,
    ];

    /// Operators a field type supports. New types add an arm with their own list.
    pub fn for_type(field_type: FieldType) -> &'static [FilterOperator] {
        match field_type {
            FieldType::SingleLineText => Self::TEXT,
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
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::TEXT.iter().copied().find(|o| o.as_str() == s)
    }

    pub fn needs_value(self) -> bool {
        !matches!(self, FilterOperator::IsEmpty | FilterOperator::IsNotEmpty)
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

    /// How the direction reads for a field type (text sorts alphabetically).
    pub fn label(self, field_type: FieldType) -> &'static str {
        match (field_type, self) {
            (FieldType::SingleLineText, SortOrder::Asc) => "A → Z",
            (FieldType::SingleLineText, SortOrder::Desc) => "Z → A",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SortItem {
    pub field_id: String,
    pub order: SortOrder,
}

/// Per-column settings in a view (Teable's `columnMeta`). Width and order can join later.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ColumnMeta {
    #[serde(default)]
    pub hidden: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViewDto {
    pub id: String,
    pub table_id: String,
    pub name: String,
    pub filter: Option<FilterGroup>,
    pub sort: Vec<SortItem>,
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
