# Plan: Tables, folders and fields (Teable-style)

Status: implemented. Backend verified (tests + HTTP); UI not yet clicked through. See §11.
Scope: tables with text columns, folders, the sidebar tree, the SQLite backend. Spaces and bases
exist in the data model but have no UI.

---

## 1. Brief

Users can:

- create a table, and it appears in the sidebar;
- create a folder, and put tables into it (both show in the sidebar);
- open a table by clicking it in the sidebar, which shows it in the main container;
- rename columns, add text columns, add rows and type text into cells.

Constraints:

- Only one field type works today, single-line text. The model must take more types later
  (number, boolean, date…) without a migration of existing data.
- Plugins will later add their own tables, and those must show in the sidebar.
- Every table lives in a base, and every base in a space, as in Teable. For now there is one
  default space and one default base, and no way to switch.
- Storage is SQLite.

Done means: everything in section 9 passes in `dx serve`, and `cargo test` passes.

---

## 2. Audit of Teable

Source: `github.com/teableio/teable` at commit `ba82b94` (2026-12-22). I read the code, not
the live site (`teable.ai` is blocked from this sandbox). Each claim is marked **observed**
(read in the code), or **inferred** (my reading of it).

| # | Finding | Kind | Where |
|---|---------|------|-------|
| F1 | There are 3 levels: `Space` → `Base` (`space_id`) → `TableMeta` (`base_id`). | observed | `packages/db-main-prisma/prisma/template.prisma`, models `Space`, `Base`, `TableMeta` |
| F2 | Table *metadata* and table *data* are separate. `table_meta` holds the name, icon, `order` and `db_table_name`. The rows live in a real database table named by `db_table_name`. | observed | `TableMeta.dbTableName`; `table-open-api-v2.service.ts:105` builds it as `` `${baseId}.${name}` `` (a schema per base in Postgres) |
| F3 | Each column is a row in `field`, with `type`, `cell_value_type`, `db_field_type`, `db_field_name`, `options` (JSON text), `is_primary` and `order`. The display `name` is separate from `db_field_name`. | observed | model `Field` |
| F4 | A rename only changes `name`, and the physical column keeps its `db_field_name`. | inferred from F3 | (a separate `PUT :tableId/db-table-name` endpoint exists for the physical name) |
| F5 | `type` is a string enum of 20 types: `singleLineText`, `longText`, `number`, `checkbox`, `date`, `singleSelect`, `link`, `formula`, …. It has only 4 value kinds, `cell_value_type` ∈ {string, number, boolean, dateTime}, and 7 database types, `db_field_type` ∈ {TEXT, INTEGER, REAL, DATETIME, BOOLEAN, JSON, BLOB}. | observed | `packages/core/src/models/field/constant.ts` |
| F6 | Every data table has system columns: `__id`, `__auto_number` and `__created_time` (and last-modified/by). The default row order is `__auto_number asc`. | observed | `apps/nestjs-backend/src/features/table/*.spec.ts` (lines with `'__id'`, `'__created_time'`, `'__auto_number'`) |
| F7 | The sidebar tree is a separate table, `base_node`: `parent_id` (self-reference), `resource_type`, `resource_id`, `order`, and unique `(base_id, resource_type, resource_id)`. A folder is a resource like any other, stored in `base_node_folder` (`base_id`, `name`). | observed | models `BaseNode`, `BaseNodeFolder` |
| F8 | Folder names are unique within a base among folders that aren't deleted. | observed | comment on `BaseNodeFolder` (a partial unique index in a migration) |
| F9 | Because `resource_type` is a string, other things can live in the tree (Teable also puts dashboards and workflows there). | observed (string column) / inferred (other kinds) | `BaseNode.resourceType`; `features/base-node/resource/` |
| F10 | Ordering uses a `Float` `order` column on base, table, field, view and node, so inserting between two items needs no renumbering. | observed | every model listed |
| F11 | Ids are a type prefix plus 16 random characters: `spc`, `bse`, `bno`, `bnf`, `tbl`, `fld`, `rec`, `viw`. | observed | `packages/core/src/utils/id-generator.ts` |
| F12 | Views (grid, kanban, calendar, gallery, form) are rows in `view`, per table, holding the filter, sort, group and per-view `column_meta`. They aren't needed now. | observed | model `View` |
| F13 | Plugins have a `plugin` registry table, and plugin panels attach to a table (`plugin_panel.table_id`). | observed | models `Plugin`, `PluginPanel` |
| F14 | Endpoints are REST: `POST /table`, `PUT /table/:id/name`, `PUT /table/:id/order`, and `GET base-node/tree`, `POST base-node`, `PUT base-node/:id/move`, `DELETE base-node/folder/:id`. | observed | `table-open-api.controller.ts`, `base-node.controller.ts` |

