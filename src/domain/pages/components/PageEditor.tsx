import { type RefObject, useCallback, useEffect, useMemo, useRef, useState } from 'react';

import { useQueryClient } from '@tanstack/react-query';

import { fetchLinkPreview } from '@/domain/bookmarks/apis/bookmarks';
import { attachmentUrl, openAttachment, saveAttachment } from '@/domain/pages/apis/pages';
import type { Page } from '@/domain/pages/apis/pages.dto';
import { pageQueryKey, usePage, usePageContentSave, usePages } from '@/domain/pages/queries/pages';
import { openExternal } from '@/domain/settings/apis/settings';
import { ackPageChange } from '@/domain/storage/apis/storage';
import useAutosave from '@/shared/hooks/useAutosave';
import useResolvedTheme from '@/shared/hooks/useResolvedTheme';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';
import { parseRef, toRef } from '@/utils/attachmentRef';
import { normalizeFenceLanguages } from '@/utils/markdownFences';
import { type OutlineItem, buildOutline } from '@/utils/outline';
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
import { listen } from '@tauri-apps/api/event';

import CodeLanguageMenu from './CodeLanguageMenu';
import FindBar from './FindBar';
import OutlinePanel from './OutlinePanel';
import PageTitle from './PageTitle';
import { damdaSlashItems } from './blocks/slashItems';
import RowProperties from './database/RowProperties';
import { codeBlock, schema } from './editorSchema';
import { findExtension, setFindQuery } from './findExtension';

const SAVE_DELAY_MS = 1000;
/** How long the "make it a bookmark" offer stays after a web address is pasted. */
const BOOKMARK_OFFER_MS = 8000;

interface BookmarkOffer {
  blockId: string;
  url: string;
}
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

