import { type QueryClient, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import {
  createPage,
  getPage,
  listPages,
  movePage,
  renamePage,
  savePageContent,
  setPageIcon,
} from '@/domain/pages/apis/pages';
import type { Page, PageMeta } from '@/domain/pages/apis/pages.dto';
import type { AppError } from '@/shared/api/common.dto';
import type { QueryMutationHandle } from '@/shared/queries';
import { useStore } from '@/shared/store/rootStore';

export const pagesQueryKey = (workspaceId: string | undefined) => ['pages', 'list', workspaceId];
export const pageQueryKey = (id: string) => ['pages', 'detail', id];

const NO_PAGES: PageMeta[] = [];

/** Replaces one entry of the cached list with the meta a command returned. */
function patchList(queryClient: QueryClient, meta: PageMeta) {
  queryClient.setQueryData<PageMeta[]>(pagesQueryKey(meta.workspaceId), (prev) =>
    prev?.map((page) => (page.id === meta.id ? meta : page)),
  );
}

/** The pages of the workspace on screen. */
export function usePages() {
  const workspaceId = useStore((s) => s.workspaceId);

  const { data, isLoading, isSuccess } = useQuery<PageMeta[]>({
    queryKey: pagesQueryKey(workspaceId),
    queryFn: () => listPages(workspaceId ?? ''),
    enabled: workspaceId !== undefined,
  });

  return { pages: data ?? NO_PAGES, isLoading, isSuccess };
}

/** Loads the file fresh every time a tab opens, and never refetches under the cursor. */
export function usePage(id: string) {
  const { data, isLoading, error } = useQuery<Page, AppError>({
    queryKey: pageQueryKey(id),
    queryFn: () => getPage(id),
    staleTime: Infinity,
    gcTime: 0,
    retry: false,
  });

  return { page: data, isLoading, error };
}

export function usePageCreate({ onSuccess, onError }: QueryMutationHandle<Page> = {}) {
  const queryClient = useQueryClient();

  const { mutate, isPending } = useMutation<Page, AppError, string | undefined>({
    mutationKey: ['pages', 'create'],
    // In the workspace on screen.
    mutationFn: (parentId) => createPage({ workspaceId: useStore.getState().workspaceId ?? '', parentId }),
    onSuccess: async (data) => {
      await queryClient.invalidateQueries({ queryKey: ['pages', 'list'] });

      onSuccess?.(data);
    },
    onError: (err) => {
      onError?.(err);
    },
  });

  return { createPage: mutate, isLoading: isPending };
}

/** Returns the promise so autosave can keep the title when a save fails. */
export function usePageRename({ onSuccess, onError }: QueryMutationHandle<PageMeta> = {}) {
  const queryClient = useQueryClient();

  const { mutateAsync, isPending } = useMutation<PageMeta, AppError, { id: string; title: string }>({
    mutationKey: ['pages', 'rename'],
    mutationFn: renamePage,
    onSuccess: (data) => {
      patchList(queryClient, data);

      onSuccess?.(data);
    },
    onError: (err) => {
      onError?.(err);
    },
  });

  return { renamePage: mutateAsync, isLoading: isPending };
}

export function usePageIconUpdate({ onSuccess, onError }: QueryMutationHandle<PageMeta> = {}) {
  const queryClient = useQueryClient();

  const { mutate, isPending } = useMutation<PageMeta, AppError, { id: string; icon?: string }>({
    mutationKey: ['pages', 'icon', 'update'],
    mutationFn: setPageIcon,
    onSuccess: (data) => {
      patchList(queryClient, data);

      onSuccess?.(data);
    },
    onError: (err) => {
      onError?.(err);
    },
  });

  return { updatePageIcon: mutate, isLoading: isPending };
}

/** Does not write into the detail cache: the editor already holds the newer document. */
export function usePageContentSave({ onSuccess, onError }: QueryMutationHandle<PageMeta> = {}) {
  const queryClient = useQueryClient();

  const { mutateAsync, isPending } = useMutation<PageMeta, AppError, { id: string; content: unknown[] }>({
    mutationKey: ['pages', 'content', 'save'],
    mutationFn: savePageContent,
    onSuccess: (data) => {
      patchList(queryClient, data);

      onSuccess?.(data);
    },
    onError: (err) => {
      onError?.(err);
    },
  });

  return { savePageContent: mutateAsync, isLoading: isPending };
}

export function usePageMove({ onSuccess, onError }: QueryMutationHandle<PageMeta> = {}) {
  const queryClient = useQueryClient();

  const { mutate, isPending } = useMutation<PageMeta, AppError, { id: string; parentId?: string; beforeId?: string }>({
    mutationKey: ['pages', 'move'],
    mutationFn: movePage,
    onSuccess: async (data) => {
      // A move can renumber siblings, so the whole list is refetched.
      await queryClient.invalidateQueries({ queryKey: pagesQueryKey(data.workspaceId) });

      onSuccess?.(data);
    },
    onError: (err) => {
      onError?.(err);
    },
  });

  return { movePage: mutate, isLoading: isPending };
}
