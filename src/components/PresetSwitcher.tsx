import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  Bookmark,
  Check,
  ChevronDown,
  Copy,
  Edit3,
  Plus,
  RotateCcw,
  Save,
  Search,
  SlidersHorizontal,
  Trash2,
} from 'lucide-react';
import { useI18n } from '../i18n';
import type { PresetScope, StoredPreset } from '../types';
import { Badge, Button, Collapsible, Popover, SegmentedControl, Switch, type BadgeTone } from './ui';

export interface PresetSwitcherProps {
  disabled?: boolean;
  userPresets: StoredPreset[];
  activePreset: StoredPreset | null;
  activePresetDirty: boolean;
  onSelectPreset: (preset: StoredPreset) => void;
  onUpdateActivePreset: () => void;
  onCreatePreset: (params: {
    name: string;
    scope: PresetScope;
    includeCamera: boolean;
  }) => void;
  onRenamePreset: (preset: StoredPreset, newName: string) => void;
  onDeletePreset: (id: string) => void;
  onCopyPresetCode: (preset: StoredPreset) => Promise<void> | void;
  onResetAllToStock: () => void;
  onOpenPresetsModal: () => void;
}

const SCOPE_TONE: Record<PresetScope, BadgeTone> = {
  group: 'neutral',
  class: 'neutral',
  full: 'accent',
};

