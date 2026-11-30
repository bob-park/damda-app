import PageTree from '@/domain/pages/components/PageTree';
import TrashPanel from '@/domain/pages/components/TrashPanel';
import WorkspaceSwitcher from '@/domain/workspaces/components/WorkspaceSwitcher';
import { useStore } from '@/shared/store/rootStore';

import SidebarResizer from './SidebarResizer';
import SyncStatusRow from './SyncStatusRow';

/** Page tree with the sync status pinned to the bottom. */
export default function Sidebar() {
  // store
  const sidebarView = useStore((s) => s.sidebarView);
  const sidebarWidth = useStore((s) => s.sidebarWidth);

  return (
    <aside
      className="border-base-300 bg-base-200 relative flex shrink-0 flex-col border-r"
      style={{ width: sidebarWidth }}
    >
      <WorkspaceSwitcher />
      {sidebarView === 'trash' ? <TrashPanel /> : <PageTree />}
      <SyncStatusRow />
      <SidebarResizer />
    </aside>
  );
}
