import PageTree from '@/domain/pages/components/PageTree';
import TrashPanel from '@/domain/pages/components/TrashPanel';
import WorkspaceSwitcher from '@/domain/workspaces/components/WorkspaceSwitcher';
import { useStore } from '@/shared/store/rootStore';

import SyncStatusRow from './SyncStatusRow';

/** Page tree with the sync status pinned to the bottom. */
export default function Sidebar() {
  // store
  const sidebarView = useStore((s) => s.sidebarView);

  return (
    <aside className="border-base-300 bg-base-200 flex w-[210px] shrink-0 flex-col border-r">
      <WorkspaceSwitcher />
      {sidebarView === 'trash' ? <TrashPanel /> : <PageTree />}
      <SyncStatusRow />
    </aside>
  );
}
