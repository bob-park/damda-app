/** Mirrors `domain::storage::StorageStatus` (src-tauri). */
export interface StorageStatus {
  mode: 'local' | 'icloud';
  availability: 'available' | 'noDrive' | 'noAccess';
  /** The notes folder in use. */
  path: string;
  /** Conflicts and saves waiting for the folder; the status row is red while above zero. */
  problems: number;
}