export const PresetSwitcher: React.FC<PresetSwitcherProps> = ({
  disabled = false,
  userPresets,
  activePreset,
  activePresetDirty,
  onSelectPreset,
  onUpdateActivePreset,
  onCreatePreset,
  onRenamePreset,
  onDeletePreset,
  onCopyPresetCode,
  onResetAllToStock,
  onOpenPresetsModal,
}) => {
  const { t, fmt } = useI18n();
  const [open, setOpen] = useState(false);
  const [search, setSearch] = useState('');
  const [showCreate, setShowCreate] = useState(false);
  const [newName, setNewName] = useState('');
  const [newScope, setNewScope] = useState<PresetScope>('full');
  const [newIncludeCam, setNewIncludeCam] = useState(true);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editingName, setEditingName] = useState('');
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [confirmResetAll, setConfirmResetAll] = useState(false);
  const newNameInputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (open && showCreate) {
      newNameInputRef.current?.focus({ preventScroll: true });
    }
  }, [open, showCreate]);

  const scopeShort = (scope: PresetScope) =>
    scope === 'group'
      ? t.presets.scopeGroupShort
      : scope === 'class'
        ? t.presets.scopeClassShort
        : t.presets.scopeFullShort;

  const filteredPresets = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return userPresets;
    return userPresets.filter(
      (p) =>
        p.name.toLowerCase().includes(q) ||
        p.description.toLowerCase().includes(q)
    );
  }, [userPresets, search]);

  const handleClose = () => {
    setOpen(false);
    setShowCreate(false);
    setEditingId(null);
    setConfirmResetAll(false);
  };

  const handleCreateSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = newName.trim();
    if (!trimmed) return;
    onCreatePreset({
      name: trimmed,
      scope: newScope,
      includeCamera: newIncludeCam,
    });
    setNewName('');
    setShowCreate(false);
  };

  const commitRename = (preset: StoredPreset) => {
    const trimmed = editingName.trim();
    if (trimmed && trimmed !== preset.name) {
      onRenamePreset(preset, trimmed);
    }
    setEditingId(null);
  };

  const handleCopy = async (preset: StoredPreset) => {
    await onCopyPresetCode(preset);
    setCopiedId(preset.id);
    window.setTimeout(() => setCopiedId((cur) => (cur === preset.id ? null : cur)), 1600);
  };

  return (
    <Popover
      open={open}
      onClose={handleClose}
      align="end"
      widthClass="w-[348px]"
      trigger={
        <button
          type="button"
          disabled={disabled}
          onClick={() => setOpen((v) => !v)}
          aria-expanded={open}
          title={
            activePreset
              ? activePresetDirty
                ? `${activePreset.name} · ${t.presets.modifiedBadge}`
                : activePreset.name
              : t.presets.noActivePreset
          }
          className={`h-8 px-2.5 rounded-[8px] border text-xs font-medium inline-flex items-center gap-1.5 max-w-[200px] transition-[background-color,border-color,color,opacity,transform,scale] duration-150 ease-[var(--ease-studio)] active:scale-[0.98] cursor-pointer disabled:opacity-45 disabled:pointer-events-none ${
            open
              ? 'bg-surface-overlay border-line-default text-fg-primary'
              : activePreset
                ? 'bg-surface-sunken hover:bg-surface-overlay border-line-subtle hover:border-line-default text-fg-primary'
                : 'bg-transparent hover:bg-surface-overlay border-transparent hover:border-line-subtle text-fg-secondary hover:text-fg-primary'
          }`}
        >
          <Bookmark
            className={`w-3.5 h-3.5 shrink-0 ${
              activePreset ? 'text-accent-ink' : 'text-fg-muted'
            }`}
            strokeWidth={1.5}
          />
          <span className="truncate">
            {activePreset ? activePreset.name : t.presets.noActivePreset}
          </span>
          {activePreset && activePresetDirty && (
            <span
              className="w-1.5 h-1.5 rounded-full bg-accent shrink-0"
              aria-label={t.presets.modifiedBadge}
            />
          )}
          <ChevronDown
            className={`w-3.5 h-3.5 text-fg-muted shrink-0 transition-transform duration-150 ${
              open ? 'rotate-180' : ''
            }`}
            strokeWidth={1.5}
          />
        </button>
      }
    >
      <div className="space-y-2.5">
        {/* Dirty active preset banner */}
        {activePreset && activePresetDirty && (
          <div className="rounded-[8px] bg-accent-soft border border-accent-line p-2.5 space-y-2">
            <div className="flex items-center justify-between gap-2 min-w-0">
              <div className="flex items-center gap-1.5 min-w-0">
                <span className="w-1.5 h-1.5 rounded-full bg-accent shrink-0" />
                <span className="text-xs font-medium text-fg-primary truncate">
                  {activePreset.name}
                </span>
              </div>
              <Badge tone="accent">{t.presets.modifiedBadge}</Badge>
            </div>
            <div className="flex items-center gap-1.5">
              <Button
                variant="primary"
                size="xs"
                className="flex-1 h-7 justify-center"
                onClick={() => onUpdateActivePreset()}
              >
                <Save className="w-3.5 h-3.5" strokeWidth={1.5} />
                <span className="truncate">
                  {fmt(t.presets.updateNamed, { name: activePreset.name })}
                </span>
              </Button>
              <Button
                variant="secondary"
                size="xs"
                className="h-7 shrink-0"
                onClick={() => {
                  setShowCreate(true);
                  setNewScope(activePreset.scope);
                }}
              >
                {t.presets.saveAsNew}
              </Button>
            </div>
          </div>
        )}

        {/* Header row + inline quick create form */}
        <div>
          <div className="flex items-center justify-between gap-2">
            <div className="text-xs font-medium text-fg-secondary tabular-nums">
              {t.presets.modalTitle}
              {userPresets.length > 0 && (
                <span className="text-fg-muted font-normal"> ({userPresets.length})</span>
              )}
            </div>
            <Button
              variant={showCreate ? 'secondary' : 'accentGhost'}
              size="xs"
              className="h-6 px-2"
              onClick={() => setShowCreate((v) => !v)}
            >
              <Plus className="w-3.5 h-3.5" strokeWidth={1.5} />
              {t.presets.quickNewBtn}
            </Button>
          </div>

          <Collapsible open={showCreate}>
            <div className="pt-2.5">
            <form
              onSubmit={handleCreateSubmit}
              className="rounded-[8px] bg-surface-base border border-line-subtle p-2.5 space-y-2"
            >
              <input
                ref={newNameInputRef}
                type="text"
                value={newName}
                onChange={(e) => setNewName(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Escape') {
                    e.stopPropagation();
                    setShowCreate(false);
                  }
                }}
                placeholder={t.presets.namePlaceholder}
                aria-label={t.presets.namePlaceholder}
                className="w-full h-7 bg-surface-sunken border border-line-subtle focus:border-accent-line rounded-[6px] px-2.5 text-xs text-fg-primary placeholder:text-fg-muted"
              />
              <SegmentedControl<PresetScope>
                size="xs"
                value={newScope}
                onChange={setNewScope}
                ariaLabel={t.presets.scopeLabel}
                className="w-full"
                options={(['full', 'class', 'group'] as PresetScope[]).map((sc) => ({
                  value: sc,
                  label: scopeShort(sc),
                }))}
              />
              <div className="flex items-center justify-between gap-2 pt-0.5">
                <label className="flex items-center gap-1.5 text-[11px] text-fg-secondary cursor-pointer select-none">
                  <Switch
                    checked={newIncludeCam}
                    ariaLabel={t.presets.includeCamera}
                    onChange={setNewIncludeCam}
                  />
                  <span className="truncate">{t.presets.includeCamera}</span>
                </label>
                <Button
                  type="submit"
                  variant="primary"
                  size="xs"
                  className="h-6 px-2.5 shrink-0"
                  disabled={!newName.trim()}
                >
                  {t.presets.saveNew}
                </Button>
              </div>
            </form>
            </div>
          </Collapsible>
        </div>

        {/* Search when list grows */}
        {userPresets.length >= 5 && (
          <div className="relative">
            <Search
              className="w-3.5 h-3.5 text-fg-muted absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none"
              strokeWidth={1.5}
            />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder={t.presets.searchPlaceholder}
              aria-label={t.presets.searchPlaceholder}
              className="w-full h-7 pl-8 pr-2.5 rounded-[8px] bg-surface-base border border-line-subtle focus:border-accent-line text-xs text-fg-primary placeholder:text-fg-muted"
            />
          </div>
        )}

        {/* Preset list */}
        {userPresets.length === 0 ? (
          <div className="rounded-[8px] bg-surface-base/70 border border-dashed border-line-subtle px-3 py-5 text-center space-y-2">
            <div className="text-xs font-medium text-fg-secondary">
              {t.presets.emptyMine}
            </div>
            <div className="text-[11px] text-fg-muted leading-snug">
              {t.presets.emptyMineHint}
            </div>
            {!showCreate && (
              <Button
                variant="primary"
                size="xs"
                className="h-7 mt-1"
                onClick={() => setShowCreate(true)}
              >
                <Plus className="w-3.5 h-3.5" strokeWidth={1.5} />
                {t.presets.saveCurrentTitle}
              </Button>
            )}
          </div>
        ) : filteredPresets.length === 0 ? (
          <div className="text-xs text-fg-muted text-center py-4">
            {t.presets.emptySearch}
          </div>
        ) : (
          <div className="max-h-60 overflow-y-auto -mx-1 px-1 space-y-1">
            {filteredPresets.map((p) => {
              const isActive = activePreset?.id === p.id;
              const isEditing = editingId === p.id;
              return (
                <div
                  key={p.id}
                  className={`group rounded-[8px] px-2 py-1.5 flex items-center gap-1.5 transition-colors duration-100 ${
                    isActive
                      ? 'bg-accent-soft/80 border border-accent-line'
                      : 'border border-transparent hover:bg-surface-overlay'
                  }`}
                >
                  {isEditing ? (
                    <input
                      type="text"
                      autoFocus
                      value={editingName}
                      onChange={(e) => setEditingName(e.target.value)}
                      onBlur={() => commitRename(p)}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter') commitRename(p);
                        if (e.key === 'Escape') {
                          e.stopPropagation();
                          setEditingId(null);
                        }
                      }}
                      className="flex-1 min-w-0 h-6 bg-surface-base border border-accent-line rounded-[6px] px-2 text-xs text-fg-primary"
                    />
                  ) : (
                    <button
                      type="button"
                      onClick={() => {
                        onSelectPreset(p);
                        handleClose();
                      }}
                      className="flex-1 min-w-0 flex items-center gap-2 text-left cursor-pointer"
                    >
                      <span className="w-3.5 h-3.5 flex items-center justify-center shrink-0">
                        {isActive ? (
                          <Check className="w-3.5 h-3.5 text-accent-ink" strokeWidth={1.5} />
                        ) : (
                          <span className="w-1 h-1 rounded-full bg-fg-muted/40 group-hover:bg-fg-muted" />
                        )}
                      </span>
                      <span className="text-xs font-medium text-fg-primary truncate">
                        {p.name}
                      </span>
                      {isActive && activePresetDirty && (
                        <span
                          className="w-1.5 h-1.5 rounded-full bg-accent shrink-0"
                          title={t.presets.modifiedBadge}
                        />
                      )}
                    </button>
                  )}

                  <Badge tone={SCOPE_TONE[p.scope]} className="shrink-0">
                    {scopeShort(p.scope)}
                  </Badge>

                  {!isEditing && (
                    <div className="flex items-center gap-0.5 shrink-0 opacity-75 group-hover:opacity-100">
                      <button
                        type="button"
                        onClick={() => {
                          setEditingId(p.id);
                          setEditingName(p.name);
                        }}
                        title={t.presets.rename}
                        aria-label={t.presets.rename}
                        className="w-6 h-6 rounded-[6px] hover:bg-surface-base text-fg-muted hover:text-fg-primary flex items-center justify-center cursor-pointer"
                      >
                        <Edit3 className="w-3 h-3" strokeWidth={1.5} />
                      </button>
                      <button
                        type="button"
                        onClick={() => void handleCopy(p)}
                        title={t.presets.copyCode}
                        aria-label={t.presets.copyCode}
                        className="w-6 h-6 rounded-[6px] hover:bg-surface-base text-fg-muted hover:text-fg-primary flex items-center justify-center cursor-pointer"
                      >
                        {copiedId === p.id ? (
                          <Check className="w-3 h-3 text-status-ok" strokeWidth={1.8} />
                        ) : (
                          <Copy className="w-3 h-3" strokeWidth={1.5} />
                        )}
                      </button>
                      <button
                        type="button"
                        onClick={() => onDeletePreset(p.id)}
                        title={t.presets.delete}
                        aria-label={t.presets.delete}
                        className="w-6 h-6 rounded-[6px] hover:bg-status-err-soft text-fg-muted hover:text-status-err flex items-center justify-center cursor-pointer"
                      >
                        <Trash2 className="w-3 h-3" strokeWidth={1.5} />
                      </button>
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}

        {/* Footer actions */}
        <div className="pt-2 border-t border-line-subtle space-y-1.5">
          <button
            type="button"
            onClick={() => {
              handleClose();
              onOpenPresetsModal();
            }}
            className="w-full h-7 px-2 rounded-[8px] hover:bg-surface-overlay text-xs text-fg-secondary hover:text-fg-primary flex items-center justify-between gap-2 transition-colors cursor-pointer"
          >
            <span className="flex items-center gap-2 truncate">
              <SlidersHorizontal className="w-3.5 h-3.5 text-fg-muted shrink-0" strokeWidth={1.5} />
              <span className="truncate">{t.presets.managePresets}</span>
            </span>
          </button>

          {confirmResetAll ? (
            <div className="rounded-[8px] bg-status-err-soft border border-status-err-line px-2.5 py-1.5 flex items-center justify-between gap-2">
              <span className="text-[11px] text-fg-primary truncate">
                {t.presets.resetAllConfirm}
              </span>
              <div className="flex items-center gap-1 shrink-0">
                <Button
                  variant="ghost"
                  size="xs"
                  className="h-6 px-1.5"
                  onClick={() => setConfirmResetAll(false)}
                >
                  {t.presets.cancel}
                </Button>
                <Button
                  variant="danger"
                  size="xs"
                  className="h-6 px-2"
                  onClick={() => {
                    onResetAllToStock();
                    handleClose();
                  }}
                >
                  {t.inspector.reset}
                </Button>
              </div>
            </div>
          ) : (
            <button
              type="button"
              onClick={() => setConfirmResetAll(true)}
              className="w-full h-7 px-2 rounded-[8px] hover:bg-surface-overlay text-xs text-fg-muted hover:text-fg-secondary flex items-center gap-2 transition-colors cursor-pointer"
            >
              <RotateCcw className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
              <span className="truncate">{t.presets.resetAllStock}</span>
            </button>
          )}
        </div>
      </div>
    </Popover>
  );
};
