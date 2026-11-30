import { keepPreviousData, useQuery } from '@tanstack/react-query';

import { searchPages } from '@/domain/search/apis/search';
import type { SearchHit } from '@/domain/search/apis/search.dto';
import { useStore } from '@/shared/store/rootStore';

const NO_HITS: SearchHit[] = [];

/** Pages of the workspace on screen that match `query` and carry every tag in `tagIds`. */
export function useSearch(query: string, tagIds: string[]) {
  const workspaceId = useStore((s) => s.workspaceId);

  // Nothing to search for: no query runs.
  const enabled = workspaceId !== undefined && (query.trim() !== '' || tagIds.length > 0);

  const { data, isFetching } = useQuery<SearchHit[]>({
    queryKey: ['search', workspaceId, query, tagIds],
    queryFn: () => searchPages({ workspaceId: workspaceId ?? '', query, tagIds }),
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
