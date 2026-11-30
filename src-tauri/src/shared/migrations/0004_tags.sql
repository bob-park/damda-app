-- Index of each workspace's tags.json and of the tag ids stored in page files.
CREATE TABLE tags (
  id TEXT PRIMARY KEY,
  workspace_id TEXT NOT NULL,
  name TEXT NOT NULL,
  color TEXT NOT NULL,
  position REAL NOT NULL
);
CREATE TABLE page_tags (
  page_id TEXT NOT NULL,
  tag_id TEXT NOT NULL,
  position INTEGER NOT NULL,
  PRIMARY KEY (page_id, tag_id)
);
CREATE INDEX page_tags_tag ON page_tags (tag_id);
