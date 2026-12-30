import {
  compactAllSettings,
  compactClassSettings,
  compactGroupSettings,
  expandGroupSettings,
} from './presetCodec';
import {
  createDefaultGroupSettings,
  type CameraSettings,
  type ClassCatalog,
  type GroupSettings,
  type PresetCameraSnapshot,
  type PresetScope,
  type SparseGroupSettings,
  type StoredPreset,
} from './types';

function generatePresetId(): string {
  const rand = Math.random().toString(36).slice(2, 8);
  return `user:${Date.now().toString(36)}:${rand}`;
}

export function extractCameraSnapshot(camera: CameraSettings): PresetCameraSnapshot {
  return {
    viewmodelFov: Math.round(camera.viewmodelFov * 100) / 100,
    fovDesired: Math.round(camera.fovDesired * 100) / 100,
    minViewmodels: camera.minViewmodels,
    flipViewmodels: camera.flipViewmodels,
  };
}

export function buildGroupPreset(params: {
  name: string;
  description: string;
  group: GroupSettings;
  classId?: string;
  groupTag?: string;
  camera?: PresetCameraSnapshot;
  id?: string;
  createdAt?: string;
  tags?: string[];
}): StoredPreset {
  const now = new Date().toISOString();
  return {
    id: params.id ?? generatePresetId(),
    name: params.name.trim() || 'Custom Weapon Preset',
    description: params.description.trim(),
    scope: 'group',
    createdAt: params.createdAt ?? now,
    updatedAt: now,
    tags: params.tags,
    payload: {
      scope: 'group',
      classId: params.classId,
      ...(params.groupTag !== undefined ? { groupTag: params.groupTag } : {}),
      group: compactGroupSettings(params.group),
      camera: params.camera,
    },
  };
}

export function buildClassPreset(params: {
  name: string;
  description: string;
  classId: string;
  classSettings: Record<string, GroupSettings>;
  camera?: PresetCameraSnapshot;
  id?: string;
  createdAt?: string;
  tags?: string[];
}): StoredPreset {
  const now = new Date().toISOString();
  return {
    id: params.id ?? generatePresetId(),
    name: params.name.trim() || `Custom ${params.classId} Preset`,
    description: params.description.trim(),
    scope: 'class',
    createdAt: params.createdAt ?? now,
    updatedAt: now,
    tags: params.tags,
    payload: {
      scope: 'class',
      classId: params.classId,
      classSettings: compactClassSettings(params.classSettings),
      camera: params.camera,
    },
  };
}

export function buildFullPreset(params: {
  name: string;
  description: string;
  settingsByClass: Record<string, Record<string, GroupSettings>>;
  camera?: PresetCameraSnapshot;
  id?: string;
  createdAt?: string;
  tags?: string[];
}): StoredPreset {
  const now = new Date().toISOString();
  return {
    id: params.id ?? generatePresetId(),
    name: params.name.trim() || 'Custom Full Loadout',
    description: params.description.trim(),
    scope: 'full',
    createdAt: params.createdAt ?? now,
    updatedAt: now,
    tags: params.tags,
    payload: {
      scope: 'full',
      settingsByClass: compactAllSettings(params.settingsByClass),
      camera: params.camera,
    },
  };
}

export function buildUpdatedPreset(params: {
  preset: StoredPreset;
  currentSettings: GroupSettings;
  settingsByClass: Record<string, Record<string, GroupSettings>>;
  activeClassId: string;
  activeGroupTag: string;
  camera: CameraSettings;
  includeCamera?: boolean;
}): StoredPreset {
  const {
    preset,
    currentSettings,
    settingsByClass,
    activeClassId,
    activeGroupTag,
    camera,
  } = params;
  const shouldIncludeCamera =
    params.includeCamera !== undefined
      ? params.includeCamera
      : Boolean(preset.payload.camera);
  const cam = shouldIncludeCamera ? extractCameraSnapshot(camera) : undefined;

  if (preset.scope === 'group') {
    const hasBoundTag = Boolean(preset.payload.groupTag);
    const boundClassId = hasBoundTag
      ? preset.payload.classId || activeClassId
      : activeClassId;
    const boundGroupTag = preset.payload.groupTag || activeGroupTag;
    const targetGroup = hasBoundTag
      ? settingsByClass[boundClassId]?.[boundGroupTag] ??
        expandGroupSettings(preset.payload.group, [])
      : currentSettings;
    return buildGroupPreset({
      id: preset.id,
      createdAt: preset.createdAt,
      name: preset.name,
      description: preset.description,
      tags: preset.tags,
      group: targetGroup,
      classId: boundClassId,
      groupTag: boundGroupTag,
      camera: cam,
    });
  }

  if (preset.scope === 'class') {
    const targetClassId = preset.payload.classId || activeClassId;
    return buildClassPreset({
      id: preset.id,
      createdAt: preset.createdAt,
      name: preset.name,
      description: preset.description,
      tags: preset.tags,
      classId: targetClassId,
      classSettings: settingsByClass[targetClassId] ?? {},
      camera: cam,
    });
  }

  return buildFullPreset({
    id: preset.id,
    createdAt: preset.createdAt,
    name: preset.name,
    description: preset.description,
    tags: preset.tags,
    settingsByClass,
    camera: cam,
  });
}

