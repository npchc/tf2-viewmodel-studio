import React, { useEffect, useMemo, useState } from 'react';
import {
  Bookmark,
  Check,
  Copy,
  Edit3,
  Plus,
  RotateCcw,
  Search,
  Share2,
  Trash2,
  Undo2,
} from 'lucide-react';
import { useI18n } from '../i18n';
import {
  decodePresetCode,
  encodePresetCode,
  summarizePresetPayload,
  type DecodedPreset,
} from '../presetCodec';
import {
  buildClassPreset,
  buildFullPreset,
  buildGroupPreset,
  buildUpdatedPreset,
  extractCameraSnapshot,
} from '../presets';
import type {
  CameraSettings,
  ClassCatalog,
  GroupSettings,
  PresetCameraSnapshot,
  PresetScope,
  StoredPreset,
} from '../types';
import { Badge, Button, ModalShell, SegmentedControl, Select, Switch, type BadgeTone } from './ui';

interface PresetsModalProps {
  open?: boolean;
  activeClass: ClassCatalog | undefined;
  activeGroupLabel: string;
  activeGroupTag: string;
  currentSettings: GroupSettings;
  settingsByClass: Record<string, Record<string, GroupSettings>>;
  camera: CameraSettings;
  userPresets: StoredPreset[];
  activePresetId: string | null;
  activePresetDirty: boolean;
  canUndo: boolean;
  onApplyPreset: (
    preset: Pick<StoredPreset, 'name' | 'scope' | 'payload'> & { id?: string },
    targetMode: 'auto' | 'group' | 'class' | 'all'
  ) => void;
  onUndo: () => void;
  onSaveUserPreset: (preset: StoredPreset, makeActive?: boolean) => void;
  onDeleteUserPreset: (id: string) => void;
  onResetAllToStock: () => void;
  onClose: () => void;
  onToast: (msg: string) => void;
}

const SCOPE_TONE: Record<PresetScope, BadgeTone> = {
  group: 'neutral',
  class: 'neutral',
  full: 'accent',
};

