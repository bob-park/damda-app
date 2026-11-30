import { openSettings } from '@/domain/settings/apis/settings';
import { useUpdateStatus } from '@/domain/updater/queries/updater';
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
  const sidebarView = useStore((s) => s.sidebarView);
  const showSidebar = useStore((s) => s.showSidebar);
  const openSearch = useStore((s) => s.openSearch);

  // hooks
  const { t } = useI18n();

  // queries
  const { status } = useUpdateStatus();

  return (
    // The window has no title bar: the traffic lights sit over the top of this column, and its
    // empty space drags the window.
    <nav
      aria-label={t.nav.label}
      data-tauri-drag-region
      className="border-base-300 bg-base-200 flex w-11 shrink-0 flex-col items-center border-r pt-10 pb-2"
    >
      <button
        type="button"
        aria-label={t.nav.search}
        aria-keyshortcuts="Meta+K"
        title={t.nav.search}
        className={cx(BUTTON, 'text-muted hover:bg-subtle mb-1')}
        onClick={() => openSearch()}
      >
        <Icon name="search" size={18} />
      </button>
      {(['pages', 'trash'] as const).map((view) => {
        const on = !sidebarCollapsed && sidebarView === view;

        return (
          <button
            key={view}
            type="button"
            aria-label={t.nav[view]}
            aria-pressed={on}
            title={t.nav[view]}
            className={cx(BUTTON, 'mb-1', {
              'bg-accent-subtle text-primary': on,
              'text-muted hover:bg-subtle': !on,
            })}
            onClick={() => showSidebar(view)}
          >
            <Icon name={view} size={18} />
          </button>
        );
      })}
      <div className="flex-1 self-stretch" data-tauri-drag-region />
      {sidebarCollapsed && <SyncStatusRow compact />}
      {status.status === 'ready' && (
        <button
          type="button"
          aria-label={t.updates.ready(status.version)}
          title={t.updates.ready(status.version)}
          className={cx(BUTTON, 'bg-accent-subtle text-primary relative mb-1')}
          onClick={() => {
            void openSettings('updates');
          }}
        >
          <Icon name="download" size={18} />
          <span aria-hidden="true" className="bg-primary absolute top-1 right-1 size-2 rounded-full" />
        </button>
      )}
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
