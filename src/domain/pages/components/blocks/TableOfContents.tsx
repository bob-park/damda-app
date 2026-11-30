import { useState } from 'react';

import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { buildOutline } from '@/utils/outline';

import { createReactBlockSpec, useEditorChange } from '@blocknote/react';

/** The page's headings as links, kept up to date as the page changes. */
export const createTableOfContents = createReactBlockSpec(
  { type: 'toc', propSchema: {}, content: 'none' },
  {
    render: function TableOfContents({ editor }) {
      // state
      const [items, setItems] = useState(() => buildOutline(editor.document));

      // hooks
      const { t } = useI18n();

      useEditorChange(() => setItems(buildOutline(editor.document)), editor);

      // handle
      const handleSelect = (id: string) => {
        editor.setTextCursorPosition(id, 'start');
        editor.focus();
        document.querySelector(`[data-id="${CSS.escape(id)}"]`)?.scrollIntoView({
          block: 'start',
          behavior: window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth',
        });
      };

      return (
        <nav aria-label={t.outline.title} contentEditable={false} className="flex w-full flex-col py-1 select-none">
          {items.length === 0 ? (
            <p className="text-muted">{t.outline.empty}</p>
          ) : (
            items.map((item) => (
              <button
                key={item.id}
                type="button"
                title={item.text}
                style={{ paddingLeft: (item.level - 1) * 16 }}
                className="text-muted hover:text-primary cursor-pointer truncate py-0.5 text-left underline-offset-2 hover:underline"
                onClick={() => handleSelect(item.id)}
              >
                {item.text}
              </button>
            ))
          )}
        </nav>
      );
    },
  },
);
