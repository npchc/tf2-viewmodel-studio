import type { ReactNode } from 'react';

export interface CollapsibleProps {
  open: boolean;
  className?: string;
  innerClassName?: string;
  children: ReactNode;
}

export function Collapsible({
  open,
  className = '',
  innerClassName = '',
  children,
}: CollapsibleProps) {
  return (
    <div
      aria-hidden={!open || undefined}
      inert={!open}
      className={`grid transition-[grid-template-rows,opacity] duration-[180ms] ease-[var(--ease-studio)] ${
        open ? 'grid-rows-[1fr] opacity-100' : 'grid-rows-[0fr] opacity-0 pointer-events-none'
      } ${className}`}
    >
      <div className={`min-h-0 overflow-hidden ${innerClassName}`}>{children}</div>
    </div>
  );
}
