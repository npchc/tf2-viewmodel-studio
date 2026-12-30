import { useEffect, useState } from 'react';

export interface PresenceState {
  mounted: boolean;
  closing: boolean;
}

function prefersReducedMotion(): boolean {
  return (
    typeof window !== 'undefined' &&
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  );
}

/**
 * Splits mount lifetime from open state so CSS exit animations finish
 * reliably across WebView2 and WebKit before unmounting.
 */
export function usePresence(open: boolean, durationMs: number): PresenceState {
  const [mounted, setMounted] = useState(open);
  const [prevOpen, setPrevOpen] = useState(open);

  if (open !== prevOpen) {
    setPrevOpen(open);
    if (open) {
      setMounted(true);
    }
  }

  const closing = !open && mounted;

  useEffect(() => {
    if (open || !mounted) return;
    if (durationMs <= 0 || prefersReducedMotion()) {
      setMounted(false);
      return;
    }
    const timer = window.setTimeout(() => {
      setMounted(false);
    }, durationMs);
    return () => window.clearTimeout(timer);
  }, [open, mounted, durationMs]);

  return { mounted: open || mounted, closing };
}

/**
 * Retains the last non-null value while closing so exiting overlays keep
 * rendering their final content until unmount.
 */
export function usePresenceValue<T>(
  value: T | null,
  durationMs: number
): { value: T | null; open: boolean; closing: boolean } {
  const { mounted, closing } = usePresence(value !== null, durationMs);
  const [lastValue, setLastValue] = useState<T | null>(value);

  if (value !== null && value !== lastValue) {
    setLastValue(value);
  }

  if (!mounted) {
    return { value: null, open: false, closing: false };
  }

  return {
    value: value ?? lastValue,
    open: value !== null,
    closing,
  };
}
