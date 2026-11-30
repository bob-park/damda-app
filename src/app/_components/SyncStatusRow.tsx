import { useI18n } from '@/shared/providers/i18n/I18nProvider';

/**
 * Where the notes are saved. Always "local only" for now: the iCloud states arrive with the sync work.
 * `compact` shows the dot alone (collapsed sidebar).
 */
export default function SyncStatusRow({ compact = false }: { compact?: boolean }) {
  // hooks
  const { t } = useI18n();

  if (compact) {
    return (
      <span
        role="img"
        aria-label={t.sync.localOnly}
        title={t.sync.localOnly}
        className="bg-neutral my-2 size-2 rounded-full"
      />
    );
  }

  return (
    <div className="border-base-300 text-muted flex shrink-0 items-center gap-2 border-t px-3 py-2.5 text-[12px]">
      <span aria-hidden="true" className="bg-neutral size-2 shrink-0 rounded-full" />
      <span className="truncate">{t.sync.localOnly}</span>
    </div>
  );
}
