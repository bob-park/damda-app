/** Something the import can start from. Mirrors `domain::notion::Root` (src-tauri). */
export interface NotionRoot {
  id: string;
  kind: 'page' | 'database';
  title: string;
  icon?: string;
}

/** One line of the result. For a skipped page `text` is a code (`changedHere`, `elsewhere`). */
export interface ImportItem {
  page: string;
  text: string;
}

/** Mirrors `domain::notion::Report`. */
export interface ImportReport {
  pages: number;
  skipped: ImportItem[];
  notes: ImportItem[];
  cancelled: boolean;
  error?: string;
}

/** Mirrors `notion::Progress`: `done` of the `found` pages and databases; `found` grows while the import runs. */
export interface ImportProgress {
  done: number;
  found: number;
  current: string;
}
