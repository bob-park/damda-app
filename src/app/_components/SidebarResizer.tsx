import { type KeyboardEvent, type PointerEvent, useRef } from 'react';

import { useI18n } from '@/shared/providers/i18n/I18nProvider';
import { useStore } from '@/shared/store/rootStore';
import { SIDEBAR_WIDTH } from '@/utils/workspaceLayout';

const STEP = 16;

/**
 * The sidebar's right edge: drag it to change the width, double-click to go back to the
 * default, or focus it and use the arrow keys. Sits over the sidebar's border.
 */
export default function SidebarResizer() {
  // ref
  // Where the drag started: pointer x and the width at that moment.
  const startRef = useRef<{ x: number; width: number }>(undefined);

  // store
  const sidebarWidth = useStore((s) => s.sidebarWidth);
  const setSidebarWidth = useStore((s) => s.setSidebarWidth);

  // hooks
  const { t } = useI18n();

  // handle
  const handlePointerDown = (e: PointerEvent<HTMLDivElement>) => {
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    // The sidebar follows the pointer directly while dragged, without its width transition.
    e.currentTarget.parentElement?.setAttribute('data-resizing', '');
    startRef.current = { x: e.clientX, width: sidebarWidth };
  };

  const handlePointerMove = (e: PointerEvent<HTMLDivElement>) => {
    const start = startRef.current;

    if (start) {
      setSidebarWidth(start.width + e.clientX - start.x);
    }
  };

  const handlePointerUp = (e: PointerEvent<HTMLDivElement>) => {
    e.currentTarget.parentElement?.removeAttribute('data-resizing');
    startRef.current = undefined;
  };

  const handleKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const step = e.key === 'ArrowRight' ? STEP : e.key === 'ArrowLeft' ? -STEP : 0;

    if (step) {
      e.preventDefault();
      setSidebarWidth(sidebarWidth + step);
    }
  };

  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={t.nav.resizeSidebar}
      aria-valuenow={sidebarWidth}
      aria-valuemin={SIDEBAR_WIDTH.min}
      aria-valuemax={SIDEBAR_WIDTH.max}
      tabIndex={0}
      title={t.nav.resizeSidebar}
      className="hover:bg-primary/40 focus-visible:bg-primary/40 absolute top-0 right-0 z-10 h-full w-1.5 cursor-col-resize touch-none focus-visible:outline-none"
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      onPointerCancel={handlePointerUp}
      onDoubleClick={() => setSidebarWidth(SIDEBAR_WIDTH.default)}
      onKeyDown={handleKeyDown}
    />
  );
}
