import type { CameraSettings, GroupSettings } from './types';

export const MAX_HISTORY_SIZE = 30;

export interface HistorySnapshot {
  settingsByClass: Record<string, Record<string, GroupSettings>>;
  camera: CameraSettings;
  activePresetId: string | null;
}

export interface HistoryEntry {
  snapshot: HistorySnapshot;
  coalesceKey?: string;
  ts: number;
}

export function pushHistory(
  stack: HistoryEntry[],
  snapshot: HistorySnapshot,
  opts?: { coalesceKey?: string; now?: number; windowMs?: number }
): HistoryEntry[] {
  const now = opts?.now ?? Date.now();
  const windowMs = opts?.windowMs ?? 500;
  const coalesceKey = opts?.coalesceKey;
  const last = stack.length > 0 ? stack[stack.length - 1] : undefined;

  if (
    coalesceKey !== undefined &&
    last !== undefined &&
    last.coalesceKey === coalesceKey &&
    now - last.ts <= windowMs
  ) {
    return [...stack.slice(0, -1), { snapshot: last.snapshot, coalesceKey: last.coalesceKey, ts: now }];
  }

  const entry: HistoryEntry = {
    snapshot,
    ...(coalesceKey !== undefined ? { coalesceKey } : {}),
    ts: now,
  };
  const next = [...stack, entry];
  return next.length > MAX_HISTORY_SIZE
    ? next.slice(next.length - MAX_HISTORY_SIZE)
    : next;
}

export function popHistory(stack: HistoryEntry[]): {
  snapshot: HistorySnapshot | null;
  stack: HistoryEntry[];
} {
  if (stack.length === 0) {
    return { snapshot: null, stack };
  }
  const last = stack[stack.length - 1];
  return { snapshot: last.snapshot, stack: stack.slice(0, -1) };
}
