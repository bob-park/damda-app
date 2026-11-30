/** A stored version of a page: a conflict copy or a backup. Mirrors `storage::tracker::Version`. */
export interface PageVersion {
  workspaceId: string;
  pageId: string;
  /** When it was stored (unix ms). With the two ids it names the version. */
  at: number;
  title: string;
}

export type VersionKind = 'conflict' | 'backup';

/** Mirrors `domain::storage::StorageStatus` (src-tauri). */
export interface StorageStatus {
  mode: 'local' | 'icloud';
  availability: 'available' | 'noDrive' | 'noAccess';
  /** The notes folder in use. */
  path: string;
  /** Conflicts and saves waiting for the folder; the status row is red while above zero. */
  problems: number;
}
