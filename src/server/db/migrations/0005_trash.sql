-- Trash: deleting marks things instead of removing them. Everything removed by one user action
-- shares a batch id, so restoring is "clear the marks of this batch" (see services/trash_service.rs).
ALTER TABLE space      ADD COLUMN deleted_time  TEXT;
ALTER TABLE space      ADD COLUMN deleted_batch TEXT;
ALTER TABLE base       ADD COLUMN deleted_time  TEXT;
ALTER TABLE base       ADD COLUMN deleted_batch TEXT;
ALTER TABLE table_meta ADD COLUMN deleted_time  TEXT;
ALTER TABLE table_meta ADD COLUMN deleted_batch TEXT;
ALTER TABLE field      ADD COLUMN deleted_time  TEXT;
ALTER TABLE field      ADD COLUMN deleted_batch TEXT;

-- Folder names are unique only among folders that aren't in the trash (a rebuild: SQLite can't
-- drop the old table-level UNIQUE).
CREATE TABLE base_node_folder_new (
  id                 TEXT PRIMARY KEY,
  base_id            TEXT NOT NULL REFERENCES base(id),
  name               TEXT NOT NULL,
  created_time       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  last_modified_time TEXT,
  deleted_time       TEXT,
  deleted_batch      TEXT
);
INSERT INTO base_node_folder_new (id, base_id, name, created_time, last_modified_time)
  SELECT id, base_id, name, created_time, last_modified_time FROM base_node_folder;
DROP TABLE base_node_folder;
ALTER TABLE base_node_folder_new RENAME TO base_node_folder;
CREATE UNIQUE INDEX base_node_folder_name ON base_node_folder(base_id, name) WHERE deleted_time IS NULL;

CREATE TABLE trash_batch (
  id            TEXT PRIMARY KEY,
  space_id      TEXT NOT NULL,
  base_id       TEXT,
  resource_type TEXT NOT NULL,   -- 'record' | 'field' | 'table' | 'folder' | 'base' | 'space'
  resource_id   TEXT NOT NULL,   -- the table for records, the field, table, folder, base or space
  table_id      TEXT,            -- for records and fields
  name          TEXT NOT NULL,   -- snapshot for display
  count         INTEGER NOT NULL DEFAULT 1,
  deleted_time  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
