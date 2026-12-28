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
}

impl FieldType {
    pub const ALL: [FieldType; 12] = [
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
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.as_str() == s)
    }

    /// Kind of value a cell holds (Teable: string | number | boolean | dateTime).
    pub fn cell_value_type(self) -> &'static str {
        match self {
            FieldType::Number | FieldType::Currency | FieldType::Rating => "number",
            FieldType::Checkbox => "boolean",
            FieldType::Date => "dateTime",
            _ => "string",
        }
    }

    /// SQLite column type of the physical column.
    pub fn db_field_type(self) -> &'static str {
        match self {
            FieldType::Number | FieldType::Currency => "REAL",
            FieldType::Checkbox | FieldType::Rating => "INTEGER",
            _ => "TEXT",
        }
    }

    /// Stored and compared as text (case-insensitively).
    pub fn is_text(self) -> bool {
        matches!(
            self,
            FieldType::SingleLineText | FieldType::LongText | FieldType::Email | FieldType::Phone | FieldType::Url
        )
    }

    pub fn is_numeric(self) -> bool {
        matches!(self, FieldType::Number | FieldType::Currency | FieldType::Rating)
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

pub const CHOICE_COLORS: [&str; 8] = ["blue", "green", "yellow", "orange", "red", "purple", "pink", "gray"];

/// Per-type settings (the `field.options` JSON column).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FieldOptions {
    /// `percent` only appends "%" to the raw value.
    Number { precision: u8, percent: bool },
    Currency { symbol: String, precision: u8 },
    Date { include_time: bool },
    Select { choices: Vec<Choice> },
    Rating { max: u8 },
}

pub const MAX_PRECISION: u8 = 8;
pub const MAX_RATING: u8 = 10;

impl FieldOptions {
    /// Options a type gets when none are given.
    pub fn default_for(t: FieldType) -> Option<Self> {
        match t {
            FieldType::Number => Some(Self::Number { precision: 0, percent: false }),
            FieldType::Currency => Some(Self::Currency { symbol: "$".into(), precision: 2 }),
            FieldType::Date => Some(Self::Date { include_time: false }),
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
}

impl FieldDto {
    pub fn choices(&self) -> &[Choice] {
        match &self.options {
            Some(FieldOptions::Select { choices }) => choices,
            _ => &[],
        }
    }

    pub fn include_time(&self) -> bool {
        matches!(self.options, Some(FieldOptions::Date { include_time: true }))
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
            _ => v.to_string(),
        }
    }
}
