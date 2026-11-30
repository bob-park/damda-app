import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import { createWorkspace, deleteWorkspace, listWorkspaces, renameWorkspace } from '@/domain/workspaces/apis/workspaces';
import type { Workspace } from '@/domain/workspaces/apis/workspaces.dto';
import type { AppError } from '@/shared/api/common.dto';
import type { QueryMutationHandle } from '@/shared/queries';

export const WORKSPACES_QUERY_KEY = ['workspaces', 'list'];

const NO_WORKSPACES: Workspace[] = [];

export function useWorkspaces() {
  const { data, isLoading, isSuccess } = useQuery<Workspace[]>({
    queryKey: WORKSPACES_QUERY_KEY,
    queryFn: listWorkspaces,
  });

  return { workspaces: data ?? NO_WORKSPACES, isLoading, isSuccess };
}

export function useWorkspaceCreate({ onSuccess, onError }: QueryMutationHandle<Workspace> = {}) {
  const queryClient = useQueryClient();

  const { mutate, isPending } = useMutation<Workspace, AppError, string>({
    mutationKey: ['workspaces', 'create'],
    mutationFn: createWorkspace,
    onSuccess: (data) => {
      queryClient.setQueryData<Workspace[]>(WORKSPACES_QUERY_KEY, (prev) => [...(prev ?? []), data]);

      onSuccess?.(data);
    },
    onError: (err) => {
      onError?.(err);
    },
  });

  return { createWorkspace: mutate, isLoading: isPending };
}

export function useWorkspaceRename({ onSuccess, onError }: QueryMutationHandle<Workspace> = {}) {
  const queryClient = useQueryClient();

  const { mutate, isPending } = useMutation<Workspace, AppError, { id: string; name: string }>({
    mutationKey: ['workspaces', 'rename'],
    mutationFn: renameWorkspace,
    onSuccess: (data) => {
      queryClient.setQueryData<Workspace[]>(WORKSPACES_QUERY_KEY, (prev) =>
        prev?.map((ws) => (ws.id === data.id ? data : ws)),
      );

      onSuccess?.(data);
    },
    onError: (err) => {
      onError?.(err);
    },
  });

  return { renameWorkspace: mutate, isLoading: isPending };
}

export function useWorkspaceDelete({ onSuccess, onError }: QueryMutationHandle<string> = {}) {
  const queryClient = useQueryClient();

  const { mutate, isPending } = useMutation<void, AppError, string>({
    mutationKey: ['workspaces', 'delete'],
    mutationFn: deleteWorkspace,
    onSuccess: (_, id) => {
      queryClient.setQueryData<Workspace[]>(WORKSPACES_QUERY_KEY, (prev) => prev?.filter((ws) => ws.id !== id));

      onSuccess?.(id);
    },
    onError: (err) => {
      onError?.(err);
    },
  });

  return { deleteWorkspace: mutate, isLoading: isPending };
}
