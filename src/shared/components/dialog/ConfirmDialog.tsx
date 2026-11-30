import { useEffect, useId, useRef } from 'react';

import { useI18n } from '@/shared/providers/i18n/I18nProvider';

interface ConfirmDialogProps {
  open: boolean;
  title: string;
  body?: string;
  /** Label of the button that does the irreversible thing. */
  confirmLabel: string;
  /** `primary` for a big step that destroys nothing. */
  tone?: 'danger' | 'primary';
  onConfirm: () => void;
  onCancel: () => void;
}

/**
 * Asks before something that cannot be undone. A native modal `<dialog>`: focus is trapped,
 * Escape cancels, and focus starts on Cancel so Enter alone never destroys anything.
 */
export default function ConfirmDialog({
  open,
  title,
  body,
  confirmLabel,
  tone = 'danger',
  onConfirm,
  onCancel,
}: ConfirmDialogProps) {
  // ref
  const dialogRef = useRef<HTMLDialogElement>(null);

  // hooks
  const { t } = useI18n();
  // Several of these dialogs are mounted at once; each names itself by its own title.
  const titleId = useId();

  // useEffect
  useEffect(() => {
    const dialog = dialogRef.current;

    if (open && !dialog?.open) {
      dialog?.showModal();
    } else if (!open && dialog?.open) {
      dialog.close();
    }
  }, [open]);

  return (
    <dialog
      ref={dialogRef}
      aria-labelledby={titleId}
      className="border-base-300 bg-card text-base-content motion-safe:animate-dialog motion-safe:backdrop:animate-fade m-auto w-[340px] rounded-xl border p-5 shadow-lg backdrop:bg-black/30"
      onCancel={(e) => {
        e.preventDefault();
        onCancel();
      }}
    >
      <h2 id={titleId} className="font-semibold">
        {title}
      </h2>
      {body && <p className="text-muted mt-1.5">{body}</p>}
      <div className="mt-5 flex justify-end gap-2">
        <button
          type="button"
          autoFocus
          className="bg-subtle cursor-pointer rounded-xl px-3.5 py-2 font-semibold"
          onClick={onCancel}
        >
          {t.common.cancel}
        </button>
        <button
          type="button"
          className={`${tone === 'danger' ? 'bg-error text-error-content' : 'bg-primary text-primary-content'} cursor-pointer rounded-xl px-3.5 py-2 font-semibold`}
          onClick={onConfirm}
        >
          {confirmLabel}
        </button>
      </div>
    </dialog>
  );
}
