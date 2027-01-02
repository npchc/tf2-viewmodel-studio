import type {
  AnimVpkInfo,
  BuildOptions,
  ClassBuildSource,
  ClassCatalog,
  ClassSourceKind,
  CustomAnimPack,
  GroupSettings,
  SkippedPackInfo,
} from './types';
import { DEFAULT_OUTPUT_VPK_NAME, isGroupModified } from './types';

export const AUTO_NAME_BRAND = 'TF2VM';
export const MAX_AUTO_VPK_STEM_LEN = 64;

export function toAsciiLower(s: string): string {
  return s.replace(/[A-Z]/g, (ch) => String.fromCharCode(ch.charCodeAt(0) + 32));
}

export function ensureVpkExt(raw: string): string {
  const clean = raw.trim().replace(/[\\/]/g, '') || DEFAULT_OUTPUT_VPK_NAME;
  return toAsciiLower(clean).endsWith('.vpk') ? clean : `${clean}.vpk`;
}

export function computeWinningVpkName(current: string, conflicts: string[]): string | null {
  const normalized = ensureVpkExt(current);
  const base = normalized.replace(/^!+/, '') || DEFAULT_OUTPUT_VPK_NAME;
  const conflictNames = conflicts.map((c) => toAsciiLower(c.replace(/^custom\//i, '')));
  // Characters like leading space (' ' = 0x20) sort strictly before '!' (0x21).
  if (conflictNames.some((n) => n.length > 0 && n.charCodeAt(0) < 33)) {
    return null;
  }
  let maxBangs = 0;
  for (const n of conflictNames) {
    const m = n.match(/^!+/);
    if (m && m[0].length > maxBangs) maxBangs = m[0].length;
  }
  let candidate = `${'!'.repeat(maxBangs + 1)}${base}`;
  let guard = 0;
  while (conflictNames.some((n) => n < toAsciiLower(candidate)) && guard < 16) {
    candidate = `!${candidate}`;
    guard++;
  }
  return conflictNames.some((n) => n < toAsciiLower(candidate)) ? null : candidate;
}

function shortFnv1aHex(input: string): string {
  let hash = 0x811c9dc5;
  for (let i = 0; i < input.length; i++) {
    hash ^= input.charCodeAt(i);
    hash = Math.imul(hash, 0x01000193) >>> 0;
  }
  return hash.toString(16).padStart(8, '0').slice(0, 4);
}

export function extractPriorityPrefix(currentOutputName: string): string {
  const trimmed = currentOutputName.trim().replace(/[\\/]/g, '');
  const bangMatch = trimmed.match(/^!+/);
  if (bangMatch) return bangMatch[0];
  return '__';
}

export function sanitizePackToken(rawName: string, isFixed = false): string {
  if (isFixed) return 'fixed';
  const baseName = rawName.split(/[\\/]/).pop() ?? rawName;
  let stem = toAsciiLower(baseName.trim());
  if (stem.endsWith('.vpk')) stem = stem.slice(0, -4);
  if (stem.endsWith('_dir')) stem = stem.slice(0, -4);
  stem = stem.replace(/^[!_\s]+/, '');
  // Strip common trailing version / packaging markers only when something remains.
  const stripped = stem
    .replace(/([_-]v\d+(?:\.\d+)*)+$/i, '')
    .replace(/([_-](?:release|latest|final|repack|pack))+$/i, '')
    .replace(/^[_-]+|[_-]+$/g, '');
  if (stripped.length > 0) stem = stripped;

  const slug = stem
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .replace(/-{2,}/g, '-');

  if (!slug) {
    return `pack-${shortFnv1aHex(baseName)}`;
  }
  if (slug.length > 14) {
    return slug.slice(0, 14).replace(/-+$/g, '') || `pack-${shortFnv1aHex(baseName)}`;
  }
  return slug;
}

export interface BuildPlanPackToken {
  token: string;
  name: string;
  kind: ClassSourceKind;
}

export interface BuildPlan {
  hasManualLayers: boolean;
  autoMode: boolean;
  effectiveFixedVpk: string | null;
  effectiveCustomPacks: CustomAnimPack[];
  classes: ClassBuildSource[];
  usedPackTokens: BuildPlanPackToken[];
  hasOverrides: boolean;
  hasSkipped: boolean;
  hasStandalone: boolean;
  overrides: Array<{ cls: string; winner: string; overridden: string }>;
}

export function computeBuildPlan(params: {
  catalog: ClassCatalog[];
  settingsByClass: Record<string, Record<string, GroupSettings>>;
  selectedClasses: string[];
  options: BuildOptions;
  detectedPacks: AnimVpkInfo[];
  packMetaByPath: Record<string, AnimVpkInfo>;
}): BuildPlan {
  const {
    catalog,
    settingsByClass,
    selectedClasses,
    options,
    detectedPacks,
    packMetaByPath,
  } = params;

  const hasManualLayers =
    Boolean(options.fixedVmVpk) || options.customAnimVpks.length > 0;
  const autoMode = !hasManualLayers && !options.useStockAnimations;

  const autoCustomPacks = autoMode
    ? detectedPacks.filter((p) => {
        const incompat = p.incompatibleClasses ?? [];
        return incompat.length === 0 || p.classes.some((c) => !incompat.includes(c));
      })
    : [];

  const effectiveFixedVpk = options.fixedVmVpk ?? null;
  const effectiveCustomPacks: CustomAnimPack[] = hasManualLayers
    ? options.customAnimVpks
    : autoCustomPacks.map((p) => ({
        path: p.path,
        enabled: true,
        skipIncompatible: (p.incompatibleClasses?.length ?? 0) > 0,
      }));

  const catalogById = new Map(catalog.map((c) => [c.id, c]));
  const layers: Array<{
    name: string;
    path: string;
    classes: Set<string>;
    incompatible: Set<string>;
    skipIncompat: boolean;
    isFixedSlot: boolean;
    isFixedName: boolean;
  }> = [];

  if (!(options.useStockAnimations && !hasManualLayers)) {
    if (effectiveFixedVpk) {
      const meta = packMetaByPath[effectiveFixedVpk];
      if (meta) {
        layers.push({
          name: meta.name,
          path: effectiveFixedVpk,
          classes: new Set(meta.classes),
          incompatible: new Set(meta.incompatibleClasses ?? []),
          skipIncompat: false,
          isFixedSlot: true,
          isFixedName: true,
        });
      }
    }
    for (const p of effectiveCustomPacks) {
      if (!p.enabled) continue;
      const meta = packMetaByPath[p.path];
      if (!meta) continue;
      layers.push({
        name: meta.name,
        path: p.path,
        classes: new Set(meta.classes),
        incompatible: new Set(meta.incompatibleClasses ?? []),
        skipIncompat: Boolean(p.skipIncompatible),
        isFixedSlot: false,
        isFixedName: Boolean(meta.isFixedViewmodels),
      });
    }
  }

  const classes: ClassBuildSource[] = [];
  const overrides: Array<{ cls: string; winner: string; overridden: string }> = [];
  const seenTokens = new Set<string>();
  const usedPackTokens: BuildPlanPackToken[] = [];
  let hasSkipped = false;
  let hasStandalone = false;

  for (const classId of selectedClasses) {
    let sourceKind: ClassSourceKind = 'stock';
    let sourceName = 'stock';
    let sourcePath: string | null = null;
    const skippedPacks: SkippedPackInfo[] = [];
    const appliedStack: string[] = [];

    for (const layer of layers) {
      if (!layer.classes.has(classId)) continue;
      const isIncompat = layer.incompatible.has(classId);
      if (isIncompat && layer.skipIncompat) {
        skippedPacks.push({ name: layer.name, reason: '$includemodel' });
        hasSkipped = true;
        continue;
      }
      sourceKind =
        layer.isFixedSlot || layer.isFixedName
          ? 'fixed'
          : isIncompat
            ? 'custom_hub'
            : 'custom';
      sourceName = layer.name;
      sourcePath = layer.path;
      appliedStack.push(layer.name);
    }

    if (appliedStack.length >= 2) {
      overrides.push({
        cls: classId,
        winner: appliedStack[appliedStack.length - 1],
        overridden: appliedStack.slice(0, -1).join(', '),
      });
    }

    const clsDef = catalogById.get(classId);
    const clsSettings = settingsByClass[classId] ?? {};
    let modifiedGroups = 0;
    const standaloneModels: string[] = [];

    if (clsDef) {
      for (const grp of clsDef.groups) {
        const gs = clsSettings[grp.tag];
        if (!isGroupModified(gs)) continue;
        modifiedGroups++;
        if (grp.standaloneVModels && grp.standaloneVModels.length > 0) {
          for (const rel of grp.standaloneVModels) {
            const norm = rel.replace(/\\/g, '/').toLowerCase();
            if (!standaloneModels.includes(norm)) standaloneModels.push(norm);
          }
        }
      }
    }
    if (standaloneModels.length > 0) hasStandalone = true;

    classes.push({
      classId,
      sourceKind,
      sourceName,
      sourcePath,
      skippedPacks,
      modifiedGroups,
      standaloneModels,
      hubSubMdlCount: 0,
    });

    if (sourceKind !== 'stock') {
      const token = sanitizePackToken(sourceName, sourceKind === 'fixed');
      if (!seenTokens.has(token)) {
        seenTokens.add(token);
        usedPackTokens.push({ token, name: sourceName, kind: sourceKind });
      }
    }
  }

  return {
    hasManualLayers,
    autoMode,
    effectiveFixedVpk,
    effectiveCustomPacks,
    classes,
    usedPackTokens,
    hasOverrides: overrides.length > 0,
    hasSkipped,
    hasStandalone,
    overrides,
  };
}

export function buildAutoVpkName(
  plan: Pick<BuildPlan, 'usedPackTokens' | 'hasStandalone'>,
  currentOutputName: string,
  maxStemLength = MAX_AUTO_VPK_STEM_LEN
): string {
  const prefix = extractPriorityPrefix(currentOutputName);
  const head = `${prefix}${AUTO_NAME_BRAND}_`;
  const tokens = plan.usedPackTokens.map((t) => t.token);

  if (tokens.length === 0) {
    const suffix = plan.hasStandalone ? 'stock+vmodel' : 'stock';
    const stem = `${head}${suffix}`.slice(0, maxStemLength).replace(/[+_-]+$/g, '');
    return `${stem || `${prefix}${AUTO_NAME_BRAND}`}.vpk`;
  }

  const maxTokens = 3;
  const chosen: string[] = [];
  for (let i = 0; i < tokens.length && i < maxTokens; i++) {
    const remainingAfter = tokens.length - (i + 1);
    const tail = remainingAfter > 0 ? `+${remainingAfter}` : '';
    const candidate = `${head}${[...chosen, tokens[i]].join('+')}${tail}`;
    if (chosen.length > 0 && candidate.length > maxStemLength) {
      break;
    }
    chosen.push(tokens[i]);
  }

  const remaining = tokens.length - chosen.length;
  let body = chosen.join('+');
  if (remaining > 0) {
    body = `${body}+${remaining}`;
  } else if (plan.hasStandalone && `${head}${body}+vmodel`.length <= maxStemLength) {
    body = `${body}+vmodel`;
  }

  let stem = `${head}${body}`;
  if (stem.length > maxStemLength) {
    const avail = Math.max(4, maxStemLength - head.length);
    stem = `${head}${body.slice(0, avail).replace(/[+_-]+$/g, '')}`;
  }
  return `${stem}.vpk`;
}
