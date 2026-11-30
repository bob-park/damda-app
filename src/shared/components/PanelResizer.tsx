import { type KeyboardEvent, type PointerEvent, useRef } from 'react';

import type { WidthBounds } from '@/utils/workspaceLayout';

import cx from 'classnames';

const STEP = 16;

interface PanelResizerProps {
  width: number;
  bounds: WidthBounds;
  onChange: (width: number) => void;
  /** The panel's edge the handle sits on: dragging it outward makes the panel wider. */
  edge: 'left' | 'right';
  label: string;
}

/**
 * The draggable edge of a side panel: drag it to change the width, double-click to go back to
 * the default, or focus it and use the arrow keys. Its parent must be `relative`; while dragged,
 * the parent gets `data-resizing` so a width transition can step aside.
 */
export default function PanelResizer({ width, bounds, onChange, edge, label }: PanelResizerProps) {
  // ref
  // Where the drag started: pointer x and the width at that moment.
  const startRef = useRef<{ x: number; width: number }>(undefined);

  // handle
  // Moving the pointer right widens a panel whose handle is on its right edge, and narrows one
  // whose handle is on its left.
  const outward = edge === 'right' ? 1 : -1;

  const handlePointerDown = (e: PointerEvent<HTMLDivElement>) => {
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    e.currentTarget.parentElement?.setAttribute('data-resizing', '');
    startRef.current = { x: e.clientX, width };
  };

  const handlePointerMove = (e: PointerEvent<HTMLDivElement>) => {
    const start = startRef.current;

    if (start) {
      onChange(start.width + (e.clientX - start.x) * outward);
    }
  };

  const handlePointerUp = (e: PointerEvent<HTMLDivElement>) => {
    e.currentTarget.parentElement?.removeAttribute('data-resizing');
    startRef.current = undefined;
  };

  const handleKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const direction = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;

    if (direction) {
      e.preventDefault();
      onChange(width + direction * outward * STEP);
    }
  };

  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      aria-valuenow={width}
      aria-valuemin={bounds.min}
      aria-valuemax={bounds.max}
      tabIndex={0}
      title={label}
      className={cx(
        'hover:bg-primary/40 focus-visible:bg-primary/40 absolute top-0 z-10 h-full w-1.5 cursor-col-resize touch-none focus-visible:outline-none',
        edge === 'right' ? 'right-0' : 'left-0',
      )}
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      onPointerCancel={handlePointerUp}
      onDoubleClick={() => onChange(bounds.default)}
      onKeyDown={handleKeyDown}
    />
  );
}
