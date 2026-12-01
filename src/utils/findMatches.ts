export interface MatchRange {
  from: number;
  to: number;
}

/** Where `query` occurs in `text`, ignoring case: in order, never overlapping. */
export function findMatches(text: string, query: string): MatchRange[] {
  if (query === '') {
    return [];
  }

  // A regex, not `toLowerCase().indexOf`: lowercasing can change a string's length (İ), and
  // the offsets must index the text as given.
  const pattern = new RegExp(query.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), 'gi');

  return Array.from(text.matchAll(pattern), (match) => ({ from: match.index, to: match.index + match[0].length }));
}

/**
 * Which match a new search starts on: the first at or after `pos` (the cursor), wrapping to
 * the first of all. -1 when there is none.
 */
export function startIndex(matches: MatchRange[], pos: number): number {
  const next = matches.findIndex((match) => match.from >= pos);

  return next === -1 && matches.length > 0 ? 0 : next;
}