Not checked, so unknown: what Teable puts in a new table by default, how deep folders can nest, and
the exact real-time (ShareDB `ops`) protocol. None of these block the plan. Section 8 records our own
choice for each.

---

## 3. Design decisions

| # | Decision | Why |
|---|----------|-----|
| D1 | Keep Teable's split: metadata tables plus **one real SQLite table per user table** (F2). | It matches Teable, and real columns make future types, sorting and indexes cheap. |
| D2 | SQLite has no schemas, so the physical names come from ids: table `t_<tableId>`, column `c_<fieldId>`. | A rename is then a metadata-only `UPDATE` (F4). No user text ever reaches DDL, so no identifier injection is possible. |
| D3 | The sidebar is the `base_node` tree (F7), and the `resource_type` text is `folder` or `table` today. | Plugin tables and future kinds become new nodes, with no schema change (F9). |
| D4 | A plugin table is a normal `table_meta` row with `plugin_id` set (null means the user created it). | It shows in the sidebar for free. The sidebar can show the plugin's icon, and the plugin can lock the schema later. |
| D5 | `field.type` is stored as Teable's string (`singleLineText`), and Rust has `enum FieldType { SingleLineText }`. Creating a field with any other type is rejected. | New types are a new enum arm: the compiler finds every `match` to update, and old data is untouched. |
| D6 | Cell values are `enum CellValue { Null, Text(String) }`, sent as JSON. | Future `Number`, `Bool` and `Date` arms map to F5's value kinds. |
| D7 | Order columns are `REAL`. The midpoint of the neighbours is used for an insert, and `max + 1` for appending. | F10 |
| D8 | Ids are a prefix plus 16 random alphanumerics (F11). | They're readable in logs, and safe in a physical name. |
| D9 | The first time the app runs, it creates `Default space` and `Default base`. The client asks `get_current_base()` and keeps the result in context. | A space and base switcher later only has to change that context value. |
| D10 | Transport is **Dioxus server functions** (`#[get]` and `#[post]`), which the project already has through `fullstack`. The SQLite code lives only in the `server` feature. | It gives a real FE/BE boundary that works on web and desktop. See open question Q1 for bundled desktop. |
| D11 | The database driver is `rusqlite` with `bundled`. One connection sits behind a `Mutex`, in WAL mode, called through `spawn_blocking`. Migrations are `.sql` files tracked by `PRAGMA user_version`. | It's the fewest moving parts. `ponytail:` single connection; move to an r2d2 pool if writes contend. |
| D12 | There's no `view` table yet. Column order is `field.order`, and row order is `__auto_number` (F6). | YAGNI. Calendar and kanban views later add `view` (F12) without touching fields or records. |
| D13 | There's no delete or trash in this pass. | It wasn't asked for. The schema leaves room for a `deleted_time` column (Teable uses one) when it's added. |

---

## 4. Data model (SQLite)

`server/db/migrations/0001_init.sql`:

