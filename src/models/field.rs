use serde::{Deserialize, Serialize};

/// Column type. Stored as Teable's string name, so later types add an arm without touching data.
/// Every `match` on this enum is a place a new type plugs in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FieldType {
    SingleLineText,
    LongText,
    Number,
    Currency,
    Checkbox,
    Date,
    SingleSelect,
    MultipleSelect,
    Rating,
    Email,
    Phone,
    Url,
    Link,
    Lookup,
    Rollup,
    AutoNumber,
    CreatedTime,
    LastModifiedTime,
}

impl FieldType {
    pub const ALL: [FieldType; 18] = [
        FieldType::SingleLineText,
        FieldType::LongText,
        FieldType::Number,
        FieldType::Currency,
        FieldType::Checkbox,
        FieldType::Date,
        FieldType::SingleSelect,
        FieldType::MultipleSelect,
        FieldType::Rating,
        FieldType::Email,
        FieldType::Phone,
        FieldType::Url,
        FieldType::Link,
        FieldType::Lookup,
        FieldType::Rollup,
        FieldType::AutoNumber,
        FieldType::CreatedTime,
        FieldType::LastModifiedTime,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            FieldType::SingleLineText => "singleLineText",
            FieldType::LongText => "longText",
            FieldType::Number => "number",
            FieldType::Currency => "currency",
            FieldType::Checkbox => "checkbox",
            FieldType::Date => "date",
            FieldType::SingleSelect => "singleSelect",
            FieldType::MultipleSelect => "multipleSelect",
            FieldType::Rating => "rating",
            FieldType::Email => "email",
            FieldType::Phone => "phone",
            FieldType::Url => "url",
            FieldType::Link => "link",
            FieldType::Lookup => "lookup",
            FieldType::Rollup => "rollup",
            FieldType::AutoNumber => "autoNumber",
            FieldType::CreatedTime => "createdTime",
            FieldType::LastModifiedTime => "lastModifiedTime",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.as_str() == s)
    }

    /// Kind of value a cell holds (Teable: string | number | boolean | dateTime).
    pub fn cell_value_type(self) -> &'static str {
        match self {
            FieldType::Number | FieldType::Currency | FieldType::Rating | FieldType::Rollup | FieldType::AutoNumber => "number",
            FieldType::Checkbox => "boolean",
            FieldType::Date | FieldType::CreatedTime | FieldType::LastModifiedTime => "dateTime",
            _ => "string",
        }
    }

    /// SQLite column type of the physical column.
    pub fn db_field_type(self) -> &'static str {
        match self {
            FieldType::Number | FieldType::Currency => "REAL",
            FieldType::Checkbox | FieldType::Rating | FieldType::AutoNumber => "INTEGER",
            _ => "TEXT",
        }
    }

    /// False for link fields (values in `link_edge`) and computed fields (worked out on read).
    pub fn has_column(self) -> bool {
        !matches!(self, FieldType::Link | FieldType::Lookup | FieldType::Rollup)
    }

    /// Has a column of its own and so can change type (not a link, computed or auto field).
    pub fn is_plain(self) -> bool {
        self.has_column() && self.system_column().is_none()
    }

    /// Lookup and rollup: read-only, calculated from linked records.
    pub fn is_computed(self) -> bool {
        matches!(self, FieldType::Lookup | FieldType::Rollup)
    }

    /// Read-only fields backed by a system column of the record table (no column is added or dropped for them).
    pub fn system_column(self) -> Option<&'static str> {
        match self {
            FieldType::AutoNumber => Some("__auto_number"),
            FieldType::CreatedTime => Some("__created_time"),
            FieldType::LastModifiedTime => Some("__last_modified_time"),
            _ => None,
        }
    }

    /// Name a new field of this type gets when the user gives none.
    pub fn default_name(self) -> Option<&'static str> {
        match self {
            FieldType::AutoNumber => Some("Auto number"),
            FieldType::CreatedTime => Some("Created time"),
            FieldType::LastModifiedTime => Some("Last modified time"),
            _ => None,
        }
    }

    /// Holds an ISO date-time.
    pub fn is_date(self) -> bool {
        matches!(self, FieldType::Date | FieldType::CreatedTime | FieldType::LastModifiedTime)
    }

    /// Holds a date a calendar can place records by (only `Date` can be moved or set there).
    pub fn is_date_like(self) -> bool {
        matches!(self, FieldType::Date | FieldType::CreatedTime | FieldType::LastModifiedTime)
    }

    /// Can a view group by it? Everything but long text and lookups (several values per cell).
    pub fn is_groupable(self) -> bool {
        !matches!(self, FieldType::LongText | FieldType::Lookup)
    }

    /// Stored and compared as text (case-insensitively).
    pub fn is_text(self) -> bool {
        matches!(
            self,
            FieldType::SingleLineText | FieldType::LongText | FieldType::Email | FieldType::Phone | FieldType::Url
        )
    }

    pub fn is_numeric(self) -> bool {
        matches!(self, FieldType::Number | FieldType::Currency | FieldType::Rating | FieldType::AutoNumber)
    }

    pub fn is_select(self) -> bool {
        matches!(self, FieldType::SingleSelect | FieldType::MultipleSelect)
    }
}

