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
