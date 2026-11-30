export interface Autosave<T> {
  /** Replaces the pending value and restarts the delay. */
  schedule: (value: T) => void;
  /** Saves a pending value now. Does nothing when there is none. */
  flush: () => void;
  /** Whether a value is still waiting to be saved. */
  isPending: () => boolean;
}

/**
 * Debounced save: calls `save(value)` `delayMs` after the last `schedule(value)`.
 * When `save` returns a promise that rejects, the value becomes pending again (unless a newer
 * one was scheduled), so the next flush retries it instead of dropping the edit.
 */
export function createAutosave<T>(save: (value: T) => unknown, delayMs: number): Autosave<T> {
  let pending: { value: T } | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const flush = () => {
    clearTimeout(timer);

    if (pending) {
      const { value } = pending;

      pending = undefined;
      Promise.resolve(save(value)).catch(() => {
        pending ??= { value };
      });
    }
  };

  return {
    schedule: (value) => {
      pending = { value };
      clearTimeout(timer);
      timer = setTimeout(flush, delayMs);
    },
    flush,
    isPending: () => pending !== undefined,
  };
}
