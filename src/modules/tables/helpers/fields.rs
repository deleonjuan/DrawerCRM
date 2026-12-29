use crate::models::FieldType;

use crate::modules::tables::constants::{ADD_COL_PX, INDEX_COL_PX};

/// Glyph shown before a column's name, like Teable's type icons. One arm per field type.
pub fn field_type_glyph(field_type: FieldType) -> &'static str {
    match field_type {
        FieldType::SingleLineText => "A",
        FieldType::LongText => "¶",
        FieldType::Number => "#",
        FieldType::Currency => "$",
        FieldType::Checkbox => "✓",
        FieldType::Date => "◷",
        FieldType::SingleSelect => "◉",
        FieldType::MultipleSelect => "☰",
        FieldType::Rating => "★",
        FieldType::Email => "@",
        FieldType::Phone => "☎",
        FieldType::Url => "↗",
        FieldType::Link => "⇄",
        FieldType::Lookup => "↳",
        FieldType::Rollup => "Σ",
        FieldType::AutoNumber => "№",
        FieldType::CreatedTime => "⊕",
        FieldType::LastModifiedTime => "⟳",
    }
}

pub fn field_type_label(field_type: FieldType) -> &'static str {
    match field_type {
        FieldType::SingleLineText => "Single line text",
        FieldType::LongText => "Long text",
        FieldType::Number => "Number",
        FieldType::Currency => "Currency",
        FieldType::Checkbox => "Checkbox",
        FieldType::Date => "Date",
        FieldType::SingleSelect => "Single select",
        FieldType::MultipleSelect => "Multiple select",
        FieldType::Rating => "Rating",
        FieldType::Email => "Email",
        FieldType::Phone => "Phone",
        FieldType::Url => "URL",
        FieldType::Link => "Link to another table",
        FieldType::Lookup => "Lookup",
        FieldType::Rollup => "Rollup",
        FieldType::AutoNumber => "Auto number",
        FieldType::CreatedTime => "Created time",
        FieldType::LastModifiedTime => "Last modified time",
    }
}

/// Total grid width for columns of these widths: index + fields + the add-column column.
pub fn grid_width_px(widths: &[u32]) -> u32 {
    INDEX_COL_PX + widths.iter().sum::<u32>() + ADD_COL_PX
}

#[cfg(test)]
mod tests {
    #[test]
    fn grid_width() {
        assert_eq!(super::grid_width_px(&[]), 64 + 96);
        assert_eq!(super::grid_width_px(&[180, 180, 240]), 64 + 600 + 96);
    }
}
