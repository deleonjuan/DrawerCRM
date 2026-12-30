pub const DEFAULT_SPACE_NAME: &str = "Space";
pub const DEFAULT_BASE_NAME: &str = "Untitled base";
pub const DEFAULT_TABLE_PREFIX: &str = "Table";
pub const DEFAULT_FIELD_PREFIX: &str = "Field";
pub const DEFAULT_FOLDER_NAME: &str = "New folder";
pub const PRIMARY_FIELD_NAME: &str = "Name";
/// Empty rows a new table starts with.
pub const NEW_TABLE_ROWS: usize = 3;
pub const MAX_PAGE_SIZE: u32 = 500;
pub const MAX_NAME_CHARS: usize = 255;
pub const MAX_TEXT_CHARS: usize = 10_000;
/// Env var that overrides the database path (tests use `:memory:`).
pub const DB_PATH_ENV: &str = "APP_DB_PATH";
pub const DEFAULT_VIEW_NAME: &str = "Grid view";
pub const VIEW_TYPE_GRID: &str = "grid";
/// A filter is the top group plus at most one level of nested groups (as Teable's UI offers).
pub const MAX_FILTER_DEPTH: usize = 2;
pub const MAX_FILTER_CONDITIONS: usize = 50;
pub const MAX_SORTS: usize = 10;
pub const MAX_LONG_TEXT_CHARS: usize = 100_000;
pub const MAX_CHOICES: usize = 100;
pub const CHOICE_ID_PREFIX: &str = "cho";
/// Items stay in the trash this long before they are deleted for good.
pub const TRASH_RETENTION_DAYS: u32 = 30;
/// Most cells one paste or batch edit may touch.
pub const MAX_PASTE_CELLS: usize = 10_000;
pub const MAX_GROUPS: usize = crate::models::MAX_GROUP_LEVELS;
