import { useState } from 'react';

import { fetchLinkPreview } from '@/domain/bookmarks/apis/bookmarks';
import { openExternal } from '@/domain/settings/apis/settings';
import Icon from '@/shared/components/icon/Icon';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';
import { linkTarget } from '@/utils/pageLink';

import { createReactBlockSpec } from '@blocknote/react';

/** `example.com` from a URL, or the text itself when it does not parse. */
function hostOf(url: string) {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}

/**
 * A link shown as a card with the page's title, description and icon. The preview is fetched
 * once, when the URL is set, and stored in the block, so the card also renders offline.
 */
export const createBookmark = createReactBlockSpec(
  {
    type: 'bookmark',
    propSchema: {
      url: { default: '' },
      title: { default: '' },
      description: { default: '' },
      icon: { default: '' },
    },
    content: 'none',
  },
  {
    render: function Bookmark({ block, editor }) {
      // state
      const [draft, setDraft] = useState('');
      const [isLoading, setIsLoading] = useState(false);
      const [iconFailed, setIconFailed] = useState(false);
      const [invalid, setInvalid] = useState(false);

      // store
      const showError = useStore((s) => s.showError);

      // hooks
      const { t } = useI18n();

      // handle
      const { url, title, description, icon } = block.props;

      const handleSubmit = () => {
        const next = draft.trim();

        // Only web links become bookmarks; anything else is left for the user to fix.
        if (linkTarget(next).kind !== 'external' || next.toLowerCase().startsWith('mailto:')) {
          setInvalid(true);

          return;
        }

        setIsLoading(true);
        void fetchLinkPreview(next)
          .catch(() => ({ url: next, title: undefined, description: undefined, icon: undefined }))
          .then((preview) => {
            // The block can be deleted while the preview loads; then there is nothing to fill in.
            if (editor.getBlock(block.id)) {
              editor.updateBlock(block, {
                props: {
                  url: next,
                  title: preview.title ?? '',
                  description: preview.description ?? '',
                  icon: preview.icon ?? '',
                },
              });
            }

            setIsLoading(false);
          });
      };

      if (!url) {
        return (
          <span className="flex w-full flex-col gap-1">
            <input
              autoFocus
              aria-label={t.editor.bookmarkUrl}
              placeholder={t.editor.bookmarkUrl}
              value={draft}
              disabled={isLoading}
              aria-invalid={invalid}
              aria-describedby={invalid ? `bookmark-error-${block.id}` : undefined}
              className="border-base-300 bg-base-100 h-9 w-full rounded-xl border px-3"
              onChange={(e) => {
                setDraft(e.target.value);
                setInvalid(false);
              }}
              onKeyDown={(e) => {
                // Typing here must not reach the editor's own shortcuts.
                e.stopPropagation();

                if (e.key === 'Enter' && !e.nativeEvent.isComposing) {
                  e.preventDefault();
                  handleSubmit();
                }
              }}
            />
            {invalid && (
              <span id={`bookmark-error-${block.id}`} role="alert" className="text-error text-[12px]">
                {t.editor.bookmarkInvalid}
              </span>
            )}
          </span>
        );
      }

      return (
        <button
          type="button"
          contentEditable={false}
          title={url}
          className="border-base-300 hover:bg-subtle flex w-full cursor-pointer items-center gap-3 rounded-xl border px-3.5 py-2.5 text-left select-none"
          onClick={() => {
            const target = linkTarget(url);

            if (target.kind === 'external') {
              void openExternal(target.url).catch(showError);
            }
          }}
        >
          <span className="flex min-w-0 flex-1 flex-col gap-0.5">
            <span className="truncate font-semibold" title={title || url}>
              {title || url}
            </span>
            {description && <span className="text-muted line-clamp-2 text-[13px]">{description}</span>}
            <span className="text-muted flex items-center gap-1.5 text-[12px]">
              {icon && !iconFailed ? (
                <img
                  src={icon}
                  alt=""
                  width={14}
                  height={14}
                  referrerPolicy="no-referrer"
                  className="size-3.5 shrink-0"
                  onError={() => setIconFailed(true)}
                />
              ) : (
                <Icon name="link" size={12} />
              )}
              <span className="truncate">{hostOf(url)}</span>
            </span>
          </span>
        </button>
      );
    },
  },
);
