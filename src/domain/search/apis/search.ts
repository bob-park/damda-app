import type { RowTag, SearchHit } from '@/domain/search/apis/search.dto';
import call from '@/shared/api';

/** Pages that match `query` and carry every tag (by name) in `tagNames`. */
export async function searchPages({
  workspaceId,
  query,
  tagNames,
}: {
  workspaceId: string;
  query: string;
  tagNames: string[];
}) {
  return call<SearchHit[]>('search_pages', { workspaceId, query, tagNames });
}

/** The tags in use by the workspace's database rows, each name once. */
export async function listSearchTags(workspaceId: string) {
  return call<RowTag[]>('search_tags', { workspaceId });
}
