import { MutationCache, QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { ReactQueryDevtools } from '@tanstack/react-query-devtools';

import type { AppError } from '@/shared/api/common.dto';
import { useStore } from '@/shared/store/rootStore';

import { QUERY_DEFAULTS } from './defaults';

// One client per window: each Tauri window is its own JS context.
export const queryClient = new QueryClient({
  // Every failed mutation (a setting that didn't save, …) is shown by ErrorAlert.
  mutationCache: new MutationCache({
    onError: (error) => useStore.getState().showError(error as unknown as AppError),
  }),
  defaultOptions: QUERY_DEFAULTS,
});

export default function RQProvider({ children }: Readonly<{ children: React.ReactNode }>) {
  return (
    <QueryClientProvider client={queryClient}>
      {children}
      {import.meta.env.DEV && <ReactQueryDevtools initialIsOpen={false} />}
    </QueryClientProvider>
  );
}
