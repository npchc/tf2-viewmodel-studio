import type { ReactNode } from 'react';

export interface SegmentedOption<T extends string> {
  value: T;
  label: ReactNode;
  title?: string;
  ariaLabel?: string;
  disabled?: boolean;
}

export interface SegmentedControlProps<T extends string> {
  value: T;
  options: SegmentedOption<T>[];
  onChange: (value: T) => void;
  ariaLabel?: string;
  size?: 'xs' | 'sm';
  fullWidth?: boolean;
  className?: string;
}

export function SegmentedControl<T extends string>({
  value,
  options,
  onChange,
  ariaLabel,
  size = 'sm',
  fullWidth = false,
  className = '',
}: SegmentedControlProps<T>) {
  const height = size === 'xs' ? 'h-6 text-xs px-2' : 'h-7 text-xs px-2.5';
  return (
    <div
      role="group"
      aria-label={ariaLabel}
      className={`inline-flex items-center p-0.5 rounded-[8px] bg-surface-sunken border border-line-subtle gap-0.5 ${
        fullWidth ? 'w-full' : ''
      } ${className}`}
    >
      {options.map((opt) => {
        const active = opt.value === value;
        return (
          <button
            key={opt.value}
            type="button"
            title={opt.title}
            aria-label={opt.ariaLabel}
            aria-pressed={active}
            disabled={opt.disabled}
            onClick={() => onChange(opt.value)}
            className={`${height} ${
              fullWidth ? 'flex-1 justify-center' : ''
            } inline-flex items-center gap-1.5 rounded-[6px] whitespace-nowrap cursor-pointer transition-[background-color,color,box-shadow] duration-150 ease-[var(--ease-studio)] disabled:opacity-40 disabled:pointer-events-none ${
              active
                ? 'bg-surface-active text-fg-primary shadow-[inset_0_1px_0_rgba(255,255,255,0.08)] font-medium'
                : 'text-fg-secondary hover:text-fg-primary hover:bg-surface-overlay/60'
            }`}
          >
            {opt.label}
          </button>
        );
      })}
    </div>
  );
}
