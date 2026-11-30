import type { Page, PageMeta } from '@/domain/pages/apis/pages.dto';
import call from '@/shared/api';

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
export async function purgePage(id: string) {
  return call<string[]>('purge_page', { id });
}
