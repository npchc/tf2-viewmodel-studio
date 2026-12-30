import React, { useMemo, useState } from 'react';
import { Search } from 'lucide-react';
import { useI18n } from '../i18n';
import type {
  ClassCatalog,
  GroupSettings,
  VpkWeaponEntry,
  WeaponGroupDef,
} from '../types';
import { isGroupModified } from '../types';
import { canonicalModelAlias, normalizeModelPath } from '../weaponMapping';
import { Badge, Tf2ClassIcon } from './ui';

interface ClassWeaponSidebarProps {
  catalog: ClassCatalog[];
  vpkWeapons: VpkWeaponEntry[];
  selectedClassId: string;
  selectedGroupTag: string;
  settingsByClass: Record<string, Record<string, GroupSettings>>;
  onSelectClass: (classId: string) => void;
  onSelectGroup: (tag: string) => void;
  onJumpToWeapon: (
    classId: string,
    groupTag: string,
    weaponMdl?: string | null
  ) => void;
}

interface MatchedGroupItem {
  group: WeaponGroupDef;
  matchedVariantLabel: string | null;
  matchedVariantPath: string | null;
}

const SLOT_ORDER = ['Primary', 'Secondary', 'Melee', 'PDA', 'Inspect'];

export const ClassWeaponSidebar: React.FC<ClassWeaponSidebarProps> = ({
  catalog,
  vpkWeapons,
  selectedClassId,
  selectedGroupTag,
  settingsByClass,
  onSelectClass,
  onSelectGroup,
  onJumpToWeapon,
}) => {
  const {
    t,
    language,
    uiMode,
    fmt,
    getClassName,
    getGroupLabel,
    getSlotLabel,
  } = useI18n();
  const [search, setSearch] = useState('');

  const activeClass = useMemo(
    () => catalog.find((c) => c.id === selectedClassId) ?? catalog[0],
    [catalog, selectedClassId]
  );

  const weaponNameMap = useMemo(() => {
    const map = new Map<string, VpkWeaponEntry>();
    for (const entry of vpkWeapons) {
      map.set(normalizeModelPath(entry.path), entry);
      const alias = canonicalModelAlias(entry.path);
      if (!map.has(alias)) {
        map.set(alias, entry);
      }
    }
    return map;
  }, [vpkWeapons]);

  const matchGroup = (
    cls: ClassCatalog,
    g: WeaponGroupDef,
    q: string
  ): MatchedGroupItem | null => {
    const localLabel = getGroupLabel(cls.id, g.tag, g.label);
    const groupDirectMatch =
      !q ||
      localLabel.toLowerCase().includes(q) ||
      g.label.toLowerCase().includes(q) ||
      g.tag.toLowerCase().includes(q);

    let matchedVariantLabel: string | null = null;
    let matchedVariantPath: string | null = null;

    if (q) {
      for (const variant of g.variants) {
        const hit =
          weaponNameMap.get(normalizeModelPath(variant.weaponMdl)) ??
          weaponNameMap.get(canonicalModelAlias(variant.weaponMdl));
        const localized =
          language === 'ru'
            ? hit?.nameRu ?? hit?.nameEn
            : hit?.nameEn ?? hit?.nameRu;
        const candidateNames = [
          variant.label,
          hit?.nameEn ?? '',
          hit?.nameRu ?? '',
        ];
        if (candidateNames.some((n) => n.toLowerCase().includes(q))) {
          matchedVariantLabel = localized ?? variant.label;
          matchedVariantPath = variant.weaponMdl;
          break;
        }
      }
    }

    if (!groupDirectMatch && !matchedVariantPath) {
      return null;
    }

    return {
      group: g,
      matchedVariantLabel: groupDirectMatch ? null : matchedVariantLabel,
      matchedVariantPath: groupDirectMatch ? null : matchedVariantPath,
    };
  };

  const trimmedQuery = search.trim().toLowerCase();

  const groupedBySlot = useMemo(() => {
    if (!activeClass) return [];
    const map = new Map<string, MatchedGroupItem[]>();
    for (const g of activeClass.groups) {
      const matched = matchGroup(activeClass, g, trimmedQuery);
      if (!matched) continue;
      const list = map.get(g.slot) ?? [];
      list.push(matched);
      map.set(g.slot, list);
    }
    return SLOT_ORDER.filter((s) => map.has(s)).map((slot) => ({
      slot,
      items: map.get(slot)!,
    }));
  }, [activeClass, trimmedQuery, getGroupLabel, weaponNameMap, language]);

  const otherClassMatches = useMemo(() => {
    if (!trimmedQuery) return [];
    const results: { cls: ClassCatalog; items: MatchedGroupItem[] }[] = [];
    for (const cls of catalog) {
      if (cls.id === selectedClassId) continue;
      const items: MatchedGroupItem[] = [];
      for (const g of cls.groups) {
        if (g.slot === 'Inspect') continue;
        const matched = matchGroup(cls, g, trimmedQuery);
        if (matched) items.push(matched);
      }
      if (items.length > 0) {
        results.push({ cls, items });
      }
    }
    return results;
  }, [catalog, selectedClassId, trimmedQuery, getGroupLabel, weaponNameMap, language]);

  const renderGroupButton = (
    clsId: string,
    item: MatchedGroupItem,
    isOtherClass: boolean
  ) => {
    const g = item.group;
    const isSelected = !isOtherClass && g.tag === selectedGroupTag;
    const grpSettings = settingsByClass[clsId]?.[g.tag];
    const modified = isGroupModified(grpSettings);
    const label = getGroupLabel(clsId, g.tag, g.label);

    return (
      <button
        key={`${clsId}::${g.tag}`}
        type="button"
        onClick={() => {
          if (item.matchedVariantPath) {
            onJumpToWeapon(clsId, g.tag, item.matchedVariantPath);
          } else if (isOtherClass) {
            onJumpToWeapon(clsId, g.tag);
          } else {
            onSelectGroup(g.tag);
          }
        }}
        aria-current={isSelected ? 'true' : undefined}
        title={label}
        className={`w-full min-h-[34px] flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-[8px] text-left transition-[background-color,border-color,color,opacity,transform,scale] duration-150 ease-[var(--ease-studio)] active:scale-[0.98] cursor-pointer border ${
          isSelected
            ? 'bg-surface-overlay text-fg-primary border-line-default shadow-[inset_0_1px_0_rgba(255,255,255,0.06)]'
            : 'text-fg-secondary border-transparent hover:bg-surface-base hover:text-fg-primary'
        }`}
      >
        <div className="min-w-0">
          <div className="text-xs font-medium leading-snug truncate">{label}</div>
          {item.matchedVariantLabel && (
            <div className="text-[11px] text-accent-ink/90 truncate leading-tight">
              {item.matchedVariantLabel}
            </div>
          )}
          {uiMode === 'pro' && !item.matchedVariantLabel && (
            <div className="text-[11px] font-mono text-fg-muted truncate leading-tight">
              &amp;::{g.tag}
            </div>
          )}
        </div>
        <div className="flex items-center gap-1.5 shrink-0">
          {grpSettings?.hidden && (
            <Badge tone="err">{t.sidebar.hiddenBadge}</Badge>
          )}
          {modified && !grpSettings?.hidden && (
            <span
              className="w-1.5 h-1.5 rounded-full bg-accent"
              aria-hidden="true"
            />
          )}
        </div>
      </button>
    );
  };

  return (
    <aside className="flex-1 min-h-0 bg-surface-sunken flex flex-col overflow-hidden">
      {/* 9-Class Selector Grid */}
      <div className="px-2 py-3 border-b border-line-subtle">
        <div className="px-1 text-xs font-medium text-fg-muted mb-2">
          {t.sidebar.classLabel}
        </div>
        <div className="grid grid-cols-3 gap-1">
          {catalog.map((cls) => {
            const active = cls.id === selectedClassId;
            const clsSettings = settingsByClass[cls.id] ?? {};
            const modifiedCount =
              Object.values(clsSettings).filter(isGroupModified).length;
            const label = getClassName(cls.id, cls.name);
            return (
              <button
                key={cls.id}
                type="button"
                onClick={() => onSelectClass(cls.id)}
                aria-pressed={active}
                title={
                  modifiedCount > 0
                    ? `${label} · ${fmt(t.sidebar.modifiedCount, { count: modifiedCount })}`
                    : label
                }
                className={`relative h-[60px] px-0.5 rounded-[8px] border flex flex-col items-center justify-center gap-1.5 transition-[background-color,border-color,color,opacity,transform,scale] duration-150 ease-[var(--ease-studio)] active:scale-[0.98] cursor-pointer ${
                  active
                    ? 'bg-accent-soft text-accent-ink border-accent-line shadow-[inset_0_1px_0_rgba(240,179,84,0.14)]'
                    : 'bg-surface-base/60 text-fg-secondary border-transparent hover:bg-surface-overlay hover:text-fg-primary'
                }`}
              >
                <Tf2ClassIcon classId={cls.id} className="w-[26px] h-[26px] shrink-0" />
                <span className="text-[11px] leading-tight font-medium tracking-[-0.015em] max-w-full truncate">
                  {label}
                </span>
                {modifiedCount > 0 && (
                  <span
                    className="absolute top-1.5 right-1.5 w-1.5 h-1.5 rounded-full bg-accent"
                    aria-hidden="true"
                  />
                )}
              </button>
            );
          })}
        </div>
      </div>

      {/* Weapon Search */}
      <div className="px-3 py-2.5 border-b border-line-subtle">
        <div className="relative">
          <Search
            className="w-4 h-4 text-fg-muted absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none"
            strokeWidth={1.5}
          />
          <input
            type="text"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder={t.sidebar.searchPlaceholder}
            aria-label={t.sidebar.searchPlaceholder}
            className="w-full h-8 bg-surface-base border border-line-subtle hover:border-line-default rounded-[8px] pl-8 pr-2.5 text-xs text-fg-primary placeholder:text-fg-muted transition-colors duration-150"
          />
        </div>
      </div>

      {/* Weapon Group List */}
      <div className="flex-1 min-h-0 overflow-y-auto px-2 py-2 space-y-4">
        {groupedBySlot.length === 0 && otherClassMatches.length === 0 && (
          <div className="text-xs text-fg-muted text-center py-8">
            {t.sidebar.noGroupsFound}
          </div>
        )}

        {groupedBySlot.map(({ slot, items }) => (
          <div key={slot}>
            <div className="px-2.5 pb-1 text-[11px] font-medium text-fg-muted">
              {getSlotLabel(slot)}
            </div>
            <div className="space-y-0.5">
              {items.map((item) =>
                renderGroupButton(activeClass.id, item, false)
              )}
            </div>
          </div>
        ))}

        {otherClassMatches.length > 0 && (
          <div className="pt-2 border-t border-line-subtle space-y-3">
            <div className="px-2.5 text-[11px] font-medium text-fg-muted">
              {t.sidebar.otherClasses}
            </div>
            {otherClassMatches.map(({ cls, items }) => (
              <div key={cls.id} className="space-y-0.5">
                <div className="px-2.5 pb-0.5 flex items-center gap-1.5 text-[11px] font-medium text-fg-secondary">
                  <Tf2ClassIcon
                    classId={cls.id}
                    className="w-3.5 h-3.5 shrink-0 opacity-80"
                  />
                  <span className="truncate">
                    {getClassName(cls.id, cls.name)}
                  </span>
                </div>
                {items.map((item) => renderGroupButton(cls.id, item, true))}
              </div>
            ))}
          </div>
        )}
      </div>
    </aside>
  );
};
