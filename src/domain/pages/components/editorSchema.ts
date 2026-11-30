import { codeBlockOptions } from '@blocknote/code-block';
import { BlockNoteSchema, createCodeBlockSpec } from '@blocknote/core';
import { withMultiColumn } from '@blocknote/xl-multi-column';

/** A fenced block without a language is plain text, not the library default (JavaScript). */
export const codeBlock = { ...codeBlockOptions, defaultLanguage: 'text' };

/** Default blocks, plus a code block with language list and highlighting, plus column blocks. */
export const schema = withMultiColumn(
  BlockNoteSchema.create().extend({
    blockSpecs: {
      codeBlock: createCodeBlockSpec(codeBlock),
    },
  }),
);

export type DamdaEditor = typeof schema.BlockNoteEditor;
