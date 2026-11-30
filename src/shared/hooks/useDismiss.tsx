import { type RefObject, useEffect, useRef } from 'react';

import { leavesPopover } from '@/utils/dismiss';

/**
 * Calls `onDismiss` when the user presses or focuses anything outside the given elements
 * while `active` (see `leavesPopover` for what counts). Popovers use this instead of closing on blur: in WKWebView a mouse click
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

    const handle = (kind: 'press' | 'focus') => (e: Event) => {
      const target = e.target instanceof Node ? e.target : undefined;
      const insides = refsRef.current.flatMap((ref) => (ref.current ? [ref.current] : []));

      if (leavesPopover<Node>(target, insides, kind)) {
        onDismissRef.current();
      }
    };
    const onPress = handle('press');
    const onFocus = handle('focus');

    // Capture: the press must be seen even when what was pressed stops the event.
    document.addEventListener('pointerdown', onPress, true);
    document.addEventListener('focusin', onFocus, true);

    return () => {
      document.removeEventListener('pointerdown', onPress, true);
      document.removeEventListener('focusin', onFocus, true);
    };
  }, [active]);
}
