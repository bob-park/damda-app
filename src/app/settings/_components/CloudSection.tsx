import { useState } from 'react';

import { useMoveToIcloud, useStorageStatus } from '@/domain/storage/queries/storage';
import ConfirmDialog from '@/shared/components/dialog/ConfirmDialog';
import Button from '@/shared/components/settings/Button';
import SettingRow from '@/shared/components/settings/SettingRow';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';

/** Where the notes are saved, and the one-way move into iCloud Drive. */
export default function CloudSection() {
  // state
  const [confirming, setConfirming] = useState(false);

  // hooks
  const { t } = useI18n();

  // queries
  const { status } = useStorageStatus();
  const { moveToIcloud, isLoading } = useMoveToIcloud();

  if (!status) {
    return <></>;
  }

  const away = status.availability !== 'available';
  const state = status.mode === 'local' ? t.cloud.local : away ? t.cloud.away : t.cloud.icloud;

  return (
    <>
      <SettingRow label={state} hint={status.path}>
        {status.mode === 'local' && !away && (
          <Button disabled={isLoading} onClick={() => setConfirming(true)}>
            {isLoading ? t.cloud.moving : t.cloud.move}
          </Button>
        )}
      </SettingRow>
      {away && <p className="text-muted py-3 text-[12px]">{t.cloud[status.availability]}</p>}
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
    </>
  );
}
