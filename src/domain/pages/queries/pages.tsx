import { type QueryClient, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import {
  attachmentUrl,
  createDatabase,
  createPage,
  emptyTrash,
  getPage,
  listPages,
  listTrash,
  movePage,
  patchPageProperties,
  purgePage,
  renamePage,
  restorePage,
  savePageContent,
  setDatabase,
  setPageCover,
  setPageIcon,
  trashPage,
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

      // A page removed on another Mac comes back when text typed here is saved into it.
      const listed = queryClient.getQueryData<PageMeta[]>(pagesQueryKey(data.workspaceId));

      if (listed && !listed.some((page) => page.id === data.id)) {
        void queryClient.invalidateQueries({ queryKey: pagesQueryKey(data.workspaceId) });
      }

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

export const trashQueryKey = (workspaceId: string | undefined) => ['pages', 'trash', workspaceId];

/** The trash of the workspace on screen. */
export function useTrash() {
  const workspaceId = useStore((s) => s.workspaceId);

  const { data, isLoading } = useQuery<PageMeta[]>({
    queryKey: trashQueryKey(workspaceId),
    queryFn: () => listTrash(workspaceId ?? ''),
    enabled: workspaceId !== undefined,
  });

  return { pages: data ?? NO_PAGES, isLoading };
}

/** Trash, restore and purge change both the tree and the trash, so both lists are refetched. */
function useTrashMutation(
  key: string,
  mutationFn: (id: string) => Promise<string[]>,
  handle: QueryMutationHandle<string[]>,
) {
  const queryClient = useQueryClient();

  const { mutate, isPending } = useMutation<string[], AppError, string>({
    mutationKey: ['pages', key],
    mutationFn,
    onSuccess: (data) => {
      handle.onSuccess?.(data);
    },
    onError: (err) => {
      handle.onError?.(err);
    },
    // Also after a failure: emptying the trash may have deleted some pages before it stopped.
    onSettled: async () => {
      await queryClient.invalidateQueries({ queryKey: ['pages', 'list'] });
      await queryClient.invalidateQueries({ queryKey: ['pages', 'trash'] });
    },
  });

  return { mutate, isLoading: isPending };
}

export function usePageTrash(handle: QueryMutationHandle<string[]> = {}) {
  const { mutate, isLoading } = useTrashMutation('trash', trashPage, handle);

  return { trashPage: mutate, isLoading };
}

export function usePageRestore(handle: QueryMutationHandle<string[]> = {}) {
  const { mutate, isLoading } = useTrashMutation('restore', restorePage, handle);

  return { restorePage: mutate, isLoading };
}

export function useTrashEmpty(handle: QueryMutationHandle<string[]> = {}) {
  const { mutate, isLoading } = useTrashMutation('empty', emptyTrash, handle);

  return { emptyTrash: mutate, isLoading };
}

export function usePagePurge(handle: QueryMutationHandle<string[]> = {}) {
  const { mutate, isLoading } = useTrashMutation('purge', purgePage, handle);

  return { purgePage: mutate, isLoading };
}

export function usePageCoverUpdate({ onSuccess, onError }: QueryMutationHandle<PageMeta> = {}) {
  const queryClient = useQueryClient();

  const { mutate, isPending } = useMutation<PageMeta, AppError, { id: string; cover?: string }>({
    mutationKey: ['pages', 'cover', 'update'],
    mutationFn: setPageCover,
    onSuccess: (data) => {
      patchList(queryClient, data);

      onSuccess?.(data);
    },
    onError: (err) => {
      onError?.(err);
    },
  });

  return { updatePageCover: mutate, isLoading: isPending };
}

/** A loadable URL for one of a page's attachments; undefined while resolving or when there is no file. */
export function useAttachmentUrl(pageId: string, file: string | undefined) {
  const { data } = useQuery<string>({
    queryKey: ['pages', 'attachment', pageId, file],
    queryFn: () => attachmentUrl({ pageId, file: file ?? '' }),
    enabled: file !== undefined,
    staleTime: Infinity,
    retry: false,
  });

  return { url: file === undefined ? undefined : data };
}

export function useDatabaseCreate({ onSuccess, onError }: QueryMutationHandle<Page> = {}) {
  const queryClient = useQueryClient();

  const { mutate, isPending } = useMutation<Page, AppError, { parentId?: string; database: unknown }>({
    mutationKey: ['pages', 'database', 'create'],
    // In the workspace on screen.
    mutationFn: (args) => createDatabase({ workspaceId: useStore.getState().workspaceId ?? '', ...args }),
    onSuccess: async (data) => {
      await queryClient.invalidateQueries({ queryKey: ['pages', 'list'] });

      onSuccess?.(data);
    },
    onError: (err) => {
      onError?.(err);
    },
  });

  return { createDatabase: mutate, isLoading: isPending };
}

/** Saves a database definition and puts the saved page in the detail cache the view reads. */
export function useDatabaseUpdate({ onSuccess, onError }: QueryMutationHandle<Page> = {}) {
  const queryClient = useQueryClient();

  const { mutate, isPending } = useMutation<Page, AppError, { id: string; database: unknown }>({
    mutationKey: ['pages', 'database', 'update'],
    mutationFn: setDatabase,
    onMutate: ({ id, database }) => {
      // Shown at once: dragging a column or ticking a filter must not wait for the disk.
      queryClient.setQueryData<Page>(pageQueryKey(id), (prev) => prev && { ...prev, database });
    },
    onSuccess: (data) => {
      // An older reply must not overwrite a newer optimistic definition: while another save
      // of this kind is still on its way, the cache already shows what the user did last.
      if (queryClient.isMutating({ mutationKey: ['pages', 'database', 'update'] }) <= 1) {
        queryClient.setQueryData<Page>(pageQueryKey(data.id), data);
      }

      onSuccess?.(data);
    },
    onError: async (err, { id }) => {
      // The optimistic definition was not saved; show what is on disk.
      await queryClient.invalidateQueries({ queryKey: pageQueryKey(id) });

      onError?.(err);
    },
  });

  return { updateDatabase: mutate, isLoading: isPending };
}

/** Changes cells of a row. The row's entry in the page list is updated at once and confirmed by the reply. */
export function usePagePropertiesPatch({ onSuccess, onError }: QueryMutationHandle<PageMeta> = {}) {
  const queryClient = useQueryClient();

  const { mutate, isPending } = useMutation<PageMeta, AppError, { id: string; patch: Record<string, unknown> }>({
    mutationKey: ['pages', 'properties', 'patch'],
    mutationFn: patchPageProperties,
    onMutate: ({ id, patch }) => {
      queryClient.setQueriesData<PageMeta[]>({ queryKey: ['pages', 'list'] }, (prev) =>
        prev?.map((page) => {
          if (page.id !== id) {
            return page;
          }

          const properties = { ...page.properties };

          for (const [key, value] of Object.entries(patch)) {
            if (value === null) {
              delete properties[key];
            } else {
              properties[key] = value;
            }
          }

          return { ...page, properties };
        }),
      );
    },
    onSuccess: (data) => {
      // Same rule as for the definition: the last edit wins on screen, not the last reply.
      if (queryClient.isMutating({ mutationKey: ['pages', 'properties', 'patch'] }) <= 1) {
        patchList(queryClient, data);
      }

      onSuccess?.(data);
    },
    onError: async (err) => {
      await queryClient.invalidateQueries({ queryKey: ['pages', 'list'] });

      onError?.(err);
    },
  });

  return { patchProperties: mutate, isLoading: isPending };
}
