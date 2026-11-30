import PageTree from '@/domain/pages/components/PageTree';

import SyncStatusRow from './SyncStatusRow';

/** Page tree with the sync status pinned to the bottom. */
export default function Sidebar() {
  return (
    <aside className="border-base-300 bg-base-200 flex w-[210px] shrink-0 flex-col border-r">
      {/* Level with the tab bar; the traffic lights overlap its left end. Drags the window. */}
      <div className="h-9 shrink-0" data-tauri-drag-region />
      <PageTree />
      <SyncStatusRow />
    </aside>
  );
}
