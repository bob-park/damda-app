import { useEffect } from 'react';

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import { getStorageStatus, moveToIcloud } from '@/domain/storage/apis/storage';
import type { StorageStatus } from '@/domain/storage/apis/storage.dto';
import type { AppError } from '@/shared/api/common.dto';
import type { QueryMutationHandle } from '@/shared/queries';

import { listen } from '@tauri-apps/api/event';

/** Where the notes live. `storage://changed` means the folder itself changed: refetch everything. */
export function useStorageStatus() {
  const queryClient = useQueryClient();

  const { data } = useQuery<StorageStatus>({
    queryKey: ['storage', 'status'],
    queryFn: getStorageStatus,
  });

  useEffect(() => {
    const unlisten = listen('storage://changed', () => {
      void queryClient.invalidateQueries();
    });

    return () => {
      void unlisten.then((fn) => fn());
    };
  }, [queryClient]);

  return { status: data };
}

export function useMoveToIcloud({ onSuccess, onError }: QueryMutationHandle<void> = {}) {
  const { mutate, isPending } = useMutation<void, AppError>({
    mutationKey: ['storage', 'moveToIcloud'],
    mutationFn: moveToIcloud,
    onSuccess: (data) => onSuccess?.(data),
    onError: (err) => onError?.(err),
  });

  return { moveToIcloud: () => mutate(), isLoading: isPending };
}
