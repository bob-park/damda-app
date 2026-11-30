import { useRef, useState } from 'react';

import { saveAttachment } from '@/domain/pages/apis/pages';
import type { Page } from '@/domain/pages/apis/pages.dto';
import {
  useAttachmentUrl,
  usePageCoverUpdate,
  usePageIconUpdate,
  usePageRename,
  usePages,
} from '@/domain/pages/queries/pages';
import useAutosave from '@/shared/hooks/useAutosave';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';

import PageIcon, { imageIcon } from './PageIcon';

const SAVE_DELAY_MS = 1000;

/** The first user-perceived character, so one emoji stays one emoji. */
const firstGrapheme = (text: string) => [...new Intl.Segmenter().segment(text.trim())][0]?.segment;

/** Page icon and title above the editor. Both save on their own; there is no save button. */
interface PageTitleProps {
  page: Page;
  /** Enter in the title: move into the document. */
  onEnter: () => void;
}

export default function PageTitle({ page, onEnter }: PageTitleProps) {
  // ref
  const fileRef = useRef<HTMLInputElement>(null);
  const pickingRef = useRef<'cover' | 'icon'>('cover');

  // state
  const [title, setTitle] = useState(page.title);
  const [iconDraft, setIconDraft] = useState<string>();
  const [failedCover, setFailedCover] = useState<string>();

  // store
  const showError = useStore((s) => s.showError);

  // hooks
  const { t } = useI18n();

  // queries
  const { pages } = usePages();
  const { renamePage } = usePageRename();
  const { updatePageIcon } = usePageIconUpdate();
  const { updatePageCover } = usePageCoverUpdate();

  const { schedule } = useAutosave<string>((value) => renamePage({ id: page.id, title: value }), SAVE_DELAY_MS);

  // handle
  // The list cache follows icon changes; the loaded page is only the starting point.
  const meta = pages.find((item) => item.id === page.id);
  const icon = meta?.icon;
  const { url: coverUrl } = useAttachmentUrl(page.id, meta?.cover);

  const pickImage = (target: 'cover' | 'icon') => {
    pickingRef.current = target;
    fileRef.current?.click();
  };

  const handleFile = (file: File | undefined) => {
    if (!file) {
      return;
    }

    void saveAttachment(page.id, file)
      .then((stored) => {
        if (pickingRef.current === 'cover') {
          updatePageCover({ id: page.id, cover: stored });
        } else {
          updatePageIcon({ id: page.id, icon: imageIcon(stored) });
          setIconDraft(undefined);
        }
      })
      .catch(showError);
  };

  const commitIcon = () => {
    if (iconDraft !== undefined) {
      updatePageIcon({ id: page.id, icon: firstGrapheme(iconDraft) });
      setIconDraft(undefined);
    }
  };

  const LINK = 'text-muted hover:bg-subtle cursor-pointer rounded-lg px-2 py-1 text-[12px]';

  return (
    <div className="group/title flex flex-col items-start gap-2 px-[54px] pb-3">
      <input
        ref={fileRef}
        type="file"
        accept="image/*"
        hidden
        onChange={(e) => {
          handleFile(e.target.files?.[0]);
          e.target.value = '';
        }}
      />
      {coverUrl && failedCover !== coverUrl && (
        // A cover whose file is missing (not synced yet, or removed) simply does not show.
        <img
          src={coverUrl}
          alt=""
          className="h-[180px] w-full rounded-xl object-cover"
          onError={() => setFailedCover(coverUrl)}
        />
      )}
      <div className="flex items-end gap-1">
        {iconDraft === undefined ? (
          <button
            type="button"
            aria-label={t.pages.icon}
            title={t.pages.icon}
            className="text-muted hover:bg-subtle flex size-10 cursor-pointer items-center justify-center rounded-xl"
            onClick={() => setIconDraft(icon?.startsWith('attachment:') ? '' : (icon ?? ''))}
          >
            <PageIcon page={{ id: page.id, icon }} size={icon ? 28 : 22} />
          </button>
        ) : (
          <>
            <input
              autoFocus
              aria-label={t.pages.icon}
              value={iconDraft}
              className="border-base-300 bg-base-100 h-10 w-16 rounded-xl border text-center text-[24px]"
              onChange={(e) => setIconDraft(e.target.value)}
              onBlur={(e) => {
                // Moving to "Upload image" must not commit the half-typed emoji first.
                if (!e.relatedTarget?.closest('[data-icon-actions]')) {
                  commitIcon();
                }
              }}
              onKeyDown={(e) => {
                if (e.key === 'Enter' && !e.nativeEvent.isComposing) {
                  commitIcon();
                } else if (e.key === 'Escape') {
                  setIconDraft(undefined);
                }
              }}
            />
            <span data-icon-actions>
              {/* Keeps the emoji field focused: its blur would commit and remove this button
                  before the click landed (WKWebView does not focus a button on click). */}
              <button
                type="button"
                className={LINK}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => pickImage('icon')}
              >
                {t.pages.uploadIcon}
              </button>
            </span>
          </>
        )}
        {/* Shown on hover or keyboard focus, like the tree row actions. */}
        <span className="flex opacity-0 group-focus-within/title:opacity-100 group-hover/title:opacity-100">
          <button type="button" className={LINK} onClick={() => pickImage('cover')}>
            {meta?.cover ? t.pages.changeCover : t.pages.addCover}
          </button>
          {meta?.cover && (
            <button type="button" className={LINK} onClick={() => updatePageCover({ id: page.id })}>
              {t.pages.removeCover}
            </button>
          )}
        </span>
      </div>
      {/* A long title wraps. The hidden copy in the same grid cell gives the field its height. */}
      <div className="grid w-full text-[32px] leading-tight font-bold">
        <span aria-hidden="true" className="invisible col-start-1 row-start-1 break-words whitespace-pre-wrap">
          {title || t.pages.untitled}{' '}
        </span>
        <textarea
          aria-label={t.pages.title}
          rows={1}
          value={title}
          placeholder={t.pages.untitled}
          className="placeholder:text-muted col-start-1 row-start-1 w-full resize-none overflow-hidden rounded-lg bg-transparent break-words"
          onChange={(e) => {
            // A title is one line of text: a pasted line break becomes a space.
            const value = e.target.value.replace(/\s*\n\s*/g, ' ');

            setTitle(value);
            schedule(value);
          }}
          onKeyDown={(e) => {
            // Enter while composing Korean confirms the syllable; it must not leave the field.
            if (e.key === 'Enter' && !e.nativeEvent.isComposing) {
              e.preventDefault();
              onEnter();
            }
          }}
        />
      </div>
    </div>
  );
}
