-- A rebuildable index of the page files. No foreign key on parent_id:
-- files can arrive from another Mac in any order.
CREATE TABLE pages (
  id TEXT PRIMARY KEY,
  parent_id TEXT,
  title TEXT NOT NULL,
  icon TEXT,
  kind TEXT NOT NULL,
  position REAL NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  trashed_at INTEGER
);
CREATE INDEX pages_parent ON pages (parent_id, position);
