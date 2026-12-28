-- Metadata, modelled on Teable (space → base → table_meta → field; base_node tree).
-- Each user table's rows live in its own physical table "t_<tableId>", created at runtime.

CREATE TABLE space (
  id                 TEXT PRIMARY KEY,
  name               TEXT NOT NULL,
  created_time       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  last_modified_time TEXT
);

CREATE TABLE base (
  id                 TEXT PRIMARY KEY,
  space_id           TEXT NOT NULL REFERENCES space(id),
  name               TEXT NOT NULL,
  icon               TEXT,
  "order"            REAL NOT NULL,
  created_time       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  last_modified_time TEXT
);
CREATE INDEX base_space ON base(space_id);

CREATE TABLE table_meta (
  id                 TEXT PRIMARY KEY,
  base_id            TEXT NOT NULL REFERENCES base(id),
  name               TEXT NOT NULL,
  description        TEXT,
  icon               TEXT,
  db_table_name      TEXT NOT NULL UNIQUE,
  plugin_id          TEXT,            -- NULL = created by the user
  created_time       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  last_modified_time TEXT
);
CREATE INDEX table_meta_base ON table_meta(base_id);

CREATE TABLE field (
  id                 TEXT PRIMARY KEY,
  table_id           TEXT NOT NULL REFERENCES table_meta(id),
  name               TEXT NOT NULL,
  type               TEXT NOT NULL,   -- 'singleLineText', …
  cell_value_type    TEXT NOT NULL,   -- 'string', …
  db_field_type      TEXT NOT NULL,   -- 'TEXT', …
  db_field_name      TEXT NOT NULL,   -- c_<fieldId>
  options            TEXT,            -- JSON, per-type settings later
  is_primary         INTEGER NOT NULL DEFAULT 0,
  "order"            REAL NOT NULL,
  created_time       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  last_modified_time TEXT,
  UNIQUE (table_id, db_field_name)
);
CREATE INDEX field_table ON field(table_id);

CREATE TABLE base_node_folder (
  id                 TEXT PRIMARY KEY,
  base_id            TEXT NOT NULL REFERENCES base(id),
  name               TEXT NOT NULL,
  created_time       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  last_modified_time TEXT,
  UNIQUE (base_id, name)
);

CREATE TABLE base_node (
  id                 TEXT PRIMARY KEY,
  base_id            TEXT NOT NULL REFERENCES base(id),
  parent_id          TEXT REFERENCES base_node(id),  -- NULL = root
  resource_type      TEXT NOT NULL,                  -- 'folder' | 'table'
  resource_id        TEXT NOT NULL,
  "order"            REAL NOT NULL,
  UNIQUE (base_id, resource_type, resource_id)
);
CREATE INDEX base_node_parent ON base_node(base_id, parent_id);
