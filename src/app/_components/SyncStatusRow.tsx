import { openSettings } from '@/domain/settings/apis/settings';
import { useStorageStatus } from '@/domain/storage/queries/storage';
import Icon from '@/shared/components/icon/Icon';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';

import cx from 'classnames';

/**
 * Where the notes are saved: a gray ring on this Mac only, a green dot in iCloud, a red sign when something needs
 * the user. Opens the iCloud settings. `compact` shows the dot alone (collapsed sidebar).
 */
export default function SyncStatusRow({ compact = false }: { compact?: boolean }) {
  // hooks
  const { t } = useI18n();

  // queries
  const { status } = useStorageStatus();

  const kind = !status || status.mode === 'local' ? 'local' : status.problems > 0 ? 'problem' : 'icloud';
  const label = { local: t.sync.localOnly, icloud: t.sync.icloud, problem: t.sync.problem }[kind];
  // Each state has its own shape, not only its own color: a ring, a dot, a warning sign.
  const dot =
    kind === 'problem' ? (
      <span aria-hidden="true" className="text-error -mx-0.5 flex shrink-0">
        <Icon name="warning" size={12} />
      </span>
    ) : (
      <span
        aria-hidden="true"
        className={cx('size-2 shrink-0 rounded-full', {
          'border-neutral border-[1.5px]': kind === 'local',
          'bg-success': kind === 'icloud',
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
