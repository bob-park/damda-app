import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import type { PageMeta } from '@/domain/pages/apis/pages.dto';
import { pagesQueryKey } from '@/domain/pages/queries/pages';
import { createTag, deleteTag, listTags, setPageTags, updateTag } from '@/domain/tags/apis/tags';
import type { Tag } from '@/domain/tags/apis/tags.dto';
import type { AppError } from '@/shared/api/common.dto';
import type { QueryMutationHandle } from '@/shared/queries';
import { useStore } from '@/shared/store/rootStore';

export const tagsQueryKey = (workspaceId: string | undefined) => ['tags', 'list', workspaceId];

const NO_TAGS: Tag[] = [];

/** The tags of the workspace on screen. */
export function useTags() {
  const workspaceId = useStore((s) => s.workspaceId);

  const { data, isLoading } = useQuery<Tag[]>({
    queryKey: tagsQueryKey(workspaceId),
    queryFn: () => listTags(workspaceId ?? ''),
    enabled: workspaceId !== undefined,
  });

  return { tags: data ?? NO_TAGS, isLoading };
}

export function useTagCreate({ onSuccess, onError }: QueryMutationHandle<Tag> = {}) {
  const queryClient = useQueryClient();

  const { mutate, isPending } = useMutation<Tag, AppError, string>({
    mutationKey: ['tags', 'create'],
    mutationFn: (name) => createTag({ workspaceId: useStore.getState().workspaceId ?? '', name }),
    onSuccess: async (data) => {
      await queryClient.invalidateQueries({ queryKey: ['tags', 'list'] });

      onSuccess?.(data);
    },
    onError: (err) => {
      onError?.(err);
    },
  });

  return { createTag: mutate, isLoading: isPending };
}

export function useTagUpdate({ onSuccess, onError }: QueryMutationHandle<Tag> = {}) {
  const queryClient = useQueryClient();

  const { mutate, isPending } = useMutation<Tag, AppError, { id: string; name?: string; color?: string }>({
    mutationKey: ['tags', 'update'],
    mutationFn: updateTag,
    onSuccess: async (data) => {
      await queryClient.invalidateQueries({ queryKey: ['tags', 'list'] });

      onSuccess?.(data);
    },
    onError: (err) => {
      onError?.(err);
    },
  });

  return { updateTag: mutate, isLoading: isPending };
}

export function useTagDelete({ onSuccess, onError }: QueryMutationHandle<string> = {}) {
  const queryClient = useQueryClient();

  const { mutate, isPending } = useMutation<void, AppError, string>({
    mutationKey: ['tags', 'delete'],
    mutationFn: deleteTag,
    onSuccess: async (_, id) => {
      // The tag is gone from the pages too.
      await queryClient.invalidateQueries({ queryKey: ['tags', 'list'] });
      await queryClient.invalidateQueries({ queryKey: ['pages', 'list'] });

      onSuccess?.(id);
    },
    onError: (err) => {
      onError?.(err);
    },
  });

  return { deleteTag: mutate, isLoading: isPending };
}

export function usePageTagsUpdate({ onSuccess, onError }: QueryMutationHandle<PageMeta> = {}) {
  const queryClient = useQueryClient();

  const { mutate, isPending } = useMutation<PageMeta, AppError, { pageId: string; tagIds: string[] }>({
    mutationKey: ['tags', 'page', 'update'],
    mutationFn: setPageTags,
    onSuccess: (data) => {
      queryClient.setQueryData<PageMeta[]>(pagesQueryKey(data.workspaceId), (prev) =>
        prev?.map((page) => (page.id === data.id ? data : page)),
      );

      onSuccess?.(data);
    },
    onError: (err) => {
      onError?.(err);
    },
  });

  return { updatePageTags: mutate, isLoading: isPending };
}
