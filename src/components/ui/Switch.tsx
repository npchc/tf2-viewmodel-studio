export interface SwitchProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  ariaLabel?: string;
  size?: 'sm' | 'md';
  id?: string;
}

export function Switch({
  checked,
  onChange,
  disabled = false,
  ariaLabel,
  size = 'sm',
  id,
}: SwitchProps) {
  const trackSize = size === 'md' ? 'w-9 h-5' : 'w-7 h-4';
  const thumbSize = size === 'md' ? 'w-3.5 h-3.5' : 'w-2.5 h-2.5';
  const thumbTranslate = size === 'md'
    ? checked ? 'translate-x-[18px]' : 'translate-x-[3px]'
    : checked ? 'translate-x-[13px]' : 'translate-x-[3px]';

  return (
    <button
      id={id}
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={ariaLabel}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={`relative inline-flex items-center shrink-0 rounded-full border cursor-pointer transition-[background-color,border-color,opacity] duration-150 ease-[var(--ease-studio)] disabled:opacity-40 disabled:cursor-not-allowed ${trackSize} ${
        checked
          ? 'bg-accent border-accent'
          : 'bg-surface-active border-line-default hover:border-line-strong'
      }`}
    >
      <span
        className={`pointer-events-none inline-block rounded-full transition-transform duration-150 ease-[var(--ease-studio)] ${thumbSize} ${thumbTranslate} ${
          checked ? 'bg-accent-fg' : 'bg-fg-secondary'
        }`}
      />
    </button>
  );
}
