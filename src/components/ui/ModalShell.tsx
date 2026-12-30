import { useEffect, useRef, type ReactNode } from 'react';
import { X } from 'lucide-react';
import { usePresence } from './usePresence';

export const MODAL_EXIT_MS = 160;

export interface ModalShellProps {
  open?: boolean;
  onClose: () => void;
  title: string;
  subtitle?: string;
  icon?: ReactNode;
  headerRight?: ReactNode;
  footer?: ReactNode;
  maxWidth?: string;
  maxHeight?: string;
  closeOnBackdrop?: boolean;
  closeAriaLabel?: string;
  bodyClassName?: string;
  children: ReactNode;
}

export function ModalShell({
  open = true,
  onClose,
  title,
  subtitle,
  icon,
  headerRight,
  footer,
  maxWidth = 'max-w-2xl',
  maxHeight = 'max-h-[88vh]',
  closeOnBackdrop = true,
  closeAriaLabel = 'Close',
  bodyClassName = 'p-5 space-y-5',
  children,
}: ModalShellProps) {
  const dialogRef = useRef<HTMLDivElement>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;
  const { mounted, closing } = usePresence(open, MODAL_EXIT_MS);

  useEffect(() => {
    if (!open) return;
    previousFocusRef.current = document.activeElement as HTMLElement | null;
    const node = dialogRef.current;
    if (node) {
      node.focus({ preventScroll: true });
    }
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        onCloseRef.current();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      previousFocusRef.current?.focus?.({ preventScroll: true });
    };
  }, [open]);

  if (!mounted) return null;

  return (
    <div
      aria-hidden={closing || undefined}
      inert={closing}
      className={`${
        closing ? 'animate-studio-fade-out pointer-events-none' : 'animate-studio-fade'
      } fixed inset-0 z-50 flex items-center justify-center bg-black/68 p-4`}
      onClick={() => {
        if (!closing && closeOnBackdrop) onClose();
      }}
    >
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-label={title}
        tabIndex={-1}
        onClick={(e) => e.stopPropagation()}
        className={`${
          closing ? 'animate-studio-dialog-out' : 'animate-studio-dialog'
        } w-full ${maxWidth} ${maxHeight} flex flex-col rounded-[12px] bg-surface-raised border border-line-default shadow-[0_24px_64px_rgba(0,0,0,0.62)] overflow-hidden outline-none`}
      >
        <div className="px-5 py-3.5 border-b border-line-subtle flex items-center justify-between gap-3 shrink-0">
          <div className="flex items-center gap-2.5 min-w-0">
            {icon && (
              <span className="text-fg-secondary shrink-0 flex items-center justify-center">
                {icon}
              </span>
            )}
            <div className="min-w-0">
              <h2 className="text-sm font-medium text-fg-primary leading-tight truncate">
                {title}
              </h2>
              {subtitle && (
                <p className="text-xs text-fg-muted leading-tight mt-0.5 truncate">
                  {subtitle}
                </p>
              )}
            </div>
          </div>
          <div className="flex items-center gap-2 shrink-0">
            {headerRight}
            <button
              type="button"
              onClick={onClose}
              aria-label={closeAriaLabel}
              className="w-7 h-7 rounded-[6px] inline-flex items-center justify-center text-fg-muted hover:text-fg-primary hover:bg-surface-overlay transition-[background-color,border-color,color,opacity,transform,scale] duration-150 ease-[var(--ease-studio)] active:scale-[0.98] cursor-pointer"
            >
              <X className="w-4 h-4" strokeWidth={1.5} />
            </button>
          </div>
        </div>

        <div className={`flex-1 overflow-y-auto ${bodyClassName}`}>{children}</div>

        {footer && (
          <div className="px-5 py-3 border-t border-line-subtle bg-surface-base/70 flex items-center justify-between gap-3 shrink-0">
            {footer}
          </div>
        )}
      </div>
    </div>
  );
}
