import { useEffect, useRef, useState } from 'react';

import { type Autosave, createAutosave } from '@/utils/autosave';

import { listen } from '@tauri-apps/api/event';

/**
 * Calls `save(value)` `delayMs` after the last `schedule(value)`. `flush()` saves a pending value now.
 * Return the save's promise: a value whose save failed is kept and retried by the next flush.
 * A pending value is also flushed when the window loses focus or is hidden, when the app is
 * about to quit (`app://before-quit`), and on unmount.
 */
export default function useAutosave<T>(save: (value: T) => unknown, delayMs: number): Autosave<T> {
  // ref
  const saveRef = useRef(save);

  // state
  const [autosave] = useState(() => createAutosave<T>((value) => saveRef.current(value), delayMs));

  // useEffect
  useEffect(() => {
    saveRef.current = save;
  });

  useEffect(() => {
    const handleVisibilityChange = () => {
      if (document.visibilityState === 'hidden') {
        autosave.flush();
      }
    };

    window.addEventListener('blur', autosave.flush);
    document.addEventListener('visibilitychange', handleVisibilityChange);

    const unlisten = listen('app://before-quit', autosave.flush);

    return () => {
      window.removeEventListener('blur', autosave.flush);
      document.removeEventListener('visibilitychange', handleVisibilityChange);
      void unlisten.then((fn) => fn());
      autosave.flush();
    };
  }, [autosave]);

  return autosave;
}
