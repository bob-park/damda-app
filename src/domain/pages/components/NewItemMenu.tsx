import { type KeyboardEvent, useRef, useState } from 'react';

import Icon from '@/shared/components/icon/Icon';
import { stepMenuFocus } from '@/shared/components/menu/menuKeys';
import useDismiss from '@/shared/hooks/useDismiss';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';

interface NewItemMenuProps {
  onNewPage: () => void;
  onNewDatabase: () => void;
}

/** The sidebar's one "New" button: it asks whether to make a page or a database. */
export default function NewItemMenu({ onNewPage, onNewDatabase }: NewItemMenuProps) {
  // ref
  const buttonRef = useRef<HTMLButtonElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);

  // state
  const [open, setOpen] = useState(false);

  // hooks
  const { t } = useI18n();

  useDismiss([menuRef, buttonRef], open, () => setOpen(false));

  // handle
  const close = () => {
    setOpen(false);
    buttonRef.current?.focus();
  };

  const handleKeyDown = (e: KeyboardEvent<HTMLElement>) => {
    if (e.key === 'Escape') {
      close();

      return;
    }

    stepMenuFocus(e);
  };

  const ITEMS = [
    { icon: 'page' as const, label: t.pages.newKinds.page, hint: t.pages.newKinds.pageHint, run: onNewPage },
    {
      icon: 'database' as const,
      label: t.pages.newKinds.database,
      hint: t.pages.newKinds.databaseHint,
      run: onNewDatabase,
    },
  ];

  return (
    <div className="relative shrink-0">
      <button
        ref={buttonRef}
        type="button"
        aria-haspopup="menu"
        aria-expanded={open}
        className="bg-accent-subtle text-primary flex h-7 w-full cursor-pointer items-center justify-center gap-1.5 rounded-lg px-1.5 font-semibold focus-visible:-outline-offset-2"
        onClick={() => setOpen((v) => !v)}
      >
        <Icon name="plus" size={14} />
        {t.pages.newItem}
      </button>
      {open && (
        <div
          ref={menuRef}
          role="menu"
          aria-label={t.pages.newItem}
          className="border-base-300 bg-card motion-safe:animate-pop absolute top-8 left-0 z-20 flex min-w-48 origin-top-left flex-col rounded-xl border p-1 shadow-lg"
          onKeyDown={handleKeyDown}
        >
          {ITEMS.map((item, i) => (
            <button
              key={item.icon}
              type="button"
              role="menuitem"
              autoFocus={i === 0}
              className="hover:bg-subtle flex cursor-pointer items-start gap-2 rounded-lg px-2.5 py-1.5 text-left"
              onClick={() => {
                setOpen(false);
                item.run();
              }}
            >
              <span className="mt-0.5 shrink-0" aria-hidden="true">
                <Icon name={item.icon} size={14} />
              </span>
              <span className="flex flex-col">
                <span className="font-semibold">{item.label}</span>
                <span className="text-muted text-[11px]">{item.hint}</span>
              </span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
