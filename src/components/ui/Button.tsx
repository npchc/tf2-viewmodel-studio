import { forwardRef, type ButtonHTMLAttributes } from 'react';

export type ButtonVariant = 'primary' | 'secondary' | 'ghost' | 'danger' | 'accentGhost';
export type ButtonSize = 'xs' | 'sm' | 'md' | 'icon' | 'iconSm';

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  active?: boolean;
}

const VARIANT_CLASSES: Record<ButtonVariant, string> = {
  primary:
    'bg-accent text-accent-fg border border-transparent hover:bg-accent-hover shadow-[inset_0_1px_0_rgba(255,255,255,0.22)] font-medium',
  secondary:
    'bg-surface-overlay text-fg-primary border border-line-default hover:bg-surface-active hover:border-line-strong',
  ghost:
    'bg-transparent text-fg-secondary border border-transparent hover:bg-surface-overlay hover:text-fg-primary',
  accentGhost:
    'bg-accent-soft text-accent-ink border border-accent-line hover:bg-accent/20',
  danger:
    'bg-status-err-soft text-status-err border border-status-err-line hover:bg-status-err/20',
};

const ACTIVE_CLASSES: Partial<Record<ButtonVariant, string>> = {
  secondary: 'bg-accent-soft text-accent-ink border-accent-line hover:bg-accent/20 hover:border-accent-line',
  ghost: 'bg-accent-soft text-accent-ink border-accent-line hover:bg-accent/20 hover:text-accent-ink',
};

const SIZE_CLASSES: Record<ButtonSize, string> = {
  xs: 'h-6 px-2 text-xs rounded-[6px] gap-1',
  sm: 'h-8 px-2.5 text-xs rounded-[8px] gap-1.5',
  md: 'h-9 px-3.5 text-[13px] rounded-[8px] gap-2',
  icon: 'h-8 w-8 rounded-[8px] justify-center',
  iconSm: 'h-7 w-7 rounded-[6px] justify-center',
};

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(function Button(
  { variant = 'secondary', size = 'sm', active = false, className = '', type = 'button', ...props },
  ref
) {
  const variantClass = active ? ACTIVE_CLASSES[variant] ?? VARIANT_CLASSES[variant] : VARIANT_CLASSES[variant];
  return (
    <button
      ref={ref}
      type={type}
      className={`inline-flex items-center whitespace-nowrap shrink-0 select-none cursor-pointer transition-[background-color,border-color,color,opacity,transform,scale] duration-150 ease-[var(--ease-studio)] active:scale-[0.98] disabled:opacity-40 disabled:pointer-events-none ${variantClass} ${SIZE_CLASSES[size]} ${className}`}
      {...props}
    />
  );
});
