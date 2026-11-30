import { useEffect } from 'react';

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import {
  discardConflict,
  getStorageStatus,
  listVersions,
  moveToIcloud,
  moveToLocal,
  restoreVersion,
} from '@/domain/storage/apis/storage';
import type { PageVersion, StorageStatus, VersionKind } from '@/domain/storage/apis/storage.dto';
import type { AppError } from '@/shared/api/common.dto';
import type { QueryMutationHandle } from '@/shared/queries';

import { listen } from '@tauri-apps/api/event';

/** Where the notes live. Mounted in every window; it also keeps that window's queries fresh. */
export function useStorageStatus() {
  const queryClient = useQueryClient();

  const { data } = useQuery<StorageStatus>({
    queryKey: ['storage', 'status'],
    queryFn: getStorageStatus,
  });

  useEffect(() => {
    // Either the folder itself changed, or pages in it did without this window doing it.
    const refetch = () => {
      void queryClient.invalidateQueries();
    };
    const unlisten = [listen('storage://changed', refetch), listen('storage://pages-changed', refetch)];

    return () => {
      unlisten.forEach((u) => {
        void u.then((fn) => fn());
      });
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

export function useMoveToLocal({ onSuccess, onError }: QueryMutationHandle<void> = {}) {
  const { mutate, isPending } = useMutation<void, AppError>({
    mutationKey: ['storage', 'moveToLocal'],
    mutationFn: moveToLocal,
    onSuccess: (data) => onSuccess?.(data),
    onError: (err) => onError?.(err),
  });

  return { moveToLocal: () => mutate(), isLoading: isPending };
}

const NO_VERSIONS: PageVersion[] = [];

/** Conflict copies or backups, newest first. */
export function useVersions(kind: VersionKind) {
  const { data } = useQuery<PageVersion[]>({
    queryKey: ['storage', 'versions', kind],
    queryFn: () => listVersions(kind),
  });

  return { versions: data ?? NO_VERSIONS };
}

export function useVersionRestore({ onSuccess, onError }: QueryMutationHandle<void> = {}) {
  const { mutate, isPending } = useMutation<void, AppError, { kindName: VersionKind; version: PageVersion }>({
    mutationKey: ['storage', 'versions', 'restore'],
    mutationFn: restoreVersion,
    onSuccess: (data) => onSuccess?.(data),
    onError: (err) => onError?.(err),
  });

  return { restoreVersion: mutate, isLoading: isPending };
}

export function useConflictDiscard({ onSuccess, onError }: QueryMutationHandle<void> = {}) {
  const { mutate, isPending } = useMutation<void, AppError, PageVersion>({
    mutationKey: ['storage', 'versions', 'discard'],
    mutationFn: discardConflict,
    onSuccess: (data) => onSuccess?.(data),
    onError: (err) => onError?.(err),
  });

  return { discardConflict: mutate, isLoading: isPending };
}