/// One option of a select field. Cells store `id`, so renaming or recoloring never rewrites data.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    /// Empty on creation: the server assigns it.
    #[serde(default)]
    pub id: String,
    pub name: String,
    /// One of `CHOICE_COLORS`; styled by `.tg-chip-<color>`.
    pub color: String,
}

pub const CHOICE_COLORS: [&str; 12] =
    ["blue", "green", "yellow", "orange", "red", "purple", "pink", "gray", "teal", "cyan", "indigo", "brown"];

/// The colour the `n`th choice gets by default.
pub fn choice_color(n: usize) -> String {
    CHOICE_COLORS[n % CHOICE_COLORS.len()].to_string()
}

/// Per-type settings (the `field.options` JSON column).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FieldOptions {
    /// `percent` only appends "%" to the raw value.
    Number { precision: u8, percent: bool },
    Currency { symbol: String, precision: u8 },
    /// `highlight_overdue` shows dates before today in red.
    Date {
        include_time: bool,
        #[serde(default)]
        highlight_overdue: bool,
    },
    Select { choices: Vec<Choice> },
    Rating { max: u8 },
    /// `symmetric_field_id` is set by the server (the mirror field in the foreign table).
    /// `title_field_id`: which field of the foreign table names a linked record (its primary field when None).
    /// Shows `lookup_field_id` of the records linked through `link_field_id`.
    Lookup { link_field_id: String, lookup_field_id: String },
    /// Aggregates `lookup_field_id` of the linked records; `precision` is for display.
    Rollup { link_field_id: String, lookup_field_id: String, expression: RollupExpr, precision: u8 },
    Link {
        foreign_table_id: String,
        relationship: Relationship,
        symmetric_field_id: Option<String>,
        is_one_way: bool,
        #[serde(default)]
        title_field_id: Option<String>,
    },
}

/// Teable's rollup expression names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RollupExpr {
    CountAll,
    CountA,
    CountDistinct,
    Sum,
    Average,
    Min,
    Max,
    And,
    Or,
    ArrayJoin,
}

impl RollupExpr {
    pub const ALL: [RollupExpr; 10] = [
        RollupExpr::CountAll,
        RollupExpr::CountA,
        RollupExpr::CountDistinct,
        RollupExpr::Sum,
        RollupExpr::Average,
        RollupExpr::Min,
        RollupExpr::Max,
        RollupExpr::And,
        RollupExpr::Or,
        RollupExpr::ArrayJoin,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            RollupExpr::CountAll => "countAll",
            RollupExpr::CountA => "counta",
            RollupExpr::CountDistinct => "countDistinct",
            RollupExpr::Sum => "sum",
            RollupExpr::Average => "average",
            RollupExpr::Min => "min",
            RollupExpr::Max => "max",
            RollupExpr::And => "and",
            RollupExpr::Or => "or",
            RollupExpr::ArrayJoin => "arrayJoin",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.as_str() == s)
    }

    pub fn label(self) -> &'static str {
        match self {
            RollupExpr::CountAll => "Count (all linked records)",
            RollupExpr::CountA => "Count (not empty)",
            RollupExpr::CountDistinct => "Count (unique)",
            RollupExpr::Sum => "Sum",
            RollupExpr::Average => "Average",
            RollupExpr::Min => "Min",
            RollupExpr::Max => "Max",
            RollupExpr::And => "All checked",
            RollupExpr::Or => "Any checked",
            RollupExpr::ArrayJoin => "Join values",
        }
    }

    /// Can this aggregate a field of type `t`?
    pub fn accepts(self, t: FieldType) -> bool {
        match self {
            RollupExpr::CountAll | RollupExpr::CountA | RollupExpr::CountDistinct => true,
            RollupExpr::Sum | RollupExpr::Average => t.is_numeric(),
            RollupExpr::Min | RollupExpr::Max => t.is_numeric() || t.is_date(),
            RollupExpr::And | RollupExpr::Or => t == FieldType::Checkbox,
            RollupExpr::ArrayJoin => t.is_text() || t.is_numeric(),
        }
    }
}

