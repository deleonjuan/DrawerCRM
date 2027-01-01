-- Notes, calls and meetings logged on a record (and, later, its comments). No foreign key: records
-- live in tables created at runtime; entries are removed with the record when it is purged.
CREATE TABLE record_entry (
  id                 TEXT PRIMARY KEY,
  table_id           TEXT NOT NULL,
  record_id          TEXT NOT NULL,
  kind               TEXT NOT NULL,   -- 'note' | 'call' | 'meeting' | 'comment'
  title              TEXT,
  body               TEXT NOT NULL,
  occurred_time      TEXT NOT NULL,   -- when it happened (the user's own date and time)
  created_time       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  last_modified_time TEXT
);
CREATE INDEX record_entry_record ON record_entry(table_id, record_id, occurred_time);
