import PageTree from '@/domain/pages/components/PageTree';
import WorkspaceSwitcher from '@/domain/workspaces/components/WorkspaceSwitcher';

import SyncStatusRow from './SyncStatusRow';

/** Page tree with the sync status pinned to the bottom. */
export default function Sidebar() {
  return (
    <aside className="border-base-300 bg-base-200 flex w-[210px] shrink-0 flex-col border-r">
      <WorkspaceSwitcher />
      <PageTree />
      <SyncStatusRow />
    </aside>
  );
}