export const PresetsModal: React.FC<PresetsModalProps> = ({
  open = true,
  activeClass,
  activeGroupLabel,
  activeGroupTag,
  currentSettings,
  settingsByClass,
  camera,
  userPresets,
  activePresetId,
  activePresetDirty,
  canUndo,
  onApplyPreset,
  onUndo,
  onSaveUserPreset,
  onDeleteUserPreset,
  onResetAllToStock,
  onClose,
  onToast,
}) => {
  const { t, fmt, getClassName } = useI18n();
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [search, setSearch] = useState('');
  const [confirmResetAll, setConfirmResetAll] = useState(false);

  const [saveName, setSaveName] = useState('');
  const [saveDesc, setSaveDesc] = useState('');
  const [saveScope, setSaveScope] = useState<PresetScope>('full');
  const [saveIncludeCam, setSaveIncludeCam] = useState(true);

  const [editingId, setEditingId] = useState<string | null>(null);
  const [editingName, setEditingName] = useState('');

  const [importText, setImportText] = useState('');
  const [decoded, setDecoded] = useState<DecodedPreset | null>(null);
  const [decodeError, setDecodeError] = useState<string | null>(null);
  const [importTarget, setImportTarget] = useState<'auto' | 'group' | 'class' | 'all'>(
    'auto'
  );

  useEffect(() => {
    const trimmed = importText.trim();
    if (!trimmed) {
      setDecoded(null);
      setDecodeError(null);
      return;
    }
    let cancelled = false;
    decodePresetCode(trimmed)
      .then((res) => {
        if (!cancelled) {
          setDecoded(res);
          setDecodeError(null);
        }
      })
      .catch((err) => {
        if (!cancelled) {
          setDecoded(null);
          setDecodeError(err instanceof Error ? err.message : t.presets.shareDecodeError);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [importText, t.presets.shareDecodeError]);

  const cameraSnapshot: PresetCameraSnapshot = useMemo(
    () => extractCameraSnapshot(camera),
    [camera]
  );

  const filteredPresets = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return userPresets;
    return userPresets.filter(
      (p) =>
        p.name.toLowerCase().includes(q) ||
        p.description.toLowerCase().includes(q)
    );
  }, [userPresets, search]);

  const scopeLabel = (scope: PresetScope) =>
    scope === 'group'
      ? t.presets.scopeGroup
      : scope === 'class'
        ? t.presets.scopeClass
        : t.presets.scopeFull;

  const handleCopyCode = async (
    id: string,
    preset: Pick<StoredPreset, 'name' | 'description' | 'scope' | 'tags' | 'payload'>
  ) => {
    try {
      const code = await encodePresetCode(preset);
      await navigator.clipboard.writeText(code);
      setCopiedId(id);
      onToast(fmt(t.toasts.copiedGroupCode, { name: preset.name }));
      window.setTimeout(() => setCopiedId((cur) => (cur === id ? null : cur)), 1800);
    } catch {
      onToast(t.toasts.copiedFailed);
    }
  };

  const handleCopyCurrent = async (scope: PresetScope) => {
    const clsName = activeClass ? getClassName(activeClass.id, activeClass.name) : 'TF2';
    if (scope === 'group') {
      const p = buildGroupPreset({
        name: `${clsName} ${activeGroupLabel}`,
        description: activeGroupTag,
        group: currentSettings,
        classId: activeClass?.id,
        groupTag: activeGroupTag,
        camera: cameraSnapshot,
      });
      await handleCopyCode('cur-group', p);
    } else if (scope === 'class' && activeClass) {
      const p = buildClassPreset({
        name: clsName,
        description: clsName,
        classId: activeClass.id,
        classSettings: settingsByClass[activeClass.id] ?? {},
        camera: cameraSnapshot,
      });
      await handleCopyCode('cur-class', p);
    } else {
      const p = buildFullPreset({
        name: t.presets.fullLoadoutName,
        description: '',
        settingsByClass,
        camera: cameraSnapshot,
      });
      await handleCopyCode('cur-full', p);
    }
  };

  const handleCreateCustom = (e: React.FormEvent) => {
    e.preventDefault();
    const name = saveName.trim();
    if (!name) return;
    const cam = saveIncludeCam ? cameraSnapshot : undefined;
    let preset: StoredPreset;
    if (saveScope === 'group') {
      preset = buildGroupPreset({
        name,
        description: saveDesc,
        group: currentSettings,
        classId: activeClass?.id,
        groupTag: activeGroupTag,
        camera: cam,
      });
    } else if (saveScope === 'class' && activeClass) {
      preset = buildClassPreset({
        name,
        description: saveDesc,
        classId: activeClass.id,
        classSettings: settingsByClass[activeClass.id] ?? {},
        camera: cam,
      });
    } else {
      preset = buildFullPreset({
        name,
        description: saveDesc,
        settingsByClass,
        camera: cam,
      });
    }
    onSaveUserPreset(preset, true);
    setSaveName('');
    setSaveDesc('');
  };

  const handleOverwrite = (preset: StoredPreset) => {
    const updated = buildUpdatedPreset({
      preset,
      currentSettings,
      settingsByClass,
      activeClassId: activeClass?.id ?? 'scout',
      activeGroupTag,
      camera,
      includeCamera: saveIncludeCam,
    });
    onSaveUserPreset(updated, preset.id === activePresetId);
  };

  const commitRename = (preset: StoredPreset) => {
    const nextName = editingName.trim();
    if (nextName && nextName !== preset.name) {
      onSaveUserPreset({
        ...preset,
        name: nextName,
        updatedAt: new Date().toISOString(),
      });
    }
    setEditingId(null);
  };

  const renderCameraChips = (cam?: PresetCameraSnapshot) => {
    if (!cam) return null;
    return (
      <div className="flex flex-wrap items-center gap-1 pt-1">
        {cam.viewmodelFov !== undefined && (
          <Badge tone="neutral" className="font-mono">
            {t.presets.vmShort} {cam.viewmodelFov}
          </Badge>
        )}
        {cam.fovDesired !== undefined && (
          <Badge tone="neutral" className="font-mono">
            {t.presets.fovShort} {cam.fovDesired}
          </Badge>
        )}
        {cam.minViewmodels !== undefined && (
          <Badge tone={cam.minViewmodels ? 'accent' : 'neutral'}>
            {cam.minViewmodels ? t.presets.minmodeOn : t.presets.minmodeOff}
          </Badge>
        )}
        {cam.flipViewmodels && (
          <Badge tone="neutral">{t.presets.flippedOn}</Badge>
        )}
      </div>
    );
  };

  return (
    <ModalShell
      open={open}
      onClose={onClose}
      title={t.presets.modalTitle}
      icon={<Bookmark className="w-4 h-4" strokeWidth={1.5} />}
      maxWidth="max-w-3xl"
      closeAriaLabel={t.settings.close}
      bodyClassName="p-0 flex flex-col min-h-0"
      headerRight={
        canUndo ? (
          <Button variant="secondary" size="xs" className="h-7" onClick={onUndo}>
            <Undo2 className="w-3.5 h-3.5 text-accent-ink" strokeWidth={1.5} />
            {t.presets.undoLast}
          </Button>
        ) : undefined
      }
    >
      {/* Scrollable content */}
      <div className="flex-1 overflow-y-auto p-5 space-y-6">
        {/* Save current setup */}
        <form onSubmit={handleCreateCustom} className="space-y-3 pb-5 border-b border-line-subtle">
          <div className="text-xs font-medium text-fg-primary">
            {t.presets.saveCurrentTitle}
          </div>
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
            <input
              type="text"
              value={saveName}
              onChange={(e) => setSaveName(e.target.value)}
              placeholder={t.presets.namePlaceholder}
              aria-label={t.presets.namePlaceholder}
              className="h-8 bg-surface-base border border-line-subtle hover:border-line-default rounded-[8px] px-3 text-xs text-fg-primary placeholder:text-fg-muted"
            />
            <input
              type="text"
              value={saveDesc}
              onChange={(e) => setSaveDesc(e.target.value)}
              placeholder={t.presets.descPlaceholder}
              aria-label={t.presets.descPlaceholder}
              className="h-8 bg-surface-base border border-line-subtle hover:border-line-default rounded-[8px] px-3 text-xs text-fg-primary placeholder:text-fg-muted"
            />
          </div>
          <div className="flex flex-wrap items-center justify-between gap-3">
            <SegmentedControl<PresetScope>
              size="xs"
              value={saveScope}
              onChange={setSaveScope}
              ariaLabel={t.presets.scopeLabel}
              options={(['full', 'class', 'group'] as PresetScope[]).map((sc) => ({
                value: sc,
                label: scopeLabel(sc),
              }))}
            />

            <div className="flex items-center gap-2 text-xs text-fg-secondary">
              <Switch
                checked={saveIncludeCam}
                ariaLabel={t.presets.includeCamera}
                onChange={setSaveIncludeCam}
              />
              <span>{t.presets.includeCamera}</span>
            </div>

            <Button type="submit" variant="primary" size="sm" disabled={!saveName.trim()}>
              <Plus className="w-4 h-4" strokeWidth={1.5} />
              {t.presets.saveNew}
            </Button>
          </div>
        </form>

        {/* User presets list */}
        <section className="space-y-3">
          {userPresets.length >= 5 && (
            <div className="relative">
              <Search
                className="w-3.5 h-3.5 text-fg-muted absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none"
                strokeWidth={1.5}
              />
              <input
                type="text"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder={t.presets.searchPlaceholder}
                aria-label={t.presets.searchPlaceholder}
                className="w-full h-8 pl-8 pr-3 rounded-[8px] bg-surface-base border border-line-subtle focus:border-accent-line text-xs text-fg-primary placeholder:text-fg-muted"
              />
            </div>
          )}

          {userPresets.length === 0 ? (
            <div className="rounded-[8px] bg-surface-base/60 border border-dashed border-line-subtle px-4 py-7 text-center space-y-1">
              <div className="text-xs font-medium text-fg-secondary">
                {t.presets.emptyMine}
              </div>
              <div className="text-xs text-fg-muted">{t.presets.emptyMineHint}</div>
            </div>
          ) : filteredPresets.length === 0 ? (
            <div className="text-xs text-fg-muted text-center py-6">
              {t.presets.emptySearch}
            </div>
          ) : (
            <div className="divide-y divide-line-subtle border-y border-line-subtle">
              {filteredPresets.map((p) => {
                const isActive = p.id === activePresetId;
                return (
                  <div
                    key={p.id}
                    className={`py-3 flex flex-wrap items-center justify-between gap-3 ${
                      isActive ? 'bg-accent-soft/40 px-2.5 rounded-[8px]' : ''
                    }`}
                  >
                    <div className="min-w-0 flex-1 space-y-1">
                      <div className="flex flex-wrap items-center gap-2">
                        {editingId === p.id ? (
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
                            className="h-6 bg-surface-base border border-accent-line rounded-[6px] px-2 text-xs text-fg-primary"
                          />
                        ) : (
                          <span className="text-[13px] font-medium text-fg-primary truncate">
                            {p.name}
                          </span>
                        )}
                        <Badge tone={SCOPE_TONE[p.scope]}>{scopeLabel(p.scope)}</Badge>
                        {isActive && (
                          <Badge tone={activePresetDirty ? 'accent' : 'ok'}>
                            {activePresetDirty ? t.presets.modifiedBadge : t.presets.activeBadge}
                          </Badge>
                        )}
                      </div>
                      {p.description && (
                        <div className="text-xs text-fg-muted truncate">{p.description}</div>
                      )}
                      {renderCameraChips(p.payload.camera)}
                    </div>

                    <div className="flex items-center gap-1 shrink-0">
                      <Button
                        variant={isActive && activePresetDirty ? 'primary' : 'secondary'}
                        size="xs"
                        className="h-7"
                        onClick={() => handleOverwrite(p)}
                      >
                        {t.presets.overwrite}
                      </Button>
                      <Button
                        variant="ghost"
                        size="iconSm"
                        onClick={() => {
                          setEditingId(p.id);
                          setEditingName(p.name);
                        }}
                        title={t.presets.rename}
                        aria-label={t.presets.rename}
                      >
                        <Edit3 className="w-3.5 h-3.5" strokeWidth={1.5} />
                      </Button>
                      <Button
                        variant="ghost"
                        size="iconSm"
                        onClick={() => void handleCopyCode(p.id, p)}
                        title={t.presets.copyCode}
                        aria-label={t.presets.copyCode}
                      >
                        {copiedId === p.id ? (
                          <Check className="w-3.5 h-3.5 text-status-ok" strokeWidth={1.5} />
                        ) : (
                          <Copy className="w-3.5 h-3.5" strokeWidth={1.5} />
                        )}
                      </Button>
                      <Button
                        variant="ghost"
                        size="iconSm"
                        onClick={() => onDeleteUserPreset(p.id)}
                        title={t.presets.delete}
                        aria-label={t.presets.delete}
                        className="hover:text-status-err hover:bg-status-err-soft"
                      >
                        <Trash2 className="w-3.5 h-3.5" strokeWidth={1.5} />
                      </Button>
                      <Button
                        variant={isActive ? 'secondary' : 'primary'}
                        size="xs"
                        className="h-7 px-3 ml-1"
                        onClick={() => onApplyPreset(p, 'auto')}
                      >
                        {t.presets.applyPreset}
                      </Button>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </section>

        {/* Share & Import via code (placed below presets list) */}
        <section className="pt-5 border-t border-line-subtle space-y-4">
          <div className="flex items-center gap-2">
            <Share2 className="w-3.5 h-3.5 text-fg-muted" strokeWidth={1.5} />
            <h3 className="text-xs font-medium text-fg-primary">
              {t.presets.shareSectionTitle}
            </h3>
          </div>

          <div className="space-y-2">
            <div className="text-[11px] text-fg-muted">{t.presets.shareExportTitle}</div>
            <div className="grid grid-cols-3 gap-2">
              <Button
                variant="secondary"
                size="sm"
                className="justify-center"
                onClick={() => void handleCopyCurrent('group')}
              >
                {copiedId === 'cur-group' ? (
                  <Check className="w-3.5 h-3.5 text-status-ok" strokeWidth={1.5} />
                ) : (
                  <Copy className="w-3.5 h-3.5 text-fg-muted" strokeWidth={1.5} />
                )}
                {t.presets.scopeGroup}
              </Button>
              <Button
                variant="secondary"
                size="sm"
                className="justify-center"
                onClick={() => void handleCopyCurrent('class')}
              >
                {copiedId === 'cur-class' ? (
                  <Check className="w-3.5 h-3.5 text-status-ok" strokeWidth={1.5} />
                ) : (
                  <Copy className="w-3.5 h-3.5 text-fg-muted" strokeWidth={1.5} />
                )}
                {t.presets.scopeClass}
              </Button>
              <Button
                variant="secondary"
                size="sm"
                className="justify-center"
                onClick={() => void handleCopyCurrent('full')}
              >
                {copiedId === 'cur-full' ? (
                  <Check className="w-3.5 h-3.5 text-status-ok" strokeWidth={1.5} />
                ) : (
                  <Copy className="w-3.5 h-3.5 text-fg-muted" strokeWidth={1.5} />
                )}
                {t.presets.scopeFull}
              </Button>
            </div>
          </div>

          <div className="space-y-2.5">
            <div className="text-[11px] text-fg-muted">{t.presets.shareImportTitle}</div>
            <textarea
              value={importText}
              onChange={(e) => setImportText(e.target.value)}
              placeholder={t.presets.sharePastePlaceholder}
              aria-label={t.presets.shareImportTitle}
              spellCheck={false}
              rows={3}
              className="w-full rounded-[8px] bg-surface-void border border-line-subtle focus:border-accent-line p-3 font-mono text-xs text-fg-primary placeholder:text-fg-muted resize-none"
            />
            {decodeError && (
              <div className="text-xs text-status-err bg-status-err-soft border border-status-err-line rounded-[8px] px-3 py-2">
                {decodeError}
              </div>
            )}
            {decoded && (
              <div className="rounded-[8px] bg-status-ok-soft border border-status-ok-line p-3.5 space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div className="min-w-0">
                    <div className="text-[13px] font-medium text-fg-primary">
                      {decoded.name}
                    </div>
                    <div className="text-xs text-fg-secondary tabular-nums">
                      {t.presets.shareValidBadge} · {scopeLabel(decoded.scope)} ·{' '}
                      {(() => {
                        const s = summarizePresetPayload(decoded.payload);
                        return fmt(t.presets.modifiedGroupsSummary, {
                          groups: s.groups,
                          classes: s.classes,
                        });
                      })()}
                    </div>
                  </div>
                  <Select
                    value={importTarget}
                    size="xs"
                    className="w-[216px]"
                    ariaLabel={t.presets.scopeLabel}
                    onChange={(v) =>
                      setImportTarget(v as 'auto' | 'group' | 'class' | 'all')
                    }
                    options={[
                      {
                        value: 'auto',
                        label: fmt(t.presets.shareImportAuto, {
                          scope: scopeLabel(decoded.scope),
                        }),
                      },
                      { value: 'group', label: t.presets.applyToGroup },
                      { value: 'class', label: t.presets.applyToClass },
                      { value: 'all', label: t.presets.applyToAll },
                    ]}
                  />
                </div>
                <div className="flex items-center gap-2 justify-end">
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={() => {
                      onSaveUserPreset({
                        id: `user:${Date.now().toString(36)}`,
                        name: decoded.name,
                        description: decoded.description,
                        scope: decoded.scope,
                        createdAt: new Date().toISOString(),
                        updatedAt: new Date().toISOString(),
                        tags: decoded.tags,
                        payload: decoded.payload,
                      });
                    }}
                  >
                    {t.presets.shareSaveToMine}
                  </Button>
                  <Button
                    variant="primary"
                    size="sm"
                    onClick={() =>
                      onApplyPreset(
                        {
                          name: decoded.name,
                          scope: decoded.scope,
                          payload: decoded.payload,
                        },
                        importTarget
                      )
                    }
                  >
                    {t.presets.shareApplyBtn}
                  </Button>
                </div>
              </div>
            )}
          </div>
        </section>

        {/* Full stock reset */}
        <section className="pt-4 border-t border-line-subtle flex flex-wrap items-center justify-between gap-2">
          {confirmResetAll ? (
            <div className="w-full rounded-[8px] bg-status-err-soft border border-status-err-line px-3 py-2 flex items-center justify-between gap-3">
              <span className="text-xs text-fg-primary">
                {t.presets.resetAllConfirm}
              </span>
              <div className="flex items-center gap-2 shrink-0">
                <Button
                  variant="secondary"
                  size="xs"
                  className="h-7"
                  onClick={() => setConfirmResetAll(false)}
                >
                  {t.presets.cancel}
                </Button>
                <Button
                  variant="danger"
                  size="xs"
                  className="h-7"
                  onClick={() => {
                    onResetAllToStock();
                    setConfirmResetAll(false);
                  }}
                >
                  {t.inspector.reset}
                </Button>
              </div>
            </div>
          ) : (
            <Button
              variant="ghost"
              size="xs"
              className="text-fg-muted hover:text-fg-primary"
              onClick={() => setConfirmResetAll(true)}
            >
              <RotateCcw className="w-3.5 h-3.5" strokeWidth={1.5} />
              {t.presets.resetAllStock}
            </Button>
          )}
        </section>
      </div>
    </ModalShell>
  );
};
