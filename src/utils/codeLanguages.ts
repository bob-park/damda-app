/** A code block language as the editor lists it. */
export interface CodeLanguage {
  name: string;
  aliases?: string[];
}

export interface CodeLanguageMatch {
  key: string;
  name: string;
}

/**
 * The languages whose name, key or an alias contains the typed text (case-insensitive). An
 * exact match comes first, then names that start with the text, then the rest; within each,
 * the editor's own order. Empty text lists every language.
 */
export function matchLanguages(languages: Record<string, CodeLanguage>, text: string): CodeLanguageMatch[] {
  const needle = text.trim().toLowerCase();
  const all = Object.entries(languages).map(([key, language]) => ({ key, name: language.name, language }));

  if (!needle) {
    return all.map(({ key, name }) => ({ key, name }));
  }

  const rank = ({ key, name, language }: (typeof all)[number]) => {
    const words = [name, key, ...(language.aliases ?? [])].map((word) => word.toLowerCase());

    if (words.includes(needle)) {
      return 0;
    }

    if (name.toLowerCase().startsWith(needle)) {
      return 1;
    }

    return words.some((word) => word.includes(needle)) ? 2 : undefined;
  };

  return all
    .flatMap((item) => {
      const order = rank(item);

      return order === undefined ? [] : [{ key: item.key, name: item.name, order }];
    })
    .sort((a, b) => a.order - b.order)
    .map(({ key, name }) => ({ key, name }));
}
