import { useEffect } from 'react';

import PageEditor from '@/domain/pages/components/PageEditor';
import TabBar from '@/domain/pages/components/TabBar';
import DatabaseView from '@/domain/pages/components/database/DatabaseView';
import { usePages } from '@/domain/pages/queries/pages';
import SearchDialog from '@/domain/search/components/SearchDialog';
import { confirmQuit } from '@/domain/settings/apis/settings';
import { useWorkspaces } from '@/domain/workspaces/queries/workspaces';
import ErrorAlert from '@/shared/components/error/ErrorAlert';
import useSettingsShortcut from '@/shared/hooks/useSettingsShortcut';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';
import { ancestorIds } from '@/utils/pageTree';
import { pickWorkspace } from '@/utils/workspaceLayout';

import { listen } from '@tauri-apps/api/event';

import Mascot from './_components/Mascot';
import Rail from './_components/Rail';
import Sidebar from './_components/Sidebar';

/** Main window: icon rail, page tree, tabs, and the open page. */
export default function App() {
  // store
  const activeTabId = useStore((s) => s.activeTabId);
  const sidebarCollapsed = useStore((s) => s.sidebarCollapsed);
  const pruneTabs = useStore((s) => s.pruneTabs);
  const workspaceId = useStore((s) => s.workspaceId);
  const setWorkspace = useStore((s) => s.setWorkspace);
  const openSearch = useStore((s) => s.openSearch);
  const expand = useStore((s) => s.expand);

  // hooks
  const { t } = useI18n();
  useSettingsShortcut();

  // queries
  const { pages, isSuccess } = usePages();
  const { workspaces, isSuccess: workspacesLoaded } = useWorkspaces();

  // useEffect
  useEffect(() => {
    // The saved workspace may be gone (deleted, or a first run): show one that exists.
    const next = pickWorkspace(
      workspaceId,
      workspaces.map((ws) => ws.id),
    );

    if (workspacesLoaded && next && next !== workspaceId) {
      setWorkspace(next);
    }
  }, [workspaces, workspacesLoaded, workspaceId, setWorkspace]);

  useEffect(() => {
    // Restored tabs can point at pages that no longer exist. Only a list that actually loaded
    // may close tabs: a failed read must not wipe the restored layout.
    if (isSuccess) {
      pruneTabs(pages.map((page) => page.id));
    }
  }, [pages, isSuccess, pruneTabs]);

  useEffect(() => {
    // Keep the open page visible in the tree.
    if (activeTabId) {
      expand(ancestorIds(pages, activeTabId));
    }
  }, [pages, activeTabId, expand]);

  useEffect(() => {
    // The autosave hooks flush on this same event. Confirm a moment later, so their save
    // commands are sent first; Rust runs commands in order and exits on this one.
    const unlisten = listen('app://before-quit', () => {
      setTimeout(() => {
        void confirmQuit();
      }, 50);
    });

    return () => {
      void unlisten.then((fn) => fn());
    };
  }, []);

  useEffect(() => {
    // ⌘K opens search from anywhere. `code` as well, for a Korean input source.
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.metaKey && !e.shiftKey && !e.altKey && (e.key === 'k' || e.code === 'KeyK')) {
        e.preventDefault();
        openSearch();
      }
    };

    window.addEventListener('keydown', handleKeyDown);

    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [openSearch]);

  return (
    <div className="bg-base-100 flex h-full">
      <Rail />
      <Sidebar collapsed={sidebarCollapsed} />
      <main className="flex min-w-0 flex-1 flex-col">
        <TabBar />
        <div className="px-4 pt-4 empty:hidden">
          <ErrorAlert />
        </div>
        <div
          id="page-panel"
          role="tabpanel"
          aria-labelledby={activeTabId ? `pagetab-${activeTabId}` : undefined}
          className="flex min-h-0 flex-1"
        >
          {activeTabId ? (
            // A database page shows its views; every other page is a document.
            pages.find((item) => item.id === activeTabId)?.kind === 'database' ? (
              <div key={activeTabId} className="motion-safe:animate-page flex min-w-0 flex-1">
                <DatabaseView pageId={activeTabId} />
              </div>
            ) : (
              <div key={activeTabId} className="motion-safe:animate-page flex min-w-0 flex-1">
                <PageEditor pageId={activeTabId} />
              </div>
            )
          ) : (
            <div className="motion-safe:animate-page m-auto flex flex-col items-center gap-3.5 px-4">
              <Mascot className="h-28 w-32" />
              <p className="text-muted max-w-xs text-center text-balance break-keep">{t.pages.nothingOpen}</p>
            </div>
          )}
        </div>
      </main>
      <SearchDialog />
    </div>
  );
}
