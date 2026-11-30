import { type KeyboardEvent, type RefObject, useEffect, useRef, useState } from 'react';

import useDismiss from '@/shared/hooks/useDismiss';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { type CodeLanguage, matchLanguages } from '@/utils/codeLanguages';

import cx from 'classnames';

interface CodeLanguageMenuProps {
  /** The editor's scroll container: the menu is placed inside it and listens for presses on it. */
  scroller: RefObject<HTMLDivElement | null>;
  languages: Record<string, CodeLanguage>;
  /** Sets the language of the code block with this id. */
  onChoose: (blockId: string, language: string) => void;
}

interface Target {
  /** The label that opened the list; focus goes back to it. */
  select: HTMLSelectElement;
  blockId: string;
  current: string;
  top: number;
  left: number;
}

const CODE_SELECT = '[data-content-type="codeBlock"] select';

/**
 * The language list of a code block, opened from the label in the block's corner. That label is
 * BlockNote's own `<select>`, but WKWebView does not open a select that sits inside the editable
 * area, so its press is taken over here and answered with a list of our own, with a search.
 */
export default function CodeLanguageMenu({ scroller, languages, onChoose }: CodeLanguageMenuProps) {
  // ref
  const menuRef = useRef<HTMLDivElement>(null);

  // state
  const [target, setTarget] = useState<Target>();
  const [text, setText] = useState('');
  const [active, setActive] = useState(0);

  // hooks
  const { t } = useI18n();

  useDismiss([menuRef], target !== undefined, () => setTarget(undefined));

  // useEffect
  useEffect(() => {
    const el = scroller.current;

    if (!el) {
      return;
    }

    const open = (e: Event) => {
      const select = e.target instanceof Element ? e.target.closest<HTMLSelectElement>(CODE_SELECT) : undefined;
      const blockId = select?.closest('[data-id]')?.getAttribute('data-id');

      if (!select || !blockId) {
        return;
      }

      // Ours instead of the native list.
      e.preventDefault();
      e.stopPropagation();

      const box = select.getBoundingClientRect();
      const outer = el.getBoundingClientRect();

      setText('');
      setActive(0);
      setTarget({
        select,
        blockId,
        current: select.value,
        top: box.bottom - outer.top + el.scrollTop + 4,
        left: box.left - outer.left,
      });
    };

    const handleKeyDown = (e: globalThis.KeyboardEvent) => {
      if (e.key === 'Enter' || e.key === ' ' || e.key === 'ArrowDown') {
        open(e);
      }
    };

    // Capture: before ProseMirror, which would put the caret in the block instead.
    el.addEventListener('mousedown', open, true);
    el.addEventListener('keydown', handleKeyDown, true);

    return () => {
      el.removeEventListener('mousedown', open, true);
      el.removeEventListener('keydown', handleKeyDown, true);
    };
  }, [scroller]);

  if (!target) {
    return <></>;
  }

  // handle
  const found = matchLanguages(languages, text);
  const index = Math.min(active, Math.max(found.length - 1, 0));

  /** Closes the list and puts the keyboard back where it came from. */
  const close = () => {
    setTarget(undefined);
    // After the block re-renders with its new language, the label may be a new element.
    requestAnimationFrame(() => {
      const label = target.select.isConnected
        ? target.select
        : scroller.current?.querySelector<HTMLSelectElement>(`[data-id="${CSS.escape(target.blockId)}"] select`);

      label?.focus();
    });
  };

  const choose = (key: string) => {
    onChoose(target.blockId, key);
    close();
  };

  const handleKeyDown = (e: KeyboardEvent) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      close();
    } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      setActive((index + (e.key === 'ArrowDown' ? 1 : -1) + found.length) % Math.max(found.length, 1));
    } else if (e.key === 'Enter' && !e.nativeEvent.isComposing && found[index]) {
      e.preventDefault();
      choose(found[index].key);
    }
  };

  return (
    <div
      ref={menuRef}
      className="border-base-300 bg-card text-base-content motion-safe:animate-pop absolute z-20 flex w-56 origin-top-left flex-col rounded-xl border p-1.5 text-[13px] shadow-lg select-none"
      style={{ top: target.top, left: target.left }}
    >
      <input
        autoFocus
        role="combobox"
        aria-expanded
        aria-controls="code-languages"
        aria-activedescendant={found[index] ? `code-language-${found[index].key}` : undefined}
        aria-label={t.editor.searchLanguage}
        placeholder={t.editor.searchLanguage}
        autoComplete="off"
        spellCheck={false}
        className="border-base-300 bg-base-100 placeholder:text-muted mb-1 h-8 rounded-lg border px-2 select-text"
        value={text}
        onChange={(e) => {
          setText(e.target.value);
          setActive(0);
        }}
        onKeyDown={handleKeyDown}
      />
      <ul id="code-languages" role="listbox" aria-label={t.editor.codeLanguage} className="max-h-60 overflow-y-auto">
        {found.map((language, i) => (
          <li
            key={language.key}
            id={`code-language-${language.key}`}
            role="option"
            aria-selected={i === index}
            className={cx('flex cursor-pointer items-center justify-between gap-2 rounded-lg px-2 py-1.5', {
              'bg-accent-subtle': i === index,
            })}
            // Keeps the focus in the search field, so the arrow keys go on working.
            onMouseDown={(e) => e.preventDefault()}
            onMouseMove={() => setActive(i)}
            onClick={() => choose(language.key)}
          >
            <span className="truncate">{language.name}</span>
            {language.key === target.current && (
              <span className="text-primary shrink-0 text-[12px]">{t.editor.currentLanguage}</span>
            )}
          </li>
        ))}
      </ul>
      {found.length === 0 && <p className="text-muted px-2 py-1.5">{t.editor.noLanguage}</p>}
    </div>
  );
}
