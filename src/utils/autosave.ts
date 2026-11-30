export interface Autosave<T> {
  /** Replaces the pending value and restarts the delay. */
  schedule: (value: T) => void;
  /** Saves a pending value now. Does nothing when there is none. */
  flush: () => void;
}

/** Debounced save: calls `save(value)` `delayMs` after the last `schedule(value)`. */
export function createAutosave<T>(save: (value: T) => void, delayMs: number): Autosave<T> {
  let pending: { value: T } | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const flush = () => {
    clearTimeout(timer);

    if (pending) {
      const { value } = pending;

      pending = undefined;
      save(value);
    }
  };

  return {
    schedule: (value) => {
      pending = { value };
      clearTimeout(timer);
      timer = setTimeout(flush, delayMs);
    },
    flush,
  };
}