```sql
PRAGMA foreign_keys = ON;

CREATE TABLE space (
  id                 TEXT PRIMARY KEY,              -- spc…
  name               TEXT NOT NULL,
  created_time       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  last_modified_time TEXT
);

CREATE TABLE base (
  id                 TEXT PRIMARY KEY,              -- bse…
  space_id           TEXT NOT NULL REFERENCES space(id),
  name               TEXT NOT NULL,
  icon               TEXT,
  "order"            REAL NOT NULL,
  created_time       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  last_modified_time TEXT
);
CREATE INDEX base_space ON base(space_id);

CREATE TABLE table_meta (
  id                 TEXT PRIMARY KEY,              -- tbl…
  base_id            TEXT NOT NULL REFERENCES base(id),
  name               TEXT NOT NULL,
  description        TEXT,
  icon               TEXT,
  db_table_name      TEXT NOT NULL UNIQUE,          -- t_<id>
  plugin_id          TEXT,                          -- NULL = user table (D4)
  created_time       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  last_modified_time TEXT
);
CREATE INDEX table_meta_base ON table_meta(base_id);

CREATE TABLE field (
  id                 TEXT PRIMARY KEY,              -- fld…
  table_id           TEXT NOT NULL REFERENCES table_meta(id),
  name               TEXT NOT NULL,
  type               TEXT NOT NULL,                 -- 'singleLineText' (D5)
  cell_value_type    TEXT NOT NULL,                 -- 'string'
  db_field_type      TEXT NOT NULL,                 -- 'TEXT'
  db_field_name      TEXT NOT NULL,                 -- c_<id>
  options            TEXT,                          -- JSON, per-type settings later
  is_primary         INTEGER NOT NULL DEFAULT 0,
  "order"            REAL NOT NULL,
  created_time       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  last_modified_time TEXT,
  UNIQUE (table_id, db_field_name)
);
CREATE INDEX field_table ON field(table_id);

CREATE TABLE base_node_folder (
  id                 TEXT PRIMARY KEY,              -- bnf…
  base_id            TEXT NOT NULL REFERENCES base(id),
  name               TEXT NOT NULL,
  created_time       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  last_modified_time TEXT,
  UNIQUE (base_id, name)                            -- F8
);

CREATE TABLE base_node (
  id                 TEXT PRIMARY KEY,              -- bno…
  base_id            TEXT NOT NULL REFERENCES base(id),
  parent_id          TEXT REFERENCES base_node(id), -- NULL = root
  resource_type      TEXT NOT NULL,                 -- 'folder' | 'table' | later plugin kinds
  resource_id        TEXT NOT NULL,
  "order"            REAL NOT NULL,
  UNIQUE (base_id, resource_type, resource_id)
);
CREATE INDEX base_node_parent ON base_node(base_id, parent_id);
```

Each user table also gets a physical table, created by the service. It isn't part of the migration:

```sql
CREATE TABLE "t_<tableId>" (
  __auto_number        INTEGER PRIMARY KEY AUTOINCREMENT,  -- row order (F6)
  __id                 TEXT NOT NULL UNIQUE,               -- rec…
  __created_time       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  __last_modified_time TEXT,
  "c_<fieldId>"        TEXT                                -- one per field
);
-- add field:   ALTER TABLE "t_<tableId>" ADD COLUMN "c_<fieldId>" TEXT;
-- rename:      UPDATE field SET name = ? WHERE id = ?;   (no DDL, D2)
```

**Invariants**, enforced in the service layer inside one transaction each:
- Every `table_meta` row has exactly one `base_node` row (type `table`) and exactly one physical table.
- Every table has exactly one `is_primary = 1` field, which is the first one created.
- A node's `parent_id` points only at a `folder` node in the same base. A table can't be a parent.

---

## 5. Backend

### 5.1 Layout

```
src/
  models/                 shared by client and server (serde DTOs, no server deps)
    mod.rs
    ids.rs                prefixes + generate() (server only)
    node.rs               NodeDto { id, parent_id, kind: NodeKind, resource_id, name, order, children }
                          NodeKind { Folder, Table { plugin_id: Option<String> } }
    table.rs              TableDto { id, base_id, name, icon, fields: Vec<FieldDto> }
    field.rs              FieldType, FieldDto { id, name, field_type, is_primary, order }
    record.rs             CellValue, RecordDto { id, cells: HashMap<field_id, CellValue> }
    base.rs               BaseDto { id, space_id, name }
  server/                 #[cfg(feature = "server")] only
    mod.rs
    db/
      mod.rs              open(path) → WAL, foreign_keys, migrate(); global Mutex<Connection>
      migrate.rs          runs migrations/*.sql by PRAGMA user_version
      migrations/0001_init.sql
    bootstrap.rs          ensure default space + base (D9)
    repos/                plain SQL, one file per table; take &Connection / &Transaction
      base_repo.rs  node_repo.rs  folder_repo.rs  table_repo.rs  field_repo.rs  record_repo.rs
    services/             transactions + invariants; called by server fns
      table_service.rs    create_table, rename_table
      field_service.rs    create_field, rename_field
      record_service.rs   list_records, create_record, update_cell
      node_service.rs     tree, create_folder, rename_folder, move_node
    validate.rs           name rules (trim, 1..=255 chars), FieldType support check
    error.rs              AppError → ServerFnError (NotFound, Invalid, Db)
  modules/<module>/queries/   the #[get]/#[post] server fns (mirrors basekit's queries/ folders)
```

