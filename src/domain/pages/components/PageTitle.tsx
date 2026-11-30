import { useState } from 'react';

import type { Page } from '@/domain/pages/apis/pages.dto';
import { usePageIconUpdate, usePageRename, usePages } from '@/domain/pages/queries/pages';
import Icon from '@/shared/components/icon/Icon';
import useAutosave from '@/shared/hooks/useAutosave';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';

const SAVE_DELAY_MS = 1000;

/** The first user-perceived character, so one emoji stays one emoji. */
const firstGrapheme = (text: string) => [...new Intl.Segmenter().segment(text.trim())][0]?.segment;

/** Page icon and title above the editor. Both save on their own; there is no save button. */
export default function PageTitle({ page, onEnter }: { page: Page; onEnter: () => void }) {
  // state
  const [title, setTitle] = useState(page.title);
  const [iconDraft, setIconDraft] = useState<string>();

  // store
  const showError = useStore((s) => s.showError);

  // hooks
  const { t } = useI18n();

  // queries
  const { pages } = usePages();
  const { renamePage } = usePageRename({ onError: showError });
  const { updatePageIcon } = usePageIconUpdate({ onError: showError });

  const { schedule } = useAutosave<string>((value) => renamePage({ id: page.id, title: value }), SAVE_DELAY_MS);

  // handle
  // The list cache follows icon changes; the loaded page is only the starting point.
  const icon = pages.find((item) => item.id === page.id)?.icon;

  const commitIcon = () => {
    if (iconDraft !== undefined) {
      updatePageIcon({ id: page.id, icon: firstGrapheme(iconDraft) });
      setIconDraft(undefined);
    }
  };

  return (
    <div className="flex flex-col items-start gap-2 px-[54px] pb-3">
      {iconDraft === undefined ? (
        <button
          type="button"
          aria-label={t.pages.icon}
          title={t.pages.icon}
          className="text-muted hover:bg-subtle flex size-10 cursor-pointer items-center justify-center rounded-xl text-[28px]"
          onClick={() => setIconDraft(icon ?? '')}
        >
          {icon ?? <Icon name="page" size={22} />}
        </button>
      ) : (
        <input
          autoFocus
          aria-label={t.pages.icon}
          value={iconDraft}
          className="border-base-300 bg-base-100 h-10 w-16 rounded-xl border text-center text-[24px]"
          onChange={(e) => setIconDraft(e.target.value)}
          onBlur={commitIcon}
          onKeyDown={(e) => {
            if (e.key === 'Enter') {
              commitIcon();
            } else if (e.key === 'Escape') {
              setIconDraft(undefined);
            }
          }}
        />
      )}
      <input
        aria-label={t.pages.title}
        value={title}
        placeholder={t.pages.untitled}
        className="placeholder:text-muted w-full bg-transparent text-[32px] leading-tight font-bold outline-none"
        onChange={(e) => {
          setTitle(e.target.value);
          schedule(e.target.value);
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
  );
}
