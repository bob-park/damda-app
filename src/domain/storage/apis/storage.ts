import type { StorageStatus } from '@/domain/storage/apis/storage.dto';
import call from '@/shared/api';

export async function getStorageStatus() {
  return call<StorageStatus>('storage_status');
}

/** Copies the notes into iCloud Drive and switches to that folder. The local copy is kept. */
export async function moveToIcloud() {
  return call<void>('move_to_icloud');
}
