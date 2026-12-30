import React, { useMemo, useState } from 'react';
import {
  ArrowRight,
  Boxes,
  Check,
  ChevronDown,
  ChevronRight,
  RotateCcw,
  Search,
} from 'lucide-react';
import { useI18n } from '../i18n';
import type { ClassCatalog, VpkWeaponEntry, WeaponGroupDef } from '../types';
import {
  buildAllCatalogModelAliases,
  buildWeaponGroupIndex,
  canonicalModelAlias,
  isNonHorsieItem,
  matchesInspectBaseGroup,
  resolveWeaponTargetGroup,
  type ResolvedWeaponTarget,
} from '../weaponMapping';
import { Popover, Collapsible, type SelectOption } from './ui';

const MAX_RENDERED_MODELS = 120;

type ModelScope = 'class-slot' | 'all';

interface PendingJump {
  entry: VpkWeaponEntry;
  displayName: string;
  target: ResolvedWeaponTarget;
}

export interface ModelPickerProps {
  catalog: ClassCatalog[];
  activeClassId: string;
  activeGroupDef: WeaponGroupDef | undefined;
  activePreviewWeaponPath: string | null;
  previewWeaponOptions: SelectOption<string>[];
  vpkWeapons: VpkWeaponEntry[];
  isCustomPreviewActive: boolean;
  weaponLabel: string;
  onSelectPreviewWeapon: (path: string | null) => void;
  onJumpToWeapon: (
    classId: string,
    groupTag: string,
    weaponMdl?: string | null
  ) => void;
}

