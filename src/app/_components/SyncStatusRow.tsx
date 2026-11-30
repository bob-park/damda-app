import { openSettings } from '@/domain/settings/apis/settings';
import { useStorageStatus } from '@/domain/storage/queries/storage';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';

import cx from 'classnames';

/**
 * Where the notes are saved: gray on this Mac only, green in iCloud, red when something needs
 * the user. Opens the iCloud settings. `compact` shows the dot alone (collapsed sidebar).
 */
export default function SyncStatusRow({ compact = false }: { compact?: boolean }) {
  // hooks
  const { t } = useI18n();

  // queries
  const { status } = useStorageStatus();

  const kind = !status || status.mode === 'local' ? 'local' : status.problems > 0 ? 'problem' : 'icloud';
  const label = { local: t.sync.localOnly, icloud: t.sync.icloud, problem: t.sync.problem }[kind];
  const dot = (
    <span
      aria-hidden="true"
      className={cx('size-2 shrink-0 rounded-full', {
        'bg-neutral': kind === 'local',
        'bg-success': kind === 'icloud',
        'bg-error': kind === 'problem',
      })}
    />
  );

  // handle
  const handleOpen = () => {
    void openSettings('icloud');
  };

  if (compact) {
    return (
      <button
        type="button"
        aria-label={label}
        title={label}
        className="my-1 flex size-6 cursor-pointer items-center justify-center rounded-md"
        onClick={handleOpen}
      >
        {dot}
      </button>
    );
  }

  return (
    <button
      type="button"
      className="border-base-300 text-muted hover:bg-subtle flex shrink-0 cursor-pointer items-center gap-2 border-t px-3 py-2.5 text-left text-[12px]"
      onClick={handleOpen}
    >
      {dot}
      <span className="truncate">{label}</span>
    </button>
  );
}
