import { type RefObject, useEffect, useMemo, useRef, useState } from 'react';

import { useQueryClient } from '@tanstack/react-query';

import { attachmentUrl, openAttachment, saveAttachment } from '@/domain/pages/apis/pages';
import type { Page } from '@/domain/pages/apis/pages.dto';
import { usePage, usePageContentSave, usePages } from '@/domain/pages/queries/pages';
import { openExternal } from '@/domain/settings/apis/settings';
import useAutosave from '@/shared/hooks/useAutosave';
import useResolvedTheme from '@/shared/hooks/useResolvedTheme';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';
import { parseRef, toRef } from '@/utils/attachmentRef';
import { normalizeFenceLanguages } from '@/utils/markdownFences';
import { buildOutline } from '@/utils/outline';
import { linkTarget } from '@/utils/pageLink';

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
import { damdaSlashItems } from './blocks/slashItems';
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
  const workspaceId = useStore((s) => s.workspaceId) ?? '';
  const openPage = useStore((s) => s.openPage);
  const openSearch = useStore((s) => s.openSearch);
  const showError = useStore((s) => s.showError);

  // hooks
  const { locale, t } = useI18n();
  const queryClient = useQueryClient();
  const theme = useResolvedTheme();

  // The dictionary is fixed when the tab opens: rebuilding the editor on a language change
  // would throw away what was typed since the page loaded.
  const editor = useCreateBlockNote({
    schema,
    extensions: [syntaxHighlighter],
    dropCursor: multiColumnDropCursor,
    dictionary: { ...locales[locale], multi_column: multiColumnLocales[locale] },
    initialContent: page.content.length > 0 ? (page.content as PartialBlock[]) : undefined,
    // Files live beside the page; content keeps a relative reference, resolved when shown.
    uploadFile: async (file) => toRef(page.id, await saveAttachment(page.id, file)),
    resolveFileUrl: async (url) => {
      const ref = parseRef(url);

      // A reference whose file is missing resolves to itself: the block shows its broken
      // state and the page still opens.
      return ref ? attachmentUrl(ref).catch(() => url) : url;
    },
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
  const { pages } = usePages();
  const { savePageContent } = usePageContentSave();

  const { schedule } = useAutosave<unknown[]>((content) => savePageContent({ id: page.id, content }), SAVE_DELAY_MS);

  // handle
  const handleChange = () => {
    schedule(editor.document);
    setOutline(buildOutline(editor.document));
  };

  /**
   * A link never navigates the webview. A page link opens that page, a web or mail link goes
   * to the default app, anything else does nothing.
   */
  const handleLinkClick = (e: React.MouseEvent) => {
    const anchor = e.target instanceof Element ? e.target.closest('a[href]') : undefined;

    if (!anchor || !anchor.closest('.bn-editor')) {
      return;
    }

    e.preventDefault();
    e.stopPropagation();

    const target = linkTarget(anchor.getAttribute('href') ?? '');

    if (target.kind === 'external') {
      void openExternal(target.url).catch(showError);
    } else if (target.kind === 'page' && pages.some((item) => item.id === target.id)) {
      openPage(target.id, e.metaKey);
    } else if (target.kind === 'page') {
      showError({ code: 'NOT_FOUND', message: `page ${target.id}` });
    }
  };

  /** Double-clicking a file block opens the file in its default app. */
  const handleDoubleClick = (e: React.MouseEvent) => {
    const target = e.target instanceof Element ? e.target : undefined;
    const blockId = target?.closest('[data-content-type="file"]')?.closest('[data-id]')?.getAttribute('data-id');
    const block = blockId ? editor.getBlock(blockId) : undefined;
    const ref = block?.type === 'file' ? parseRef(block.props.url) : undefined;

    if (ref) {
      void openAttachment(ref).catch(showError);
    }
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
        combineByGroup(
          getDefaultReactSlashMenuItems(editor),
          getMultiColumnSlashMenuItems(editor),
          damdaSlashItems({
            editor,
            t,
            page: { id: page.id, workspaceId },
            onPageCreated: () => {
              void queryClient.invalidateQueries({ queryKey: ['pages', 'list'] });
            },
          }),
        ),
        query,
      ),
    [editor, t, page.id, workspaceId, queryClient],
  );

  return (
    <div className="flex min-w-0 flex-1">
      <div ref={scrollerRef} className="relative min-w-0 flex-1 overflow-y-auto select-text">
        <div
          className="mx-auto w-full max-w-[860px] px-2 py-10"
          onClickCapture={handleLinkClick}
          onDoubleClick={handleDoubleClick}
        >
          <PageTitle page={page} onEnter={() => editor.focus()} onPickTag={openSearch} />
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
