import { useRef } from 'react';

export interface ResizeHandleProps {
  side: 'left' | 'right';
  width: number;
  minWidth: number;
  maxWidth: number;
  onResize: (nextWidth: number) => void;
  onDragChange?: (dragging: boolean) => void;
  ariaLabel: string;
}

export function ResizeHandle({
  side,
  width,
  minWidth,
  maxWidth,
  onResize,
  onDragChange,
  ariaLabel,
}: ResizeHandleProps) {
  const dragState = useRef<{ startX: number; startW: number } | null>(null);

  const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    dragState.current = { startX: e.clientX, startW: width };
    document.body.style.cursor = 'col-resize';
    onDragChange?.(true);
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragState.current) return;
    const dx = e.clientX - dragState.current.startX;
    const raw = side === 'left' ? dragState.current.startW + dx : dragState.current.startW - dx;
    const clamped = Math.round(Math.max(minWidth, Math.min(maxWidth, raw)));
    onResize(clamped);
  };

  const handlePointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragState.current) return;
    dragState.current = null;
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
    document.body.style.cursor = '';
    onDragChange?.(false);
  };

  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={ariaLabel}
      aria-valuenow={width}
      aria-valuemin={minWidth}
      aria-valuemax={maxWidth}
      tabIndex={0}
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      onPointerCancel={handlePointerUp}
      onLostPointerCapture={handlePointerUp}
      onKeyDown={(e) => {
        const step = e.shiftKey ? 24 : 8;
        if (e.key === 'ArrowLeft') {
          e.preventDefault();
          const next = side === 'left' ? width - step : width + step;
          onResize(Math.max(minWidth, Math.min(maxWidth, next)));
        } else if (e.key === 'ArrowRight') {
          e.preventDefault();
          const next = side === 'left' ? width + step : width - step;
          onResize(Math.max(minWidth, Math.min(maxWidth, next)));
        }
      }}
      className="group relative w-[5px] -mx-[2px] shrink-0 cursor-col-resize z-20 flex items-center justify-center outline-none"
    >
      <div className="w-[1px] h-full bg-line-subtle group-hover:bg-accent/70 group-focus-visible:bg-accent transition-colors duration-150" />
    </div>
  );
}
