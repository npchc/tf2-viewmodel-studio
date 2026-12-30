import { useState, useEffect } from 'react';

export interface NumberInputProps {
  value: number;
  onChange: (value: number) => void;
  min?: number;
  max?: number;
  step?: number;
  decimals?: number;
  disabled?: boolean;
  ariaLabel?: string;
  className?: string;
}

export function NumberInput({
  value,
  onChange,
  min,
  max,
  step = 0.5,
  decimals,
  disabled = false,
  ariaLabel,
  className = '',
}: NumberInputProps) {
  const format = (n: number) =>
    decimals !== undefined ? n.toFixed(decimals) : String(Number(n.toFixed(3)));
  const [text, setText] = useState(() => format(value));
  const [focused, setFocused] = useState(false);

  useEffect(() => {
    if (!focused) {
      setText(format(value));
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [value, focused, decimals]);

  const clamp = (n: number) => {
    let out = n;
    if (min !== undefined) out = Math.max(min, out);
    if (max !== undefined) out = Math.min(max, out);
    return out;
  };

  const parseNumeric = (raw: string): number | null => {
    const normalized = raw.trim().replace(',', '.');
    if (!/^-?(?:\d+\.?\d*|\.\d+)$/.test(normalized)) return null;
    const n = Number(normalized);
    return Number.isFinite(n) ? n : null;
  };

  return (
    <input
      type="text"
      inputMode="decimal"
      role="spinbutton"
      autoComplete="off"
      spellCheck={false}
      value={text}
      aria-valuenow={value}
      aria-valuemin={min}
      aria-valuemax={max}
      disabled={disabled}
      aria-label={ariaLabel}
      onFocus={() => setFocused(true)}
      onBlur={() => {
        setFocused(false);
        const parsed = parseNumeric(text);
        if (parsed !== null) {
          const clamped = clamp(parsed);
          onChange(clamped);
          setText(format(clamped));
        } else {
          setText(format(value));
        }
      }}
      onChange={(e) => {
        const raw = e.target.value;
        setText(raw);
        const parsed = parseNumeric(raw);
        if (parsed !== null) {
          onChange(clamp(parsed));
        }
      }}
      onKeyDown={(e) => {
        if (e.key === 'Enter') {
          (e.currentTarget as HTMLInputElement).blur();
        } else if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
          e.preventDefault();
          const base = parseNumeric(text) ?? value;
          const delta = e.key === 'ArrowUp' ? step : -step;
          const next = clamp(Number((base + delta).toFixed(6)));
          onChange(next);
          setText(format(next));
        }
      }}
      className={`h-7 px-1.5 rounded-[6px] bg-surface-overlay border border-line-subtle hover:border-line-default text-xs font-mono text-fg-primary text-right tabular-nums transition-colors duration-150 disabled:opacity-40 ${className}`}
    />
  );
}
