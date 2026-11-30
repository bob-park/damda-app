-- The tags of database rows, by name: the multi-select values of each row, written as their
-- option names. Rebuilt from the page files like every index; feeds the tag list of search.
CREATE TABLE row_tags (
  page_id TEXT NOT NULL,
  workspace_id TEXT NOT NULL,
  name TEXT NOT NULL,
  color TEXT NOT NULL,
  PRIMARY KEY (page_id, name)
);
CREATE INDEX row_tags_name ON row_tags (workspace_id, name);
