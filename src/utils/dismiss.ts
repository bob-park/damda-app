/** What `leavesPopover` needs of a DOM node. */
export interface Containing {
  contains: (other: never) => boolean;
}

/**
 * Whether a press or a focus change on `target` means the user left a popover whose parts are
 * `insides` (the popover and the button that opens it).
 *
 * A focus change to an element that holds a part is not leaving: WebKit does not focus a
 * clicked button, it focuses the nearest focusable ancestor (a tree row, say), and that happens
 * before the click on the popover's own item lands.
 */
export function leavesPopover<T extends Containing>(
  target: T | undefined,
  insides: T[],
  kind: 'press' | 'focus',
): boolean {
  if (!target) {
    return false;
  }

  const contains = (outer: T, inner: T) => (outer.contains as (other: T) => boolean)(inner);

  if (insides.some((inside) => contains(inside, target))) {
    return false;
  }

  return kind === 'press' || !insides.some((inside) => contains(target, inside));
}
