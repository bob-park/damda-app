import type { PageVersion, StorageStatus, VersionKind } from '@/domain/storage/apis/storage.dto';
import call from '@/shared/api';

export async function getStorageStatus() {
  return call<StorageStatus>('storage_status');
}

/** Copies the notes into iCloud Drive and switches to that folder. The local copy is kept. */
export async function moveToIcloud() {
  return call<void>('move_to_icloud');
}

/** Copies the notes back to this Mac and stops using iCloud Drive. The iCloud folder is kept. */
export async function moveToLocal() {
  return call<void>('move_to_local');
}

export async function listVersions(kindName: VersionKind) {
  return call<PageVersion[]>('list_versions', { kindName });
}

/** Makes a stored version the page again. The page as it is now becomes a backup. */
export async function restoreVersion({ kindName, version }: { kindName: VersionKind; version: PageVersion }) {
  return call<void>('restore_version', { kindName, ...version });
}

/** Drops a conflict copy: the page stays as it is. */
export async function discardConflict(version: PageVersion) {
  return call<void>('discard_conflict', { ...version });
}

/** Tells Rust the editor now shows this page's file as it is; see `storage::tracker`. */
export async function ackPageChange(id: string) {
  return call<void>('ack_page_change', { id });
}
