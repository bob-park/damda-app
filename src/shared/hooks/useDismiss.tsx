import { type RefObject, useEffect, useRef } from 'react';

/**
 * Calls `onDismiss` when the user presses or focuses anything outside the given elements
 * while `active`. Popovers use this instead of closing on blur: in WKWebView a mouse click
 * does not focus a button, so a blur carries no `relatedTarget` and a popover that closed on
 * it would vanish before the click on one of its own buttons landed.
 */
export default function useDismiss(refs: RefObject<HTMLElement | null>[], active: boolean, onDismiss: () => void) {
  // ref
  const refsRef = useRef(refs);
  const onDismissRef = useRef(onDismiss);

  // useEffect
  useEffect(() => {
    refsRef.current = refs;
    onDismissRef.current = onDismiss;
  });

  useEffect(() => {
    if (!active) {
      return;
    }

    const handle = (e: Event) => {
      const target = e.target instanceof Node ? e.target : undefined;

      if (target && !refsRef.current.some((ref) => ref.current?.contains(target))) {
        onDismissRef.current();
      }
    };

    // Capture: the press must be seen even when what was pressed stops the event.
    document.addEventListener('pointerdown', handle, true);
    document.addEventListener('focusin', handle, true);

    return () => {
      document.removeEventListener('pointerdown', handle, true);
      document.removeEventListener('focusin', handle, true);
    };
  }, [active]);
}
