type Languages = Record<string, { aliases?: string[] }>;

const FENCE = /^(\s*)(`{3,}|~{3,})(\s*)([^\s`]*)(.*)$/;

/**
 * Rewrites the language of every opening code fence to a key of `languages`: an alias becomes
 * its key, an unknown language becomes `fallback`. The editor only accepts language keys.
 */
export function normalizeFenceLanguages(markdown: string, languages: Languages, fallback: string): string {
  const keyOf = new Map<string, string>();

  for (const [key, { aliases = [] }] of Object.entries(languages)) {
    for (const name of [key, ...aliases]) {
      keyOf.set(name.toLowerCase(), key);
    }
  }

  // The fence that opened the current code block, if we are inside one.
  let open: string | undefined;

  return markdown
    .split('\n')
    .map((line) => {
      const match = FENCE.exec(line);

      if (!match) {
        return line;
      }

      const [, indent, fence, gap, language, rest] = match;

      if (open) {
        // Only a bare fence of the same kind, at least as long, closes the block.
        if (fence.startsWith(open) && !language && !rest.trim()) {
          open = undefined;
        }

        return line;
      }

      open = fence;

      return language ? `${indent}${fence}${gap}${keyOf.get(language.toLowerCase()) ?? fallback}${rest}` : line;
    })
    .join('\n');
}
