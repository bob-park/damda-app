import PageTree from '@/domain/pages/components/PageTree';
import TrashPanel from '@/domain/pages/components/TrashPanel';
import WorkspaceSwitcher from '@/domain/workspaces/components/WorkspaceSwitcher';
import PanelResizer from '@/shared/components/PanelResizer';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';
import { SIDEBAR_WIDTH } from '@/utils/workspaceLayout';

import cx from 'classnames';

import SyncStatusRow from './SyncStatusRow';

/**
 * Page tree with the sync status pinned to the bottom. Collapsing glides the width to zero;
 * the content keeps its width meanwhile, so it slides out of view instead of reflowing.
 */
export default function Sidebar({ collapsed }: { collapsed: boolean }) {
  // store
  const sidebarView = useStore((s) => s.sidebarView);
  const sidebarWidth = useStore((s) => s.sidebarWidth);
  const setSidebarWidth = useStore((s) => s.setSidebarWidth);

  // hooks
  const { t } = useI18n();

  return (
    <aside
      // Hidden from the keyboard and screen readers while collapsed.
      inert={collapsed}
      aria-hidden={collapsed}
      className={cx(
        'border-base-300 bg-base-200 relative flex shrink-0 overflow-hidden data-resizing:transition-none motion-safe:transition-[width] motion-safe:duration-200 motion-safe:ease-(--ease-out-quint)',
        { 'border-r': !collapsed },
      )}
      style={{ width: collapsed ? 0 : sidebarWidth }}
    >
      <div className="flex h-full shrink-0 flex-col" style={{ width: sidebarWidth }}>
        <WorkspaceSwitcher />
        {sidebarView === 'trash' ? <TrashPanel /> : <PageTree />}
        <SyncStatusRow />
      </div>
      {!collapsed && (
        <PanelResizer
          width={sidebarWidth}
          bounds={SIDEBAR_WIDTH}
          onChange={setSidebarWidth}
          edge="right"
          label={t.nav.resizeSidebar}
        />
      )}
    </aside>
  );
}
