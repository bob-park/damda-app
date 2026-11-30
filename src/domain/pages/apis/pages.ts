import type { Page, PageMeta } from '@/domain/pages/apis/pages.dto';
import call from '@/shared/api';

import { convertFileSrc } from '@tauri-apps/api/core';

export async function listPages(workspaceId: string) {
  return call<PageMeta[]>('list_pages', { workspaceId });
}

export async function getPage(id: string) {
  return call<Page>('get_page', { id });
}

export async function createPage({ workspaceId, parentId }: { workspaceId: string; parentId?: string }) {
  return call<Page>('create_page', { workspaceId, parentId });
}

export async function renamePage({ id, title }: { id: string; title: string }) {
  return call<PageMeta>('rename_page', { id, title });
}

export async function setPageIcon({ id, icon }: { id: string; icon?: string }) {
  return call<PageMeta>('set_page_icon', { id, icon });
}

export async function savePageContent({ id, content }: { id: string; content: unknown[] }) {
  return call<PageMeta>('save_page_content', { id, content });
}

export async function movePage({ id, parentId, beforeId }: { id: string; parentId?: string; beforeId?: string }) {
  return call<PageMeta>('move_page', { id, parentId, beforeId });
}

/** Moves the page and its subpages to the trash; returns the ids it moved. */
export async function trashPage(id: string) {
  return call<string[]>('trash_page', { id });
}

export async function restorePage(id: string) {
  return call<string[]>('restore_page', { id });
}

/** The top page of each thing that was moved to the trash, newest first. */
export async function listTrash(workspaceId: string) {
  return call<PageMeta[]>('list_trash', { workspaceId });
}

/** Deletes a trashed page and its subpages for good. */
/** Deletes everything in the workspace's trash for good; returns the ids it deleted. */
export async function emptyTrash(workspaceId: string) {
  return call<string[]>('empty_trash', { workspaceId });
}

export async function purgePage(id: string) {
  return call<string[]>('purge_page', { id });
}

/** Stores a file for the page and returns the stored file name. The bytes go as the raw body. */
export async function saveAttachment(pageId: string, file: File) {
  return call<string>('save_attachment', new Uint8Array(await file.arrayBuffer()), {
    headers: { 'x-page-id': pageId, 'x-file-name': encodeURIComponent(file.name) },
  });
}

/** A URL the webview can load the attachment from (asset protocol). */
export async function attachmentUrl({ pageId, file }: { pageId: string; file: string }) {
  return convertFileSrc(await call<string>('attachment_path', { pageId, file }));
}

/** Opens the attachment in the Mac's default app for it. */
export async function openAttachment({ pageId, file }: { pageId: string; file: string }) {
  return call<void>('open_attachment', { pageId, file });
}

export async function setPageCover({ id, cover }: { id: string; cover?: string }) {
  return call<PageMeta>('set_page_cover', { id, cover });
}

/** Creates a database page with the given definition. Its rows are its child pages. */
export async function createDatabase({
  workspaceId,
  parentId,
  database,
}: {
  workspaceId: string;
  parentId?: string;
  database: unknown;
}) {
  return call<Page>('create_database', { workspaceId, parentId, database });
}

export async function setDatabase({ id, database }: { id: string; database: unknown }) {
  return call<Page>('set_database', { id, database });
}

/** Merges values into a row: keys in `patch` replace the stored ones, `null` removes a key. */
export async function patchPageProperties({ id, patch }: { id: string; patch: Record<string, unknown> }) {
  return call<PageMeta>('patch_page_properties', { id, patch });
}
