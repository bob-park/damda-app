import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { tagStyle } from '@/utils/tagColors';

import { createReactBlockSpec } from '@blocknote/react';

/** Emoji a callout cycles through when its icon is clicked, each with the color that suits it. */
const KINDS = [
  { emoji: '💡', color: 'yellow' },
  { emoji: 'ℹ️', color: 'blue' },
  { emoji: '✅', color: 'green' },
  { emoji: '⚠️', color: 'orange' },
  { emoji: '❗', color: 'red' },
  { emoji: '📌', color: 'gray' },
] as const;

/** A highlighted box with an icon. Clicking the icon switches to the next kind. */
export const createCallout = createReactBlockSpec(
  {
    type: 'callout',
    propSchema: { emoji: { default: '💡' }, color: { default: 'yellow' } },
    content: 'inline',
  },
  {
    render: function Callout({ block, editor, contentRef }) {
      // hooks
      const { t } = useI18n();

      // handle
      const handleClick = () => {
        const next = KINDS[(KINDS.findIndex((kind) => kind.emoji === block.props.emoji) + 1) % KINDS.length];

        editor.updateBlock(block, { props: { emoji: next.emoji, color: next.color } });
      };

      return (
        <div className="flex w-full items-start gap-2 rounded-xl px-3 py-2.5" style={tagStyle(block.props.color)}>
          <button
            type="button"
            contentEditable={false}
            aria-label={t.editor.calloutIcon}
            title={t.editor.calloutIcon}
            className="flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-md select-none"
            onClick={handleClick}
          >
            {block.props.emoji}
          </button>
          <div ref={contentRef} className="min-w-0 flex-1" />
        </div>
      );
    },
  },
);
