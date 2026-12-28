-- Views (Teable: view). Each table gets a default grid view on first use; filter and sort are
-- JSON (FilterGroup / Vec<SortItem>), column_meta is a JSON map field id → { hidden }.
CREATE TABLE view (
  id                 TEXT PRIMARY KEY,
  table_id           TEXT NOT NULL REFERENCES table_meta(id),
  name               TEXT NOT NULL,
  type               TEXT NOT NULL,
  "order"            REAL NOT NULL,
  filter             TEXT,
  sort               TEXT,
  column_meta        TEXT NOT NULL DEFAULT '{}',
  created_time       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  last_modified_time TEXT
);
CREATE INDEX view_table ON view(table_id);