### 5.2 Server functions

All of them take ids from the client and **re-check them on the server**. Each one confirms the
table, field or node exists and belongs to the base before it runs SQL.

| Fn | Route | Does |
|----|-------|------|
| `get_current_base()` | `GET /api/base/current` | Returns the default base (D9). |
| `get_node_tree(base_id)` | `GET /api/base/:base_id/node/tree` | Returns all nodes as a tree, sorted by `order`, with names joined from `table_meta` or `base_node_folder`. |
| `create_folder(base_id, parent_id?, name?)` | `POST /api/base/:base_id/folder` | Default name "New folder", then "New folder 2" and so on, to respect F8. Adds a node. |
| `rename_folder(folder_id, name)` | `PUT /api/folder/:id/name` | Rejects a duplicate name. |
| `create_table(base_id, parent_id?, name?)` | `POST /api/base/:base_id/table` | In one transaction: `table_meta` + physical table + primary field "Name" + node + 3 empty rows. Returns `TableDto`. |
| `rename_table(table_id, name)` | `PUT /api/table/:id/name` | |
| `move_node(node_id, parent_id?, order)` | `PUT /api/node/:id/move` | Rejects a parent that isn't a folder or is in another base. Rejects cycles. |
| `get_table(table_id)` | `GET /api/table/:id` | Returns the metadata and fields sorted by `order`. |
| `create_field(table_id, name?, type)` | `POST /api/table/:id/field` | `type` must be `SingleLineText`. Inserts the `field` row and runs `ALTER TABLE ADD COLUMN`. Default name "Field N". |
| `rename_field(field_id, name)` | `PUT /api/field/:id/name` | Metadata only. |
| `list_records(table_id, offset, limit)` | `GET /api/table/:id/record` | `ORDER BY __auto_number`. `limit` is capped at 500. |
| `create_record(table_id)` | `POST /api/table/:id/record` | Returns an empty `RecordDto`. |
| `update_cell(table_id, record_id, field_id, value)` | `PUT /api/table/:id/record/:rid` | Checks that the field belongs to the table and that the value matches the field type, then writes `c_<fieldId>`. Text is capped at 10 000 chars. |

### 5.3 Cargo

```toml
[dependencies]
serde = { version = "1", features = ["derive"] }
rusqlite = { version = "0.37", features = ["bundled"], optional = true }
rand = { version = "0.9", optional = true }
tokio = { version = "1", features = ["rt"], optional = true }
dirs = { version = "6", optional = true }

[features]
server = ["dioxus/server", "dep:rusqlite", "dep:rand", "dep:tokio", "dep:dirs"]
```

The database file is `dirs::data_dir()/dioxus_app/app.db`, and the `APP_DB_PATH` environment
variable overrides it (tests use `:memory:`).

---

## 6. Frontend

### 6.1 Routes

```rust
#[layout(AuthGuard)]
#[layout(AppLayout)]
    #[route("/")]                Home {},
    #[route("/table/:table_id")] TablePage { table_id: String },
```

### 6.2 Reusable pieces (in `src/components/`)

- `inline_edit.rs`: `EditableText { value, on_commit }`. Double-click switches to an input. Enter or
  blur commits, Escape cancels, and an empty value reverts. It's used for folder, table and column
  names.
- The existing `button` (installed, unchanged) is used for the add-row and add-column buttons.

### 6.3 Header title

