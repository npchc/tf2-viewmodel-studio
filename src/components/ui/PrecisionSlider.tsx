import { RotateCcw } from 'lucide-react';
import { NumberInput } from './NumberInput';

export interface PrecisionSliderProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  defaultValue?: number;
  axis?: 'x' | 'y' | 'z';
  unit?: string;
  decimals?: number;
  hint?: string;
  onChange: (value: number) => void;
  resetLabel?: string;
  compact?: boolean;
}

const AXIS_BADGE: Record<'x' | 'y' | 'z', string> = {
  x: 'text-axis-x',
  y: 'text-axis-y',
  z: 'text-axis-z',
};

const AXIS_FILL: Record<'x' | 'y' | 'z', string> = {
  x: 'var(--color-axis-x)',
  y: 'var(--color-axis-y)',
  z: 'var(--color-axis-z)',
};

export function PrecisionSlider({
  label,
  value,
  min,
  max,
  step = 0.5,
  defaultValue = 0,
  axis,
  unit = '',
  decimals = 1,
  hint,
  onChange,
  resetLabel = 'Reset',
  compact = false,
}: PrecisionSliderProps) {
  const modified = Math.abs(value - defaultValue) > 0.001;
  const span = Math.max(max - min, 0.0001);
  const clampedVal = Math.max(min, Math.min(max, value));
  const valPct = ((clampedVal - min) / span) * 100;
  const originVal = Math.max(min, Math.min(max, defaultValue));
  const originPct = ((originVal - min) / span) * 100;

  const fillStart = Math.min(valPct, originPct);
  const fillWidth = Math.abs(valPct - originPct);
  const fillColor = axis
    ? AXIS_FILL[axis]
    : modified
      ? 'var(--color-accent)'
      : 'rgba(237, 237, 239, 0.35)';

  return (
    <div className={`group ${compact ? 'space-y-1' : 'space-y-1.5'}`}>
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-1.5 min-w-0">
          {axis ? (
            <span className={`font-mono text-xs font-medium w-3.5 text-center shrink-0 ${AXIS_BADGE[axis]}`}>
              {label}
            </span>
          ) : (
            <span className="text-xs text-fg-secondary truncate">{label}</span>
          )}
          {hint && (
            <span className="text-[11px] text-fg-muted truncate">{hint}</span>
          )}
          {modified && (
            <span
              className="w-1.5 h-1.5 rounded-full bg-accent shrink-0"
              aria-hidden="true"
            />
          )}
        </div>
        <div className="flex items-center gap-1 shrink-0">
          <button
            type="button"
            onClick={() => onChange(defaultValue)}
            title={resetLabel}
            aria-label={`${resetLabel}: ${label}`}
            className={`w-5 h-5 rounded-[6px] flex items-center justify-center text-fg-muted hover:text-fg-primary hover:bg-surface-overlay transition-opacity duration-150 cursor-pointer ${
              modified ? 'opacity-100' : 'opacity-0 pointer-events-none group-hover:opacity-60'
            }`}
          >
            <RotateCcw className="w-3 h-3" strokeWidth={1.5} />
          </button>
          <NumberInput
            value={value}
            min={min}
            max={max}
            step={step}
            decimals={decimals}
            ariaLabel={hint ? `${label} ${hint}` : label}
            onChange={(n) => onChange(Number(n.toFixed(3)))}
            className="w-[62px]"
          />
          <span
            className="text-[11px] font-mono text-fg-muted w-3 shrink-0"
            aria-hidden={!unit}
          >
            {unit}
          </span>
        </div>
      </div>

      <div
        className="relative h-4 flex items-center"
        onDoubleClick={() => onChange(defaultValue)}
        title={resetLabel}
      >
        <div className="w-full h-1 rounded-full bg-surface-active relative overflow-hidden pointer-events-none">
          {fillWidth > 0.05 && (
            <div
              className="absolute top-0 bottom-0 rounded-full opacity-80"
              style={{
                left: `${fillStart}%`,
                width: `${fillWidth}%`,
                backgroundColor: fillColor,
              }}
            />
          )}
        </div>
        <div
          className="absolute top-1/2 -translate-y-1/2 -translate-x-1/2 w-[1px] h-2.5 bg-fg-muted/50 pointer-events-none"
          style={{ left: `${originPct}%` }}
        />
        <input
          type="range"
          min={min}
          max={max}
          step={step}
          value={clampedVal}
          onChange={(e) => onChange(parseFloat(e.target.value))}
          onDoubleClick={() => onChange(defaultValue)}
          aria-label={hint ? `${label} ${hint}` : label}
          className={`studio-range absolute inset-0 w-full h-full ${modified ? 'is-modified' : ''}`}
        />
      </div>
    </div>
  );
}
