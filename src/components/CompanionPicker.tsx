import React, { useState } from 'react';
import { Check, ChevronDown, Layers2, Loader2 } from 'lucide-react';
import { useI18n } from '../i18n';
import { Popover } from './ui';

export interface CompanionOption {
  groupTag: string;
  label: string;
  sublabel?: string;
}

export interface CompanionPickerProps {
  options: CompanionOption[];
  value: string | null;
  loading?: boolean;
  onChange: (groupTag: string | null) => void;
}

export const CompanionPicker: React.FC<CompanionPickerProps> = ({
  options,
  value,
  loading = false,
  onChange,
}) => {
  const { t } = useI18n();
  const [open, setOpen] = useState(false);

  const selected = value ? options.find((o) => o.groupTag === value) ?? null : null;
  const triggerLabel = selected ? selected.label : t.viewport.companionButtonOff;

  const handleSelect = (next: string | null) => {
    onChange(next);
    setOpen(false);
  };

  return (
    <Popover
      open={open}
      onClose={() => setOpen(false)}
      align="start"
      widthClass="w-[248px]"
      trigger={
        <button
          type="button"
          onClick={() => setOpen((v) => !v)}
          aria-expanded={open}
          aria-haspopup="dialog"
          title={t.viewport.companionTooltip}
          className="h-7 px-2.5 rounded-[8px] bg-surface-void/75 hover:bg-surface-raised/92 border border-line-subtle hover:border-line-default text-[11px] font-medium text-fg-primary flex items-center gap-1.5 max-w-[190px] backdrop-blur-sm transition-[background-color,border-color,color,opacity,transform,scale] duration-150 ease-[var(--ease-studio)] active:scale-[0.98] cursor-pointer"
        >
          {loading ? (
            <Loader2
              className="w-3.5 h-3.5 shrink-0 text-accent-ink animate-spin"
              strokeWidth={1.5}
            />
          ) : (
            <Layers2
              className={`w-3.5 h-3.5 shrink-0 ${
                selected ? 'text-accent-ink' : 'text-fg-muted'
              }`}
              strokeWidth={1.5}
            />
          )}
          <span className="truncate">{triggerLabel}</span>
          <ChevronDown
            className={`w-3 h-3 shrink-0 text-fg-muted transition-transform duration-150 ${
              open ? 'rotate-180' : ''
            }`}
            strokeWidth={1.5}
          />
        </button>
      }
    >
      <div className="space-y-2">
        <div className="text-[11px] font-medium text-fg-secondary">
          {t.viewport.companionTitle}
        </div>

        <div className="space-y-0.5 max-h-64 overflow-y-auto">
          <button
            type="button"
            aria-pressed={selected === null}
            onClick={() => handleSelect(null)}
            className={`w-full px-2 py-1.5 rounded-[6px] flex items-center justify-between gap-2 text-left text-xs transition-colors cursor-pointer ${
              selected === null
                ? 'bg-accent-soft text-accent-ink'
                : 'text-fg-primary hover:bg-surface-overlay'
            }`}
          >
            <span className="truncate">{t.viewport.companionNone}</span>
            {selected === null && <Check className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />}
          </button>

          <div className="h-[1px] bg-line-subtle my-1" aria-hidden="true" />

          {options.map((opt) => {
            const active = selected?.groupTag === opt.groupTag;
            return (
              <button
                key={opt.groupTag}
                type="button"
                aria-pressed={active}
                onClick={() => handleSelect(opt.groupTag)}
                className={`w-full px-2 py-1.5 rounded-[6px] flex items-center justify-between gap-2 text-left transition-colors cursor-pointer ${
                  active
                    ? 'bg-accent-soft text-accent-ink'
                    : 'text-fg-primary hover:bg-surface-overlay'
                }`}
              >
                <div className="min-w-0">
                  <div className="text-xs font-medium leading-tight truncate">
                    {opt.label}
                  </div>
                  {opt.sublabel && (
                    <div className="text-[11px] text-fg-muted leading-tight truncate">
                      {opt.sublabel}
                    </div>
                  )}
                </div>
                {active && <Check className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />}
              </button>
            );
          })}
        </div>

        <div className="pt-2 border-t border-line-subtle text-[11px] text-fg-muted leading-snug">
          {t.viewport.companionHint}
        </div>
      </div>
    </Popover>
  );
};