`Route::title()` returns `&'static str` and can't show a table's name. Add
`modules/layout/hooks/use_page_title.rs`: `AppLayout` provides a `Signal<Option<String>>`, and a
page sets it. `PageHeader` shows that signal, or `route.title()` when it's empty. The table page
sets it to the table name, so the header still comes free on every page.

### 6.4 Sidebar

This is a new **Tables** section rendered from `get_node_tree`. The static `registry.rs` section stays
for app-level entries.

```
modules/sidebar/
  hooks/use_node_tree.rs        use_resource(get_node_tree); provided in context with .restart()
  hooks/use_current_base.rs     use_resource(get_current_base) → context (D9)
  queries/nodes.rs              server fns for nodes and folders
  components/node_tree.rs       recursive list, one column
  components/folder_item.rs     disclosure ▸/▾, EditableText name, "+" to create a table inside
  components/table_item.rs      Link → Route::TablePage; selected = current route's table_id
  components/new_menu.rs        "+" in the section title → New table / New folder
  helpers.rs                    order between neighbours (D7), tree flatten for DnD
```

- **Create a table:** calls `create_table`, refreshes the tree, and opens the new table. This
  follows Teable's create-then-rename flow, and the name is editable at once.
- **Create a folder:** calls `create_folder`, refreshes the tree, and puts the new folder in rename
  mode.
- **Move:** HTML5 drag and drop (`ondragstart`, `ondragover`, `ondrop`). Dropping on a folder puts
  the table inside it. Dropping between items reorders them with D7. Then `move_node` runs and the
  tree refreshes.
- **Selection** comes from the route. The old id signal isn't used for tree items, because
  each table has its own route.
- **Plugin tables** (`NodeKind::Table { plugin_id: Some(_) }`) render the same way, with the plugin's
  icon once plugins exist.

### 6.5 Table page

```
modules/tables/
  table_page.rs                 TablePage { table_id }: loads table + records, sets page title
  hooks/use_table.rs            use_resource keyed on table_id (re-runs on navigation)
  hooks/use_records.rs          records resource + optimistic local edits
  queries/tables.rs fields.rs records.rs
  components/grid.rs            <table>: header row + body rows, horizontal scroll
  components/column_header.rs   EditableText → rename_field
  components/cell.rs            match field_type { SingleLineText => TextCell }
  components/text_cell.rs       input; commits on blur/Enter → update_cell
  components/add_column.rs      "+" header cell → create_field(SingleLineText)
  components/add_row.rs         "+ Add row" under the grid → create_record
  constants.rs                  DEFAULT_FIELD_NAME, PAGE_SIZE = 500
```

- When a commit fails, the cell shows its old value again and the error appears in a small toast. The
  local copy is rolled back, so you never see data that wasn't saved.
- The styling is a dark grid that matches the main container, in `assets/styles/table.css`. The
  installed button component is left unchanged.

---

## 7. Steps

1. **Data layer:** migration, `db/`, `bootstrap`, repos and services, plus `server/tests.rs` using
   in-memory SQLite. The tests cover:
   - creating a table produces meta, node, the physical table, a primary field and 3 rows;
   - adding a field adds the physical column;
   - renaming a field runs no DDL and keeps its data;
   - a cell update round-trips;
   - moving a node into a table is rejected;
   - a duplicate folder name is rejected.
2. **Models and server functions:** `models/`, plus each module's `queries/`, with validation.
   Check `cargo check` for the `desktop` and `server` features.
3. **Layout:** `use_page_title`, and `PageHeader` reads it.
4. **Sidebar tree:** the Tables section, create table and folder, inline rename, drag and drop.
5. **Table page:** grid, column rename, add column, add row, cell edits.
6. **Check in `dx serve`:** run every item in section 9, then restart the app and check that the data
   survived.

---

## 8. Our own choices (not copied from Teable) and open questions

- A new table gets one column, "Name", and 3 empty rows. Teable's own default wasn't verified.
- **Q1, bundled desktop:** server functions need a running server. That's fine under `dx serve` and
  on web. A bundled `.app` would need the server bundled, or the services called in-process.
  Services are plain Rust, so either option only changes the thin `queries/` layer. I'll keep server
  functions unless you want an offline-only desktop app.
- **Q2, folder depth:** the model allows nesting, but for now the UI only creates folders at the root.
  Say if you want folders inside folders.