/// Teable's relationship names. Read from this field's side: `ManyOne` = each record here links
/// to at most one record there; `OneMany` = each record there is linked from at most one here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Relationship {
    ManyMany,
    ManyOne,
    OneMany,
    OneOne,
}

impl Relationship {
    /// The mirror field's relationship.
    pub fn flip(self) -> Self {
        match self {
            Relationship::ManyOne => Relationship::OneMany,
            Relationship::OneMany => Relationship::ManyOne,
            r => r,
        }
    }

    /// A record here holds at most one link.
    pub fn single(self) -> bool {
        matches!(self, Relationship::ManyOne | Relationship::OneOne)
    }

    /// A record there can be linked from only one record here.
    pub fn exclusive_targets(self) -> bool {
        matches!(self, Relationship::OneMany | Relationship::OneOne)
    }
}

pub const MAX_PRECISION: u8 = 8;
pub const MAX_RATING: u8 = 10;

impl FieldOptions {
    /// Options a type gets when none are given.
    pub fn default_for(t: FieldType) -> Option<Self> {
        match t {
            FieldType::Number => Some(Self::Number { precision: 0, percent: false }),
            FieldType::Currency => Some(Self::Currency { symbol: "$".into(), precision: 2 }),
            FieldType::Date => Some(Self::Date { include_time: false, highlight_overdue: false }),
            FieldType::SingleSelect | FieldType::MultipleSelect => Some(Self::Select { choices: vec![] }),
            FieldType::Rating => Some(Self::Rating { max: 5 }),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldDto {
    pub id: String,
    pub table_id: String,
    pub name: String,
    pub field_type: FieldType,
    #[serde(default)]
    pub options: Option<FieldOptions>,
    pub is_primary: bool,
    pub order: f64,
    /// A lookup or rollup whose link or target field is gone.
    #[serde(default)]
    pub has_error: bool,
}

impl FieldDto {
    pub fn choices(&self) -> &[Choice] {
        match &self.options {
            Some(FieldOptions::Select { choices }) => choices,
            _ => &[],
        }
    }

    pub fn link(&self) -> Option<(&str, Relationship)> {
        match &self.options {
            Some(FieldOptions::Link { foreign_table_id, relationship, .. }) => Some((foreign_table_id, *relationship)),
            _ => None,
        }
    }

    pub fn include_time(&self) -> bool {
        matches!(self.options, Some(FieldOptions::Date { include_time: true, .. }))
    }

    pub fn highlight_overdue(&self) -> bool {
        matches!(self.options, Some(FieldOptions::Date { highlight_overdue: true, .. }))
    }

    pub fn rating_max(&self) -> u8 {
        match self.options {
            Some(FieldOptions::Rating { max }) => max,
            _ => 5,
        }
    }

    /// A number as the column shows it when not being edited.
    pub fn format_number(&self, v: f64) -> String {
        match &self.options {
            Some(FieldOptions::Number { precision, percent }) => {
                format!("{v:.p$}{}", if *percent { "%" } else { "" }, p = *precision as usize)
            }
            Some(FieldOptions::Currency { symbol, precision }) => format!("{symbol}{v:.p$}", p = *precision as usize),
            Some(FieldOptions::Rollup { precision, .. }) => format!("{v:.p$}", p = *precision as usize),
            _ => v.to_string(),
        }
    }
}

/// What changing a field's type or options would do to its values (shown before applying).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FieldChangePreview {
    /// Values that can't be converted and would be emptied.
    pub will_lose: usize,
    /// A few of those values, as text.
    pub sample: Vec<String>,
}

pub const MIN_COLUMN_PX: u32 = 60;
pub const MAX_COLUMN_PX: u32 = 800;
