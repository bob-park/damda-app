import { useState } from 'react';

import type { PageVersion } from '@/domain/storage/apis/storage.dto';
import {
  useConflictDiscard,
  useMoveToIcloud,
  useStorageStatus,
  useVersionRestore,
  useVersions,
} from '@/domain/storage/queries/storage';
import ConfirmDialog from '@/shared/components/dialog/ConfirmDialog';
import Button from '@/shared/components/settings/Button';
import SettingRow from '@/shared/components/settings/SettingRow';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';

/** Where the notes are saved, and the one-way move into iCloud Drive. */
export default function CloudSection() {
  // state
  const [confirming, setConfirming] = useState(false);

  // hooks
  const { t, locale } = useI18n();

  // queries
  const { status } = useStorageStatus();
  const { moveToIcloud, isLoading } = useMoveToIcloud();
  const { versions: conflicts } = useVersions('conflict');
  const { versions: backups } = useVersions('backup');
  const { restoreVersion, isLoading: isRestoring } = useVersionRestore();
  const { discardConflict } = useConflictDiscard();

  if (!status) {
    return <></>;
  }

  const away = status.availability !== 'available';
  const when = (version: PageVersion) =>
    new Date(version.at).toLocaleString(locale, { dateStyle: 'medium', timeStyle: 'short' });
  const name = (version: PageVersion) => version.title || t.pages.untitled;
  const state = status.mode === 'local' ? t.cloud.local : away ? t.cloud.away : t.cloud.icloud;

  return (
    <>
      {/* First, so the row below stays the last child (no divider under it) when it is alone. */}
      <ConfirmDialog
        open={confirming}
        tone="primary"
        title={t.cloud.confirmTitle}
        body={t.cloud.confirmBody}
        confirmLabel={t.cloud.move}
        onCancel={() => setConfirming(false)}
        onConfirm={() => {
          setConfirming(false);
          moveToIcloud();
        }}
      />
      <SettingRow label={state} hint={status.path}>
        {status.mode === 'local' && !away && (
          <Button disabled={isLoading} onClick={() => setConfirming(true)}>
            {isLoading ? t.cloud.moving : t.cloud.move}
          </Button>
        )}
      </SettingRow>
      {away && <p className="text-muted py-3 text-[12px]">{t.cloud[status.availability]}</p>}
      {conflicts.length > 0 && (
        <section aria-labelledby="cloud-conflicts" className="border-divider border-t py-3">
          <h3 id="cloud-conflicts" className="font-semibold">
            {t.cloud.conflicts}
          </h3>
          <p className="text-muted mt-0.5 text-[11px]">{t.cloud.conflictsHint}</p>
          <ul>
            {conflicts.map((version) => (
              <li key={`${version.pageId}-${version.at}`} className="flex items-center gap-2 py-1.5">
                <span className="min-w-0 flex-1">
                  <span className="block truncate" title={name(version)}>
                    {name(version)}
                  </span>
                  <small className="text-muted block text-[11px]">{when(version)}</small>
                </span>
                <Button aria-label={t.cloud.keepMineOf(name(version))} onClick={() => discardConflict(version)}>
                  {t.cloud.keepMine}
                </Button>
                <Button
                  aria-label={t.cloud.useOtherOf(name(version))}
                  disabled={isRestoring}
                  onClick={() => restoreVersion({ kindName: 'conflict', version })}
                >
                  {t.cloud.useOther}
                </Button>
              </li>
            ))}
          </ul>
        </section>
      )}
      {backups.length > 0 && (
        <section aria-labelledby="cloud-backups" className="border-divider border-t py-3">
          <h3 id="cloud-backups" className="font-semibold">
            {t.cloud.backups}
          </h3>
          <p className="text-muted mt-0.5 text-[11px]">{t.cloud.backupsHint}</p>
          <ul>
            {backups.map((version) => (
              <li key={`${version.pageId}-${version.at}`} className="flex items-center gap-2 py-1.5">
                <span className="min-w-0 flex-1">
                  <span className="block truncate" title={name(version)}>
                    {name(version)}
                  </span>
                  <small className="text-muted block text-[11px]">{when(version)}</small>
                </span>
                <Button
                  aria-label={t.cloud.restoreOf(name(version))}
                  disabled={isRestoring}
                  onClick={() => restoreVersion({ kindName: 'backup', version })}
                >
                  {t.cloud.restore}
                </Button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  );
}
