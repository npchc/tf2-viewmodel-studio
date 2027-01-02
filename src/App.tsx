import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { AlertTriangle, Save } from 'lucide-react';
import {
  detectTf2,
  detectTf2Graphics,
  exportCompatibilityReport,
  exportHorsieFile,
  getCatalog,
  isTauriRuntime,
  listInstalledHuds,
  listVpkWeapons,
  loadClassEmblems,
  loadHudPreview,
  loadMapEnvironment,
  loadSequenceKeyframes,
  loadViewmodelRig,
  loadWorkspaceState,
  mountTf2,
  openHorsieSettingsDialog,
  parseHorsieFile,
  pickTf2Folder,
  saveCompatibilityReportDialog,
  saveHorsieSettingsDialog,
  saveWorkspaceState,
} from './api';
import { extractCameraPatchFromDetected, patchDiffersFromCamera } from './cameraConfig';
import { BootScreen } from './components/BootScreen';
import { BuildVpkModal } from './components/BuildVpkModal';
import { ClassWeaponSidebar } from './components/ClassWeaponSidebar';
import { CompanionPicker, type CompanionOption } from './components/CompanionPicker';
import { DetectedCameraBanner } from './components/DetectedCameraBanner';
import { ImportExportModal } from './components/ImportExportModal';
import { InspectorPanel } from './components/InspectorPanel';
import { ModelPicker } from './components/ModelPicker';
import { PresetsModal } from './components/PresetsModal';
import { SettingsModal } from './components/SettingsModal';
import { ShortcutsModal } from './components/ShortcutsModal';
import { StudioHeader } from './components/StudioHeader';
import { Toast } from './components/Toast';
import { useWindowChromeState } from './components/WindowControls';
import {
  Button,
  ClassEmblemProvider,
  MODAL_EXIT_MS,
  ModalShell,
  ResizeHandle,
  usePresence,
  usePresenceValue,
} from './components/ui';
import {
  AnimationBottomBar,
  ViewportTopBar,
} from './components/ViewportToolbar';
import { popHistory, pushHistory, type HistoryEntry } from './history';
import { I18nProvider, useI18n, type Language, type UiMode } from './i18n';
import { compactAllSettings, compactGroupSettings, encodePresetCode } from './presetCodec';
import {
  applyPresetToState,
  applySparseGroupToScope,
  buildClassPreset,
  buildFullPreset,
  buildGroupPreset,
  buildUpdatedPreset,
  createStockSettingsByClass,
  extractCameraSnapshot,
  isPresetDirty,
} from './presets';
import type {
  BuildOptions,
  CameraSettings,
  ClassCatalog,
  DetectedTf2Graphics,
  GroupSequenceRoles,
  GroupSettings,
  HudPreviewPayload,
  HudSourceInfo,
  HudTextureAsset,
  MapEnvironmentPayload,
  PresetScope,
  SequenceKeyframesPayload,
  StoredPreset,
  Tf2InstallInfo,
  ViewmodelRigPayload,
  VpkWeaponEntry,
} from './types';
import { createDefaultGroupSettings, DEFAULT_BUILD_OPTIONS } from './types';
import { ALL_BACKDROP_MODES, isMapBackdrop } from './viewport/environment';
import { resolveEffectiveGraphics } from './viewport/graphicsProfile';
import {
  detectAnimationRole,
  evaluateHorsieLiveBehavior,
  getArmRemovalSide,
} from './viewport/sourceMath';
import {
  canonicalModelAlias,
  modelsMatch,
  normalizeModelPath,
} from './weaponMapping';
import { ViewmodelViewport } from './viewport/ViewmodelViewport';

function mergeGroupRoles(
  base: GroupSequenceRoles | undefined,
  override: Partial<GroupSequenceRoles> | undefined
): GroupSequenceRoles | undefined {
  if (!base) return undefined;
  if (!override) return base;
  return {
    idle: override.idle ?? base.idle,
    draw: override.draw ?? base.draw,
    attack: override.attack ?? base.attack,
    secondaryAttack: override.secondaryAttack ?? base.secondaryAttack,
    reload: override.reload ?? base.reload,
    backstab: override.backstab ?? base.backstab,
    backstabReady: override.backstabReady ?? base.backstabReady,
  };
}

function prettifyModelBasename(path: string): string {
  const base = path.split('/').pop() ?? path;
  return base.replace(/\.mdl$/i, '').replace(/^c_/, '').replace(/_/g, ' ');
}

const TRANSFORM_AXIS_KEYS = [
  'xPosition',
  'yPosition',
  'zPosition',
  'xRotation',
  'yRotation',
  'zRotation',
] as const;

function diffGroupSettings(
  classId: string,
  groupTag: string,
  prev: GroupSettings,
  next: GroupSettings
): { totalChanged: number; coalesceKey?: string } {
  const changedAxes = TRANSFORM_AXIS_KEYS.filter((k) => prev[k] !== next[k]);
  const hiddenChanged = prev.hidden !== next.hidden;
  const extraKeys = new Set([
    ...Object.keys(prev.extra ?? {}),
    ...Object.keys(next.extra ?? {}),
  ]);
  const changedExtras = Array.from(extraKeys).filter(
    (k) => prev.extra?.[k] !== next.extra?.[k]
  );
  const totalChanged =
    changedAxes.length + (hiddenChanged ? 1 : 0) + changedExtras.length;
  if (totalChanged !== 1) {
    return { totalChanged };
  }
  if (changedAxes.length === 1) {
    return {
      totalChanged,
      coalesceKey: `slider:${classId}:${groupTag}:${changedAxes[0]}`,
    };
  }
  if (hiddenChanged) {
    return { totalChanged, coalesceKey: `flag:${classId}:${groupTag}:hidden` };
  }
  return {
    totalChanged,
    coalesceKey: `flag:${classId}:${groupTag}:${changedExtras[0]}`,
  };
}

const NON_TEXT_INPUT_TYPES = new Set([
  'range',
  'checkbox',
  'radio',
  'button',
  'submit',
  'reset',
  'file',
  'color',
  'image',
  'hidden',
]);

function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target instanceof HTMLInputElement) {
    return !NON_TEXT_INPUT_TYPES.has(target.type);
  }
  return (
    target instanceof HTMLTextAreaElement ||
    target instanceof HTMLSelectElement ||
    target.isContentEditable
  );
}

const DEFAULT_CAMERA: CameraSettings = {
  viewmodelFov: 70,
  fovDesired: 90,
  aspectRatio: '16:9',
  flipViewmodels: false,
  minViewmodels: false,
  showGhost: true,
  showHud: false,
  hudSourceId: 'stock',
  hudMinmode: false,
  teamSkin: 0,
  gizmoMode: 'translate',
  backdrop: 'studio',
  crosshair: 'cross',
  graphicsMode: 'auto',
  playbackSpeed: 1,
};

const SPY_WATCH_GROUP_TAGS = new Set(['inviswatch', 'cloakanddagger', 'deadringer']);
const SPY_COMPANION_SLOTS = new Set(['Primary', 'Secondary', 'Melee']);
const MAX_COMPANION_RIG_CACHE = 6;

function detectDefaultLanguage(): Language {
  if (typeof navigator !== 'undefined' && typeof navigator.language === 'string') {
    return navigator.language.toLowerCase().startsWith('ru') ? 'ru' : 'en';
  }
  return 'en';
}

export function App() {
  const [language, setLanguage] = useState<Language>(detectDefaultLanguage);
  const [uiMode, setUiMode] = useState<UiMode>('simple');

  return (
    <I18nProvider
      language={language}
      setLanguage={setLanguage}
      uiMode={uiMode}
      setUiMode={setUiMode}
    >
      <AppWorkspace />
    </I18nProvider>
  );
}

