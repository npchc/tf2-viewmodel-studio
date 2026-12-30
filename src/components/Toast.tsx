import { useState } from 'react';
import { Undo2 } from 'lucide-react';
import { useI18n } from '../i18n';
import { Button, usePresence } from './ui';

const TOAST_EXIT_MS = 140;

export interface ToastProps {
  open?: boolean;
  message: string;
  canUndo: boolean;
  onUndo: () => void;
}

export function Toast({ open = true, message, canUndo, onUndo }: ToastProps) {
  const { t } = useI18n();
  const [snapshot, setSnapshot] = useState({ message, canUndo });
  const { mounted, closing } = usePresence(open, TOAST_EXIT_MS);

  if (open && (snapshot.message !== message || snapshot.canUndo !== canUndo)) {
    setSnapshot({ message, canUndo });
  }

  if (!mounted) return null;

  return (
    <div
      role="status"
      aria-live="polite"
      aria-hidden={closing || undefined}
      inert={closing}
      className={`${
        closing ? 'animate-studio-toast-out pointer-events-none' : 'animate-studio-toast'
      } absolute bottom-14 left-1/2 -translate-x-1/2 z-[45] w-max max-w-[min(calc(100%-24px),540px)] px-3.5 py-2 rounded-[12px] bg-surface-raised border border-line-strong text-xs text-fg-primary shadow-[0_12px_32px_rgba(0,0,0,0.55)] flex items-center gap-3`}
    >
      <span className="leading-snug">{snapshot.message}</span>
      {snapshot.canUndo && (
        <Button variant="accentGhost" size="xs" onClick={onUndo}>
          <Undo2 className="w-3.5 h-3.5" strokeWidth={1.5} />
          {t.app.undo}
        </Button>
      )}
    </div>
  );
}
