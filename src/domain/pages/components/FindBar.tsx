import { useEffect, useRef, useState } from 'react';

import Icon from '@/shared/components/icon/Icon';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';

import { useEditorChange } from '@blocknote/react';

import type { DamdaEditor } from './editorSchema';
import { type FindInfo, closeFind, getFindInfo, setFindQuery, stepFind } from './findExtension';

const BUTTON =
  'text-muted enabled:hover:bg-subtle flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-md disabled:cursor-default disabled:opacity-40';

interface FindBarProps {
  editor: DamdaEditor;
  /** Changes each time ⌘F is pressed: the input takes focus and its text is selected. */
  focusTick: number;
  onClose: () => void;
}

/** Find in page: the query, where the bar is among the matches, previous / next / close. */
export default function FindBar({ editor, focusTick, onClose }: FindBarProps) {
  // ref
  const inputRef = useRef<HTMLInputElement>(null);

  // state
  // The editor may already hold a query: the selected text, set as the bar opened.
  const [info, setInfo] = useState<FindInfo>(() => getFindInfo(editor));
  const [query, setQuery] = useState(info.query);

  // hooks
  const { t } = useI18n();

  // The text can be edited while the bar is open; the count follows.
  useEditorChange(() => setInfo(getFindInfo(editor)), editor);

  // useEffect
  useEffect(() => {
    inputRef.current?.focus();
    inputRef.current?.select();
  }, [focusTick]);

  // handle
  const handleQuery = (value: string) => {
    setQuery(value);
    setFindQuery(editor, value);
    setInfo(getFindInfo(editor));
  };

  const handleStep = (delta: 1 | -1) => {
    stepFind(editor, delta);
    setInfo(getFindInfo(editor));
  };

  const handleClose = () => {
    closeFind(editor);
    onClose();
  };

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      handleClose();
    }
  };

  const handleInputKeyDown = (e: React.KeyboardEvent) => {
    // Enter also ends a Hangul syllable; that Enter is not a step.
    if (e.key === 'Enter' && !e.nativeEvent.isComposing) {
      e.preventDefault();
      handleStep(e.shiftKey ? -1 : 1);
    }
  };

  const none = info.total === 0;

  return (
    <div
      role="search"
      className="border-base-300 bg-card motion-safe:animate-pop pointer-events-auto flex w-[300px] max-w-full items-center gap-1 rounded-xl border py-1.5 pr-1.5 pl-2.5 shadow-lg select-none"
      onKeyDown={handleKeyDown}
    >
      <span className="text-muted shrink-0">
        <Icon name="search" size={14} />
      </span>
      <input
        ref={inputRef}
        type="text"
        aria-label={t.editor.find}
        placeholder={t.editor.find}
        maxLength={200}
        className="placeholder:text-muted min-w-0 flex-1 rounded-md bg-transparent px-1 py-0.5 -outline-offset-2 select-text"
        value={query}
        onChange={(e) => handleQuery(e.target.value)}
        onKeyDown={handleInputKeyDown}
      />
      <span aria-live="polite" className="text-muted shrink-0 px-1 text-[12px] tabular-nums">
        {query === '' ? '' : none ? t.editor.findNone : `${info.current} / ${info.total}`}
      </span>
      <span className="bg-base-300 h-4 w-px shrink-0" />
      <button
        type="button"
        aria-label={t.editor.findPrevious}
        title={t.editor.findPrevious}
        className={BUTTON}
        disabled={none}
        onClick={() => handleStep(-1)}
      >
        <span className="-rotate-90">
          <Icon name="chevron" size={14} />
        </span>
      </button>
      <button
        type="button"
        aria-label={t.editor.findNext}
        title={t.editor.findNext}
        className={BUTTON}
        disabled={none}
        onClick={() => handleStep(1)}
      >
        <span className="rotate-90">
          <Icon name="chevron" size={14} />
        </span>
      </button>
      <button
        type="button"
        aria-label={t.editor.findClose}
        title={t.editor.findClose}
        className={BUTTON}
        onClick={handleClose}
      >
        <Icon name="close" size={14} />
      </button>
    </div>
  );
}
