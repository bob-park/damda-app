import { type RefObject, useEffect, useState } from 'react';

import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import type { OutlineItem } from '@/utils/outline';

import cx from 'classnames';

/** A heading counts as "current" once it is within this many pixels of the top of the view. */
const TOP_OFFSET = 32;

interface OutlinePanelProps {
  items: OutlineItem[];
  /** The scrolling element that holds the editor. */
  scroller: RefObject<HTMLDivElement | null>;
  onSelect: (id: string) => void;
}

/** The page's headings, right of the editor. Hides itself in a narrow window. */
export default function OutlinePanel({ items, scroller, onSelect }: OutlinePanelProps) {
  // state
  const [currentId, setCurrentId] = useState<string>();

  // hooks
  const { t } = useI18n();

  // useEffect
  useEffect(() => {
    const el = scroller.current;

    if (!el) {
      return;
    }

    const update = () => {
      const top = el.getBoundingClientRect().top + TOP_OFFSET;
      let current = items[0]?.id;

      // The last heading that has reached the top of the view.
      for (const item of items) {
        const block = el.querySelector(`[data-id="${CSS.escape(item.id)}"]`);

        if (block && block.getBoundingClientRect().top <= top) {
          current = item.id;
        }
      }

      setCurrentId(current);
    };

    update();
    el.addEventListener('scroll', update, { passive: true });

    return () => el.removeEventListener('scroll', update);
  }, [items, scroller]);

  return (
    <nav
      aria-label={t.outline.title}
      className="border-base-300 hidden w-[170px] shrink-0 flex-col gap-1 overflow-y-auto border-l px-2 py-4 select-none min-[1000px]:flex"
    >
      <h2 className="text-muted px-2 pb-1 text-[11px] font-semibold tracking-wide uppercase">{t.outline.title}</h2>
      {items.length === 0 ? (
        <p className="text-muted px-2">{t.outline.empty}</p>
      ) : (
        items.map((item) => (
          <button
            key={item.id}
            type="button"
            aria-current={item.id === currentId ? 'true' : undefined}
            title={item.text}
            style={{ paddingLeft: 8 + (item.level - 1) * 10 }}
            className={cx('hover:bg-subtle shrink-0 cursor-pointer truncate rounded-lg py-1 pr-2 text-left', {
              'text-primary font-semibold': item.id === currentId,
              'text-muted': item.id !== currentId,
            })}
            onClick={() => onSelect(item.id)}
          >
            {item.text}
          </button>
        ))
      )}
    </nav>
  );
}
