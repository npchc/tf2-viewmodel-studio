import { useEffect, useRef } from 'react';

export interface LogEntry {
  level: 'info' | 'warn' | 'error' | 'out' | 'in' | 'sys';
  text: string;
  prefix?: string;
}

export interface LogViewerProps {
  entries: LogEntry[];
  emptyText?: string;
  maxHeightClass?: string;
  autoScroll?: boolean;
  className?: string;
}

const LEVEL_COLORS: Record<LogEntry['level'], string> = {
  info: 'text-fg-secondary',
  warn: 'text-status-warn',
  error: 'text-status-err',
  out: 'text-accent-ink',
  in: 'text-status-ok',
  sys: 'text-fg-muted',
};

export function LogViewer({
  entries,
  emptyText = '—',
  maxHeightClass = 'max-h-48',
  autoScroll = true,
  className = '',
}: LogViewerProps) {
  const endRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (autoScroll) {
      endRef.current?.scrollIntoView({ block: 'end' });
    }
  }, [entries.length, autoScroll]);

  return (
    <div
      className={`overflow-y-auto rounded-[8px] bg-surface-void border border-line-subtle px-3 py-2 font-mono text-[11px] leading-[1.55] tabular-nums select-text ${maxHeightClass} ${className}`}
    >
      {entries.length === 0 ? (
        <div className="text-fg-muted py-1">{emptyText}</div>
      ) : (
        entries.map((entry, idx) => (
          <div key={idx} className={`${LEVEL_COLORS[entry.level]} whitespace-pre-wrap break-words`}>
            {entry.prefix && (
              <span className="text-fg-muted mr-1.5">{entry.prefix}</span>
            )}
            {entry.text}
          </div>
        ))
      )}
      <div ref={endRef} />
    </div>
  );
}