export const ModelPicker: React.FC<ModelPickerProps> = ({
  catalog,
  activeClassId,
  activeGroupDef,
  activePreviewWeaponPath,
  previewWeaponOptions,
  vpkWeapons,
  isCustomPreviewActive,
  weaponLabel,
  onSelectPreviewWeapon,
  onJumpToWeapon,
}) => {
  const { t, language, uiMode, fmt, getClassName, getGroupLabel } = useI18n();
  const [open, setOpen] = useState(false);
  const [otherExpanded, setOtherExpanded] = useState(false);
  const [scope, setScope] = useState<ModelScope>('class-slot');
  const [search, setSearch] = useState('');
  const [pendingJump, setPendingJump] = useState<PendingJump | null>(null);

  const closePopover = () => {
    setOpen(false);
    setOtherExpanded(false);
    setScope('class-slot');
    setSearch('');
    setPendingJump(null);
  };

  const handleSelectDirect = (path: string | null) => {
    onSelectPreviewWeapon(path);
    closePopover();
  };

  const groupIndex = useMemo(() => buildWeaponGroupIndex(catalog), [catalog]);

  const allCatalogAliases = useMemo(
    () => buildAllCatalogModelAliases(catalog),
    [catalog]
  );

  const existingVariantAliases = useMemo(() => {
    const set = new Set<string>(allCatalogAliases);
    for (const opt of previewWeaponOptions) {
      set.add(canonicalModelAlias(opt.value));
    }
    return set;
  }, [allCatalogAliases, previewWeaponOptions]);

  const getDisplayName = (entry: VpkWeaponEntry) => {
    const shortName = entry.path.split('/').pop() ?? entry.path;
    return (
      (language === 'ru'
        ? entry.nameRu ?? entry.nameEn
        : entry.nameEn ?? entry.nameRu) ?? shortName
    );
  };

  const getTargetLabel = (target: ResolvedWeaponTarget | null) => {
    if (!target) return null;
    const cls = catalog.find((c) => c.id === target.classId);
    const grp = cls?.groups.find((g) => g.tag === target.groupTag);
    if (!cls || !grp) return null;
    const className = getClassName(cls.id, cls.name);
    const groupName = getGroupLabel(cls.id, grp.tag, grp.label);
    return { className, groupName };
  };

  const {
    primaryItems,
    uncategorizedItems,
    nonHorsieItems,
    totalMatches,
    shownCount,
  } = useMemo(() => {
    const q = search.trim().toLowerCase();
    const matchesQuery = (entry: VpkWeaponEntry) => {
      if (!q) return true;
      return (
        entry.path.toLowerCase().includes(q) ||
        (entry.nameEn?.toLowerCase().includes(q) ?? false) ||
        (entry.nameRu?.toLowerCase().includes(q) ?? false)
      );
    };

    const sortEntries = (list: VpkWeaponEntry[]) =>
      list.sort((a, b) => {
        const na = (
          (language === 'ru' ? a.nameRu ?? a.nameEn : a.nameEn ?? a.nameRu) ??
          a.path
        ).toLowerCase();
        const nb = (
          (language === 'ru' ? b.nameRu ?? b.nameEn : b.nameEn ?? b.nameRu) ??
          b.path
        ).toLowerCase();
        return na.localeCompare(nb);
      });

    const candidates = vpkWeapons.filter(
      (entry) =>
        !existingVariantAliases.has(canonicalModelAlias(entry.path)) &&
        matchesQuery(entry)
    );

    const editableCandidates = candidates.filter(
      (entry) => !isNonHorsieItem(entry)
    );
    const blockedCandidates = sortEntries(
      candidates.filter((entry) => isNonHorsieItem(entry))
    );

    if (scope === 'all') {
      const sorted = sortEntries([...editableCandidates]);
      const sliced = sorted.slice(0, MAX_RENDERED_MODELS);
      const remaining = Math.max(0, MAX_RENDERED_MODELS - sliced.length);
      const blockedSlice = blockedCandidates.slice(0, remaining);
      return {
        primaryItems: sliced,
        uncategorizedItems: [] as VpkWeaponEntry[],
        nonHorsieItems: blockedSlice,
        totalMatches: sorted.length + blockedCandidates.length,
        shownCount: sliced.length + blockedSlice.length,
      };
    }

    const matchedThisGroup = sortEntries(
      editableCandidates.filter((entry) => {
        if (!activeGroupDef) return false;
        const target = resolveWeaponTargetGroup(
          entry,
          catalog,
          groupIndex,
          activeClassId,
          activeGroupDef.tag
        );
        if (!target) return false;
        if (target.kind === 'same-group') return true;
        if (target.kind === 'same-class') {
          return matchesInspectBaseGroup(
            catalog,
            activeClassId,
            activeGroupDef,
            target.groupTag
          );
        }
        return false;
      })
    );
    const uncategorized = q
      ? sortEntries(
          editableCandidates.filter(
            (entry) => entry.usedByClasses.length === 0
          )
        )
      : [];

    const total = matchedThisGroup.length + uncategorized.length;
    const primarySlice = matchedThisGroup.slice(0, MAX_RENDERED_MODELS);
    const remaining = Math.max(0, MAX_RENDERED_MODELS - primarySlice.length);
    const uncatSlice = uncategorized.slice(0, remaining);

    return {
      primaryItems: primarySlice,
      uncategorizedItems: uncatSlice,
      nonHorsieItems: [] as VpkWeaponEntry[],
      totalMatches: total,
      shownCount: primarySlice.length + uncatSlice.length,
    };
  }, [
    vpkWeapons,
    existingVariantAliases,
    search,
    scope,
    catalog,
    groupIndex,
    activeClassId,
    activeGroupDef,
    language,
  ]);

  const handleVpkClick = (entry: VpkWeaponEntry) => {
    const target = activeGroupDef
      ? resolveWeaponTargetGroup(
          entry,
          catalog,
          groupIndex,
          activeClassId,
          activeGroupDef.tag
        )
      : null;

    const staysInInspect =
      target?.kind === 'same-class' &&
      activeGroupDef &&
      matchesInspectBaseGroup(
        catalog,
        activeClassId,
        activeGroupDef,
        target.groupTag
      );

    if (target?.kind === 'same-class' && !staysInInspect) {
      onJumpToWeapon(target.classId, target.groupTag, entry.path);
      closePopover();
      return;
    }

    if (target?.kind === 'other-class') {
      setPendingJump({
        entry,
        displayName: getDisplayName(entry),
        target,
      });
      return;
    }

    handleSelectDirect(entry.path);
  };

  const renderVpkRow = (entry: VpkWeaponEntry) => {
    const shortName = entry.path.split('/').pop() ?? entry.path;
    const displayName = getDisplayName(entry);
    const active = activePreviewWeaponPath === entry.path;
    const target = activeGroupDef
      ? resolveWeaponTargetGroup(
          entry,
          catalog,
          groupIndex,
          activeClassId,
          activeGroupDef.tag
        )
      : null;
    const staysInInspect =
      target?.kind === 'same-class' &&
      activeGroupDef &&
      matchesInspectBaseGroup(
        catalog,
        activeClassId,
        activeGroupDef,
        target.groupTag
      );
    const targetInfo =
      target && target.kind !== 'same-group' && !staysInInspect
        ? getTargetLabel(target)
        : null;

    let hintText: string | null = null;
    if (target?.kind === 'same-class' && targetInfo) {
      hintText = targetInfo.groupName;
    } else if (target?.kind === 'other-class' && targetInfo) {
      hintText = `${targetInfo.className} · ${targetInfo.groupName}`;
    }

    return (
      <button
        key={entry.path}
        type="button"
        onClick={() => handleVpkClick(entry)}
        title={entry.path}
        className={`w-full px-2 py-1 rounded-[6px] flex items-center justify-between gap-2 text-left transition-colors cursor-pointer ${
          active
            ? 'bg-accent-soft text-accent-ink'
            : 'text-fg-secondary hover:bg-surface-overlay hover:text-fg-primary'
        }`}
      >
        <div className="min-w-0">
          <div className="text-[11px] font-medium leading-tight truncate">
            {displayName}
          </div>
          {hintText && (
            <div className="text-[11px] text-fg-muted leading-tight truncate flex items-center gap-1">
              <ArrowRight className="w-2.5 h-2.5 shrink-0 opacity-70" strokeWidth={1.5} />
              <span className="truncate">{hintText}</span>
            </div>
          )}
          {uiMode === 'pro' && displayName !== shortName && (
            <div className="text-[11px] font-mono text-fg-muted/80 leading-tight truncate">
              {shortName}
            </div>
          )}
        </div>
        {active && <Check className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />}
      </button>
    );
  };

  const renderNonHorsieRow = (entry: VpkWeaponEntry) => {
    const shortName = entry.path.split('/').pop() ?? entry.path;
    const displayName = getDisplayName(entry);
    return (
      <div
        key={entry.path}
        title={t.viewport.modelPickerNonHorsieHint}
        aria-disabled="true"
        className="w-full px-2 py-1 rounded-[6px] flex items-center justify-between gap-2 text-left text-fg-muted/70 cursor-not-allowed select-none"
      >
        <div className="min-w-0">
          <div className="text-[11px] font-medium leading-tight truncate">
            {displayName}
          </div>
          <div className="text-[11px] leading-tight truncate opacity-80">
            {t.viewport.modelPickerNonHorsieHint}
          </div>
          {uiMode === 'pro' && displayName !== shortName && (
            <div className="text-[11px] font-mono leading-tight truncate opacity-65">
              {shortName}
            </div>
          )}
        </div>
      </div>
    );
  };

  const pendingTargetInfo = pendingJump
    ? getTargetLabel(pendingJump.target)
    : null;

  return (
    <Popover
      open={open}
      onClose={closePopover}
      align="start"
      widthClass="w-[300px]"
      trigger={
        <button
          type="button"
          onClick={() => (open ? closePopover() : setOpen(true))}
          aria-expanded={open}
          aria-haspopup="dialog"
          title={weaponLabel}
          className="h-7 px-2.5 rounded-[8px] bg-surface-void/75 hover:bg-surface-raised/92 border border-line-subtle hover:border-line-default text-[11px] font-medium text-fg-primary flex items-center gap-1.5 max-w-[210px] backdrop-blur-sm transition-[background-color,border-color,color,opacity,transform,scale] duration-150 ease-[var(--ease-studio)] active:scale-[0.98] cursor-pointer"
        >
          <Boxes
            className={`w-3.5 h-3.5 shrink-0 ${
              isCustomPreviewActive ? 'text-accent-ink' : 'text-fg-muted'
            }`}
            strokeWidth={1.5}
          />
          <span className="truncate">{weaponLabel}</span>
          <ChevronDown
            className={`w-3 h-3 shrink-0 text-fg-muted transition-transform duration-150 ${
              open ? 'rotate-180' : ''
            }`}
            strokeWidth={1.5}
          />
        </button>
      }
    >
      <div className="space-y-2.5">
        {/* Header */}
        <div className="space-y-1.5 pb-2 border-b border-line-subtle">
          <div className="flex items-center justify-between gap-2">
            <span className="text-xs font-medium text-fg-primary truncate">
              {t.viewport.modelPickerTitle}
            </span>
            {uiMode === 'pro' && activeGroupDef && (
              <span className="text-[11px] font-mono text-fg-muted truncate shrink-0 max-w-[140px]">
                &amp;::{activeGroupDef.tag}
              </span>
            )}
          </div>
          {isCustomPreviewActive && (
            <button
              type="button"
              onClick={() => handleSelectDirect(null)}
              className="w-full h-7 px-2 rounded-[6px] bg-surface-overlay hover:bg-surface-active border border-line-subtle text-[11px] font-medium text-accent-ink flex items-center justify-center gap-1.5 transition-colors cursor-pointer"
            >
              <RotateCcw className="w-3 h-3 shrink-0" strokeWidth={1.5} />
              <span className="truncate">{t.sidebar.resetModel}</span>
            </button>
          )}
        </div>

        {/* Group Variants */}
        {previewWeaponOptions.length > 0 && (
          <div className="space-y-1">
            <div className="text-[11px] font-medium text-fg-muted">
              {t.viewport.modelPickerVariants}
            </div>
            <div className="max-h-36 overflow-y-auto space-y-0.5 rounded-[8px] bg-surface-base border border-line-subtle p-1">
              {previewWeaponOptions.map((opt) => {
                const active = activePreviewWeaponPath === opt.value;
                return (
                  <button
                    key={opt.value}
                    type="button"
                    disabled={opt.disabled}
                    onClick={() => handleSelectDirect(opt.value)}
                    className={`w-full px-2 py-1 rounded-[6px] flex items-center justify-between gap-2 text-left transition-colors cursor-pointer disabled:opacity-40 ${
                      active
                        ? 'bg-accent-soft text-accent-ink'
                        : 'text-fg-secondary hover:bg-surface-overlay hover:text-fg-primary'
                    }`}
                  >
                    <div className="min-w-0">
                      <div className="text-[11px] font-medium leading-tight truncate">
                        {opt.label}
                      </div>
                      {uiMode === 'pro' && opt.sublabel && (
                        <div className="text-[11px] font-mono text-fg-muted leading-tight truncate">
                          {opt.sublabel}
                        </div>
                      )}
                    </div>
                    {active && (
                      <Check className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
                    )}
                  </button>
                );
              })}
            </div>
          </div>
        )}

        {/* Collapsible Other Model (VPK) */}
        <div>
          <button
            type="button"
            onClick={() => {
              setOtherExpanded((prev) => !prev);
              setPendingJump(null);
            }}
            aria-expanded={otherExpanded}
            className="w-full h-7 px-2 rounded-[6px] bg-surface-base hover:bg-surface-overlay border border-line-subtle text-[11px] font-medium text-fg-secondary hover:text-fg-primary flex items-center justify-between gap-2 transition-[background-color,border-color,color,opacity,transform,scale] duration-150 ease-[var(--ease-studio)] active:scale-[0.98] cursor-pointer"
          >
            <span className="truncate">{t.viewport.modelPickerOtherModel}</span>
            <ChevronRight
              className={`w-3.5 h-3.5 shrink-0 text-fg-muted transition-transform duration-150 ${
                otherExpanded ? 'rotate-90' : ''
              }`}
              strokeWidth={1.5}
            />
          </button>

          <Collapsible open={otherExpanded} className="-mx-1" innerClassName="px-1">
            <div className="space-y-1.5 pt-2 pb-0.5">
              {/* Scope toggle */}
              <div className="grid grid-cols-2 gap-1 p-0.5 rounded-[8px] bg-surface-base border border-line-subtle">
                <button
                  type="button"
                  onClick={() => {
                    setScope('class-slot');
                    setPendingJump(null);
                  }}
                  aria-pressed={scope === 'class-slot'}
                  className={`h-6 px-1.5 rounded-[6px] text-[11px] font-medium truncate transition-colors cursor-pointer ${
                    scope === 'class-slot'
                      ? 'bg-surface-overlay text-fg-primary shadow-[inset_0_1px_0_rgba(255,255,255,0.06)]'
                      : 'text-fg-muted hover:text-fg-secondary'
                  }`}
                >
                  {t.viewport.modelPickerScopeClassSlot}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setScope('all');
                    setPendingJump(null);
                  }}
                  aria-pressed={scope === 'all'}
                  className={`h-6 px-1.5 rounded-[6px] text-[11px] font-medium truncate transition-colors cursor-pointer ${
                    scope === 'all'
                      ? 'bg-surface-overlay text-fg-primary shadow-[inset_0_1px_0_rgba(255,255,255,0.06)]'
                      : 'text-fg-muted hover:text-fg-secondary'
                  }`}
                >
                  {t.viewport.modelPickerScopeAll}
                </button>
              </div>

              {/* Search */}
              <div className="relative">
                <Search
                  className="w-3.5 h-3.5 text-fg-muted absolute left-2 top-1/2 -translate-y-1/2 pointer-events-none"
                  strokeWidth={1.5}
                />
                <input
                  type="text"
                  value={search}
                  onChange={(e) => {
                    setSearch(e.target.value);
                    setPendingJump(null);
                  }}
                  placeholder={t.sidebar.searchModels}
                  aria-label={t.sidebar.searchModels}
                  className="w-full h-7 bg-surface-base border border-line-subtle hover:border-line-default rounded-[6px] pl-7 pr-2 text-xs text-fg-primary placeholder:text-fg-muted transition-colors"
                />
              </div>

              {/* Inline confirmation for cross-class weapon */}
              {pendingJump && pendingTargetInfo && (
                <div className="rounded-[8px] bg-surface-overlay border border-accent-line/60 p-2 space-y-2">
                  <div className="text-[11px] text-fg-primary leading-snug">
                    <div className="font-medium truncate">
                      {pendingJump.displayName}
                    </div>
                    <div className="text-fg-secondary">
                      {fmt(t.viewport.modelPickerOtherClassPrompt, {
                        className: pendingTargetInfo.className,
                        groupName: pendingTargetInfo.groupName,
                      })}
                    </div>
                  </div>
                  <div className="flex items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() => {
                        onJumpToWeapon(
                          pendingJump.target.classId,
                          pendingJump.target.groupTag,
                          pendingJump.entry.path
                        );
                        closePopover();
                      }}
                      className="flex-1 h-7 px-2 rounded-[6px] bg-accent text-accent-fg text-[11px] font-medium hover:bg-accent-hover transition-colors cursor-pointer"
                    >
                      {t.viewport.modelPickerJump}
                    </button>
                    <button
                      type="button"
                      onClick={() => handleSelectDirect(pendingJump.entry.path)}
                      className="flex-1 h-7 px-2 rounded-[6px] bg-surface-base hover:bg-surface-active border border-line-subtle text-[11px] font-medium text-fg-secondary hover:text-fg-primary transition-colors cursor-pointer"
                    >
                      {t.viewport.modelPickerPreviewOnly}
                    </button>
                  </div>
                </div>
              )}

              {/* List */}
              <div className="max-h-44 overflow-y-auto space-y-0.5 rounded-[8px] bg-surface-base border border-line-subtle p-1">
                {primaryItems.map(renderVpkRow)}
                {uncategorizedItems.length > 0 && (
                  <>
                    <div className="px-2 pt-1.5 pb-0.5 text-[11px] font-medium text-fg-muted border-t border-line-subtle/60 mt-1">
                      {t.viewport.modelPickerUncategorized}
                    </div>
                    {uncategorizedItems.map(renderVpkRow)}
                  </>
                )}
                {nonHorsieItems.length > 0 && (
                  <>
                    <div className="px-2 pt-1.5 pb-0.5 text-[11px] font-medium text-fg-muted border-t border-line-subtle/60 mt-1">
                      {t.viewport.modelPickerNonHorsieSection}
                    </div>
                    {nonHorsieItems.map(renderNonHorsieRow)}
                  </>
                )}
                {primaryItems.length === 0 &&
                  uncategorizedItems.length === 0 &&
                  nonHorsieItems.length === 0 && (
                    <div className="text-[11px] text-fg-muted p-2 text-center leading-snug">
                      {scope === 'class-slot' && !search.trim()
                        ? t.viewport.modelPickerNoClassSlotModels
                        : t.sidebar.noModels}
                    </div>
                  )}
              </div>

              {totalMatches > shownCount && (
                <div className="text-[11px] text-fg-muted px-0.5 tabular-nums">
                  {fmt(t.sidebar.showingCount, {
                    shown: shownCount,
                    total: totalMatches,
                  })}
                </div>
              )}
            </div>
          </Collapsible>
        </div>

        {/* Footer Note */}
        <div className="pt-2 border-t border-line-subtle text-[11px] text-fg-muted leading-snug">
          {t.inspector.previewModelHint}
        </div>
      </div>
    </Popover>
  );
};
