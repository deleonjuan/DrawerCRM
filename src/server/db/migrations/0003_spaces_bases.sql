-- Last place visited (Teable's user_last_visit; single user for now, a user_id column can join
-- later). The newest 'space' row is the space to reopen; a 'base' row's time is "last opened".
CREATE TABLE last_visit (
  resource_type      TEXT NOT NULL,          -- 'space' | 'base'
  resource_id        TEXT NOT NULL,
  parent_resource_id TEXT NOT NULL,          -- '' for spaces, the space id for bases
  last_visit_time    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  PRIMARY KEY (resource_type, resource_id)
);
CREATE INDEX last_visit_parent ON last_visit(resource_type, parent_resource_id, last_visit_time);
