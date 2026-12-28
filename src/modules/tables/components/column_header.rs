use dioxus::prelude::*;

use crate::components::inline_edit::EditableText;
use crate::components::ui::table::TableHead;
use crate::models::FieldDto;
use crate::modules::tables::helpers::{field_type_glyph, field_type_label};
use crate::modules::tables::hooks::use_table_state;
use crate::modules::tables::queries::rename_field;

/// Column header: type glyph + name (double-click to rename). Long names are cut with "…";
/// hovering shows the full name.
#[component]
pub fn ColumnHeader(field: FieldDto) -> Element {
    let state = use_table_state();
    let id = field.id.clone();
    let class = if field.is_primary { "tg-col tg-primary tg-frozen" } else { "tg-col" };

    rsx! {
        TableHead { class,
            div { class: "tg-col-inner", title: "{field.name}",
                span { class: "tg-type", title: field_type_label(field.field_type), {field_type_glyph(field.field_type)} }
                if field.has_error {
                    span { class: "tg-warn", title: "The link or field this one depends on is missing", "⚠" }
                }
                EditableText {
                    value: field.name.clone(),
                    on_commit: move |name| {
                        let id = id.clone();
                        async move {
                            match rename_field(id, name).await {
                                Ok(f) => state.replace_field(f),
                                Err(e) => state.report(e),
                            }
                        }
                    },
                }
            }
        }
    }
}
