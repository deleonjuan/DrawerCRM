/// Rows loaded per table (the server caps it at 500 too).
pub const PAGE_SIZE: u32 = 500;
pub const ADD_COLUMN_LABEL: &str = "+";
pub const ADD_ROW_LABEL: &str = "+";

// Column widths (px). The grid uses a fixed layout so every row lines up with the header.
pub const INDEX_COL_PX: u32 = 64;
pub const FIELD_COL_PX: u32 = 180;
pub const ADD_COL_PX: u32 = 96;
