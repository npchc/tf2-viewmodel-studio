import { useState, useRef, useEffect, useLayoutEffect, useId, type CSSProperties } from 'react';
import { createPortal } from 'react-dom';
import { Check, ChevronDown } from 'lucide-react';
import { usePresence } from './usePresence';

const SELECT_EXIT_MS = 120;

export interface SelectOption<T extends string = string> {
  value: T;
  label: string;
  sublabel?: string;
  disabled?: boolean;
}

export interface SelectProps<T extends string = string> {
  value: T;
  options: SelectOption<T>[];
  onChange: (value: T) => void;
  placeholder?: string;
  ariaLabel?: string;
  disabled?: boolean;
  className?: string;
  mono?: boolean;
  size?: 'xs' | 'sm';
  placement?: 'auto' | 'top' | 'bottom';
}

export function Select<T extends string = string>({
  value,
  options,
  onChange,
  placeholder = '—',
  ariaLabel,
  disabled = false,
  className = '',
  mono = false,
  size = 'sm',
  placement = 'auto',
}: SelectProps<T>) {
  const [open, setOpen] = useState(false);
  const [activeIndex, setActiveIndex] = useState(-1);
  const [menuStyle, setMenuStyle] = useState<CSSProperties | null>(null);
  const [openSide, setOpenSide] = useState<'top' | 'bottom'>('bottom');
  const rootRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const menuRef = useRef<HTMLUListElement>(null);
  const listId = useId();
  const { mounted, closing } = usePresence(open, SELECT_EXIT_MS);

  const selected = options.find((o) => o.value === value);

  useLayoutEffect(() => {
    if (!open) return;
    const triggerEl = triggerRef.current;
    if (!triggerEl) return;
    const rect = triggerEl.getBoundingClientRect();
    const width = Math.min(Math.max(rect.width, 160), Math.max(0, window.innerWidth - 16));
    const left = Math.max(8, Math.min(rect.left, window.innerWidth - width - 8));
    const spaceBelow = window.innerHeight - rect.bottom;
    const spaceAbove = rect.top;
    const openUp =
      placement === 'top' ||
      (placement === 'auto' && spaceBelow < 220 && spaceAbove > spaceBelow);
    setOpenSide(openUp ? 'top' : 'bottom');

    if (openUp) {
      setMenuStyle({
        position: 'fixed',
        left,
        bottom: window.innerHeight - rect.top + 4,
        width,
        maxHeight: Math.max(120, Math.min(280, spaceAbove - 12)),
        transformOrigin: 'bottom center',
      });
    } else {
      setMenuStyle({
        position: 'fixed',
        left,
        top: rect.bottom + 4,
        width,
        maxHeight: Math.max(120, Math.min(280, spaceBelow - 12)),
        transformOrigin: 'top center',
      });
    }
  }, [open, placement]);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (e: MouseEvent) => {
      const target = e.target as Node;
      if (
        rootRef.current &&
        !rootRef.current.contains(target) &&
        (!menuRef.current || !menuRef.current.contains(target))
      ) {
        setOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        e.stopImmediatePropagation();
        setOpen(false);
      } else if (e.key === 'ArrowDown') {
        e.preventDefault();
        setActiveIndex((i) => Math.min(options.length - 1, i + 1));
      } else if (e.key === 'ArrowUp') {
        e.preventDefault();
        setActiveIndex((i) => Math.max(0, i - 1));
      } else if (e.key === 'Enter' && activeIndex >= 0) {
        e.preventDefault();
        const opt = options[activeIndex];
        if (opt && !opt.disabled) {
          onChange(opt.value);
          setOpen(false);
        }
      }
    };
    const onResize = () => setOpen(false);
    const onScroll = (e: Event) => {
      if (menuRef.current && e.target instanceof Node && menuRef.current.contains(e.target)) {
        return;
      }
      setOpen(false);
    };
    window.addEventListener('mousedown', onPointerDown);
    window.addEventListener('keydown', onKeyDown, true);
    window.addEventListener('resize', onResize);
    window.addEventListener('scroll', onScroll, true);
    return () => {
      window.removeEventListener('mousedown', onPointerDown);
      window.removeEventListener('keydown', onKeyDown, true);
      window.removeEventListener('resize', onResize);
      window.removeEventListener('scroll', onScroll, true);
    };
  }, [open, activeIndex, options, onChange]);

  const heightCls = size === 'xs' ? 'h-7 px-2 text-xs' : 'h-8 px-2.5 text-xs';

  return (
    <div ref={rootRef} className={`relative ${className}`}>
      <button
        ref={triggerRef}
        type="button"
        role="combobox"
        aria-expanded={open}
        aria-controls={listId}
        aria-label={ariaLabel}
        disabled={disabled}
        onClick={() => {
          const next = !open;
          setOpen(next);
          if (next) {
            const idx = options.findIndex((o) => o.value === value);
            setActiveIndex(idx >= 0 ? idx : 0);
          }
        }}
        className={`w-full ${heightCls} inline-flex items-center justify-between gap-2 rounded-[8px] bg-surface-overlay border border-line-subtle hover:border-line-default text-fg-primary transition-colors duration-150 cursor-pointer disabled:opacity-40 disabled:pointer-events-none ${
          mono ? 'font-mono' : ''
        }`}
      >
        <span className="truncate">{selected ? selected.label : placeholder}</span>
        <ChevronDown
          className={`w-3.5 h-3.5 text-fg-muted shrink-0 transition-transform duration-150 ${
            open ? 'rotate-180' : ''
          }`}
          strokeWidth={1.5}
        />
      </button>

      {mounted &&
        menuStyle &&
        createPortal(
          <ul
            ref={menuRef}
            id={listId}
            role="listbox"
            data-select-portal=""
            aria-hidden={closing || undefined}
            inert={closing}
            style={menuStyle}
            className={`${
              closing ? 'animate-studio-pop-out pointer-events-none' : 'animate-studio-pop'
            } ${
              openSide === 'top' ? 'studio-pop-up' : 'studio-pop-down'
            } z-[60] overflow-y-auto p-1 rounded-[8px] bg-surface-raised border border-line-default shadow-[0_12px_32px_rgba(0,0,0,0.48)]`}
          >
            {options.map((opt, idx) => {
              const isSelected = opt.value === value;
              const isHighlighted = idx === activeIndex;
              return (
                <li key={opt.value} role="option" aria-selected={isSelected}>
                  <button
                    type="button"
                    disabled={opt.disabled}
                    onMouseEnter={() => setActiveIndex(idx)}
                    onClick={() => {
                      onChange(opt.value);
                      setOpen(false);
                    }}
                    className={`w-full px-2 py-1.5 rounded-[6px] flex items-center justify-between gap-2 text-left text-xs transition-colors duration-100 cursor-pointer disabled:opacity-40 ${
                      mono ? 'font-mono' : ''
                    } ${
                      isSelected
                        ? 'bg-accent-soft text-accent-ink'
                        : isHighlighted
                          ? 'bg-surface-overlay text-fg-primary'
                          : 'text-fg-secondary'
                    }`}
                  >
                    <div className="min-w-0">
                      <div className="truncate">{opt.label}</div>
                      {opt.sublabel && (
                        <div className="text-[11px] text-fg-muted truncate font-sans">
                          {opt.sublabel}
                        </div>
                      )}
                    </div>
                    {isSelected && <Check className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />}
                  </button>
                </li>
              );
            })}
          </ul>,
          document.body,
        )}
    </div>
  );
}
