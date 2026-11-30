import type { KeyboardEvent } from 'react';

/**
 * Arrow-key navigation for a `role="menu"` container: moves focus between its enabled items
 * (`menuitem`, `menuitemradio`), wrapping around. Returns true when it handled the key.
 */
export function stepMenuFocus(e: KeyboardEvent<HTMLElement>): boolean {
  const step = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;

  if (!step) {
    return false;
  }

  e.preventDefault();

  const items = [...e.currentTarget.querySelectorAll<HTMLElement>('[role^="menuitem"]:not(:disabled)')];
  const index = items.findIndex((item) => item === document.activeElement);

  items[(index + step + items.length) % items.length]?.focus();

  return true;
}
