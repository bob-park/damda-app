/**
 * React Query defaults for every window. `networkMode: 'always'`: commands go to the Rust half
 * of this app, never over the network. The library default (`online`) would pause every save
 * without an error while the Mac is offline.
 */
export const QUERY_DEFAULTS = {
  queries: {
    networkMode: 'always',
    refetchOnWindowFocus: false,
    retryOnMount: true,
    staleTime: 60 * 1_000,
    gcTime: 120 * 1_000,
  },
  mutations: {
    networkMode: 'always',
  },
} as const;
