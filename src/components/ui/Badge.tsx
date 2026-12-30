import type { ReactNode } from 'react';

export type BadgeTone = 'neutral' | 'accent' | 'ok' | 'warn' | 'err';

const TONE_CLASSES: Record<BadgeTone, string> = {
  neutral: 'bg-surface-overlay text-fg-secondary border-line-subtle',
  accent: 'bg-accent-soft text-accent-ink border-accent-line',
  ok: 'bg-status-ok-soft text-status-ok border-status-ok-line',
  warn: 'bg-status-warn-soft text-status-warn border-status-warn-line',
  err: 'bg-status-err-soft text-status-err border-status-err-line',
};

export function Badge({
  tone = 'neutral',
  className = '',
  children,
}: {
  tone?: BadgeTone;
  className?: string;
  children: ReactNode;
}) {
  return (
    <span
      className={`inline-flex items-center gap-1 px-1.5 py-0.5 rounded-[6px] border text-[11px] leading-4 font-medium tabular-nums shrink-0 ${TONE_CLASSES[tone]} ${className}`}
    >
      {children}
    </span>
  );
}

export function Keycap({
  children,
  className = '',
}: {
  children: ReactNode;
  className?: string;
}) {
  return (
    <kbd
      className={`inline-flex items-center justify-center min-w-[20px] h-5 px-1.5 rounded-[6px] bg-surface-overlay border border-line-default text-[11px] leading-none font-mono text-fg-secondary shadow-[inset_0_-1px_0_rgba(0,0,0,0.35)] ${className}`}
    >
      {children}
    </kbd>
  );
}
