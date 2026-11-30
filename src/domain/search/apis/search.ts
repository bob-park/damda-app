import type { SearchHit } from '@/domain/search/apis/search.dto';
import call from '@/shared/api';

export async function searchPages({
  workspaceId,
  query,
  tagIds,
}: {
  workspaceId: string;
  query: string;
  tagIds: string[];
}) {
  return call<SearchHit[]>('search_pages', { workspaceId, query, tagIds });
}
