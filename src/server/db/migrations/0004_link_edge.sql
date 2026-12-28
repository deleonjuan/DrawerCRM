-- Links between records. One row per direction: a link is stored under its field and again, swapped,
-- under the symmetric field, so reading a field is one indexed query.
CREATE TABLE link_edge (
  field_id       TEXT NOT NULL REFERENCES field(id),
  from_record_id TEXT NOT NULL,
  to_record_id   TEXT NOT NULL,
  "order"        REAL NOT NULL,
  PRIMARY KEY (field_id, from_record_id, to_record_id)
);
CREATE INDEX link_edge_to ON link_edge(field_id, to_record_id);
