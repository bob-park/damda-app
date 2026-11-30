import { openSettings } from '@/domain/settings/apis/settings';
import Icon from '@/shared/components/icon/Icon';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';

import cx from 'classnames';

import SyncStatusRow from './SyncStatusRow';

const BUTTON = 'flex size-8 cursor-pointer items-center justify-center rounded-[10px]';

/** The narrow icon column at the window's left edge. */
export default function Rail() {
  // store
  const sidebarCollapsed = useStore((s) => s.sidebarCollapsed);
  const toggleSidebar = useStore((s) => s.toggleSidebar);

  // hooks
  const { t } = useI18n();

  return (
    <nav
      aria-label={t.nav.label}
      className="border-base-300 bg-base-200 flex w-11 shrink-0 flex-col items-center border-r py-2"
    >
      <button
        type="button"
        aria-label={t.nav.pages}
        aria-pressed={!sidebarCollapsed}
        title={t.nav.pages}
        className={cx(BUTTON, {
          'bg-accent-subtle text-primary': !sidebarCollapsed,
          'text-muted hover:bg-subtle': sidebarCollapsed,
        })}
        onClick={toggleSidebar}
      >
        <Icon name="pages" size={18} />
      </button>
      <div className="flex-1" />
      {sidebarCollapsed && <SyncStatusRow compact />}
      <button
        type="button"
        aria-label={t.nav.settings}
        title={t.nav.settings}
        className={cx(BUTTON, 'text-muted hover:bg-subtle')}
        onClick={() => {
          void openSettings();
        }}
      >
        <Icon name="settings" size={18} />
      </button>
    </nav>
  );
}
