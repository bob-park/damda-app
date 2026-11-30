import { type RefObject, useEffect, useMemo, useRef, useState } from 'react';

import type { Page } from '@/domain/pages/apis/pages.dto';
import { usePage, usePageContentSave } from '@/domain/pages/queries/pages';
import useAutosave from '@/shared/hooks/useAutosave';
import useResolvedTheme from '@/shared/hooks/useResolvedTheme';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';
import { normalizeFenceLanguages } from '@/utils/markdownFences';
import { buildOutline } from '@/utils/outline';

import { syntaxHighlighter } from '@blocknote/code-block';
import { type PartialBlock, combineByGroup, filterSuggestionItems } from '@blocknote/core';
import * as locales from '@blocknote/core/locales';
import { BlockNoteView } from '@blocknote/mantine';
import '@blocknote/mantine/style.css';
import { SuggestionMenuController, getDefaultReactSlashMenuItems, useCreateBlockNote } from '@blocknote/react';
import {
  getMultiColumnSlashMenuItems,
  multiColumnDropCursor,
  locales as multiColumnLocales,
} from '@blocknote/xl-multi-column';

import OutlinePanel from './OutlinePanel';
import PageTitle from './PageTitle';
import { codeBlock, schema } from './editorSchema';

const SAVE_DELAY_MS = 1000;
const CODE_BLOCK = '[data-content-type="codeBlock"]';

/** A copy button that follows the code block under the pointer. */
function CodeCopyButton({ scroller }: { scroller: RefObject<HTMLDivElement | null> }) {
  // state
  const [target, setTarget] = useState<{ block: Element; top: number; right: number }>();
  const [copied, setCopied] = useState(false);

  // hooks
  const { t } = useI18n();

  // useEffect
  useEffect(() => {
    const el = scroller.current;

    if (!el) {
      return;
    }

    const handleMouseOver = (e: MouseEvent) => {
      const over = e.target instanceof Element ? e.target : undefined;
      const block = over?.closest(CODE_BLOCK);

      if (block) {
        const box = block.getBoundingClientRect();
        const outer = el.getBoundingClientRect();

        setTarget((prev) => {
          if (prev?.block !== block) {
            setCopied(false);
          }

          return { block, top: box.top - outer.top + el.scrollTop + 6, right: outer.right - box.right + 6 };
        });
      } else if (!over?.closest('[data-code-copy]')) {
        setTarget(undefined);
      }
    };

    el.addEventListener('mouseover', handleMouseOver);

    return () => el.removeEventListener('mouseover', handleMouseOver);
  }, [scroller]);

  // handle
  const handleCopy = () => {
    void navigator.clipboard.writeText(target?.block.querySelector('code')?.textContent ?? '').then(() => {
      setCopied(true);
    });
  };

  if (!target) {
    return null;
  }

  return (
    <button
      type="button"
      data-code-copy
      style={{ top: target.top, right: target.right }}
      className="bg-base-100 text-base-content border-base-300 absolute z-10 cursor-pointer rounded-lg border px-2 py-1 text-[12px] select-none"
      onClick={handleCopy}
    >
      <span aria-live="polite">{copied ? t.editor.copied : t.editor.copy}</span>
    </button>
  );
}

function LoadedEditor({ page }: { page: Page }) {
  // ref
  const scrollerRef = useRef<HTMLDivElement>(null);

  // state
  const [outline, setOutline] = useState(() => buildOutline(page.content));

  // store
  const outlineCollapsed = useStore((s) => s.outlineCollapsed);

  // hooks
  const { locale } = useI18n();
  const theme = useResolvedTheme();

  // The dictionary is fixed when the tab opens: rebuilding the editor on a language change
  // would throw away what was typed since the page loaded.
  const editor = useCreateBlockNote({
    schema,
    extensions: [syntaxHighlighter],
    dropCursor: multiColumnDropCursor,
    dictionary: { ...locales[locale], multi_column: multiColumnLocales[locale] },
    initialContent: page.content.length > 0 ? (page.content as PartialBlock[]) : undefined,
    // Plain text is read as markdown (headings, lists, fenced code), except inside a code block.
    // Fence languages are mapped first: BlockNote throws on an alias such as `bash` or an
    // unknown language, and the paste would be lost.
    pasteHandler: ({ event, editor: target, defaultPasteHandler }) => {
      const data = event.clipboardData;
      const text = data?.getData('text/plain');
      const inCodeBlock = target.getTextCursorPosition().block.type === 'codeBlock';

      if (!text || inCodeBlock || data?.types.includes('text/html')) {
        return defaultPasteHandler();
      }

      target.pasteMarkdown(normalizeFenceLanguages(text, codeBlock.supportedLanguages, codeBlock.defaultLanguage));

      return true;
    },
  });

  // queries
  const { savePageContent } = usePageContentSave();

  const { schedule } = useAutosave<unknown[]>((content) => savePageContent({ id: page.id, content }), SAVE_DELAY_MS);

  // handle
  const handleChange = () => {
    schedule(editor.document);
    setOutline(buildOutline(editor.document));
  };

  const handleOutlineSelect = (id: string) => {
    editor.setTextCursorPosition(id, 'start');
    editor.focus();
    scrollerRef.current?.querySelector(`[data-id="${CSS.escape(id)}"]`)?.scrollIntoView({
      block: 'start',
      behavior: window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth',
    });
  };

  // memorize
  const getSlashMenuItems = useMemo(
    () => async (query: string) =>
      filterSuggestionItems(
        combineByGroup(getDefaultReactSlashMenuItems(editor), getMultiColumnSlashMenuItems(editor)),
        query,
      ),
    [editor],
  );

  return (
    <div className="flex min-w-0 flex-1">
      <div ref={scrollerRef} className="relative min-w-0 flex-1 overflow-y-auto select-text">
        <div className="mx-auto w-full max-w-[860px] px-2 py-10">
          <PageTitle page={page} onEnter={() => editor.focus()} />
          <BlockNoteView
            editor={editor}
            theme={theme}
            slashMenu={false}
            className="damda-editor"
            onChange={handleChange}
          >
            <SuggestionMenuController triggerCharacter="/" getItems={getSlashMenuItems} />
          </BlockNoteView>
        </div>
        <CodeCopyButton scroller={scrollerRef} />
      </div>
      {!outlineCollapsed && <OutlinePanel items={outline} scroller={scrollerRef} onSelect={handleOutlineSelect} />}
    </div>
  );
}

/** The open page: title, icon and block editor. Every change saves itself about a second later. */
export default function PageEditor({ pageId }: { pageId: string }) {
  // store
  const closeTab = useStore((s) => s.closeTab);
  const showError = useStore((s) => s.showError);

  // queries
  const { page, error } = usePage(pageId);

  // useEffect
  useEffect(() => {
    if (error?.code === 'NOT_FOUND') {
      closeTab(pageId);
    } else if (error) {
      showError(error);
    }
  }, [error, pageId, closeTab, showError]);

  // Nothing while loading: a local file read is too quick for a spinner to do anything but flash.
  if (!page) {
    return <div className="flex-1" />;
  }

  return <LoadedEditor page={page} />;
}
