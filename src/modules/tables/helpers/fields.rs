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

/// `left` of each frozen column: the row-number column plus the widths before it.
pub fn frozen_lefts(widths: &[u32], count: usize) -> Vec<u32> {
    let mut left = INDEX_COL_PX;
    widths
        .iter()
        .take(count)
        .map(|w| {
            let at = left;
            left += w;
            at
        })
        .collect()
}

/// The classes of the column at `i` when the first `lefts.len()` columns are frozen; the last of them
/// carries the separator and, while scrolled sideways, the shadow.
pub fn frozen_class(i: usize, lefts: &[u32]) -> &'static str {
    if i >= lefts.len() {
        ""
    } else if i + 1 == lefts.len() {
        " tg-frozen tg-frozen-last"
    } else {
        " tg-frozen"
    }
}

/// Inline `left` of a frozen column.
pub fn frozen_style(i: usize, lefts: &[u32]) -> Option<String> {
    lefts.get(i).map(|l| format!("left: {l}px"))
}

/// How many of the `wanted` frozen columns to really freeze: fewer when they would take more than
/// 60% of the grid's visible width (`view_w`, 0 while not measured), but always the first one.
pub fn effective_frozen(widths: &[u32], wanted: usize, view_w: f64) -> usize {
    let mut n = wanted.clamp(1, widths.len().max(1)).min(widths.len());
    if view_w > 0.0 {
        while n > 1 && f64::from(INDEX_COL_PX + widths[..n].iter().sum::<u32>()) > view_w * 0.6 {
            n -= 1;
        }
    }
    n
}

#[cfg(test)]
mod tests {
    #[test]
    fn frozen_offsets_and_the_width_guard() {
        assert_eq!(super::frozen_lefts(&[180, 240, 100], 3), [64, 244, 484]);
        assert_eq!(super::frozen_lefts(&[180, 240], 1), [64]);
        assert_eq!(super::frozen_lefts(&[], 3), Vec::<u32>::new());
        // 3 columns take 64 + 520 = 584; a 700px grid allows 420 of them (2 would take 484), so 1.
        assert_eq!(super::effective_frozen(&[180, 240, 100], 3, 700.0), 1);
        assert_eq!(super::effective_frozen(&[180, 240, 100], 3, 1400.0), 3); // 584 <= 840
        assert_eq!(super::effective_frozen(&[180, 240, 100], 3, 0.0), 3); // not measured yet
        assert_eq!(super::effective_frozen(&[180], 5, 1000.0), 1); // never more than there are
    }

    #[test]
    fn grid_width() {
        assert_eq!(super::grid_width_px(&[]), 64 + 96);
        assert_eq!(super::grid_width_px(&[180, 180, 240]), 64 + 600 + 96);
    }
}