- **Q3, sidebar placeholders:** the Finder-like placeholder entries in `registry.rs` stay above the
  Tables section, unless you want them removed.

## 9. Acceptance

- [ ] On first launch, a default space and base exist, and the sidebar shows an empty Tables section.
- [ ] "+" → New table creates "Table 1". It shows in the sidebar, opens in the main container, and the
      header shows "Table 1".
- [ ] The grid shows a "Name" column and 3 empty rows. Typing in a cell and leaving it saves the
      text, and it's still there after a restart.
- [ ] Double-clicking a column header renames it. The data in that column is kept.
- [ ] "+" in the header adds a text column. "+ Add row" adds a row.
- [ ] "+" → New folder creates a folder. Dragging a table onto it moves the table inside, and the
      folder opens and closes.
- [ ] Tables and folders can be renamed in place. A duplicate folder name shows an error.
- [ ] Clicking another table switches the main container and the header.
- [x] `cargo test --no-default-features --features server` passes (8 tests).

## 10. Out of scope (later)

These are left for later:
- other views (calendar, kanban, gallery, form) through a `view` table (F12);
- other field types;
- deleting things, the trash, and undo;
- sorting, filtering and search;
- real-time collaboration;
- permissions;
- the UI for switching spaces and bases;
- import;
- running plugins. The data and sidebar hooks for plugins are in place (D3, D4).

## 11. Implementation notes (where the code differs from the plan)

- Server-function args that aren't in the path are sent as a JSON body, keyed by argument name.
- `move_node` takes `before_id` (a sibling node) rather than an order number. The server
  computes the order itself, in `server/services/order.rs`, instead of a client-side
  `sidebar/helpers.rs`.
- `use_current_base` is part of `sidebar/hooks/use_node_tree.rs`. `NodeTree` holds the base, the
  tree, and the create/rename/move actions. `AppLayout` provides it, so the sidebar and the table
  page share it, and the table page's header title comes from the tree.
- Tree rows are `div`s that navigate on click, not `Link`s, because an `<a>` drags its URL instead of
  the row.
- Run the backend tests with `cargo test --no-default-features --features server`.
- The database is at `~/Library/Application Support/dioxus_app/app.db` on macOS.

## 12. Hide fields, filter and sort (added after v1)

- Stored per view, as in Teable. The `view` table (migration 0002) holds `filter` and `sort` as JSON, plus `column_meta` (a map from field id to `{ hidden }`). Each table has one default grid view, created on first use, so tables made before views existed don't need a data migration.
- Filtering and sorting run in SQLite (`server/services/record_query.rs`), with every value bound as a parameter. The text operators are:
  - is and is not (case-insensitive);
  - contains and does not contain;
  - is empty and is not empty.
- Conditions are joined by "all" or "any". Groups can nest one level deep. A condition with no value yet is ignored.
- The primary field can't be hidden. Hidden fields can still be used in filters and sorts.
- The UI is in `modules/tables/components/view_toolbar/`. The reusable `Popover` is in `components/popover.rs`, and the Rust/UI `Switch` copy is in `components/ui/switch.rs`.
- Not done yet: reordering fields by drag in the hide-fields list (Teable's grip handle), and Teable's searchable field dropdowns. Native `<select>`s are used instead.

## 13. Page header slot + table header controls

- Pages wrap their content in `modules/layout::Page { title?, actions?, children }`. The header (title on the left, `actions` on the right) is rendered inside the page, so its controls can use the page's own context, such as the table's state. Without a title, `Route::title()` is used. `AppLayout` only renders the sidebar and the `Outlet`.
- The table page header is: title, then [add record], then a `ButtonGroup` [hide fields · filter · sort], then [search]. All of these are `IconButton`s with native `title` tooltips and a count badge.
- Search filters rows on the server (`list_records(…, search)`): a row matches when any visible column contains the text. It combines with the view's filter and isn't saved. Fast typing only applies the latest response.
- The search field is always open at ≥ 1024px. Below that it's an icon that opens the field and focuses it. Escape clears the search and closes the field.
- `TablePage` is keyed by table id, so switching tables starts with fresh state (search, menus).
