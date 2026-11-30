/** Tag color names, mirroring `COLORS` in src-tauri/src/domain/tags/model.rs. */
export const TAG_COLORS = ['gray', 'brown', 'orange', 'yellow', 'green', 'blue', 'purple', 'pink', 'red'] as const;

export type TagColor = (typeof TAG_COLORS)[number];

/**
 * Inline style for a tag chip. The values are CSS variables defined per theme in
 * `globals.css`; a color name this version does not know (a newer file) shows as gray.
 */
export function tagStyle(color: string): { backgroundColor: string; color: string } {
  const known = TAG_COLORS.find((name) => name === color) ?? 'gray';

  return { backgroundColor: `var(--tag-${known}-bg)`, color: `var(--tag-${known}-fg)` };
}
