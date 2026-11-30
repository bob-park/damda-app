/**
 * The tags whose name contains the typed text (case-insensitive), names that start with it
 * first. Empty text matches nothing: the dialog then shows every tag as a chip anyway.
 */
export function matchingTags<T extends { name: string }>(tags: T[], text: string): T[] {
  const needle = text.trim().toLowerCase();

  if (!needle) {
    return [];
  }

  const found = tags.filter((tag) => tag.name.toLowerCase().includes(needle));
  const starts = (tag: T) => (tag.name.toLowerCase().startsWith(needle) ? 0 : 1);

  return found.sort((a, b) => starts(a) - starts(b));
}
