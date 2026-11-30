-- Workspaces, and pages recreated with the workspace they live in. The index is rebuilt
-- from the files at every start, so dropping the old rows loses nothing.
DROP TABLE pages;
CREATE TABLE workspaces (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  icon TEXT,
  position REAL NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE TABLE pages (
  id TEXT PRIMARY KEY,
  workspace_id TEXT NOT NULL,
  parent_id TEXT,
  title TEXT NOT NULL,
  icon TEXT,
  cover TEXT,
  kind TEXT NOT NULL,
  position REAL NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  trashed_at INTEGER
);
CREATE INDEX pages_parent ON pages (workspace_id, parent_id, position);