function LoadedEditor({ page, onReload }: { page: Page; onReload: () => void }) {
  // ref
  const scrollerRef = useRef<HTMLDivElement>(null);
  // The editor is created once; its paste handler reaches the current setter through this.
  const offerRef = useRef<(offer: BookmarkOffer) => void>(() => undefined);

  // state
  // Unset until the first edit: until then the outline is read from the editor (see below).
  const [outline, setOutline] = useState<OutlineItem[]>();
  const [offer, setOffer] = useState<BookmarkOffer>();
  // The find bar's focus tick (see `FindBar`); unset while the bar is closed.
  const [find, setFind] = useState<number>();

  // store
  const outlineCollapsed = useStore((s) => s.outlineCollapsed);
  const workspaceId = useStore((s) => s.workspaceId) ?? '';
  const openPage = useStore((s) => s.openPage);
  const showError = useStore((s) => s.showError);

  // hooks
  const { locale, t } = useI18n();
  const queryClient = useQueryClient();
  const theme = useResolvedTheme();

  // The dictionary is fixed when the tab opens: rebuilding the editor on a language change
  // would throw away what was typed since the page loaded.
  const editor = useCreateBlockNote({
    schema,
    extensions: [syntaxHighlighter, findExtension],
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

      // A web address pasted on its own, into an empty paragraph: paste it as a link as usual,
      // and offer to make it a bookmark card instead.
      const block = target.getTextCursorPosition().block;
      const url = text.trim();
      const isEmptyParagraph = block.type === 'paragraph' && Array.isArray(block.content) && block.content.length === 0;

      if (isEmptyParagraph && /^https?:\/\/\S+$/i.test(url)) {
        offerRef.current({ blockId: block.id, url });

        return defaultPasteHandler();
      }

      target.pasteMarkdown(normalizeFenceLanguages(text, codeBlock.supportedLanguages, codeBlock.defaultLanguage));

      return true;
    },
  });

  // queries
  const { pages } = usePages();
  const { savePageContent } = usePageContentSave();

  const { schedule, isPending } = useAutosave<unknown[]>(
    (content) => savePageContent({ id: page.id, content }),
    SAVE_DELAY_MS,
  );

  // useEffect
  useEffect(() => {
    // This editor shows the file as it is now; see `storage::tracker` (Rust).
    void ackPageChange(page.id);

    // Another Mac changed this page. With nothing typed and unsaved, show the new text.
    // Otherwise keep typing: the save keeps the other version as a conflict copy.
    const unlisten = listen<string[]>('storage://pages-changed', (e) => {
      if (e.payload.includes(page.id) && !isPending()) {
        onReload();
      }
    });

    return () => {
      void unlisten.then((fn) => fn());
    };
  }, [page.id, isPending, onReload]);

  useEffect(() => {
    offerRef.current = setOffer;
  }, []);

  useEffect(() => {
    // The offer goes away on its own; it must not sit over the page.
    if (!offer) {
      return;
    }

    const timer = setTimeout(() => setOffer(undefined), BOOKMARK_OFFER_MS);

    return () => clearTimeout(timer);
  }, [offer]);

  const findOpen = find !== undefined;

  useEffect(() => {
    // ⌘F finds in this page. `code` as well, for a Korean input source.
    const handleKeyDown = (e: KeyboardEvent) => {
      // Not with Control: ⌃⌘F is the system's full-screen shortcut.
      const isFind = e.metaKey && !e.ctrlKey && !e.shiftKey && !e.altKey && (e.key === 'f' || e.code === 'KeyF');

      if (!isFind || useStore.getState().search) {
        return;
      }

      e.preventDefault();

      const selected = editor.getSelectedText();

      // The bar opens on what is selected, when that is a word or a phrase.
      if (!findOpen && selected.trim() !== '' && !selected.includes('\n')) {
        setFindQuery(editor, selected);
      }

      setFind((tick) => (tick ?? 0) + 1);
    };

    window.addEventListener('keydown', handleKeyDown);

    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [editor, findOpen]);

  // handle
  const rowMeta = pages.find((item) => item.id === page.id);
  const rowOf = pages.find((item) => item.id === rowMeta?.parentId && item.kind === 'database')?.id;

  // From the editor, not from the stored content: blocks written without ids (a Notion import)
  // get theirs when the editor opens, and the outline finds a heading by its id.
  const openedOutline = useMemo(() => buildOutline(editor.document), [editor]);

  const handleChange = () => {
    schedule(editor.document);
    setOutline(buildOutline(editor.document));
  };

  const handleMakeBookmark = () => {
    if (!offer) {
      return;
    }

    const { blockId, url } = offer;

    setOffer(undefined);

    if (!editor.getBlock(blockId)) {
      return;
    }

    editor.updateBlock(blockId, { type: 'bookmark', props: { url } });
    void fetchLinkPreview(url)
      .then((preview) => {
        if (editor.getBlock(blockId)) {
          editor.updateBlock(blockId, {
            type: 'bookmark',
            props: {
              url,
              title: preview.title ?? '',
              description: preview.description ?? '',
              icon: preview.icon ?? '',
            },
          });
        }
      })
      // Without a preview the card shows the address alone.
      .catch(() => undefined);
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
            onError: showError,
            onPageCreated: () => {
              void queryClient.invalidateQueries({ queryKey: ['pages', 'list'] });
            },
          }),
        ),
        query,
      ),
    [editor, t, page.id, workspaceId, queryClient, showError],
  );

  return (
    <div className="@container flex min-w-0 flex-1">
      <div ref={scrollerRef} className="relative flex min-w-0 flex-1 flex-col overflow-y-auto select-text">
        <div
          className="mx-auto w-full max-w-[1100px] shrink-0 px-2 py-10"
          onClickCapture={handleLinkClick}
          onDoubleClick={handleDoubleClick}
        >
          <PageTitle page={page} onEnter={() => editor.focus()} />
          {/* A row of a database shows its properties between the title and the text. */}
          {rowOf && rowMeta && <RowProperties row={rowMeta} databaseId={rowOf} />}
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
        <CodeLanguageMenu
          scroller={scrollerRef}
          languages={codeBlock.supportedLanguages}
          onChoose={(blockId, language) => {
            editor.updateBlock(blockId, { props: { language } });
          }}
        />
        {/* `mt-auto`: on a page shorter than the window these still sit at the bottom. */}
        <div className="pointer-events-none sticky bottom-4 mt-auto flex shrink-0 flex-col items-center gap-2 px-4 pb-4">
          {offer && (
            <button
              type="button"
              className="border-base-300 bg-card text-primary motion-safe:animate-pop pointer-events-auto cursor-pointer rounded-xl border px-3.5 py-2 font-semibold shadow-lg select-none"
              onClick={handleMakeBookmark}
            >
              {t.editor.makeBookmark}
            </button>
          )}
          {findOpen && <FindBar editor={editor} focusTick={find} onClose={() => setFind(undefined)} />}
        </div>
      </div>
      {!outlineCollapsed && (
        <OutlinePanel items={outline ?? openedOutline} scroller={scrollerRef} onSelect={handleOutlineSelect} />
      )}
    </div>
  );
}

/** The open page: title, icon and block editor. Every change saves itself about a second later. */
export default function PageEditor({ pageId }: { pageId: string }) {
  // store
  const closeTab = useStore((s) => s.closeTab);
  const showError = useStore((s) => s.showError);

  // state
  // Bumped to build the editor again from the page file.
  const [nonce, setNonce] = useState(0);

  // hooks
  const queryClient = useQueryClient();

  // queries
  const { page, error } = usePage(pageId);

  // handle
  const handleReload = useCallback(() => {
    void queryClient.refetchQueries({ queryKey: pageQueryKey(pageId) }).then(() => setNonce((n) => n + 1));
  }, [queryClient, pageId]);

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

  return <LoadedEditor key={nonce} page={page} onReload={handleReload} />;
}
