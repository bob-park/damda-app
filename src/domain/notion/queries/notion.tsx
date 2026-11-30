import { useEffect, useState } from 'react';

import { useMutation } from '@tanstack/react-query';

import {
  type ImportRequest,
  cancelNotionImport,
  listNotionRoots,
  startNotionImport,
} from '@/domain/notion/apis/notion';
import type { ImportProgress, ImportReport, NotionRoot } from '@/domain/notion/apis/notion.dto';
import type { AppError } from '@/shared/api/common.dto';
import type { QueryMutationHandle } from '@/shared/queries';

import { listen } from '@tauri-apps/api/event';

export function useNotionRoots({ onSuccess, onError }: QueryMutationHandle<NotionRoot[]> = {}) {
  const { mutate, data, error, isPending } = useMutation<NotionRoot[], AppError, string>({
    mutationKey: ['notion', 'roots'],
    mutationFn: listNotionRoots,
    onSuccess: (found) => onSuccess?.(found),
    onError: (err) => onError?.(err),
  });

  return { findRoots: mutate, roots: data, error, isLoading: isPending };
}

/** Runs an import and follows it: the progress while it runs, the report when it is done. */
export function useNotionImport() {
  const [progress, setProgress] = useState<ImportProgress>();
  const [report, setReport] = useState<ImportReport>();
  const [isRunning, setIsRunning] = useState(false);

  const { mutate, error } = useMutation<void, AppError, ImportRequest>({
    mutationKey: ['notion', 'import'],
    mutationFn: startNotionImport,
    onMutate: () => {
      setProgress(undefined);
      setReport(undefined);
      setIsRunning(true);
    },
    onError: () => setIsRunning(false),
  });

  useEffect(() => {
    const unlisten = [
      listen<ImportProgress>('import://progress', (e) => setProgress(e.payload)),
      listen<ImportReport>('import://done', (e) => {
        setReport(e.payload);
        setIsRunning(false);
      }),
    ];

    return () => {
      unlisten.forEach((u) => {
        void u.then((fn) => fn());
      });
    };
  }, []);

  return {
    startImport: mutate,
    cancelImport: () => {
      void cancelNotionImport();
    },
    progress,
    report,
    error,
    isRunning,
  };
}
