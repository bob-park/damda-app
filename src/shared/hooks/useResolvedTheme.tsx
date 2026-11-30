import { useSyncExternalStore } from 'react';

import { useThemePref } from '@/domain/settings/queries/settings';
import { resolveTheme } from '@/utils/theme';

const DARK_QUERY = '(prefers-color-scheme: dark)';

function subscribe(onChange: () => void) {
  const media = window.matchMedia(DARK_QUERY);

  media.addEventListener('change', onChange);

  return () => media.removeEventListener('change', onChange);
}

/** The theme actually shown: the stored preference, with `system` resolved against the OS. */
export default function useResolvedTheme(): 'light' | 'dark' {
  // hooks
  const prefersDark = useSyncExternalStore(subscribe, () => window.matchMedia(DARK_QUERY).matches);

  // queries
  const { theme } = useThemePref();

  return resolveTheme(theme, prefersDark);
}
