import { codeBlockOptions } from '@blocknote/code-block';
import { BlockNoteSchema, createCodeBlockSpec } from '@blocknote/core';
import { withMultiColumn } from '@blocknote/xl-multi-column';

import { createBookmark } from './blocks/Bookmark';
import { createCallout } from './blocks/Callout';
import { createDatabaseBlock } from './blocks/DatabaseBlock';
import { createSubPage } from './blocks/SubPage';
import { createTableOfContents } from './blocks/TableOfContents';

/** A fenced block without a language is plain text, not the library default (JavaScript). */
export const codeBlock = { ...codeBlockOptions, defaultLanguage: 'text' };

/**
 * Default blocks, a code block with language list and highlighting, column blocks, and the
 * app's own: callout, table of contents, subpage link, bookmark.
 */
export const schema = withMultiColumn(
  BlockNoteSchema.create().extend({
    blockSpecs: {
      codeBlock: createCodeBlockSpec(codeBlock),
      callout: createCallout(),
      toc: createTableOfContents(),
      subPage: createSubPage(),
      bookmark: createBookmark(),
      database: createDatabaseBlock(),
    },
  }),
);

export type DamdaEditor = typeof schema.BlockNoteEditor;
