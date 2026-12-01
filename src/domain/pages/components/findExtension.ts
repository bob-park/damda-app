import { type MatchRange, findMatches, startIndex } from '@/utils/findMatches';

import { createExtension } from '@blocknote/core';
import { type EditorState, Plugin, PluginKey, TextSelection, type Transaction } from 'prosemirror-state';
import { Decoration, DecorationSet } from 'prosemirror-view';

import type { DamdaEditor } from './editorSchema';

interface FindState {
  query: string;
  /** Document positions, in order. */
  matches: MatchRange[];
  /** The match the find bar is on; -1 when there is none. */
  index: number;
  decorations: DecorationSet;
}

type FindMeta = { query: string } | { step: 1 | -1 };

export interface FindInfo {
  query: string;
  total: number;
  /** 1-based; 0 when nothing matches. */
  current: number;
}

const findKey = new PluginKey<FindState>('damda-find');
const NONE: FindState = { query: '', matches: [], index: -1, decorations: DecorationSet.empty };

/**
 * Matches block by block: inside one block a match crosses bold and link boundaries, and it
 * never runs from one block into the next.
 */
function collect(doc: EditorState['doc'], query: string): MatchRange[] {
  const found: MatchRange[] = [];

  if (query === '') {
    return found;
  }

  doc.descendants((node, pos) => {
    if (!node.isTextblock) {
      return true;
    }

    // One placeholder per non-text inline node keeps text offsets equal to positions.
    const text = node.textBetween(0, node.content.size, undefined, '￼');

    for (const match of findMatches(text, query)) {
      found.push({ from: pos + 1 + match.from, to: pos + 1 + match.to });
    }

    return false;
  });

  return found;
}

function build(doc: EditorState['doc'], query: string, matches: MatchRange[], index: number): FindState {
  if (query === '') {
    return NONE;
  }

  return {
    query,
    matches,
    index,
    decorations: DecorationSet.create(
      doc,
      matches.map((match, i) =>
        Decoration.inline(match.from, match.to, { class: i === index ? 'find-match find-current' : 'find-match' }),
      ),
    ),
  };
}

const plugin = new Plugin<FindState>({
  key: findKey,
  state: {
    init: () => NONE,
    apply(tr: Transaction, prev: FindState): FindState {
      const meta = tr.getMeta(findKey) as FindMeta | undefined;

      if (meta && 'query' in meta) {
        const matches = collect(tr.doc, meta.query);

        // From the cursor on, as the page reads: a search opened on selected text stays on it.
        return build(tr.doc, meta.query, matches, startIndex(matches, tr.selection.from));
      }

      if (meta && prev.matches.length > 0) {
        const count = prev.matches.length;

        return build(tr.doc, prev.query, prev.matches, (prev.index + meta.step + count) % count);
      }

      if (tr.docChanged && prev.query !== '') {
        const matches = collect(tr.doc, prev.query);

        return build(tr.doc, prev.query, matches, Math.min(Math.max(prev.index, 0), matches.length - 1));
      }

      return prev;
    },
  },
  props: {
    decorations: (state) => findKey.getState(state)?.decorations,
  },
});

/** Find in page: highlights matches as decorations. It never changes the document. */
export const findExtension = createExtension({ key: 'find', prosemirrorPlugins: [plugin] });

function send(editor: DamdaEditor, meta: FindMeta) {
  const view = editor.prosemirrorView;

  // Not an edit: no undo step.
  view.dispatch(view.state.tr.setMeta(findKey, meta).setMeta('addToHistory', false));
}

function reveal(editor: DamdaEditor, smooth: boolean) {
  editor.domElement?.querySelector('.find-current')?.scrollIntoView({
    block: 'center',
    behavior: smooth && !window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 'smooth' : 'auto',
  });
}

export function getFindInfo(editor: DamdaEditor): FindInfo {
  const state = findKey.getState(editor.prosemirrorState) ?? NONE;

  return { query: state.query, total: state.matches.length, current: state.index + 1 };
}

export function setFindQuery(editor: DamdaEditor, query: string) {
  send(editor, { query });
  // At once: a smooth scroll would restart on every keystroke.
  reveal(editor, false);
}

export function stepFind(editor: DamdaEditor, delta: 1 | -1) {
  send(editor, { step: delta });
  reveal(editor, true);
}

/** Clears the highlights and leaves the selection on the match the bar was on. */
export function closeFind(editor: DamdaEditor) {
  const view = editor.prosemirrorView;
  const state = findKey.getState(view.state) ?? NONE;
  const match = state.matches[state.index];
  const tr = view.state.tr.setMeta(findKey, { query: '' }).setMeta('addToHistory', false);

  if (match) {
    tr.setSelection(TextSelection.create(tr.doc, match.from, match.to));
  }

  view.dispatch(tr);
  editor.focus();
}