function stableStringify(value: unknown): string {
  if (value === null || typeof value !== 'object') {
    return JSON.stringify(value);
  }
  if (Array.isArray(value)) {
    return `[${value.map(stableStringify).join(',')}]`;
  }
  const entries = Object.entries(value as Record<string, unknown>)
    .filter(([, v]) => v !== undefined)
    .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0));
  return `{${entries.map(([k, v]) => `${JSON.stringify(k)}:${stableStringify(v)}`).join(',')}}`;
}

function isCameraSnapshotDirty(
  expected: PresetCameraSnapshot | undefined,
  camera: CameraSettings
): boolean {
  if (!expected) return false;
  if (
    expected.viewmodelFov !== undefined &&
    Math.abs(expected.viewmodelFov - camera.viewmodelFov) > 0.01
  ) {
    return true;
  }
  if (
    expected.fovDesired !== undefined &&
    Math.abs(expected.fovDesired - camera.fovDesired) > 0.01
  ) {
    return true;
  }
  if (
    expected.minViewmodels !== undefined &&
    expected.minViewmodels !== camera.minViewmodels
  ) {
    return true;
  }
  if (
    expected.flipViewmodels !== undefined &&
    expected.flipViewmodels !== camera.flipViewmodels
  ) {
    return true;
  }
  return false;
}

export function isPresetDirty(params: {
  preset: StoredPreset;
  currentSettings: GroupSettings;
  settingsByClass: Record<string, Record<string, GroupSettings>>;
  activeClassId: string;
  activeGroupTag: string;
  camera: CameraSettings;
}): boolean {
  const { preset, currentSettings, settingsByClass, activeClassId, camera } = params;
  const { payload } = preset;

  if (isCameraSnapshotDirty(payload.camera, camera)) {
    return true;
  }

  if (payload.scope === 'group') {
    const targetSettings = payload.groupTag
      ? settingsByClass[payload.classId || activeClassId]?.[payload.groupTag] ??
        createDefaultGroupSettings([])
      : currentSettings;
    const cur = compactGroupSettings(targetSettings);
    const saved = payload.group ?? {};
    return stableStringify(cur) !== stableStringify(saved);
  }

  if (payload.scope === 'class') {
    const targetClassId = payload.classId || activeClassId;
    const cur = compactClassSettings(settingsByClass[targetClassId] ?? {});
    const saved = payload.classSettings ?? {};
    return stableStringify(cur) !== stableStringify(saved);
  }

  const cur = compactAllSettings(settingsByClass);
  const saved = payload.settingsByClass ?? {};
  return stableStringify(cur) !== stableStringify(saved);
}

export function createStockSettingsByClass(
  catalog: ClassCatalog[]
): Record<string, Record<string, GroupSettings>> {
  const next: Record<string, Record<string, GroupSettings>> = {};
  for (const cls of catalog) {
    const clsMap: Record<string, GroupSettings> = {};
    for (const grp of cls.groups) {
      clsMap[grp.tag] = createDefaultGroupSettings(grp.extraKeys);
    }
    next[cls.id] = clsMap;
  }
  return next;
}

export interface BatchApplyResult {
  settingsByClass: Record<string, Record<string, GroupSettings>>;
  cameraPatch?: PresetCameraSnapshot;
  affectedClasses: number;
  affectedGroups: number;
}

