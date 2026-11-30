import type { PageMeta } from '@/domain/pages/apis/pages.dto';
import type { Tag } from '@/domain/tags/apis/tags.dto';
import call from '@/shared/api';

export async function listTags(workspaceId: string) {
  return call<Tag[]>('list_tags', { workspaceId });
}

/** Creates the tag, or returns the existing one with that name. */
export async function createTag({ workspaceId, name }: { workspaceId: string; name: string }) {
  return call<Tag>('create_tag', { workspaceId, name });
}

export async function updateTag({ id, name, color }: { id: string; name?: string; color?: string }) {
  return call<Tag>('update_tag', { id, name, color });
}

export async function deleteTag(id: string) {
  return call<void>('delete_tag', { id });
}

export async function setPageTags({ pageId, tagIds }: { pageId: string; tagIds: string[] }) {
  return call<PageMeta>('set_page_tags', { pageId, tagIds });
}
