import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { usePresence } from './usePresence';

const POPOVER_EXIT_MS = 120;

export interface PopoverProps {
  open: boolean;
  onClose: () => void;
  trigger: ReactNode;
  align?: 'start' | 'end';
  widthClass?: string;
  children: ReactNode;
}

export function Popover({
  open,
  onClose,
  trigger,
  align = 'end',
  widthClass = 'w-64',
  children,
}: PopoverProps) {
  const rootRef = useRef<HTMLDivElement>(null);
  const [maxHeight, setMaxHeight] = useState<number | undefined>(undefined);
  const { mounted, closing } = usePresence(open, POPOVER_EXIT_MS);

  useLayoutEffect(() => {
    if (!open) return;
    const updateMaxHeight = () => {
      const el = rootRef.current;
      if (!el) return;
      const rect = el.getBoundingClientRect();
      setMaxHeight(Math.max(160, Math.round(window.innerHeight - rect.bottom - 56)));
    };
    updateMaxHeight();
    window.addEventListener('resize', updateMaxHeight);
    return () => {
      window.removeEventListener('resize', updateMaxHeight);
    };
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (e: MouseEvent) => {
      const target = e.target as Node | null;
      const targetEl = target instanceof Element ? target : target?.parentElement;
      if (targetEl?.closest('[data-select-portal]')) {
        return;
      }
      if (rootRef.current && (!target || !rootRef.current.contains(target))) {
        onClose();
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener('mousedown', onPointerDown);
    window.addEventListener('keydown', onKeyDown);
    return () => {
      window.removeEventListener('mousedown', onPointerDown);
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [open, onClose]);

  return (
    <div ref={rootRef} className="relative inline-flex">
      {trigger}
      {mounted && (
        <div
          aria-hidden={closing || undefined}
          inert={closing}
          style={{
            ...(maxHeight !== undefined ? { maxHeight } : undefined),
            transformOrigin: align === 'end' ? 'top right' : 'top left',
          }}
          className={`${
            closing ? 'animate-studio-pop-out pointer-events-none' : 'animate-studio-pop'
          } studio-pop-down absolute top-full mt-1.5 z-40 overflow-y-auto ${
            align === 'end' ? 'right-0' : 'left-0'
          } ${widthClass} rounded-[12px] bg-surface-raised border border-line-default shadow-[0_16px_40px_rgba(0,0,0,0.52)] p-3`}
        >
          {children}
        </div>
      )}
    </div>
  );
}
