import { keepPreviousData, useQuery } from '@tanstack/react-query';

import { listSearchTags, searchPages } from '@/domain/search/apis/search';
import type { RowTag, SearchHit } from '@/domain/search/apis/search.dto';
import { useStore } from '@/shared/store/rootStore';

const NO_HITS: SearchHit[] = [];
const NO_TAGS: RowTag[] = [];

/** Pages of the workspace on screen that match `query` and carry every tag in `tagNames`. */
export function useSearch(query: string, tagNames: string[]) {
  const workspaceId = useStore((s) => s.workspaceId);

  // Nothing to search for: no query runs.
  const enabled = workspaceId !== undefined && (query.trim() !== '' || tagNames.length > 0);

  const { data, isFetching } = useQuery<SearchHit[]>({
    queryKey: ['search', workspaceId, query, tagNames],
    queryFn: () => searchPages({ workspaceId: workspaceId ?? '', query, tagNames }),
    enabled,
    // Results follow edits made since the last search.
    staleTime: 0,
    // Keep the last results on screen while the next ones load, so the list does not blink.
    placeholderData: keepPreviousData,
  });

  // `keepPreviousData` would otherwise leave the last results under an emptied input, where
  // Enter would open one of them.
  return { hits: enabled ? (data ?? NO_HITS) : NO_HITS, isLoading: isFetching };
}

/** The tags of the workspace's database rows, fresh each time the search opens. */
export function useSearchTags(enabled: boolean) {
  const workspaceId = useStore((s) => s.workspaceId);

  const { data } = useQuery<RowTag[]>({
    queryKey: ['search', 'tags', workspaceId],
    queryFn: () => listSearchTags(workspaceId ?? ''),
    enabled: enabled && workspaceId !== undefined,
    staleTime: 0,
  });

  return { tags: data ?? NO_TAGS };
}