function AppWorkspace() {
  const { language, setLanguage, uiMode, setUiMode, t, fmt, getClassName, getGroupLabel } =
    useI18n();
  const windowChrome = useWindowChromeState();

  const [installInfo, setInstallInfo] = useState<Tf2InstallInfo | null>(null);
  const [classEmblems, setClassEmblems] = useState<Record<string, HudTextureAsset> | null>(null);
  const [includeCustom, setIncludeCustom] = useState(true);
  const [bootError, setBootError] = useState<string | null>(null);
  const [outsideTauri, setOutsideTauri] = useState(false);
  const [mounting, setMounting] = useState(true);

  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [inspectorOpen, setInspectorOpen] = useState(true);
  const [sidebarWidth, setSidebarWidth] = useState<number>(() => {
    const saved = Number(localStorage.getItem('tf2vm_sidebar_w'));
    return Number.isFinite(saved) && saved >= 220 && saved <= 400 ? saved : 292;
  });
  const [inspectorWidth, setInspectorWidth] = useState<number>(() => {
    const saved = Number(localStorage.getItem('tf2vm_inspector_w'));
    return Number.isFinite(saved) && saved >= 280 && saved <= 460 ? saved : 320;
  });
  const [rigRetryNonce, setRigRetryNonce] = useState(0);

  useEffect(() => {
    localStorage.setItem('tf2vm_sidebar_w', String(sidebarWidth));
  }, [sidebarWidth]);

  useEffect(() => {
    localStorage.setItem('tf2vm_inspector_w', String(inspectorWidth));
  }, [inspectorWidth]);

  const [catalog, setCatalog] = useState<ClassCatalog[]>([]);
  const [vpkWeapons, setVpkWeapons] = useState<VpkWeaponEntry[]>([]);
  const [hudSources, setHudSources] = useState<HudSourceInfo[]>([]);
  const [hudData, setHudData] = useState<HudPreviewPayload | null>(null);
  const [loadingHud, setLoadingHud] = useState(false);
  const hudCacheRef = useRef<Map<string, HudPreviewPayload>>(new Map());
  const [detectedGraphics, setDetectedGraphics] =
    useState<DetectedTf2Graphics | null>(null);
  const [loadingGraphics, setLoadingGraphics] = useState(false);
  const [graphicsError, setGraphicsError] = useState(false);
  const [selectedClassId, setSelectedClassId] = useState('scout');
  const [selectedGroupTag, setSelectedGroupTag] = useState('scatterguns');
  const [previewModelsByGroup, setPreviewModelsByGroup] = useState<
    Record<string, string>
  >({});
  const [spyWatchCompanionGroup, setSpyWatchCompanionGroup] = useState<string | null>(
    null
  );

  const [settingsByClass, setSettingsByClass] = useState<
    Record<string, Record<string, GroupSettings>>
  >({});
  const [templatesByClass, setTemplatesByClass] = useState<
    Record<string, string | null>
  >({});

  const [camera, setCamera] = useState<CameraSettings>(DEFAULT_CAMERA);
  const [hasSavedCamera, setHasSavedCamera] = useState(false);
  const hasSavedCameraRef = useRef(false);
  const [cfgBannerDismissed, setCfgBannerDismissed] = useState<boolean>(
    () => localStorage.getItem('tf2vm_cfg_prompt_dismissed') === '1'
  );
  const [compareStock, setCompareStock] = useState(false);
  const [mapEnv, setMapEnv] = useState<MapEnvironmentPayload | null>(null);
  const [loadingMapEnv, setLoadingMapEnv] = useState(false);
  const [mapEnvError, setMapEnvError] = useState(false);
  const mapEnvCacheRef = useRef<Map<string, MapEnvironmentPayload>>(new Map());

  // GPU Rig & Keyframe Cache State
  const [rig, setRig] = useState<ViewmodelRigPayload | null>(null);
  const [keyframes, setKeyframes] = useState<SequenceKeyframesPayload | null>(null);
  const [idleKeyframes, setIdleKeyframes] =
    useState<SequenceKeyframesPayload | null>(null);
  const [loadingRig, setLoadingRig] = useState(false);
  const [meshError, setMeshError] = useState<string | null>(null);

  const [activeSequence, setActiveSequence] = useState<string>('sg_idle');
  const [displayFrame, setDisplayFrame] = useState<number>(0);
  const [scrubFrame, setScrubFrame] = useState<number | null>(null);
  const [playing, setPlaying] = useState(true);

  const mountEpochRef = useRef(0);
  const keyframeCacheRef = useRef<Map<string, SequenceKeyframesPayload>>(new Map());
  const companionRigCacheRef = useRef<Map<string, ViewmodelRigPayload>>(new Map());
  const companionReqIdRef = useRef(0);
  const [loadedCompanion, setLoadedCompanion] = useState<{
    groupTag: string;
    rig: ViewmodelRigPayload;
    keyframes: SequenceKeyframesPayload;
  } | null>(null);
  const [loadingCompanionRig, setLoadingCompanionRig] = useState(false);

  // Modals
  const [modalMode, setModalMode] = useState<'export' | 'import' | null>(null);
  const [buildModalOpen, setBuildModalOpen] = useState(false);
  const [presetsModalOpen, setPresetsModalOpen] = useState(false);
  const [settingsModalOpen, setSettingsModalOpen] = useState(false);
  const [shortcutsModalOpen, setShortcutsModalOpen] = useState(false);

  const [buildOptions, setBuildOptions] = useState<BuildOptions>(DEFAULT_BUILD_OPTIONS);
  const outputVpkNameRef = useRef<string>(DEFAULT_BUILD_OPTIONS.outputVpkName);
  useEffect(() => {
    outputVpkNameRef.current = buildOptions.outputVpkName;
  }, [buildOptions.outputVpkName]);
  const [userPresets, setUserPresets] = useState<StoredPreset[]>([]);
  const [activePresetId, setActivePresetId] = useState<string | null>(null);
  const [pendingPresetSwitch, setPendingPresetSwitch] = useState<{
    preset: Pick<StoredPreset, 'name' | 'scope' | 'payload'> & { id?: string };
    targetMode: 'auto' | 'group' | 'class' | 'all';
    reason: 'dirty-switch' | 'dirty-revert' | 'full-overwrite';
  } | null>(null);
  const [vpkDirty, setVpkDirty] = useState(false);
  const [historyStack, setHistoryStack] = useState<HistoryEntry[]>([]);
  const historyStackRef = useRef<HistoryEntry[]>([]);
  const settingsByClassRef = useRef(settingsByClass);
  const cameraRef = useRef(camera);
  const activePresetIdRef = useRef(activePresetId);
  const gizmoDraggingRef = useRef(false);
  useEffect(() => {
    settingsByClassRef.current = settingsByClass;
  }, [settingsByClass]);
  useEffect(() => {
    cameraRef.current = camera;
  }, [camera]);
  useEffect(() => {
    activePresetIdRef.current = activePresetId;
  }, [activePresetId]);
  const [workspaceHydrated, setWorkspaceHydrated] = useState(false);
  const [exportText, setExportText] = useState('');
  const [toast, setToast] = useState<{ msg: string; canUndo?: boolean } | null>(null);

  const showToast = useCallback((msg: string, canUndo = false) => {
    const next = { msg, canUndo };
    setToast(next);
    window.setTimeout(
      () => setToast((cur) => (cur === next ? null : cur)),
      canUndo ? 4500 : 2800
    );
  }, []);

  const activeClass = useMemo(
    () => catalog.find((c) => c.id === selectedClassId) ?? catalog[0],
    [catalog, selectedClassId]
  );

  const PANE_FADE_MS = 140;
  const sidebarPresence = usePresence(sidebarOpen, PANE_FADE_MS);
  const inspectorPresence = usePresence(inspectorOpen, PANE_FADE_MS);
  const settingsPresence = usePresence(settingsModalOpen, MODAL_EXIT_MS);
  const shortcutsPresence = usePresence(shortcutsModalOpen, MODAL_EXIT_MS);
  const importExportPresence = usePresenceValue(
    modalMode && activeClass ? modalMode : null,
    MODAL_EXIT_MS
  );
  const buildPresence = usePresence(buildModalOpen, MODAL_EXIT_MS);
  const presetsPresence = usePresence(presetsModalOpen, MODAL_EXIT_MS);
  const pendingSwitchPresence = usePresenceValue(pendingPresetSwitch, MODAL_EXIT_MS);

  const activeGroupDef = useMemo(
    () =>
      activeClass?.groups.find((g) => g.tag === selectedGroupTag) ??
      activeClass?.groups[0],
    [activeClass, selectedGroupTag]
  );

  const activeClassLabel = activeClass
    ? getClassName(activeClass.id, activeClass.name)
    : '';
  const activeGroupKey = `${selectedClassId}::${selectedGroupTag}`;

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

  const getLocalizedWeaponName = useCallback(
    (path: string | null | undefined, fallback?: string): string => {
      if (!path) return fallback ?? '';
      const hit =
        weaponNameMap.get(normalizeModelPath(path)) ??
        weaponNameMap.get(canonicalModelAlias(path));
      const localized =
        language === 'ru'
          ? hit?.nameRu ?? hit?.nameEn
          : hit?.nameEn ?? hit?.nameRu;
      return localized ?? fallback ?? prettifyModelBasename(path);
    },
    [weaponNameMap, language]
  );

  const savedPreviewWeaponPath = previewModelsByGroup[activeGroupKey] ?? null;

  const activePreviewWeaponPath =
    savedPreviewWeaponPath ?? activeGroupDef?.weaponMdl ?? null;

  const isCustomPreviewActive = Boolean(
    savedPreviewWeaponPath &&
      !modelsMatch(savedPreviewWeaponPath, activeGroupDef?.weaponMdl)
  );

  const activeVariant = useMemo(() => {
    if (!activeGroupDef || !activePreviewWeaponPath) return undefined;
    return activeGroupDef.variants.find((v) =>
      modelsMatch(v.weaponMdl, activePreviewWeaponPath)
    );
  }, [activeGroupDef, activePreviewWeaponPath]);

  const effectiveRoles = useMemo(
    () => mergeGroupRoles(activeGroupDef?.roles, activeVariant?.rolesOverride),
    [activeGroupDef?.roles, activeVariant?.rolesOverride]
  );

  const previewWeaponOptions = useMemo(() => {
    if (!activeGroupDef) return [];
    const options: {
      value: string;
      label: string;
      sublabel?: string;
      isDefault?: boolean;
    }[] = [];
    const seen = new Set<string>();
    const addOpt = (
      path: string,
      fallbackLabel: string,
      isDefault: boolean
    ) => {
      const key = canonicalModelAlias(path);
      if (seen.has(key)) return;
      seen.add(key);
      const name = getLocalizedWeaponName(path, fallbackLabel);
      const shortName = path.split('/').pop() ?? path;
      options.push({
        value: path,
        label: isDefault ? fmt(t.inspector.previewModelDefault, { name }) : name,
        sublabel: uiMode === 'pro' ? shortName : undefined,
        isDefault,
      });
    };

    for (const v of activeGroupDef.variants) {
      addOpt(v.weaponMdl, v.label, modelsMatch(v.weaponMdl, activeGroupDef.weaponMdl));
    }
    if (
      activeGroupDef.weaponMdl &&
      !seen.has(canonicalModelAlias(activeGroupDef.weaponMdl))
    ) {
      options.unshift({
        value: activeGroupDef.weaponMdl,
        label: fmt(t.inspector.previewModelDefault, {
          name: getLocalizedWeaponName(activeGroupDef.weaponMdl),
        }),
        sublabel:
          uiMode === 'pro'
            ? activeGroupDef.weaponMdl.split('/').pop() ?? activeGroupDef.weaponMdl
            : undefined,
        isDefault: true,
      });
      seen.add(canonicalModelAlias(activeGroupDef.weaponMdl));
    }
    if (
      savedPreviewWeaponPath &&
      !seen.has(canonicalModelAlias(savedPreviewWeaponPath))
    ) {
      addOpt(savedPreviewWeaponPath, prettifyModelBasename(savedPreviewWeaponPath), false);
    }
    return options;
  }, [
    activeGroupDef,
    savedPreviewWeaponPath,
    getLocalizedWeaponName,
    fmt,
    t.inspector.previewModelDefault,
    uiMode,
  ]);

  const activeWeaponLabel =
    activeClass && activeGroupDef
      ? getGroupLabel(activeClass.id, activeGroupDef.tag, activeGroupDef.label)
      : selectedGroupTag;

  const viewportWeaponLabel = isCustomPreviewActive
    ? getLocalizedWeaponName(activePreviewWeaponPath, activeVariant?.label)
    : activeWeaponLabel;

  const currentSettings: GroupSettings = useMemo(() => {
    const saved = settingsByClass[selectedClassId]?.[selectedGroupTag];
    if (saved) return saved;
    return createDefaultGroupSettings(activeGroupDef?.extraKeys ?? []);
  }, [settingsByClass, selectedClassId, selectedGroupTag, activeGroupDef]);

  const pushUndoSnapshot = useCallback((coalesceKey?: string) => {
    const next = pushHistory(
      historyStackRef.current,
      {
        settingsByClass: settingsByClassRef.current,
        camera: cameraRef.current,
        activePresetId: activePresetIdRef.current,
      },
      coalesceKey !== undefined ? { coalesceKey } : undefined
    );
    historyStackRef.current = next;
    setHistoryStack(next);
  }, []);

  const commitCurrentGroupSettings = useCallback(
    (next: GroupSettings, opts?: { historyMode?: 'auto' | 'discrete' }) => {
      const mode = opts?.historyMode ?? 'auto';
      const prevGroup =
        settingsByClassRef.current[selectedClassId]?.[selectedGroupTag] ??
        createDefaultGroupSettings(activeGroupDef?.extraKeys ?? []);
      const diff = diffGroupSettings(
        selectedClassId,
        selectedGroupTag,
        prevGroup,
        next
      );
      if (mode === 'discrete') {
        if (diff.totalChanged === 0) return;
        pushUndoSnapshot(undefined);
      } else if (!gizmoDraggingRef.current && diff.totalChanged > 0) {
        pushUndoSnapshot(diff.coalesceKey);
      }
      const nextMap = {
        ...settingsByClassRef.current,
        [selectedClassId]: {
          ...(settingsByClassRef.current[selectedClassId] ?? {}),
          [selectedGroupTag]: next,
        },
      };
      settingsByClassRef.current = nextMap;
      setVpkDirty(true);
      setSettingsByClass(nextMap);
    },
    [selectedClassId, selectedGroupTag, activeGroupDef?.extraKeys, pushUndoSnapshot]
  );

  const updateCurrentGroupSettings = useCallback(
    (next: GroupSettings) => commitCurrentGroupSettings(next, { historyMode: 'auto' }),
    [commitCurrentGroupSettings]
  );

  const handleGizmoDragStart = useCallback(() => {
    gizmoDraggingRef.current = true;
    pushUndoSnapshot(undefined);
  }, [pushUndoSnapshot]);

  const handleGizmoDragEnd = useCallback(() => {
    gizmoDraggingRef.current = false;
  }, []);

  const handleResetGroup = useCallback(() => {
    commitCurrentGroupSettings(
      createDefaultGroupSettings(activeGroupDef?.extraKeys ?? []),
      { historyMode: 'discrete' }
    );
  }, [commitCurrentGroupSettings, activeGroupDef?.extraKeys]);

  const handleResetPosition = useCallback(() => {
    const cur =
      settingsByClassRef.current[selectedClassId]?.[selectedGroupTag] ??
      createDefaultGroupSettings(activeGroupDef?.extraKeys ?? []);
    commitCurrentGroupSettings(
      { ...cur, xPosition: 0, yPosition: 0, zPosition: 0 },
      { historyMode: 'discrete' }
    );
  }, [selectedClassId, selectedGroupTag, activeGroupDef?.extraKeys, commitCurrentGroupSettings]);

  const handleResetRotation = useCallback(() => {
    const cur =
      settingsByClassRef.current[selectedClassId]?.[selectedGroupTag] ??
      createDefaultGroupSettings(activeGroupDef?.extraKeys ?? []);
    commitCurrentGroupSettings(
      { ...cur, xRotation: 0, yRotation: 0, zRotation: 0 },
      { historyMode: 'discrete' }
    );
  }, [selectedClassId, selectedGroupTag, activeGroupDef?.extraKeys, commitCurrentGroupSettings]);

  const handleResetTransform = useCallback(() => {
    const cur =
      settingsByClassRef.current[selectedClassId]?.[selectedGroupTag] ??
      createDefaultGroupSettings(activeGroupDef?.extraKeys ?? []);
    commitCurrentGroupSettings(
      {
        ...cur,
        xPosition: 0,
        yPosition: 0,
        zPosition: 0,
        xRotation: 0,
        yRotation: 0,
        zRotation: 0,
      },
      { historyMode: 'discrete' }
    );
  }, [selectedClassId, selectedGroupTag, activeGroupDef?.extraKeys, commitCurrentGroupSettings]);

  const canResetTransform =
    Math.abs(currentSettings.xPosition) > 0.001 ||
    Math.abs(currentSettings.yPosition) > 0.001 ||
    Math.abs(currentSettings.zPosition) > 0.001 ||
    Math.abs(currentSettings.xRotation) > 0.001 ||
    Math.abs(currentSettings.yRotation) > 0.001 ||
    Math.abs(currentSettings.zRotation) > 0.001;

  const handleUndo = useCallback(() => {
    const { snapshot, stack } = popHistory(historyStackRef.current);
    if (!snapshot) return;
    historyStackRef.current = stack;
    setHistoryStack(stack);
    settingsByClassRef.current = snapshot.settingsByClass;
    cameraRef.current = snapshot.camera;
    activePresetIdRef.current = snapshot.activePresetId;
    setSettingsByClass(snapshot.settingsByClass);
    setCamera(snapshot.camera);
    setActivePresetId(snapshot.activePresetId);
    setVpkDirty(true);
    showToast(t.toasts.undoneChanges);
  }, [showToast, t.toasts.undoneChanges]);

  const handleBatchApplyCurrent = useCallback(
    (target: 'class' | 'all') => {
      pushUndoSnapshot(undefined);
      const res = applySparseGroupToScope({
        sparse: compactGroupSettings(currentSettings),
        target,
        settingsByClass: settingsByClassRef.current,
        activeClassId: selectedClassId,
        activeGroupTag: selectedGroupTag,
        catalog,
      });
      settingsByClassRef.current = res.settingsByClass;
      setSettingsByClass(res.settingsByClass);
      setVpkDirty(true);
      showToast(
        target === 'class'
          ? fmt(t.toasts.appliedToClass, {
              groups: res.affectedGroups,
              className: activeClassLabel || selectedClassId,
            })
          : fmt(t.toasts.appliedToAll, {
              groups: res.affectedGroups,
              classes: res.affectedClasses,
            }),
        true
      );
    },
    [
      pushUndoSnapshot,
      currentSettings,
      selectedClassId,
      selectedGroupTag,
      catalog,
      activeClassLabel,
      showToast,
      fmt,
      t.toasts.appliedToClass,
      t.toasts.appliedToAll,
    ]
  );

  const activePreset = useMemo(
    () => userPresets.find((p) => p.id === activePresetId) ?? null,
    [userPresets, activePresetId]
  );

  const activePresetDirty = useMemo(() => {
    if (!activePreset) return false;
    return isPresetDirty({
      preset: activePreset,
      currentSettings,
      settingsByClass,
      activeClassId: selectedClassId,
      activeGroupTag: selectedGroupTag,
      camera,
    });
  }, [
    activePreset,
    currentSettings,
    settingsByClass,
    selectedClassId,
    selectedGroupTag,
    camera,
  ]);

  const handleApplyLibraryPreset = useCallback(
    (
      preset: Pick<StoredPreset, 'name' | 'scope' | 'payload'> & { id?: string },
      targetMode: 'auto' | 'group' | 'class' | 'all',
      options?: { toastMessage?: string }
    ) => {
      pushUndoSnapshot(undefined);
      const res = applyPresetToState({
        preset,
        targetMode,
        settingsByClass: settingsByClassRef.current,
        activeClassId: selectedClassId,
        activeGroupTag: selectedGroupTag,
        catalog,
      });
      settingsByClassRef.current = res.settingsByClass;
      setSettingsByClass(res.settingsByClass);
      if (res.cameraPatch) {
        const nextCamera = { ...cameraRef.current, ...res.cameraPatch };
        cameraRef.current = nextCamera;
        setCamera(nextCamera);
      }
      if (preset.id && targetMode === 'auto') {
        activePresetIdRef.current = preset.id;
        setActivePresetId(preset.id);
      }
      setVpkDirty(true);
      showToast(
        options?.toastMessage ?? fmt(t.toasts.appliedPreset, { name: preset.name }),
        true
      );
    },
    [
      pushUndoSnapshot,
      selectedClassId,
      selectedGroupTag,
      catalog,
      showToast,
      fmt,
      t.toasts.appliedPreset,
    ]
  );

  const handleRequestApplyPreset = useCallback(
    (
      preset: Pick<StoredPreset, 'name' | 'scope' | 'payload'> & { id?: string },
      targetMode: 'auto' | 'group' | 'class' | 'all'
    ) => {
      const isSameActive = Boolean(
        activePreset && preset.id && preset.id === activePreset.id && targetMode === 'auto'
      );

      if (activePreset && activePresetDirty) {
        setPendingPresetSwitch({
          preset,
          targetMode,
          reason: isSameActive ? 'dirty-revert' : 'dirty-switch',
        });
        return;
      }

      if (isSameActive) {
        return;
      }

      const isFull =
        targetMode === 'all' || (targetMode === 'auto' && preset.scope === 'full');
      if (
        !activePreset &&
        isFull &&
        Object.keys(compactAllSettings(settingsByClass)).length > 0
      ) {
        setPendingPresetSwitch({
          preset,
          targetMode,
          reason: 'full-overwrite',
        });
        return;
      }

      handleApplyLibraryPreset(preset, targetMode);
    },
    [activePreset, activePresetDirty, settingsByClass, handleApplyLibraryPreset]
  );

  const handleConfirmSaveAndSwitch = useCallback(() => {
    if (!pendingPresetSwitch) return;
    const { preset, targetMode } = pendingPresetSwitch;
    const savedName = activePreset?.name;
    if (activePreset) {
      const updated = buildUpdatedPreset({
        preset: activePreset,
        currentSettings,
        settingsByClass,
        activeClassId: selectedClassId,
        activeGroupTag: selectedGroupTag,
        camera,
      });
      setUserPresets((prev) => {
        const idx = prev.findIndex((p) => p.id === updated.id);
        if (idx >= 0) {
          const next = [...prev];
          next[idx] = updated;
          return next;
        }
        return [updated, ...prev];
      });
    }
    setPendingPresetSwitch(null);
    handleApplyLibraryPreset(preset, targetMode, {
      toastMessage: savedName
        ? fmt(t.presets.savedAndAppliedPreset, {
            saved: savedName,
            applied: preset.name,
          })
        : undefined,
    });
  }, [
    pendingPresetSwitch,
    activePreset,
    currentSettings,
    settingsByClass,
    selectedClassId,
    selectedGroupTag,
    camera,
    handleApplyLibraryPreset,
    fmt,
    t.presets.savedAndAppliedPreset,
  ]);

  const handleConfirmDiscardAndSwitch = useCallback(() => {
    if (!pendingPresetSwitch) return;
    const { preset, targetMode } = pendingPresetSwitch;
    setPendingPresetSwitch(null);
    handleApplyLibraryPreset(preset, targetMode);
  }, [pendingPresetSwitch, handleApplyLibraryPreset]);

  const handleSaveUserPreset = useCallback(
    (preset: StoredPreset, makeActive = false) => {
      setUserPresets((prev) => {
        const idx = prev.findIndex((p) => p.id === preset.id);
        if (idx >= 0) {
          const next = [...prev];
          next[idx] = preset;
          showToast(fmt(t.toasts.updatedPreset, { name: preset.name }));
          return next;
        }
        showToast(fmt(t.toasts.savedPreset, { name: preset.name }));
        return [preset, ...prev];
      });
      if (makeActive) {
        setActivePresetId(preset.id);
      }
    },
    [showToast, fmt, t.toasts.savedPreset, t.toasts.updatedPreset]
  );

  const handleCreateQuickPreset = useCallback(
    (params: { name: string; scope: PresetScope; includeCamera: boolean }) => {
      const cam = params.includeCamera ? extractCameraSnapshot(camera) : undefined;
      let preset: StoredPreset;
      if (params.scope === 'group') {
        preset = buildGroupPreset({
          name: params.name,
          description: '',
          group: currentSettings,
          classId: activeClass?.id,
          groupTag: selectedGroupTag,
          camera: cam,
        });
      } else if (params.scope === 'class' && activeClass) {
        preset = buildClassPreset({
          name: params.name,
          description: '',
          classId: activeClass.id,
          classSettings: settingsByClass[activeClass.id] ?? {},
          camera: cam,
        });
      } else {
        preset = buildFullPreset({
          name: params.name,
          description: '',
          settingsByClass,
          camera: cam,
        });
      }
      handleSaveUserPreset(preset, true);
    },
    [
      camera,
      currentSettings,
      activeClass,
      selectedGroupTag,
      settingsByClass,
      handleSaveUserPreset,
    ]
  );

  const handleUpdateActivePreset = useCallback(() => {
    if (!activePreset) return;
    const updated = buildUpdatedPreset({
      preset: activePreset,
      currentSettings,
      settingsByClass,
      activeClassId: selectedClassId,
      activeGroupTag: selectedGroupTag,
      camera,
    });
    handleSaveUserPreset(updated, true);
  }, [
    activePreset,
    currentSettings,
    settingsByClass,
    selectedClassId,
    selectedGroupTag,
    camera,
    handleSaveUserPreset,
  ]);

  const handleRenameUserPreset = useCallback(
    (preset: StoredPreset, newName: string) => {
      const trimmed = newName.trim();
      if (!trimmed || trimmed === preset.name) return;
      handleSaveUserPreset({
        ...preset,
        name: trimmed,
        updatedAt: new Date().toISOString(),
      });
    },
    [handleSaveUserPreset]
  );

  const handleDeleteUserPreset = useCallback(
    (id: string) => {
      setUserPresets((prev) => {
        const found = prev.find((p) => p.id === id);
        if (found) showToast(fmt(t.toasts.deletedPreset, { name: found.name }));
        return prev.filter((p) => p.id !== id);
      });
      setActivePresetId((cur) => (cur === id ? null : cur));
    },
    [showToast, fmt, t.toasts.deletedPreset]
  );

  const handleCopyPresetCode = useCallback(
    async (preset: StoredPreset) => {
      try {
        const code = await encodePresetCode(preset);
        await navigator.clipboard.writeText(code);
        showToast(fmt(t.toasts.copiedGroupCode, { name: preset.name }));
      } catch {
        showToast(t.toasts.copiedFailed);
      }
    },
    [showToast, fmt, t.toasts.copiedGroupCode, t.toasts.copiedFailed]
  );

  const handleResetAllToStock = useCallback(() => {
    pushUndoSnapshot(undefined);
    const next = createStockSettingsByClass(catalog);
    settingsByClassRef.current = next;
    activePresetIdRef.current = null;
    setSettingsByClass(next);
    setActivePresetId(null);
    setVpkDirty(true);
    showToast(t.presets.resetAllDone, true);
  }, [pushUndoSnapshot, catalog, showToast, t.presets.resetAllDone]);

  const detectedVmPatch = useMemo(
    () => extractCameraPatchFromDetected(detectedGraphics),
    [detectedGraphics]
  );

  const showDetectedCameraBanner = Boolean(
    detectedGraphics &&
      !hasSavedCamera &&
      !cfgBannerDismissed &&
      Object.keys(detectedVmPatch).length > 0 &&
      patchDiffersFromCamera(detectedVmPatch, camera)
  );

  const handleApplyDetectedBanner = useCallback(() => {
    if (!detectedGraphics || Object.keys(detectedVmPatch).length === 0) return;
    pushUndoSnapshot(undefined);
    const nextCamera = { ...cameraRef.current, ...detectedVmPatch };
    cameraRef.current = nextCamera;
    setCamera(nextCamera);
    hasSavedCameraRef.current = true;
    setHasSavedCamera(true);
    setCfgBannerDismissed(true);
    localStorage.setItem('tf2vm_cfg_prompt_dismissed', '1');
    showToast(t.settings.detectedVmAppliedToast, true);
  }, [
    detectedGraphics,
    detectedVmPatch,
    pushUndoSnapshot,
    showToast,
    t.settings.detectedVmAppliedToast,
  ]);

  const handleDismissDetectedBanner = useCallback(() => {
    setCfgBannerDismissed(true);
    localStorage.setItem('tf2vm_cfg_prompt_dismissed', '1');
  }, []);

  const refreshDetectedGraphics = useCallback(async () => {
    setLoadingGraphics(true);
    setGraphicsError(false);
    try {
      const detected = await detectTf2Graphics({
        rescanCustom: true,
        includeCustom,
        outputVpkName: outputVpkNameRef.current,
      });
      setDetectedGraphics(detected);
    } catch {
      setDetectedGraphics(null);
      setGraphicsError(true);
    } finally {
      setLoadingGraphics(false);
    }
  }, [includeCustom]);

  const graphicsProfile = useMemo(
    () => resolveEffectiveGraphics(camera.graphicsMode, detectedGraphics),
    [camera.graphicsMode, detectedGraphics]
  );

  const handleMountRoot = useCallback(async (root: string, withCustom: boolean, outVpkName?: string) => {
    setMounting(true);
    setBootError(null);
    mountEpochRef.current++;
    companionReqIdRef.current++;
    keyframeCacheRef.current.clear();
    companionRigCacheRef.current.clear();
    hudCacheRef.current.clear();
    mapEnvCacheRef.current.clear();
    setLoadedCompanion(null);
    setLoadingCompanionRig(false);
    setHudData(null);
    setMapEnv(null);
    setClassEmblems(null);
    try {
      const effectiveOutName = outVpkName ?? outputVpkNameRef.current;
      const info = await mountTf2(root, withCustom, effectiveOutName);
      setInstallInfo(info);
      setGraphicsError(false);
      const [cat, weapons, huds, graphics, emblems] = await Promise.all([
        getCatalog(),
        listVpkWeapons(),
        listInstalledHuds().catch(() => [] as HudSourceInfo[]),
        detectTf2Graphics({ includeCustom: withCustom, outputVpkName: effectiveOutName }).catch(() => {
          setGraphicsError(true);
          return null;
        }),
        loadClassEmblems().catch(() => null),
      ]);
      setCatalog(cat);
      setVpkWeapons(weapons);
      setHudSources(huds);
      setDetectedGraphics(graphics);
      setClassEmblems(emblems);
    } catch (err) {
      setBootError(String(err));
    } finally {
      setMounting(false);
    }
  }, []);

  // Boot: auto-detect TF2 & hydrate workspace.json (incl. language, uiMode, camera)
  useEffect(() => {
    if (!isTauriRuntime()) {
      setMounting(false);
      setOutsideTauri(true);
      return;
    }

    (async () => {
      try {
        const [detected, saved] = await Promise.all([
          detectTf2(),
          loadWorkspaceState().catch(() => null),
        ]);
        if (saved) {
          if (saved.settingsByClass) {
            settingsByClassRef.current = saved.settingsByClass;
            setSettingsByClass(saved.settingsByClass);
          }
          if (saved.templatesByClass) setTemplatesByClass(saved.templatesByClass);
          if (saved.buildOptions) {
            const mergedBuild = { ...DEFAULT_BUILD_OPTIONS, ...saved.buildOptions };
            outputVpkNameRef.current = mergedBuild.outputVpkName;
            setBuildOptions(mergedBuild);
          }
          if (Array.isArray(saved.userPresets)) setUserPresets(saved.userPresets);
          if (typeof saved.activePresetId === 'string') {
            activePresetIdRef.current = saved.activePresetId;
            setActivePresetId(saved.activePresetId);
          }
          if (saved.language === 'ru' || saved.language === 'en') {
            setLanguage(saved.language);
          }
          if (saved.uiMode === 'simple' || saved.uiMode === 'pro') {
            setUiMode(saved.uiMode);
          }
          if (saved.camera && typeof saved.camera === 'object') {
            hasSavedCameraRef.current = true;
            setHasSavedCamera(true);
            const rawMode = saved.camera.graphicsMode;
            const graphicsMode =
              rawMode === 'auto' || rawMode === 'high' || rawMode === 'low'
                ? rawMode
                : DEFAULT_CAMERA.graphicsMode;
            const rawBackdrop = saved.camera.backdrop;
            const backdrop = ALL_BACKDROP_MODES.includes(rawBackdrop)
              ? rawBackdrop
              : DEFAULT_CAMERA.backdrop;
            const nextCamera = { ...DEFAULT_CAMERA, ...saved.camera, graphicsMode, backdrop };
            cameraRef.current = nextCamera;
            setCamera(nextCamera);
          }
          if (
            saved.previewModelsByGroup &&
            typeof saved.previewModelsByGroup === 'object'
          ) {
            setPreviewModelsByGroup(saved.previewModelsByGroup);
          }
          if (typeof saved.spyWatchCompanionGroup === 'string') {
            const trimmedCompanion = saved.spyWatchCompanionGroup.trim();
            if (trimmedCompanion.length > 0) {
              setSpyWatchCompanionGroup(trimmedCompanion);
            }
          }
        }
        setWorkspaceHydrated(true);
        if (detected) {
          await handleMountRoot(detected.tf2Root, includeCustom, outputVpkNameRef.current);
        } else {
          const cat = await getCatalog();
          setCatalog(cat);
          setMounting(false);
        }
      } catch (err) {
        setWorkspaceHydrated(true);
        setBootError(String(err));
        setMounting(false);
      }
    })();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Load & cache TF2 HUD preview data (stock or custom from tf/custom) when HUD is visible
  useEffect(() => {
    if (!installInfo || !camera.showHud || !isTauriRuntime()) return;

    const effectiveHudId =
      hudSources.length === 0 || hudSources.some((s) => s.id === camera.hudSourceId)
        ? camera.hudSourceId
        : 'stock';

    if (effectiveHudId !== camera.hudSourceId) {
      setCamera((c) => ({ ...c, hudSourceId: effectiveHudId }));
      return;
    }

    const cacheKey = `${effectiveHudId}::${camera.hudMinmode ? '1' : '0'}`;
    const cached = hudCacheRef.current.get(cacheKey);
    if (cached) {
      setHudData(cached);
      return;
    }

    let cancelled = false;
    setLoadingHud(true);
    loadHudPreview(effectiveHudId, camera.hudMinmode)
      .then((payload) => {
        if (cancelled) return;
        hudCacheRef.current.set(cacheKey, payload);
        setHudData(payload);
      })
      .catch(() => {
        if (!cancelled) {
          setHudData(null);
        }
      })
      .finally(() => {
        if (!cancelled) setLoadingHud(false);
      });

    return () => {
      cancelled = true;
    };
  }, [installInfo, camera.showHud, camera.hudSourceId, camera.hudMinmode, hudSources]);

  // Load & cache real TF2 skybox + BSP light_environment for curated maps
  useEffect(() => {
    if (!installInfo || !isTauriRuntime() || !isMapBackdrop(camera.backdrop)) {
      setMapEnv(null);
      setLoadingMapEnv(false);
      setMapEnvError(false);
      return;
    }

    const mapId = camera.backdrop;
    const cached = mapEnvCacheRef.current.get(mapId);
    if (cached) {
      setMapEnv(cached);
      setLoadingMapEnv(false);
      setMapEnvError(false);
      return;
    }

    let cancelled = false;
    setLoadingMapEnv(true);
    setMapEnvError(false);
    loadMapEnvironment(mapId)
      .then((payload) => {
        if (cancelled) return;
        mapEnvCacheRef.current.set(mapId, payload);
        setMapEnv(payload);
      })
      .catch(() => {
        if (!cancelled) {
          setMapEnv(null);
          setMapEnvError(true);
        }
      })
      .finally(() => {
        if (!cancelled) setLoadingMapEnv(false);
      });

    return () => {
      cancelled = true;
    };
  }, [installInfo, camera.backdrop]);

  // Debounced autosave of workspace.json
  useEffect(() => {
    if (!workspaceHydrated || !isTauriRuntime()) return;
    const timer = window.setTimeout(() => {
      const compactTemplates: Record<string, string> = {};
      for (const [k, v] of Object.entries(templatesByClass)) {
        if (v) compactTemplates[k] = v;
      }
      saveWorkspaceState({
        settingsByClass,
        templatesByClass: compactTemplates,
        buildOptions,
        userPresets,
        activePresetId,
        language,
        uiMode,
        camera,
        previewModelsByGroup,
        spyWatchCompanionGroup,
      }).catch(() => {});
    }, 500);
    return () => window.clearTimeout(timer);
  }, [
    workspaceHydrated,
    settingsByClass,
    templatesByClass,
    buildOptions,
    userPresets,
    activePresetId,
    language,
    uiMode,
    camera,
    previewModelsByGroup,
    spyWatchCompanionGroup,
  ]);

  const handleSelectPreviewWeapon = useCallback(
    (nextPath: string | null) => {
      if (!activeGroupDef) return;
      const isDefault =
        !nextPath || modelsMatch(nextPath, activeGroupDef.weaponMdl);
      const targetPath = isDefault ? activeGroupDef.weaponMdl : nextPath;

      setPreviewModelsByGroup((prev) => {
        const next = { ...prev };
        if (isDefault) {
          delete next[activeGroupKey];
        } else if (nextPath) {
          next[activeGroupKey] = nextPath;
        }
        return next;
      });

      const oldRole = detectAnimationRole(activeSequence, effectiveRoles);
      const nextVariant = targetPath
        ? activeGroupDef.variants.find((v) => modelsMatch(v.weaponMdl, targetPath))
        : undefined;
      const nextRoles = mergeGroupRoles(
        activeGroupDef.roles,
        nextVariant?.rolesOverride
      );
      if (oldRole !== 'other' && nextRoles) {
        const mappedSeq = nextRoles[oldRole];
        if (
          mappedSeq &&
          mappedSeq.toLowerCase() !== activeSequence.toLowerCase()
        ) {
          setActiveSequence(mappedSeq);
          setDisplayFrame(0);
          setScrubFrame(0);
        }
      }
    },
    [activeGroupDef, activeGroupKey, activeSequence, effectiveRoles]
  );

  const handleSelectClass = useCallback(
    (classId: string) => {
      setSelectedClassId(classId);
      const cls = catalog.find((c) => c.id === classId);
      if (cls && cls.groups.length > 0) {
        const grp = cls.groups[0];
        setSelectedGroupTag(grp.tag);
        const savedPath = previewModelsByGroup[`${classId}::${grp.tag}`];
        const savedVariant = savedPath
          ? grp.variants.find((v) => modelsMatch(v.weaponMdl, savedPath))
          : undefined;
        const nextRoles = mergeGroupRoles(grp.roles, savedVariant?.rolesOverride);
        setActiveSequence(nextRoles?.idle ?? grp.defaultSequence);
      }
      setDisplayFrame(0);
      setScrubFrame(0);
      setPlaying(true);
    },
    [catalog, previewModelsByGroup]
  );

  const handleSelectGroup = useCallback(
    (tag: string) => {
      setSelectedGroupTag(tag);
      const grp = activeClass?.groups.find((g) => g.tag === tag);
      if (grp) {
        const savedPath = previewModelsByGroup[`${selectedClassId}::${tag}`];
        const savedVariant = savedPath
          ? grp.variants.find((v) => modelsMatch(v.weaponMdl, savedPath))
          : undefined;
        const nextRoles = mergeGroupRoles(grp.roles, savedVariant?.rolesOverride);
        setActiveSequence(nextRoles?.idle ?? grp.defaultSequence);
      }
      setDisplayFrame(0);
      setScrubFrame(0);
      setPlaying(true);
    },
    [activeClass, previewModelsByGroup, selectedClassId]
  );

  const handleJumpToWeapon = useCallback(
    (classId: string, groupTag: string, weaponMdl?: string | null) => {
      const cls = catalog.find((c) => c.id === classId);
      const grp = cls?.groups.find((g) => g.tag === groupTag);
      if (!cls || !grp) return;

      const groupKey = `${classId}::${groupTag}`;
      let effectivePath: string | null = null;

      if (weaponMdl !== undefined) {
        const isDefault =
          !weaponMdl || modelsMatch(weaponMdl, grp.weaponMdl);
        effectivePath = isDefault ? null : weaponMdl;
        setPreviewModelsByGroup((prev) => {
          const next = { ...prev };
          if (isDefault) {
            delete next[groupKey];
          } else if (weaponMdl) {
            next[groupKey] = weaponMdl;
          }
          return next;
        });
      } else {
        effectivePath = previewModelsByGroup[groupKey] ?? null;
      }

      const targetPath = effectivePath ?? grp.weaponMdl;
      const targetVariant = targetPath
        ? grp.variants.find((v) => modelsMatch(v.weaponMdl, targetPath))
        : undefined;
      const nextRoles = mergeGroupRoles(grp.roles, targetVariant?.rolesOverride);

      setSelectedClassId(classId);
      setSelectedGroupTag(groupTag);
      setActiveSequence(nextRoles?.idle ?? grp.defaultSequence);
      setDisplayFrame(0);
      setScrubFrame(0);
      setPlaying(true);
    },
    [catalog, previewModelsByGroup]
  );

  const fetchKeyframesCached = useCallback(
    async (armsMdl: string, weaponMdl: string | null, seq: string) => {
      const key = `${armsMdl}|${weaponMdl ?? ''}|${seq.toLowerCase()}`;
      const cached = keyframeCacheRef.current.get(key);
      if (cached) return cached;
      const epoch = mountEpochRef.current;
      const loaded = await loadSequenceKeyframes({
        armsMdl,
        weaponMdl,
        sequence: seq,
      });
      if (epoch === mountEpochRef.current) {
        keyframeCacheRef.current.set(key, loaded);
      }
      return loaded;
    },
    []
  );

  // Load static GPU Rig once per (class, weapon, teamSkin)
  const rigReqIdRef = useRef(0);
  useEffect(() => {
    if (!installInfo || !activeClass || !activeGroupDef) return;

    const myId = ++rigReqIdRef.current;
    const weaponPath = activePreviewWeaponPath;
    const idleSeq = effectiveRoles?.idle ?? activeGroupDef.roles.idle;
    setLoadingRig(true);
    setMeshError(null);

    Promise.all([
      loadViewmodelRig({
        classId: activeClass.id,
        armsMdl: activeClass.armsMdl,
        weaponMdl: weaponPath,
        teamSkin: camera.teamSkin,
      }),
      fetchKeyframesCached(
        activeClass.armsMdl,
        weaponPath,
        idleSeq
      ),
    ])
      .then(([loadedRig, loadedIdle]) => {
        if (myId !== rigReqIdRef.current) return;
        setRig(loadedRig);
        setIdleKeyframes(loadedIdle);
      })
      .catch((err) => {
        if (myId !== rigReqIdRef.current) return;
        setMeshError(String(err));
      })
      .finally(() => {
        if (myId === rigReqIdRef.current) setLoadingRig(false);
      });
  }, [
    installInfo,
    activeClass,
    activeGroupDef,
    activePreviewWeaponPath,
    effectiveRoles?.idle,
    camera.teamSkin,
    rigRetryNonce,
    fetchKeyframesCached,
  ]);

  // Swap active sequence keyframes (cached)
  const seqReqIdRef = useRef(0);
  useEffect(() => {
    if (!installInfo || !activeClass || !activeGroupDef) return;

    const myId = ++seqReqIdRef.current;
    const weaponPath = activePreviewWeaponPath;
    const seq = activeSequence || effectiveRoles?.idle || activeGroupDef.defaultSequence;

    fetchKeyframesCached(activeClass.armsMdl, weaponPath, seq)
      .then((loaded) => {
        if (myId !== seqReqIdRef.current) return;
        setKeyframes(loaded);
        if (loaded.sequenceName !== activeSequence) {
          setActiveSequence(loaded.sequenceName);
        }
        setDisplayFrame(0);
        setScrubFrame(null);
      })
      .catch((err) => {
        if (myId !== seqReqIdRef.current) return;
        setMeshError(String(err));
      });
  }, [
    installInfo,
    activeClass,
    activeGroupDef,
    activePreviewWeaponPath,
    effectiveRoles?.idle,
    activeSequence,
    fetchKeyframesCached,
  ]);

  // Live Horsie flags (exact per-class & Sniper right-arm parity!)
  const removeArmSide = useMemo(
    () => getArmRemovalSide(activeClass?.id, currentSettings),
    [activeClass?.id, currentSettings]
  );

  const currentRole = useMemo(
    () => detectAnimationRole(activeSequence, effectiveRoles),
    [activeSequence, effectiveRoles]
  );

  const liveBehavior = useMemo(
    () => evaluateHorsieLiveBehavior(currentRole, currentSettings, activeSequence),
    [currentRole, currentSettings, activeSequence]
  );

  // Spy watch dual-viewmodel companion preview (idle only, saved group settings, not for Disguise Kit)
  const isSpyWatchActive =
    selectedClassId === 'spy' && SPY_WATCH_GROUP_TAGS.has(selectedGroupTag);

  const spyClassDef = useMemo(
    () => catalog.find((c) => c.id === 'spy'),
    [catalog]
  );

  const spyCompanionGroups = useMemo(
    () =>
      (spyClassDef?.groups ?? []).filter((g) => SPY_COMPANION_SLOTS.has(g.slot)),
    [spyClassDef]
  );

  const spyCompanionOptions = useMemo<CompanionOption[]>(() => {
    return spyCompanionGroups.map((grp) => {
      const savedPath = previewModelsByGroup[`spy::${grp.tag}`] ?? null;
      const effectivePath = savedPath ?? grp.weaponMdl ?? null;
      const isCustom = Boolean(savedPath && !modelsMatch(savedPath, grp.weaponMdl));
      const variant = effectivePath
        ? grp.variants.find((v) => modelsMatch(v.weaponMdl, effectivePath))
        : undefined;
      return {
        groupTag: grp.tag,
        label: getGroupLabel('spy', grp.tag, grp.label),
        sublabel:
          isCustom && effectivePath
            ? getLocalizedWeaponName(effectivePath, variant?.label)
            : undefined,
      };
    });
  }, [spyCompanionGroups, previewModelsByGroup, getGroupLabel, getLocalizedWeaponName]);

  const activeCompanionDef = useMemo(() => {
    if (!isSpyWatchActive || !spyWatchCompanionGroup) return undefined;
    return spyCompanionGroups.find((g) => g.tag === spyWatchCompanionGroup);
  }, [isSpyWatchActive, spyWatchCompanionGroup, spyCompanionGroups]);

  const activeCompanionWeaponPath = useMemo(() => {
    if (!activeCompanionDef) return null;
    return (
      previewModelsByGroup[`spy::${activeCompanionDef.tag}`] ??
      activeCompanionDef.weaponMdl ??
      null
    );
  }, [activeCompanionDef, previewModelsByGroup]);

  const activeCompanionIdleSeq = useMemo(() => {
    if (!activeCompanionDef) return null;
    const variant = activeCompanionWeaponPath
      ? activeCompanionDef.variants.find((v) =>
          modelsMatch(v.weaponMdl, activeCompanionWeaponPath)
        )
      : undefined;
    return (
      mergeGroupRoles(activeCompanionDef.roles, variant?.rolesOverride)?.idle ??
      activeCompanionDef.roles.idle
    );
  }, [activeCompanionDef, activeCompanionWeaponPath]);

  const activeCompanionSettings: GroupSettings | null = useMemo(() => {
    if (!activeCompanionDef) return null;
    return (
      settingsByClass.spy?.[activeCompanionDef.tag] ??
      createDefaultGroupSettings(activeCompanionDef.extraKeys)
    );
  }, [activeCompanionDef, settingsByClass]);

  const activeCompanionRemoveArmSide = useMemo(
    () =>
      activeCompanionSettings
        ? getArmRemovalSide('spy', activeCompanionSettings)
        : 'none',
    [activeCompanionSettings]
  );

  const activeCompanionLiveBehavior = useMemo(
    () =>
      activeCompanionSettings && activeCompanionIdleSeq
        ? evaluateHorsieLiveBehavior(
            'idle',
            activeCompanionSettings,
            activeCompanionIdleSeq
          )
        : null,
    [activeCompanionSettings, activeCompanionIdleSeq]
  );

  useEffect(() => {
    if (
      !installInfo ||
      !spyClassDef ||
      !activeCompanionDef ||
      !activeCompanionIdleSeq
    ) {
      companionReqIdRef.current++;
      setLoadedCompanion(null);
      setLoadingCompanionRig(false);
      return;
    }

    const myId = ++companionReqIdRef.current;
    const epoch = mountEpochRef.current;
    const targetGroupTag = activeCompanionDef.tag;
    const armsMdl = spyClassDef.armsMdl;
    const weaponMdl = activeCompanionWeaponPath;
    const teamSkin = camera.teamSkin;
    const rigKey = `${armsMdl}|${weaponMdl ?? ''}|${teamSkin}`;
    const cache = companionRigCacheRef.current;
    const cachedRig = cache.get(rigKey);

    setLoadingCompanionRig(true);
    let rigPromise: Promise<ViewmodelRigPayload>;
    if (cachedRig) {
      // Promote entry to most-recently-used position
      cache.delete(rigKey);
      cache.set(rigKey, cachedRig);
      rigPromise = Promise.resolve(cachedRig);
    } else {
      rigPromise = loadViewmodelRig({
        classId: 'spy',
        armsMdl,
        weaponMdl,
        teamSkin,
      }).then((loaded) => {
        if (epoch === mountEpochRef.current) {
          if (cache.has(rigKey)) {
            cache.delete(rigKey);
          } else if (cache.size >= MAX_COMPANION_RIG_CACHE) {
            const oldest = cache.keys().next().value;
            if (oldest) cache.delete(oldest);
          }
          cache.set(rigKey, loaded);
        }
        return loaded;
      });
    }

    Promise.all([
      rigPromise,
      fetchKeyframesCached(armsMdl, weaponMdl, activeCompanionIdleSeq),
    ])
      .then(([loadedRig, loadedIdle]) => {
        if (myId !== companionReqIdRef.current) return;
        setLoadedCompanion({
          groupTag: targetGroupTag,
          rig: loadedRig,
          keyframes: loadedIdle,
        });
      })
      .catch(() => {
        if (myId !== companionReqIdRef.current) return;
        setLoadedCompanion(null);
      })
      .finally(() => {
        if (myId === companionReqIdRef.current) setLoadingCompanionRig(false);
      });
  }, [
    installInfo,
    spyClassDef,
    activeCompanionDef,
    activeCompanionWeaponPath,
    activeCompanionIdleSeq,
    camera.teamSkin,
    fetchKeyframesCached,
  ]);

  const activeLoadedCompanion =
    isSpyWatchActive &&
    loadedCompanion &&
    loadedCompanion.groupTag === activeCompanionDef?.tag
      ? loadedCompanion
      : null;

  const anyModalOpen =
    Boolean(modalMode) ||
    buildModalOpen ||
    presetsModalOpen ||
    settingsModalOpen ||
    shortcutsModalOpen ||
    Boolean(pendingPresetSwitch);

  useEffect(() => {
    if (anyModalOpen) {
      setCompareStock(false);
    }
  }, [anyModalOpen]);

  // Keyboard shortcuts (W/E/G/F/H/C-hold/Space/Ctrl+Z/?)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (isEditableTarget(e.target)) {
        return;
      }
      if (
        (e.ctrlKey || e.metaKey) &&
        !e.altKey &&
        !e.shiftKey &&
        (e.code === 'KeyZ' || e.key.toLowerCase() === 'z')
      ) {
        e.preventDefault();
        handleUndo();
        return;
      }
      if (e.key === '?' || (e.shiftKey && e.key === '/')) {
        e.preventDefault();
        setShortcutsModalOpen((v) => !v);
        return;
      }
      if (anyModalOpen) return;

      const k = e.key.toLowerCase();
      if ((k === 'c' || e.code === 'KeyC') && !e.ctrlKey && !e.metaKey && !e.altKey) {
        if (!e.repeat) {
          setCompareStock(true);
        }
        return;
      }
      if (k === 'w') setCamera((c) => ({ ...c, gizmoMode: 'translate' }));
      else if (k === 'e') setCamera((c) => ({ ...c, gizmoMode: 'rotate' }));
      else if (k === 'g') setCamera((c) => ({ ...c, showGhost: !c.showGhost }));
      else if (k === 'f') setCamera((c) => ({ ...c, flipViewmodels: !c.flipViewmodels }));
      else if (k === 'h') setCamera((c) => ({ ...c, showHud: !c.showHud }));
      else if (e.key === ' ') {
        e.preventDefault();
        setPlaying((p) => !p);
      }
    };
    const onKeyUp = (e: KeyboardEvent) => {
      if (e.key.toLowerCase() === 'c' || e.code === 'KeyC') {
        setCompareStock(false);
      }
    };
    const onWindowBlur = () => {
      setCompareStock(false);
    };
    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('keyup', onKeyUp);
    window.addEventListener('blur', onWindowBlur);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('keyup', onKeyUp);
      window.removeEventListener('blur', onWindowBlur);
    };
  }, [handleUndo, anyModalOpen]);

  const handleOpenExport = async () => {
    if (!activeClass) return;
    const content = await exportHorsieFile(
      activeClass.id,
      settingsByClass[activeClass.id] ?? {},
      templatesByClass[activeClass.id] ?? null
    );
    setExportText(content);
    setModalMode('export');
  };

  const handleImportText = async (content: string) => {
    if (!activeClass) return;
    const parsed = await parseHorsieFile(content);
    const count = Object.keys(parsed).length;
    setSettingsByClass((prev) => ({
      ...prev,
      [activeClass.id]: {
        ...(prev[activeClass.id] ?? {}),
        ...parsed,
      },
    }));
    setTemplatesByClass((prev) => ({
      ...prev,
      [activeClass.id]: content,
    }));
    setVpkDirty(true);
    showToast(
      fmt(t.toasts.importedGroups, {
        count,
        className: activeClassLabel,
      })
    );
  };

  const handlePickFolder = async () => {
    const folder = await pickTf2Folder(t.dialogs.pickTf2);
    if (folder) {
      await handleMountRoot(folder, includeCustom);
      showToast(t.toasts.mountedTf2);
    }
  };

  const handleToggleCustomVpks = async () => {
    const next = !includeCustom;
    setIncludeCustom(next);
    if (installInfo) {
      await handleMountRoot(installInfo.tf2Root, next);
      showToast(next ? t.toasts.customOverlayOn : t.toasts.customOverlayOff);
    }
  };

  return (
    <ClassEmblemProvider emblems={classEmblems}>
    <div
      className={`h-screen w-screen flex flex-col bg-surface-void text-fg-primary overflow-hidden ${
        isTauriRuntime() && !windowChrome.isMaximized ? 'border border-line-default' : ''
      }`}
    >
      <StudioHeader
        installInfo={installInfo}
        sidebarOpen={sidebarOpen}
        inspectorOpen={inspectorOpen}
        canBuild={Boolean(installInfo && catalog.length > 0)}
        canOpenPresets={Boolean(activeClass)}
        vpkDirty={vpkDirty}
        hasUndo={historyStack.length > 0}
        undoCount={historyStack.length}
        userPresets={userPresets}
        activePreset={activePreset}
        activePresetDirty={activePresetDirty}
        onToggleSidebar={() => setSidebarOpen((v) => !v)}
        onToggleInspector={() => setInspectorOpen((v) => !v)}
        onLocateTf2={() => void handlePickFolder()}
        onUndo={handleUndo}
        onSelectPreset={(p) => handleRequestApplyPreset(p, 'auto')}
        onUpdateActivePreset={handleUpdateActivePreset}
        onCreatePreset={handleCreateQuickPreset}
        onRenamePreset={handleRenameUserPreset}
        onDeletePreset={handleDeleteUserPreset}
        onCopyPresetCode={handleCopyPresetCode}
        onResetAllToStock={handleResetAllToStock}
        onOpenPresets={() => setPresetsModalOpen(true)}
        onOpenBuild={() => setBuildModalOpen(true)}
        onOpenSettings={() => setSettingsModalOpen(true)}
        onOpenShortcuts={() => setShortcutsModalOpen(true)}
        windowMaximized={windowChrome.isMaximized}
        windowFocused={windowChrome.isFocused}
      />

      {/* Main 3-Pane Workspace */}
      {!installInfo && !mounting ? (
        <BootScreen
          error={outsideTauri ? t.app.bootOutsideTauri : bootError}
          onSelectFolder={() => void handlePickFolder()}
        />
      ) : (
        <main className="relative isolate flex-1 flex min-h-0 overflow-hidden bg-surface-void">
          <div
            style={{ width: sidebarPresence.mounted ? sidebarWidth : 0 }}
            aria-hidden={!sidebarOpen || undefined}
            inert={!sidebarOpen}
            className={
              sidebarPresence.closing
                ? 'absolute inset-y-0 left-0 z-30 overflow-hidden flex flex-col items-end min-h-0 pointer-events-none'
                : 'shrink-0 overflow-hidden flex flex-col items-end min-h-0'
            }
          >
            <div
              style={{ width: sidebarWidth }}
              className={`flex-1 flex flex-col min-h-0 transition-opacity duration-[140ms] ease-[var(--ease-studio)] ${
                sidebarOpen ? 'opacity-100' : 'opacity-0 pointer-events-none'
              }`}
            >
              <ClassWeaponSidebar
                catalog={catalog}
                vpkWeapons={vpkWeapons}
                selectedClassId={selectedClassId}
                selectedGroupTag={selectedGroupTag}
                settingsByClass={settingsByClass}
                onSelectClass={handleSelectClass}
                onSelectGroup={handleSelectGroup}
                onJumpToWeapon={handleJumpToWeapon}
              />
            </div>
          </div>
          <div
            style={sidebarPresence.closing ? { left: sidebarWidth } : undefined}
            aria-hidden={!sidebarOpen || undefined}
            inert={!sidebarOpen}
            className={`${
              sidebarPresence.closing
                ? 'absolute inset-y-0 z-30 w-0 pointer-events-none'
                : 'relative shrink-0 w-0 z-20'
            } transition-opacity duration-[140ms] ease-[var(--ease-studio)] ${
              sidebarOpen ? 'opacity-100' : 'opacity-0 pointer-events-none'
            }`}
          >
            <div className="absolute inset-y-0 left-0 -translate-x-1/2 flex">
              <ResizeHandle
                side="left"
                width={sidebarWidth}
                minWidth={220}
                maxWidth={400}
                onResize={setSidebarWidth}
                ariaLabel={t.app.resizeSidebar}
              />
            </div>
          </div>

          <section className="relative flex-1 flex flex-col min-w-0 overflow-hidden">
            <ViewportTopBar
              camera={camera}
              hudSources={hudSources}
              hudLoading={loadingHud}
              detectedGraphics={detectedGraphics}
              graphicsLoading={loadingGraphics}
              graphicsError={graphicsError}
              mapEnvLoading={loadingMapEnv}
              mapEnvError={mapEnvError}
              compareStock={compareStock}
              canResetTransform={canResetTransform}
              onRefreshGraphics={() => void refreshDetectedGraphics()}
              onToggleCompareStock={() => setCompareStock((v) => !v)}
              onResetTransform={handleResetTransform}
              onChange={(patch) => {
                if (
                  patch.viewmodelFov !== undefined ||
                  patch.fovDesired !== undefined ||
                  patch.minViewmodels !== undefined ||
                  patch.flipViewmodels !== undefined
                ) {
                  hasSavedCameraRef.current = true;
                  setHasSavedCamera(true);
                }
                const nextCamera = { ...cameraRef.current, ...patch };
                cameraRef.current = nextCamera;
                setCamera(nextCamera);
              }}
            />

            {showDetectedCameraBanner && detectedGraphics && (
              <DetectedCameraBanner
                detected={detectedGraphics}
                onApply={handleApplyDetectedBanner}
                onDismiss={handleDismissDetectedBanner}
              />
            )}

            <ViewmodelViewport
              rig={rig}
              keyframes={keyframes}
              idleKeyframes={idleKeyframes}
              loading={loadingRig || mounting}
              error={meshError}
              classId={activeClass?.id ?? 'scout'}
              classNameLabel={activeClassLabel || 'Class'}
              weaponLabel={viewportWeaponLabel}
              hudData={hudData}
              groupSettings={currentSettings}
              cameraSettings={camera}
              mapEnv={mapEnv}
              graphicsProfile={graphicsProfile}
              liveBehavior={liveBehavior}
              removeArmSide={removeArmSide}
              playing={playing}
              scrubFrame={scrubFrame}
              compareStock={compareStock}
              companionRig={activeLoadedCompanion?.rig ?? null}
              companionKeyframes={activeLoadedCompanion?.keyframes ?? null}
              companionSettings={
                activeLoadedCompanion ? activeCompanionSettings : null
              }
              companionLiveBehavior={
                activeLoadedCompanion ? activeCompanionLiveBehavior : null
              }
              companionRemoveArmSide={
                activeLoadedCompanion ? activeCompanionRemoveArmSide : 'none'
              }
              modelPicker={
                <ModelPicker
                  catalog={catalog}
                  activeClassId={selectedClassId}
                  activeGroupDef={activeGroupDef}
                  activePreviewWeaponPath={activePreviewWeaponPath}
                  previewWeaponOptions={previewWeaponOptions}
                  vpkWeapons={vpkWeapons}
                  isCustomPreviewActive={isCustomPreviewActive}
                  weaponLabel={viewportWeaponLabel}
                  onSelectPreviewWeapon={handleSelectPreviewWeapon}
                  onJumpToWeapon={handleJumpToWeapon}
                />
              }
              companionPicker={
                isSpyWatchActive && spyCompanionOptions.length > 0 ? (
                  <CompanionPicker
                    options={spyCompanionOptions}
                    value={activeCompanionDef?.tag ?? null}
                    loading={loadingCompanionRig}
                    onChange={setSpyWatchCompanionGroup}
                  />
                ) : undefined
              }
              onFrameTick={setDisplayFrame}
              onRetry={() => setRigRetryNonce((n) => n + 1)}
              onGizmoDragStart={handleGizmoDragStart}
              onGizmoDragEnd={handleGizmoDragEnd}
              onTransformChange={(patch) => {
                const cur =
                  settingsByClassRef.current[selectedClassId]?.[selectedGroupTag] ??
                  createDefaultGroupSettings(activeGroupDef?.extraKeys ?? []);
                updateCurrentGroupSettings({ ...cur, ...patch });
              }}
            />

            <AnimationBottomBar
              sequences={rig?.sequences ?? []}
              roles={effectiveRoles}
              groupSettings={currentSettings}
              activeSequence={activeSequence}
              frame={displayFrame}
              numFrames={keyframes?.numFrames ?? 1}
              fps={keyframes?.fps ?? 30}
              playing={playing}
              playbackSpeed={camera.playbackSpeed}
              onSelectSequence={(seq, autoPlay) => {
                setActiveSequence(seq);
                setDisplayFrame(0);
                setScrubFrame(0);
                if (autoPlay) setPlaying(true);
              }}
              onFrameChange={(f) => {
                setPlaying(false);
                setDisplayFrame(f);
                setScrubFrame(f);
              }}
              onTogglePlay={() => {
                setScrubFrame(null);
                setPlaying((p) => !p);
              }}
              onSpeedChange={(playbackSpeed) =>
                setCamera((c) => ({ ...c, playbackSpeed }))
              }
            />

            {/* Toast Notification (centered over viewport above AnimationBottomBar) */}
            <Toast
              open={Boolean(toast)}
              message={toast?.msg ?? ''}
              canUndo={Boolean(toast?.canUndo && historyStack.length > 0)}
              onUndo={handleUndo}
            />
          </section>

          <div
            style={inspectorPresence.closing ? { right: inspectorWidth } : undefined}
            aria-hidden={!inspectorOpen || undefined}
            inert={!inspectorOpen}
            className={`${
              inspectorPresence.closing
                ? 'absolute inset-y-0 z-30 w-0 pointer-events-none'
                : 'relative shrink-0 w-0 z-20'
            } transition-opacity duration-[140ms] ease-[var(--ease-studio)] ${
              inspectorOpen ? 'opacity-100' : 'opacity-0 pointer-events-none'
            }`}
          >
            <div className="absolute inset-y-0 left-0 -translate-x-1/2 flex">
              <ResizeHandle
                side="right"
                width={inspectorWidth}
                minWidth={280}
                maxWidth={460}
                onResize={setInspectorWidth}
                ariaLabel={t.app.resizeInspector}
              />
            </div>
          </div>
          <div
            style={{ width: inspectorPresence.mounted ? inspectorWidth : 0 }}
            aria-hidden={!inspectorOpen || undefined}
            inert={!inspectorOpen}
            className={
              inspectorPresence.closing
                ? 'absolute inset-y-0 right-0 z-30 overflow-hidden flex flex-col items-start min-h-0 pointer-events-none'
                : 'shrink-0 overflow-hidden flex flex-col items-start min-h-0'
            }
          >
            <div
              style={{ width: inspectorWidth }}
              className={`flex-1 flex flex-col min-h-0 transition-opacity duration-[140ms] ease-[var(--ease-studio)] ${
                inspectorOpen ? 'opacity-100' : 'opacity-0 pointer-events-none'
              }`}
            >
              <InspectorPanel
                classId={activeClass?.id ?? 'scout'}
                groupDef={activeGroupDef}
                activeClassName={activeClassLabel}
                settings={currentSettings}
                rig={rig}
                onChange={updateCurrentGroupSettings}
                onResetGroup={handleResetGroup}
                onResetPosition={handleResetPosition}
                onResetRotation={handleResetRotation}
                onApplyToClass={() => handleBatchApplyCurrent('class')}
                onApplyToAllClasses={() => handleBatchApplyCurrent('all')}
              />
            </div>
          </div>
        </main>
      )}

      {/* Settings Modal (Language RU/EN, Simple/Pro, Camera, TF2, Tools) */}
      {settingsPresence.mounted && (
        <SettingsModal
          open={settingsModalOpen}
          camera={camera}
          installInfo={installInfo}
          includeCustom={includeCustom}
          detectedGraphics={detectedGraphics}
          activeClassId={activeClass?.id ?? null}
          activeClassLabel={activeClassLabel}
          onCameraChange={(patch) => {
            hasSavedCameraRef.current = true;
            setHasSavedCamera(true);
            const nextCamera = { ...cameraRef.current, ...patch };
            cameraRef.current = nextCamera;
            setCamera(nextCamera);
          }}
          onApplyDetectedVm={(patch, toastMsg) => {
            hasSavedCameraRef.current = true;
            setHasSavedCamera(true);
            const nextCamera = { ...cameraRef.current, ...patch };
            cameraRef.current = nextCamera;
            setCamera(nextCamera);
            showToast(toastMsg);
          }}
          onResetCamera={() => {
            hasSavedCameraRef.current = true;
            setHasSavedCamera(true);
            cameraRef.current = DEFAULT_CAMERA;
            setCamera(DEFAULT_CAMERA);
          }}
          onPickFolder={handlePickFolder}
          onToggleCustom={handleToggleCustomVpks}
          onOpenImport={() => setModalMode('import')}
          onOpenExport={() => void handleOpenExport()}
          onOpenPresets={() => setPresetsModalOpen(true)}
          onOpenShortcuts={() => setShortcutsModalOpen(true)}
          onExportCompatReport={async () => {
            try {
              const report = await exportCompatibilityReport(outputVpkNameRef.current);
              const saved = await saveCompatibilityReportDialog(
                report,
                t.settings.exportCompatReport
              );
              if (saved) showToast(t.settings.compatReportSaved);
            } catch (err) {
              showToast(fmt(t.settings.compatReportError, { error: String(err) }));
            }
          }}
          onClose={() => setSettingsModalOpen(false)}
        />
      )}

      {/* Keyboard Shortcuts Modal */}
      {shortcutsPresence.mounted && (
        <ShortcutsModal
          open={shortcutsModalOpen}
          onClose={() => setShortcutsModalOpen(false)}
        />
      )}

      {/* Import / Export Modal */}
      {importExportPresence.value && activeClass && (
        <ImportExportModal
          key={`${importExportPresence.value}:${activeClass.id}`}
          open={importExportPresence.open}
          mode={importExportPresence.value}
          classNameLabel={activeClassLabel}
          filename={activeClass.settingsFilename}
          initialContent={importExportPresence.value === 'export' ? exportText : ''}
          onClose={() => setModalMode(null)}
          onSaveToFile={async (content) => {
            const saved = await saveHorsieSettingsDialog(
              activeClass.settingsFilename,
              content,
              t.dialogs.saveHorsie
            );
            if (saved) {
              showToast(fmt(t.toasts.savedFile, { filename: activeClass.settingsFilename }));
            }
          }}
          onImportContent={handleImportText}
          onLoadFromFile={async () => {
            const loaded = await openHorsieSettingsDialog(t.dialogs.openHorsie);
            if (!loaded) return false;
            await handleImportText(loaded.content);
            return true;
          }}
        />
      )}

      {/* Build VPK Modal */}
      {buildPresence.mounted && (
        <BuildVpkModal
          open={buildModalOpen}
          catalog={catalog}
          settingsByClass={settingsByClass}
          options={buildOptions}
          onOptionsChange={setBuildOptions}
          onClose={() => setBuildModalOpen(false)}
          onBuildSuccess={() => setVpkDirty(false)}
          onReloadViewport={async () => {
            if (!installInfo) return;
            await handleMountRoot(installInfo.tf2Root, true);
            setIncludeCustom(true);
            showToast(t.toasts.reloadedVpks);
          }}
          onToast={showToast}
        />
      )}

      {/* Presets Modal */}
      {presetsPresence.mounted && (
        <PresetsModal
          open={presetsModalOpen}
          activeClass={activeClass}
          activeGroupLabel={activeWeaponLabel}
          activeGroupTag={selectedGroupTag}
          currentSettings={currentSettings}
          settingsByClass={settingsByClass}
          camera={camera}
          userPresets={userPresets}
          activePresetId={activePresetId}
          activePresetDirty={activePresetDirty}
          canUndo={historyStack.length > 0}
          onApplyPreset={handleRequestApplyPreset}
          onUndo={handleUndo}
          onSaveUserPreset={handleSaveUserPreset}
          onDeleteUserPreset={handleDeleteUserPreset}
          onResetAllToStock={handleResetAllToStock}
          onClose={() => {
            if (!pendingPresetSwitch) setPresetsModalOpen(false);
          }}
          onToast={showToast}
        />
      )}

      {/* Unsaved preset switch confirmation */}
      {pendingSwitchPresence.value && (
        <ModalShell
          open={pendingSwitchPresence.open}
          onClose={() => setPendingPresetSwitch(null)}
          title={
            pendingSwitchPresence.value.reason === 'dirty-switch'
              ? t.presets.unsavedSwitchTitle
              : pendingSwitchPresence.value.reason === 'dirty-revert'
                ? t.presets.unsavedRevertTitle
                : t.presets.confirmFullTitle
          }
          icon={<AlertTriangle className="w-4 h-4 text-accent-ink" strokeWidth={1.6} />}
          maxWidth="max-w-md"
          closeAriaLabel={t.presets.cancel}
          footer={
            <div className="w-full flex flex-wrap items-center justify-end gap-2">
              <Button
                variant="ghost"
                size="sm"
                onClick={() => setPendingPresetSwitch(null)}
              >
                {t.presets.cancel}
              </Button>
              {pendingSwitchPresence.value.reason === 'dirty-switch' ? (
                <>
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={handleConfirmDiscardAndSwitch}
                  >
                    {t.presets.discardAndSwitch}
                  </Button>
                  <Button
                    variant="primary"
                    size="sm"
                    onClick={handleConfirmSaveAndSwitch}
                  >
                    <Save className="w-3.5 h-3.5" strokeWidth={1.6} />
                    {t.presets.saveAndSwitch}
                  </Button>
                </>
              ) : (
                <Button
                  variant={
                    pendingSwitchPresence.value.reason === 'dirty-revert'
                      ? 'danger'
                      : 'primary'
                  }
                  size="sm"
                  onClick={handleConfirmDiscardAndSwitch}
                >
                  {pendingSwitchPresence.value.reason === 'dirty-revert'
                    ? t.presets.discardChanges
                    : t.presets.confirmApply}
                </Button>
              )}
            </div>
          }
        >
          <p className="text-xs text-fg-secondary leading-relaxed">
            {pendingSwitchPresence.value.reason === 'dirty-switch'
              ? fmt(t.presets.unsavedSwitchDesc, {
                  current: activePreset?.name ?? '',
                  next: pendingSwitchPresence.value.preset.name,
                })
              : pendingSwitchPresence.value.reason === 'dirty-revert'
                ? fmt(t.presets.unsavedRevertDesc, {
                    current: activePreset?.name ?? '',
                  })
                : t.presets.confirmFullDesc}
          </p>
        </ModalShell>
      )}
    </div>
    </ClassEmblemProvider>
  );
}
export default App;