export function applySparseGroupToScope(params: {
  sparse: SparseGroupSettings;
  target: 'group' | 'class' | 'all';
  settingsByClass: Record<string, Record<string, GroupSettings>>;
  activeClassId: string;
  activeGroupTag: string;
  catalog: ClassCatalog[];
  preserveExtra?: boolean;
}): BatchApplyResult {
  const next: Record<string, Record<string, GroupSettings>> = {
    ...params.settingsByClass,
  };
  let affectedClasses = 0;
  let affectedGroups = 0;

  const targetClasses =
    params.target === 'all'
      ? params.catalog
      : params.catalog.filter((c) => c.id === params.activeClassId);

  for (const cls of targetClasses) {
    const prevClass = next[cls.id] ?? {};
    const nextClass: Record<string, GroupSettings> = { ...prevClass };
    const targetGroups =
      params.target === 'group'
        ? cls.groups.filter((g) => g.tag === params.activeGroupTag)
        : cls.groups;

    if (targetGroups.length === 0) continue;
    affectedClasses += 1;

    for (const grp of targetGroups) {
      const existing = prevClass[grp.tag];
      nextClass[grp.tag] = expandGroupSettings(
        params.sparse,
        grp.extraKeys,
        params.preserveExtra ? existing : undefined
      );
      affectedGroups += 1;
    }
    next[cls.id] = nextClass;
  }

  return { settingsByClass: next, affectedClasses, affectedGroups };
}

export function applyPresetToState(params: {
  preset: Pick<StoredPreset, 'scope' | 'payload'>;
  targetMode: 'auto' | 'group' | 'class' | 'all';
  settingsByClass: Record<string, Record<string, GroupSettings>>;
  activeClassId: string;
  activeGroupTag: string;
  catalog: ClassCatalog[];
  includeCamera?: boolean;
}): BatchApplyResult {
  const { payload } = params.preset;
  const includeCamera = params.includeCamera !== false;
  const cameraPatch = includeCamera ? payload.camera : undefined;

  const resolvedScope: PresetScope | 'all' =
    params.targetMode === 'auto'
      ? payload.scope
      : params.targetMode === 'all'
        ? 'all'
        : params.targetMode;

  // Legacy template-style full preset with broadcast `payload.group`
  if (
    payload.scope === 'full' &&
    payload.group !== undefined &&
    Object.keys(payload.settingsByClass ?? {}).length === 0
  ) {
    const res = applySparseGroupToScope({
      sparse: payload.group,
      target: resolvedScope === 'group' ? 'group' : resolvedScope === 'class' ? 'class' : 'all',
      settingsByClass: params.settingsByClass,
      activeClassId: params.activeClassId,
      activeGroupTag: params.activeGroupTag,
      catalog: params.catalog,
    });
    return { ...res, cameraPatch };
  }

  // Group preset applied to single group / whole class / all classes
  if (payload.scope === 'group' && payload.group !== undefined) {
    const target =
      resolvedScope === 'group' ? 'group' : resolvedScope === 'class' ? 'class' : 'all';
    const res = applySparseGroupToScope({
      sparse: payload.group,
      target,
      settingsByClass: params.settingsByClass,
      activeClassId: params.activeClassId,
      activeGroupTag: params.activeGroupTag,
      catalog: params.catalog,
    });
    return { ...res, cameraPatch };
  }

  // Class preset applies its map onto activeClass (or its source class)
  if (payload.scope === 'class') {
    const targetClassId =
      params.targetMode === 'class' || !payload.classId
        ? params.activeClassId
        : payload.classId;
    const cls = params.catalog.find((c) => c.id === targetClassId);
    const next: Record<string, Record<string, GroupSettings>> = {
      ...params.settingsByClass,
    };
    const nextClass: Record<string, GroupSettings> = {};
    const cs = payload.classSettings ?? {};
    let affectedGroups = 0;

    if (cls) {
      for (const grp of cls.groups) {
        nextClass[grp.tag] = expandGroupSettings(cs[grp.tag], grp.extraKeys);
        affectedGroups += 1;
      }
      next[cls.id] = nextClass;
    } else {
      for (const [tag, sparse] of Object.entries(cs)) {
        nextClass[tag] = expandGroupSettings(sparse, []);
        affectedGroups += 1;
      }
      next[targetClassId] = nextClass;
    }
    return {
      settingsByClass: next,
      cameraPatch,
      affectedClasses: 1,
      affectedGroups,
    };
  }

  // Full loadout preset with per-class/per-group settings map
  const next: Record<string, Record<string, GroupSettings>> = {};
  const srcMap = payload.settingsByClass ?? {};
  let affectedClasses = 0;
  let affectedGroups = 0;

  for (const cls of params.catalog) {
    const clsSrc = srcMap[cls.id] ?? {};
    const nextClass: Record<string, GroupSettings> = {};
    for (const grp of cls.groups) {
      nextClass[grp.tag] = expandGroupSettings(clsSrc[grp.tag], grp.extraKeys);
      affectedGroups += 1;
    }
    next[cls.id] = nextClass;
    affectedClasses += 1;
  }

  return {
    settingsByClass: next,
    cameraPatch,
    affectedClasses,
    affectedGroups,
  };
}
