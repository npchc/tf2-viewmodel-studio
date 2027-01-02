import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import {
  AlertTriangle,
  ArrowDown,
  ArrowUp,
  CheckCircle2,
  ChevronDown,
  Copy,
  FolderOpen,
  Hammer,
  Loader2,
  Plus,
  RefreshCw,
  ShieldAlert,
  Square,
  Trash2,
  Wrench,
  X,
} from 'lucide-react';
import {
  cancelVpkBuild,
  clearDecompileCache,
  getVpkBuildStatus,
  inspectAnimVpk,
  inspectCompilerEnv,
  onBuildDone,
  onBuildError,
  onBuildLog,
  onBuildProgress,
  pickCrowbarExe,
  pickOutputDir,
  pickVpkFiles,
  removeAutoexecPreload,
  revealInExplorer,
  startVpkBuild,
  updateAutoexecPreload,
} from '../api';
import { useI18n } from '../i18n';
import type {
  AnimVpkInfo,
  BuildLogEvent,
  BuildOptions,
  BuildProgressEvent,
  BuildResult,
  ClassBuildSource,
  ClassCatalog,
  CompilerEnvInfo,
  GroupSettings,
  LegacyStudioOutput,
} from '../types';
import { DEFAULT_OUTPUT_VPK_NAME, isGroupModified } from '../types';
import {
  buildAutoVpkName,
  computeBuildPlan,
  computeWinningVpkName,
} from '../buildPlan';
import {
  Badge,
  Button,
  Collapsible,
  LogViewer,
  ModalShell,
  SegmentedControl,
  Switch,
  Tf2ClassIcon,
} from './ui';

interface BuildVpkModalProps {
  open?: boolean;
  catalog: ClassCatalog[];
  settingsByClass: Record<string, Record<string, GroupSettings>>;
  options: BuildOptions;
  onOptionsChange: (next: BuildOptions) => void;
  onClose: () => void;
  onReloadViewport: () => Promise<void>;
  onBuildSuccess?: () => void;
  onToast: (msg: string) => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function BuildVpkModal({
  open = true,
  catalog,
  settingsByClass,
  options,
  onOptionsChange,
  onClose,
  onReloadViewport,
  onBuildSuccess,
  onToast,
}: BuildVpkModalProps) {
  const { t, uiMode, fmt, getClassName } = useI18n();
  const [tab, setTab] = useState<'quick' | 'advanced'>(
    uiMode === 'pro' ? 'advanced' : 'quick'
  );

  const modifiedClassIds = useMemo(() => {
    const out = new Set<string>();
    for (const cls of catalog) {
      const grpMap = settingsByClass[cls.id];
      if (!grpMap) continue;
      if (Object.values(grpMap).some((g) => isGroupModified(g))) {
        out.add(cls.id);
      }
    }
    return out;
  }, [catalog, settingsByClass]);

  const [selectedClasses, setSelectedClasses] = useState<string[]>(() =>
    modifiedClassIds.size > 0
      ? Array.from(modifiedClassIds)
      : catalog.map((c) => c.id)
  );

  const [envInfo, setEnvInfo] = useState<CompilerEnvInfo | null>(null);
  const [envError, setEnvError] = useState<string | null>(null);
  const [vpkMeta, setVpkMeta] = useState<Record<string, AnimVpkInfo>>({});
  const [building, setBuilding] = useState(false);
  const [progress, setProgress] = useState<BuildProgressEvent | null>(null);
  const [logs, setLogs] = useState<BuildLogEvent[]>([]);
  const [showLogs, setShowLogs] = useState(false);
  const [showSecondaryWarnings, setShowSecondaryWarnings] = useState(false);
  const [buildResult, setBuildResult] = useState<BuildResult | null>(null);
  const [buildError, setBuildError] = useState<string | null>(null);
  const [valveRcOverrideAllowed, setValveRcOverrideAllowed] = useState(false);
  const [replacePrevious, setReplacePrevious] = useState<boolean>(
    Boolean(options.autoNameFromLayers)
  );
  const [autoexecBusy, setAutoexecBusy] = useState(false);
  const [cacheBusy, setCacheBusy] = useState(false);
  const envReqIdRef = useRef(0);
  const envLoadedOnceRef = useRef(false);
  const requestedMetaRef = useRef<Set<string>>(new Set());
  const refreshEnvRef = useRef<() => Promise<void>>(async () => {});
  const onBuildSuccessRef = useRef(onBuildSuccess);
  onBuildSuccessRef.current = onBuildSuccess;
  const listenersReadyRef = useRef<Promise<void>>(Promise.resolve());
  const buildingRef = useRef(false);
  buildingRef.current = building;
  const activeRunIdRef = useRef<number | null>(null);
  const settledRunIdRef = useRef<number | null>(null);

  const refreshEnv = useCallback(async () => {
    const reqId = ++envReqIdRef.current;
    try {
      setEnvError(null);
      const info = await inspectCompilerEnv({
        outputVpkName: options.outputVpkName || null,
        outputDir: options.outputDir,
        crowbarOverride: options.crowbarPathOverride,
        useX86Tools: options.useX86Tools,
      });
      if (reqId !== envReqIdRef.current) return;
      setEnvInfo(info);
    } catch (err) {
      if (reqId !== envReqIdRef.current) return;
      setEnvError(String(err));
    }
  }, [
    options.outputVpkName,
    options.outputDir,
    options.crowbarPathOverride,
    options.useX86Tools,
  ]);
  refreshEnvRef.current = refreshEnv;

  useEffect(() => {
    if (!envLoadedOnceRef.current) {
      envLoadedOnceRef.current = true;
      void refreshEnv();
      return;
    }
    const timer = window.setTimeout(() => {
      void refreshEnv();
    }, 250);
    return () => window.clearTimeout(timer);
  }, [refreshEnv]);

  const valveConflictKey = envInfo?.valveRcConflicts.join('|') ?? '';
  useEffect(() => {
    setValveRcOverrideAllowed(false);
  }, [valveConflictKey]);

  useEffect(() => {
    const paths = [
      ...(options.fixedVmVpk ? [options.fixedVmVpk] : []),
      ...options.customAnimVpks.map((p) => p.path),
    ];
    for (const p of paths) {
      if (vpkMeta[p] || requestedMetaRef.current.has(p)) continue;
      requestedMetaRef.current.add(p);
      inspectAnimVpk(p)
        .then((info) => setVpkMeta((prev) => ({ ...prev, [p]: info })))
        .catch(() => {
          requestedMetaRef.current.delete(p);
        });
    }
  }, [options.fixedVmVpk, options.customAnimVpks, vpkMeta]);

  const settleBuildSuccess = useCallback((res: BuildResult, runId: number | null) => {
    if (!buildingRef.current) return;
    if (runId !== null && activeRunIdRef.current !== null && runId !== activeRunIdRef.current) {
      return;
    }
    if (settledRunIdRef.current !== null && (runId === null || settledRunIdRef.current === runId)) {
      return;
    }
    settledRunIdRef.current = runId ?? activeRunIdRef.current ?? -1;
    buildingRef.current = false;
    setBuilding(false);
    setBuildResult(res);
    setBuildError(null);
    onBuildSuccessRef.current?.();
    void refreshEnvRef.current();
  }, []);

  const settleBuildError = useCallback((err: string, runId: number | null) => {
    if (!buildingRef.current) return;
    if (runId !== null && activeRunIdRef.current !== null && runId !== activeRunIdRef.current) {
      return;
    }
    if (settledRunIdRef.current !== null && (runId === null || settledRunIdRef.current === runId)) {
      return;
    }
    settledRunIdRef.current = runId ?? activeRunIdRef.current ?? -1;
    buildingRef.current = false;
    setBuilding(false);
    setBuildError(err);
    setShowLogs(true);
  }, []);

  useEffect(() => {
    let active = true;
    let unlisteners: Array<() => void> = [];
    const ready = Promise.all([
      onBuildProgress((ev) => {
        if (!active) return;
        setProgress((prev) => {
          if (!prev || !buildingRef.current) return ev;
          if (ev.percent < prev.percent && ev.stage === prev.stage) return prev;
          return ev;
        });
      }),
      onBuildLog((ev) => {
        if (!active) return;
        setLogs((prev) => [...prev.slice(-400), ev]);
      }),
      onBuildDone((res) => {
        if (!active) return;
        settleBuildSuccess(res, null);
      }),
      onBuildError((err) => {
        if (!active) return;
        settleBuildError(err, null);
      }),
    ]).then((fns) => {
      if (!active) {
        for (const fn of fns) fn();
        return;
      }
      unlisteners = fns;
    });
    listenersReadyRef.current = ready.then(() => undefined);
    return () => {
      active = false;
      for (const fn of unlisteners) fn();
    };
  }, [settleBuildSuccess, settleBuildError]);

  useEffect(() => {
    if (!building) return;
    let cancelled = false;
    const syncStatus = async () => {
      if (cancelled || !buildingRef.current) return;
      try {
        const snap = await getVpkBuildStatus();
        if (cancelled || !buildingRef.current || snap.runId === 0) return;
        if (activeRunIdRef.current === null || snap.runId !== activeRunIdRef.current) {
          return;
        }
        if (snap.lastProgress) {
          const lp = snap.lastProgress;
          setProgress((prev) => {
            if (!prev || lp.percent > prev.percent || lp.stage !== prev.stage) {
              return lp;
            }
            return prev;
          });
        }
        if (!snap.isBuilding) {
          if (snap.lastResult) {
            settleBuildSuccess(snap.lastResult, snap.runId);
          } else if (snap.lastError) {
            settleBuildError(snap.lastError, snap.runId);
          }
        }
      } catch {
        // Ignore transient status check errors; next poll/event will retry.
      }
    };
    const timer = window.setInterval(() => {
      void syncStatus();
    }, 750);
    const onFocusOrVisible = () => {
      if (document.visibilityState === 'visible') {
        void syncStatus();
      }
    };
    window.addEventListener('focus', onFocusOrVisible);
    document.addEventListener('visibilitychange', onFocusOrVisible);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
      window.removeEventListener('focus', onFocusOrVisible);
      document.removeEventListener('visibilitychange', onFocusOrVisible);
    };
  }, [building, settleBuildSuccess, settleBuildError]);

  const toggleClass = (id: string) => {
    setSelectedClasses((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]
    );
  };

  const hasValveConflict = (envInfo?.valveRcConflicts.length ?? 0) > 0;
  const effectivePatchValveRc =
    options.patchValveRc && (!hasValveConflict || valveRcOverrideAllowed);
  const autoexecTarget =
    envInfo?.recommendedAutoexecPath ??
    (envInfo?.mastercomfigDetected
      ? 'tf/cfg/overrides/autoexec.cfg'
      : 'tf/cfg/autoexec.cfg');
  const autoexecShortFile = autoexecTarget
    .replace(/\\/g, '/')
    .replace(/^.*\/tf\/cfg\//i, '')
    .replace(/^tf\/cfg\//i, '');
  const autoexecBlockInstalled = Boolean(envInfo?.autoexecBlockInstalled);
  const autoexecHasPreloadExec = Boolean(envInfo?.autoexecHasPreloadExec);
  const showPreloadWithoutLauncher =
    options.enablePreload &&
    !hasValveConflict &&
    !options.patchValveRc &&
    !autoexecHasPreloadExec;
  const autoexecTweakNames = [
    ...(options.disableTracers ? ['r_drawtracers_firstperson 0'] : []),
    ...(options.hideErrors ? ['con_filter_text_out "particle"'] : []),
  ];
  const preloadSnippetLines = [
    ...(options.enablePreload ? ['exec horsies_viewmodel_editor/preloading.cfg'] : []),
    ...(options.disableTracers ? ['r_drawtracers_firstperson 0'] : []),
    ...(options.hideErrors ? ['con_filter_enable 1; con_filter_text_out "particle"'] : []),
  ];
  const preloadSnippet = preloadSnippetLines.join('\n');
  const wantsLauncher = preloadSnippetLines.length > 0;
  const showValveConflictBanner =
    hasValveConflict && (valveRcOverrideAllowed || wantsLauncher || options.patchValveRc);

  const handleApplyAutoexec = async () => {
    setAutoexecBusy(true);
    try {
      const updatedPath = await updateAutoexecPreload({
        enablePreload: options.enablePreload,
        disableTracers: options.disableTracers,
        hideErrors: options.hideErrors,
        outputVpkName: options.outputVpkName || null,
      });
      await refreshEnv();
      onToast(
        fmt(t.buildModal.autoexecAddedToast, {
          file: updatedPath.replace(/^tf\/cfg\//, ''),
        })
      );
    } catch (err) {
      setEnvError(String(err));
    } finally {
      setAutoexecBusy(false);
    }
  };

  const handleRemoveAutoexec = async () => {
    setAutoexecBusy(true);
    try {
      const removedPath = await removeAutoexecPreload();
      await refreshEnv();
      if (removedPath) {
        onToast(
          fmt(t.buildModal.autoexecRemovedToast, {
            file: removedPath.replace(/(^|, )tf\/cfg\//g, '$1'),
          })
        );
      }
    } catch (err) {
      setEnvError(String(err));
    } finally {
      setAutoexecBusy(false);
    }
  };

  const handleCopyPreloadCmd = async () => {
    if (!preloadSnippet) return;
    await navigator.clipboard.writeText(preloadSnippet);
    onToast(t.buildModal.autoexecCopied);
  };

  const priorityConflicts = envInfo?.outputPriorityConflicts ?? [];
  const hasPriorityConflict = priorityConflicts.length > 0;
  const detectedPacks = useMemo(() => envInfo?.detectedAnimPacks ?? [], [envInfo]);
  const packMetaByPath = useMemo(() => {
    const map: Record<string, AnimVpkInfo> = { ...vpkMeta };
    for (const p of detectedPacks) {
      map[p.path] = p;
    }
    return map;
  }, [vpkMeta, detectedPacks]);

  const buildPlan = useMemo(
    () =>
      computeBuildPlan({
        catalog,
        settingsByClass,
        selectedClasses,
        options,
        detectedPacks,
        packMetaByPath,
      }),
    [catalog, settingsByClass, selectedClasses, options, detectedPacks, packMetaByPath]
  );

  const {
    hasManualLayers,
    autoMode,
    effectiveFixedVpk,
    effectiveCustomPacks,
    overrides: layerOverrides,
  } = buildPlan;

  const autoSuggestedName = useMemo(
    () => buildAutoVpkName(buildPlan, options.outputVpkName),
    [buildPlan, options.outputVpkName]
  );

  const prevAutoFlagRef = useRef(Boolean(options.autoNameFromLayers));
  useEffect(() => {
    const nowAuto = Boolean(options.autoNameFromLayers);
    if (nowAuto && !prevAutoFlagRef.current) {
      setReplacePrevious(true);
    }
    prevAutoFlagRef.current = nowAuto;
  }, [options.autoNameFromLayers]);

  useEffect(() => {
    if (!options.autoNameFromLayers) return;
    if (!envInfo && !hasManualLayers && !options.useStockAnimations) return;
    if (selectedClasses.length === 0) return;
    if (options.outputVpkName !== autoSuggestedName) {
      onOptionsChange({ ...options, outputVpkName: autoSuggestedName });
    }
  }, [
    options,
    onOptionsChange,
    autoSuggestedName,
    envInfo,
    hasManualLayers,
    selectedClasses.length,
  ]);

  const replaceableOutputs = useMemo(
    () => envInfo?.replaceableStudioOutputs ?? [],
    [envInfo]
  );

  const incompatibleWarnings = useMemo(() => {
    if (options.useStockAnimations && !hasManualLayers) return [];
    const seen = new Set<string>();
    const list: Array<{ pack: AnimVpkInfo; skipped: boolean }> = [];
    if (autoMode) {
      for (const meta of detectedPacks) {
        if (!meta?.incompatibleClasses?.length || seen.has(meta.path)) continue;
        seen.add(meta.path);
        list.push({ pack: meta, skipped: true });
      }
      return list;
    }
    if (effectiveFixedVpk) {
      const meta = packMetaByPath[effectiveFixedVpk];
      if (meta?.incompatibleClasses?.length && !seen.has(meta.path)) {
        seen.add(meta.path);
        list.push({ pack: meta, skipped: false });
      }
    }
    for (const p of effectiveCustomPacks) {
      if (!p.enabled) continue;
      const meta = packMetaByPath[p.path];
      if (!meta?.incompatibleClasses?.length || seen.has(meta.path)) continue;
      seen.add(meta.path);
      list.push({ pack: meta, skipped: Boolean(p.skipIncompatible) });
    }
    return list;
  }, [
    options.useStockAnimations,
    hasManualLayers,
    autoMode,
    detectedPacks,
    effectiveFixedVpk,
    effectiveCustomPacks,
    packMetaByPath,
  ]);

  const otherStudioOutputs = useMemo(
    () => envInfo?.otherStudioOutputs ?? [],
    [envInfo]
  );
  const nestedCustomDirs = useMemo(
    () => envInfo?.nestedCustomDirs ?? [],
    [envInfo]
  );

  const materializeCustomPacks = (nextCustom: typeof options.customAnimVpks) => {
    onOptionsChange({
      ...options,
      useStockAnimations: false,
      fixedVmVpk: effectiveFixedVpk,
      customAnimVpks: nextCustom,
    });
  };

  const toolchainReady = Boolean(
    envInfo?.studiomdlPath && envInfo?.vpkToolPath && envInfo?.crowbarPath
  );
  const canBuild =
    !building &&
    !autoexecBusy &&
    toolchainReady &&
    selectedClasses.length > 0 &&
    !envInfo?.existingOutputLocked;

  const handleBuild = async () => {
    setLogs([]);
    setBuildResult(null);
    setBuildError(null);
    activeRunIdRef.current = null;
    settledRunIdRef.current = null;
    setProgress({
      stage: 'prepare',
      stepIndex: 0,
      totalSteps: selectedClasses.length * 3 + 3,
      classId: null,
      message: t.buildModal.buildingBtn,
      percent: 2,
    });
    buildingRef.current = true;
    setBuilding(true);
    try {
      await listenersReadyRef.current;
      const runId = await startVpkBuild({
        classes: selectedClasses,
        settingsByClass,
        outputVpkName: options.outputVpkName.trim() || DEFAULT_OUTPUT_VPK_NAME,
        outputDir: options.outputDir,
        fixedVmVpk: effectiveFixedVpk,
        customAnimVpks: effectiveCustomPacks,
        autoNameFromLayers: options.autoNameFromLayers,
        replacePreviousPaths: replacePrevious
          ? replaceableOutputs.map((o) => o.path)
          : [],
        enablePreload: options.enablePreload,
        patchValveRc: effectivePatchValveRc,
        disableTracers: options.disableTracers,
        hideErrors: options.hideErrors,
        applySpyIdleFixes: options.applySpyIdleFixes && Boolean(envInfo?.hasSpyIdleFixes),
        forceRedecompile: options.forceRedecompile,
        crowbarPathOverride: options.crowbarPathOverride,
        useX86Tools: options.useX86Tools,
      });
      activeRunIdRef.current = runId;
      if (settledRunIdRef.current === -1) {
        settledRunIdRef.current = runId;
      } else if (buildingRef.current) {
        const snap = await getVpkBuildStatus().catch(() => null);
        if (snap && snap.runId === runId && !snap.isBuilding) {
          if (snap.lastResult) settleBuildSuccess(snap.lastResult, runId);
          else if (snap.lastError) settleBuildError(snap.lastError, runId);
        }
      }
    } catch (err) {
      buildingRef.current = false;
      setBuilding(false);
      setBuildError(String(err));
    }
  };

  const handleAddCustomVpks = async () => {
    const picked = await pickVpkFiles(true, t.dialogs.pickCustomVpks);
    if (picked.length === 0) return;
    const base = effectiveCustomPacks;
    const existing = new Set(base.map((p) => p.path));
    const additions = picked
      .filter((p) => !existing.has(p))
      .map((path) => ({ path, enabled: true }));
    if (additions.length > 0) {
      materializeCustomPacks([...base, ...additions]);
    }
  };

  const handleMoveCustom = (idx: number, delta: number) => {
    const next = [...effectiveCustomPacks];
    const target = idx + delta;
    if (target < 0 || target >= next.length) return;
    [next[idx], next[target]] = [next[target], next[idx]];
    materializeCustomPacks(next);
  };

  const copyLogs = async () => {
    const text = logs
      .map((l) => `[${l.level.toUpperCase()}] [${l.source}] ${l.line}`)
      .join('\n');
    await navigator.clipboard.writeText(text);
    onToast(t.importExport.copied);
  };

  const valveRcPaused = hasValveConflict && !valveRcOverrideAllowed;
  const secondaryWarningCount =
    (envInfo?.existingOutputExists && !envInfo.existingOutputLocked ? 1 : 0) +
    (hasPriorityConflict ? 1 : 0) +
    (otherStudioOutputs.length > 0 ? 1 : 0) +
    (nestedCustomDirs.length > 0 ? 1 : 0) +
    (envInfo?.casualPreloaderDetected ? 1 : 0) +
    incompatibleWarnings.length;

  return (
    <ModalShell
      open={open}
      onClose={() => {
        if (!building) onClose();
      }}
      closeOnBackdrop={!building}
      title={t.buildModal.title}
      subtitle={t.buildModal.subtitle}
      icon={<Hammer className="w-4 h-4" strokeWidth={1.5} />}
      maxWidth="max-w-3xl"
      maxHeight="max-h-[90vh]"
      closeAriaLabel={t.buildModal.close}
      headerRight={
        <SegmentedControl<'quick' | 'advanced'>
          size="xs"
          value={tab}
          onChange={setTab}
          ariaLabel={t.buildModal.title}
          options={[
            { value: 'quick', label: t.buildModal.quickTab },
            { value: 'advanced', label: t.buildModal.advancedTab },
          ]}
        />
      }
      footer={
        <>
          <Button variant="ghost" size="sm" disabled={building} onClick={onClose}>
            {t.buildModal.close}
          </Button>
          <div className="flex items-center gap-2">
            {building && (
              <Button variant="danger" size="sm" onClick={() => void cancelVpkBuild()}>
                <Square className="w-3.5 h-3.5" strokeWidth={1.5} />
                {t.buildModal.cancelBuild}
              </Button>
            )}
            <Button variant="primary" size="sm" disabled={!canBuild} onClick={() => void handleBuild()}>
              {building ? (
                <Loader2 className="w-4 h-4 animate-spin" strokeWidth={1.5} />
              ) : (
                <Hammer className="w-4 h-4" strokeWidth={1.5} />
              )}
              {building ? t.buildModal.buildingBtn : t.buildModal.buildBtn}
            </Button>
          </div>
        </>
      }
    >
      {/* Status / Conflict Warnings */}
      {(envError ||
        envInfo?.existingOutputLocked ||
        Boolean(envInfo && !envInfo.crowbarPath) ||
        secondaryWarningCount > 0 ||
        showValveConflictBanner ||
        showPreloadWithoutLauncher) && (
        <div className="space-y-2">
          {envError && (
            <div className="rounded-[8px] bg-status-err-soft border border-status-err-line px-3.5 py-2.5 text-xs text-status-err">
              {envError}
            </div>
          )}
          {envInfo && !envInfo.crowbarPath && (
            <div className="rounded-[8px] bg-status-warn-soft border border-status-warn-line px-3.5 py-3 text-xs text-fg-primary space-y-2.5">
              <div className="flex items-start gap-2 min-w-0">
                <Wrench className="w-4 h-4 text-status-warn shrink-0 mt-0.5" strokeWidth={1.5} />
                <div className="min-w-0 space-y-1 leading-snug">
                  <div className="font-medium text-fg-primary">
                    {t.buildModal.crowbarMissingTitle}
                  </div>
                  <p className="text-fg-secondary">{t.buildModal.crowbarMissingDesc}</p>
                  <code className="block text-[11px] font-mono text-fg-muted select-all truncate">
                    https://github.com/mrglaster/CrowbarDecompilerCMD
                  </code>
                </div>
              </div>
              <div className="flex items-center gap-2 flex-wrap pl-6">
                <Button
                  variant="primary"
                  size="xs"
                  onClick={async () => {
                    const exe = await pickCrowbarExe(t.dialogs.pickCrowbar);
                    if (exe) onOptionsChange({ ...options, crowbarPathOverride: exe });
                  }}
                >
                  {t.buildModal.crowbarSelectBtn}
                </Button>
                <Button
                  variant="secondary"
                  size="xs"
                  onClick={async () => {
                    try {
                      await navigator.clipboard.writeText(
                        'https://github.com/mrglaster/CrowbarDecompilerCMD'
                      );
                      onToast(t.buildModal.crowbarUrlCopied);
                    } catch {
                      onToast(t.toasts.copiedFailed);
                    }
                  }}
                >
                  <Copy className="w-3.5 h-3.5 text-fg-muted" strokeWidth={1.5} />
                  {t.buildModal.crowbarCopyUrl}
                </Button>
              </div>
            </div>
          )}
          {envInfo?.existingOutputLocked && (
            <div className="rounded-[8px] bg-status-err-soft border border-status-err-line px-3.5 py-2.5 text-xs text-status-err flex items-center gap-2">
              <ShieldAlert className="w-4 h-4 shrink-0" strokeWidth={1.5} />
              <span>{t.buildModal.lockedFileWarn}</span>
            </div>
          )}
          {(showValveConflictBanner || showPreloadWithoutLauncher) && (
            <div
              className={
                hasValveConflict && valveRcOverrideAllowed
                  ? 'rounded-[8px] bg-status-err-soft border border-status-err-line px-3.5 py-3 text-xs text-fg-primary space-y-2.5'
                  : hasValveConflict && autoexecHasPreloadExec && !valveRcOverrideAllowed
                    ? 'rounded-[8px] bg-status-ok-soft border border-status-ok-line px-3.5 py-3 text-xs text-fg-primary space-y-2.5'
                    : 'rounded-[8px] bg-status-warn-soft border border-status-warn-line px-3.5 py-3 text-xs text-fg-primary space-y-2.5'
              }
            >
              <div className="flex items-start gap-2 min-w-0">
                {hasValveConflict && valveRcOverrideAllowed ? (
                  <ShieldAlert className="w-4 h-4 text-status-err shrink-0 mt-0.5" strokeWidth={1.5} />
                ) : hasValveConflict && autoexecHasPreloadExec ? (
                  <CheckCircle2 className="w-4 h-4 text-status-ok shrink-0 mt-0.5" strokeWidth={1.5} />
                ) : (
                  <AlertTriangle className="w-4 h-4 text-status-warn shrink-0 mt-0.5" strokeWidth={1.5} />
                )}
                <div className="min-w-0 space-y-1 leading-snug text-fg-secondary">
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="text-fg-primary">
                      {hasValveConflict && valveRcOverrideAllowed
                        ? fmt(t.buildModal.valveRcOverrideActiveBanner, {
                            mods: envInfo!.valveRcConflicts.join(', '),
                          })
                        : hasValveConflict
                          ? fmt(t.buildModal.conflictValveRc, {
                              mods: envInfo!.valveRcConflicts.join(', '),
                            })
                          : t.buildModal.preloadWithoutLauncherWarn}
                    </span>
                    {autoexecHasPreloadExec && (
                      <Badge tone="ok">
                        {fmt(t.buildModal.autoexecActiveBadge, {
                          file: autoexecShortFile,
                        })}
                      </Badge>
                    )}
                  </div>
                  <p className="text-[11px] text-fg-muted">
                    {autoexecHasPreloadExec
                      ? fmt(t.buildModal.autoexecManualNote, {
                          file: autoexecShortFile,
                        })
                      : fmt(t.buildModal.autoexecHint, {
                          file: autoexecShortFile,
                        })}
                    {envInfo?.mastercomfigDetected
                      ? ` ${t.buildModal.autoexecMastercomfigNote}`
                      : ''}
                    {autoexecTweakNames.length > 0
                      ? ` ${fmt(t.buildModal.autoexecIncludeTweaks, {
                          tweaks: autoexecTweakNames.join(', '),
                        })}`
                      : ''}
                  </p>
                </div>
              </div>
              <div className="flex items-center gap-2 flex-wrap pl-6">
                <Button
                  variant={autoexecHasPreloadExec ? 'secondary' : 'primary'}
                  size="xs"
                  className="h-7"
                  disabled={autoexecBusy || building || preloadSnippetLines.length === 0}
                  onClick={() => void handleApplyAutoexec()}
                >
                  {autoexecBusy ? (
                    <Loader2 className="w-3.5 h-3.5 animate-spin" strokeWidth={1.5} />
                  ) : null}
                  {fmt(
                    autoexecBlockInstalled
                      ? t.buildModal.autoexecUpdateBtn
                      : t.buildModal.autoexecAddBtn,
                    { file: autoexecShortFile }
                  )}
                </Button>
                <Button
                  variant="ghost"
                  size="xs"
                  className="h-7"
                  disabled={autoexecBusy || preloadSnippetLines.length === 0}
                  onClick={() => void handleCopyPreloadCmd()}
                >
                  <Copy className="w-3.5 h-3.5 text-fg-muted" strokeWidth={1.5} />
                  {t.buildModal.autoexecCopyBtn}
                </Button>
                {autoexecBlockInstalled && (
                  <Button
                    variant="ghost"
                    size="xs"
                    className="h-7 text-fg-muted hover:text-status-err"
                    disabled={autoexecBusy || building}
                    onClick={() => void handleRemoveAutoexec()}
                  >
                    <Trash2 className="w-3.5 h-3.5" strokeWidth={1.5} />
                    {t.buildModal.autoexecRemoveBtn}
                  </Button>
                )}
              </div>
            </div>
          )}
          {secondaryWarningCount > 0 && (
            <div className="rounded-[8px] border border-status-warn-line bg-status-warn-soft/50 overflow-hidden">
              <button
                type="button"
                aria-expanded={showSecondaryWarnings}
                onClick={() => setShowSecondaryWarnings((v) => !v)}
                className="w-full px-3.5 py-2 flex items-center justify-between gap-2 text-xs hover:bg-status-warn-soft/80 transition-colors cursor-pointer"
              >
                <span className="flex items-center gap-2 text-status-warn font-medium">
                  <AlertTriangle className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
                  <span>
                    {fmt(t.buildModal.warningsSummary, { count: secondaryWarningCount })}
                  </span>
                </span>
                <span className="flex items-center gap-1 text-[11px] text-fg-secondary shrink-0">
                  <span>
                    {showSecondaryWarnings
                      ? t.buildModal.warningsHide
                      : t.buildModal.warningsShow}
                  </span>
                  <ChevronDown
                    className={`w-3.5 h-3.5 transition-transform duration-150 ${
                      showSecondaryWarnings ? 'rotate-180' : ''
                    }`}
                    strokeWidth={1.5}
                  />
                </span>
              </button>
              <Collapsible open={showSecondaryWarnings}>
                <div className="px-2.5 pb-2.5 pt-1.5 space-y-2 border-t border-status-warn-line/60">
                  {envInfo?.existingOutputExists && !envInfo.existingOutputLocked && (
                    <div className="rounded-[8px] bg-status-warn-soft border border-status-warn-line px-3.5 py-2 text-xs text-status-warn flex items-center gap-2">
                      <AlertTriangle className="w-4 h-4 shrink-0" strokeWidth={1.5} />
                      <span>{t.buildModal.existingFileWarn}</span>
                    </div>
                  )}
                  {hasPriorityConflict && (
                    <div className="rounded-[8px] bg-status-warn-soft border border-status-warn-line px-3.5 py-2.5 text-xs text-fg-primary flex items-start justify-between gap-3">
                      <div className="flex items-start gap-2 min-w-0">
                        <AlertTriangle className="w-4 h-4 text-status-warn shrink-0 mt-0.5" strokeWidth={1.5} />
                        <span className="leading-snug text-fg-secondary">
                          {fmt(t.buildModal.priorityConflictWarn, {
                            mods: priorityConflicts.join(', '),
                          })}
                        </span>
                      </div>
                      <Button
                        variant="secondary"
                        size="xs"
                        className="h-7 shrink-0"
                        disabled={building}
                        onClick={() => {
                          const next = computeWinningVpkName(
                            options.outputVpkName,
                            priorityConflicts
                          );
                          if (!next) {
                            onToast(t.buildModal.priorityFixImpossible);
                            return;
                          }
                          onOptionsChange({ ...options, outputVpkName: next });
                        }}
                      >
                        {t.buildModal.fixPriorityName}
                      </Button>
                    </div>
                  )}
                  {otherStudioOutputs.length > 0 && (
                    <div className="rounded-[8px] bg-status-warn-soft border border-status-warn-line px-3.5 py-2.5 text-xs text-fg-secondary space-y-2">
                      <div className="flex items-start justify-between gap-3">
                        <div className="flex items-start gap-2 min-w-0">
                          <AlertTriangle className="w-4 h-4 text-status-warn shrink-0 mt-0.5" strokeWidth={1.5} />
                          <div className="space-y-1 min-w-0">
                            <div className="leading-snug">
                              {fmt(t.buildModal.legacyStudioWarn, {
                                mods: otherStudioOutputs.map((m) => m.name).join(', '),
                              })}
                            </div>
                            <div className="text-[11px] text-fg-muted leading-snug">
                              {t.buildModal.legacyImportHint}
                            </div>
                          </div>
                        </div>
                        <Button
                          variant="secondary"
                          size="xs"
                          className="h-7 shrink-0"
                          onClick={() => void revealInExplorer(otherStudioOutputs[0].path)}
                        >
                          <FolderOpen className="w-3.5 h-3.5 text-fg-muted" strokeWidth={1.5} />
                          {t.buildModal.openFolder}
                        </Button>
                      </div>
                    </div>
                  )}
                  {envInfo?.casualPreloaderDetected && (
                    <div className="rounded-[8px] bg-status-warn-soft border border-status-warn-line px-3.5 py-2.5 text-xs text-fg-secondary flex items-start gap-2">
                      <AlertTriangle className="w-4 h-4 text-status-warn shrink-0 mt-0.5" strokeWidth={1.5} />
                      <span className="leading-snug">
                        {fmt(
                          envInfo.casualPreloaderMergedStudio
                            ? t.buildModal.casualPreloaderMergedWarn
                            : t.buildModal.casualPreloaderWarn,
                          {
                            sources: (envInfo.casualPreloaderSources ?? []).join(', ') || '_casual_preloader_dir.vpk',
                          }
                        )}
                      </span>
                    </div>
                  )}
                  {nestedCustomDirs.length > 0 && (
                    <div className="rounded-[8px] bg-status-warn-soft border border-status-warn-line px-3.5 py-2.5 text-xs text-fg-secondary flex items-start justify-between gap-3">
                      <div className="flex items-start gap-2 min-w-0">
                        <AlertTriangle className="w-4 h-4 text-status-warn shrink-0 mt-0.5" strokeWidth={1.5} />
                        <span className="leading-snug">
                          {fmt(t.buildModal.nestedCustomWarn, {
                            dirs: nestedCustomDirs.join(', '),
                          })}
                        </span>
                      </div>
                      {envInfo?.defaultOutputDir && (
                        <Button
                          variant="secondary"
                          size="xs"
                          className="h-7 shrink-0"
                          onClick={() => void revealInExplorer(envInfo.defaultOutputDir!)}
                        >
                          <FolderOpen className="w-3.5 h-3.5 text-fg-muted" strokeWidth={1.5} />
                          {t.buildModal.openFolder}
                        </Button>
                      )}
                    </div>
                  )}
                  {incompatibleWarnings.map(({ pack, skipped }) => (
                    <div
                      key={pack.path}
                      className="rounded-[8px] bg-status-warn-soft border border-status-warn-line px-3.5 py-2.5 text-xs text-fg-secondary flex items-start gap-2"
                    >
                      <AlertTriangle className="w-4 h-4 text-status-warn shrink-0 mt-0.5" strokeWidth={1.5} />
                      <span className="leading-snug">
                        {fmt(
                          skipped
                            ? t.buildModal.incompatiblePackWarn
                            : t.buildModal.incompatibleManualWarn,
                          {
                            name: pack.name,
                            classes: (pack.incompatibleClasses ?? [])
                              .map((id) => getClassName(id, id))
                              .join(', '),
                          }
                        )}
                      </span>
                    </div>
                  ))}
                </div>
              </Collapsible>
            </div>
          )}
        </div>
      )}

      {/* Classes Picker */}
      <section className="space-y-3">
        <div className="flex items-center justify-between gap-2 flex-wrap">
          <h3 className="text-xs font-medium text-fg-primary tabular-nums">
            {t.buildModal.classesTitle} ({selectedClasses.length}/{catalog.length})
          </h3>
          <div className="flex items-center gap-1">
            <Button
              variant="accentGhost"
              size="xs"
              disabled={building}
              onClick={() =>
                setSelectedClasses(
                  modifiedClassIds.size > 0
                    ? Array.from(modifiedClassIds)
                    : catalog.map((c) => c.id)
                )
              }
            >
              {t.buildModal.selectModified} ({modifiedClassIds.size})
            </Button>
            <Button
              variant="ghost"
              size="xs"
              disabled={building}
              onClick={() => setSelectedClasses(catalog.map((c) => c.id))}
            >
              {t.buildModal.selectAll}
            </Button>
            <Button
              variant="ghost"
              size="xs"
              disabled={building}
              onClick={() => setSelectedClasses([])}
            >
              {t.buildModal.selectNone}
            </Button>
          </div>
        </div>

        <div className="grid grid-cols-3 gap-1.5">
          {catalog.map((cls) => {
            const checked = selectedClasses.includes(cls.id);
            const modified = modifiedClassIds.has(cls.id);
            return (
              <button
                key={cls.id}
                type="button"
                aria-pressed={checked}
                disabled={building}
                onClick={() => toggleClass(cls.id)}
                className={`h-9 px-3 rounded-[8px] border text-left text-xs flex items-center justify-between gap-2 transition-colors cursor-pointer disabled:opacity-45 ${
                  checked
                    ? 'bg-accent-soft border-accent-line text-fg-primary'
                    : 'bg-surface-base border-line-subtle text-fg-secondary hover:bg-surface-overlay hover:text-fg-primary'
                }`}
              >
                <span className="flex items-center gap-2 min-w-0">
                  <Tf2ClassIcon
                    classId={cls.id}
                    className={`w-[18px] h-[18px] shrink-0 ${checked ? 'text-accent-ink' : 'text-fg-muted'}`}
                  />
                  <span className="truncate font-medium">
                    {getClassName(cls.id, cls.name)}
                  </span>
                </span>
                {modified && (
                  <span
                    title={t.buildModal.modifiedBadge}
                    className="w-1.5 h-1.5 rounded-full bg-accent shrink-0"
                  />
                )}
              </button>
            );
          })}
        </div>
      </section>

      {/* Quick vs Advanced */}
      {tab === 'quick' ? (
        <section className="pt-5 border-t border-line-subtle space-y-3.5">
          {detectedPacks.length > 0 && !hasManualLayers && (
            <div className="rounded-[8px] bg-surface-base border border-line-subtle px-3.5 py-2.5 flex items-start justify-between gap-3">
              <div className="min-w-0 space-y-1">
                <div className="text-xs font-medium text-fg-primary">
                  {options.useStockAnimations
                    ? t.buildModal.autoDetectedStockNote
                    : t.buildModal.autoDetectedTitle}
                </div>
                {!options.useStockAnimations && (
                  <div className="flex flex-wrap gap-1.5">
                    {detectedPacks.map((pack) => {
                      const isIncompat = (pack.incompatibleClasses?.length ?? 0) > 0;
                      return (
                        <span
                          key={pack.path}
                          className={`inline-flex items-center gap-1.5 px-2 py-0.5 rounded-[6px] border text-[11px] font-mono ${
                            isIncompat
                              ? 'bg-status-warn-soft border-status-warn-line text-status-warn'
                              : 'bg-surface-overlay border-line-subtle text-fg-secondary'
                          }`}
                        >
                          <span className="truncate max-w-[180px]">{pack.name}</span>
                          <span className="text-fg-muted tabular-nums">
                            ({pack.classes.length})
                          </span>
                          {pack.isFixedViewmodels && (
                            <span className="text-accent-ink">{t.buildModal.fixedAutoBadge}</span>
                          )}
                          {isIncompat && (
                            <span>{t.buildModal.incompatibleBadge}</span>
                          )}
                        </span>
                      );
                    })}
                  </div>
                )}
              </div>
              <Button
                variant="secondary"
                size="xs"
                className="h-7 shrink-0"
                disabled={building}
                onClick={() =>
                  onOptionsChange({
                    ...options,
                    useStockAnimations: !options.useStockAnimations,
                  })
                }
              >
                {options.useStockAnimations
                  ? t.buildModal.useDetectedBtn
                  : t.buildModal.useStockBtn}
              </Button>
            </div>
          )}
          {buildPlan.classes.length > 0 && (
            <BuildPlanSummary
              title={t.buildModal.buildPlanTitle}
              sources={buildPlan.classes}
              overrides={layerOverrides}
              getClassName={getClassName}
              labels={{
                stock: t.buildModal.sourceStock,
                fixed: t.buildModal.sourceFixed,
                hub: t.buildModal.sourceHub,
                hubSubMdls: t.buildModal.sourceHubSubMdls,
                skippedShort: t.buildModal.sourceSkippedShort,
                skippedTooltip: t.buildModal.sourceSkippedTooltip,
                standaloneBadge: t.buildModal.sourceStandaloneBadge,
                modifiedGroups: t.buildModal.sourceModifiedGroups,
                overridesTitle: t.buildModal.layerOverridesTitle,
                overrideEntry: t.buildModal.layerOverrideEntry,
              }}
              fmt={fmt}
            />
          )}
          <div>
            <h3 className="text-xs font-medium text-fg-primary">{t.buildModal.outputTitle}</h3>
            <p className="text-xs text-fg-muted mt-0.5">{t.buildModal.quickSummaryDesc}</p>
          </div>
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <OutputNameField
              value={options.outputVpkName}
              autoEnabled={Boolean(options.autoNameFromLayers)}
              suggestedName={autoSuggestedName}
              disabled={building}
              label={t.buildModal.outputName}
              autoToggleLabel={t.buildModal.autoNameToggle}
              applyBtnLabel={t.buildModal.autoNameApplyBtn}
              hint={t.buildModal.autoNameHint}
              onChange={(next) =>
                onOptionsChange({
                  ...options,
                  outputVpkName: next,
                  autoNameFromLayers: false,
                })
              }
              onApplySuggested={() =>
                onOptionsChange({
                  ...options,
                  outputVpkName: autoSuggestedName,
                })
              }
              onToggleAuto={(next) =>
                onOptionsChange({
                  ...options,
                  autoNameFromLayers: next,
                  outputVpkName: next ? autoSuggestedName : options.outputVpkName,
                })
              }
            />
            <div className="space-y-1">
              <span className="text-[11px] text-fg-muted">{t.buildModal.outputDir}</span>
              <div className="h-8 px-2.5 rounded-[8px] bg-surface-base border border-line-subtle flex items-center text-xs font-mono text-fg-secondary truncate">
                {options.outputDir ?? t.buildModal.defaultCustomDir}
              </div>
            </div>
          </div>
          <ReplacePreviousRow
            outputs={replaceableOutputs}
            checked={replacePrevious}
            disabled={building}
            labelTemplate={t.buildModal.replacePreviousLabel}
            hint={t.buildModal.replacePreviousHint}
            fmt={fmt}
            onChange={setReplacePrevious}
          />
          <div className="divide-y divide-line-subtle border-y border-line-subtle">
            <ToggleRow
              checked={options.enablePreload}
              onChange={(v) => onOptionsChange({ ...options, enablePreload: v })}
              title={t.buildModal.enablePreload}
              desc={t.buildModal.enablePreloadDesc}
            />
            <ToggleRow
              checked={options.patchValveRc}
              onChange={(v) => onOptionsChange({ ...options, patchValveRc: v })}
              title={t.buildModal.patchValveRc}
              badge={
                valveRcPaused ? (
                  <Badge tone="neutral">{t.buildModal.valveRcPausedBadge}</Badge>
                ) : undefined
              }
              muted={valveRcPaused}
              desc={
                hasValveConflict && valveRcOverrideAllowed
                  ? fmt(t.buildModal.valveRcOverrideActiveBanner, {
                      mods: envInfo!.valveRcConflicts.join(', '),
                    })
                  : hasValveConflict
                    ? `${t.buildModal.patchValveRcDesc} ${fmt(
                        t.buildModal.valveRcConflictToggleNote,
                        { mods: envInfo!.valveRcConflicts.join(', ') }
                      )}`
                    : t.buildModal.patchValveRcDesc
              }
            />
          </div>
        </section>
      ) : (
        <>
          {/* Animation Layers */}
          <section className="pt-5 border-t border-line-subtle space-y-2.5">
            <div className="flex items-center justify-between gap-2">
              <h3 className="text-xs font-medium text-fg-primary">{t.buildModal.layersTitle}</h3>
              <span className="text-[11px] font-mono text-fg-muted">
                {t.buildModal.layerPipeline}
              </span>
            </div>
            <div className="divide-y divide-line-subtle border-y border-line-subtle">
              <div className="py-2 text-xs text-fg-muted tabular-nums">
                1. {t.buildModal.layerStock}
              </div>

              <div className="py-2.5 flex items-center justify-between gap-3">
                <div className="min-w-0">
                  <div className="text-xs text-fg-primary tabular-nums flex items-center gap-2">
                    <span>2. {t.buildModal.layerFixed}</span>
                  </div>
                  {effectiveFixedVpk && (
                    <div className="text-[11px] font-mono text-fg-muted truncate mt-0.5">
                      {effectiveFixedVpk}
                    </div>
                  )}
                </div>
                <div className="flex items-center gap-1.5 shrink-0">
                  {effectiveFixedVpk && (
                    <Button
                      variant="ghost"
                      size="xs"
                      disabled={building}
                      onClick={() => {
                        const nextCustom = options.customAnimVpks;
                        onOptionsChange({
                          ...options,
                          fixedVmVpk: null,
                          useStockAnimations: nextCustom.length === 0,
                          customAnimVpks: nextCustom,
                        });
                      }}
                    >
                      {t.buildModal.clearFixed}
                    </Button>
                  )}
                  <Button
                    variant="secondary"
                    size="xs"
                    className="h-7"
                    disabled={building}
                    onClick={async () => {
                      const res = await pickVpkFiles(false, t.dialogs.pickFixedVpk);
                      if (res[0]) {
                        onOptionsChange({
                          ...options,
                          useStockAnimations: false,
                          fixedVmVpk: res[0],
                        });
                      }
                    }}
                  >
                    {t.buildModal.pickFixed}
                  </Button>
                </div>
              </div>

              <div className="py-2.5 space-y-2">
                <div className="flex items-center justify-between gap-2">
                  <span className="text-xs text-fg-primary tabular-nums">
                    3. {t.buildModal.layerCustom}
                  </span>
                  <div className="flex items-center gap-1.5">
                    {(hasManualLayers || options.useStockAnimations) &&
                      detectedPacks.length > 0 && (
                        <Button
                          variant="ghost"
                          size="xs"
                          className="h-7"
                          onClick={() =>
                            onOptionsChange({
                              ...options,
                              fixedVmVpk: null,
                              customAnimVpks: [],
                              useStockAnimations: false,
                            })
                          }
                        >
                          {t.buildModal.useDetectedBtn}
                        </Button>
                      )}
                    <Button
                      variant="accentGhost"
                      size="xs"
                      className="h-7"
                      onClick={() => void handleAddCustomVpks()}
                    >
                      <Plus className="w-3.5 h-3.5" strokeWidth={1.5} />
                      {t.buildModal.addCustom}
                    </Button>
                  </div>
                </div>
                {effectiveCustomPacks.length === 0 ? (
                  <div className="text-xs text-fg-muted">{t.buildModal.noCustomPacks}</div>
                ) : (
                  <div className="space-y-1">
                    {effectiveCustomPacks.map((pack, idx) => {
                      const meta = packMetaByPath[pack.path];
                      const isIncompat = (meta?.incompatibleClasses?.length ?? 0) > 0;
                      return (
                        <div
                          key={pack.path}
                          className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-[8px] bg-surface-base border border-line-subtle text-xs"
                        >
                          <div className="flex items-center gap-2.5 min-w-0">
                            <Switch
                              checked={pack.enabled}
                              ariaLabel={meta?.name ?? pack.path}
                              onChange={(enabled) => {
                                const next = [...effectiveCustomPacks];
                                next[idx] = { ...pack, enabled };
                                materializeCustomPacks(next);
                              }}
                            />
                            <span className="truncate font-mono text-[11px] text-fg-primary">
                              {meta?.name ?? pack.path.split(/[\\/]/).pop()}
                            </span>
                            {autoMode && (
                              <span className="shrink-0 px-1.5 py-0.5 rounded-[4px] bg-accent-soft border border-accent-line text-[11px] font-mono text-accent-ink leading-none">
                                {t.buildModal.autoPackBadge}
                              </span>
                            )}
                            {isIncompat && (
                              <span className="shrink-0 px-1.5 py-0.5 rounded-[4px] bg-status-warn-soft border border-status-warn-line text-[11px] font-mono text-status-warn leading-none">
                                {t.buildModal.incompatibleBadge}
                              </span>
                            )}
                          </div>
                          <div className="flex items-center gap-0.5 shrink-0">
                            <Button
                              variant="ghost"
                              size="iconSm"
                              aria-label="Move up"
                              onClick={() => handleMoveCustom(idx, -1)}
                              className="h-6 w-6"
                            >
                              <ArrowUp className="w-3.5 h-3.5" strokeWidth={1.5} />
                            </Button>
                            <Button
                              variant="ghost"
                              size="iconSm"
                              aria-label="Move down"
                              onClick={() => handleMoveCustom(idx, 1)}
                              className="h-6 w-6"
                            >
                              <ArrowDown className="w-3.5 h-3.5" strokeWidth={1.5} />
                            </Button>
                            <Button
                              variant="ghost"
                              size="iconSm"
                              aria-label="Remove pack"
                              onClick={() => {
                                const next = effectiveCustomPacks.filter((_, i) => i !== idx);
                                if (next.length === 0 && !options.fixedVmVpk) {
                                  onOptionsChange({
                                    ...options,
                                    useStockAnimations: true,
                                    fixedVmVpk: null,
                                    customAnimVpks: [],
                                  });
                                } else {
                                  materializeCustomPacks(next);
                                }
                              }}
                              className="h-6 w-6 hover:text-status-err hover:bg-status-err-soft"
                            >
                              <Trash2 className="w-3.5 h-3.5" strokeWidth={1.5} />
                            </Button>
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>
            </div>
            {buildPlan.classes.length > 0 && (
              <BuildPlanSummary
                title={t.buildModal.buildPlanTitle}
                sources={buildPlan.classes}
                overrides={layerOverrides}
                getClassName={getClassName}
                labels={{
                  stock: t.buildModal.sourceStock,
                  fixed: t.buildModal.sourceFixed,
                  hub: t.buildModal.sourceHub,
                  hubSubMdls: t.buildModal.sourceHubSubMdls,
                  skippedShort: t.buildModal.sourceSkippedShort,
                  skippedTooltip: t.buildModal.sourceSkippedTooltip,
                  standaloneBadge: t.buildModal.sourceStandaloneBadge,
                  modifiedGroups: t.buildModal.sourceModifiedGroups,
                  overridesTitle: t.buildModal.layerOverridesTitle,
                  overrideEntry: t.buildModal.layerOverrideEntry,
                }}
                fmt={fmt}
              />
            )}
          </section>

          {/* Output & Options */}
          <section className="pt-5 border-t border-line-subtle space-y-3.5">
            <h3 className="text-xs font-medium text-fg-primary">{t.buildModal.outputTitle}</h3>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <OutputNameField
                value={options.outputVpkName}
                autoEnabled={Boolean(options.autoNameFromLayers)}
                suggestedName={autoSuggestedName}
                disabled={building}
                label={t.buildModal.outputName}
                autoToggleLabel={t.buildModal.autoNameToggle}
                applyBtnLabel={t.buildModal.autoNameApplyBtn}
                hint={t.buildModal.autoNameHint}
                onChange={(next) =>
                  onOptionsChange({
                    ...options,
                    outputVpkName: next,
                    autoNameFromLayers: false,
                  })
                }
                onApplySuggested={() =>
                  onOptionsChange({
                    ...options,
                    outputVpkName: autoSuggestedName,
                  })
                }
                onToggleAuto={(next) =>
                  onOptionsChange({
                    ...options,
                    autoNameFromLayers: next,
                    outputVpkName: next ? autoSuggestedName : options.outputVpkName,
                  })
                }
              />
              <div className="space-y-1">
                <span className="text-[11px] text-fg-muted">{t.buildModal.outputDir}</span>
                <div className="flex items-center gap-1.5">
                  <div className="flex-1 min-w-0 h-8 px-2.5 rounded-[8px] bg-surface-base border border-line-subtle flex items-center text-xs font-mono text-fg-secondary truncate">
                    {options.outputDir ?? t.buildModal.defaultCustomDir}
                  </div>
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={async () => {
                      const d = await pickOutputDir(t.dialogs.pickOutputDir);
                      if (d) onOptionsChange({ ...options, outputDir: d });
                    }}
                  >
                    {t.buildModal.browse}
                  </Button>
                  {options.outputDir && (
                    <Button
                      variant="ghost"
                      size="sm"
                      onClick={() => onOptionsChange({ ...options, outputDir: null })}
                    >
                      {t.buildModal.resetDefault}
                    </Button>
                  )}
                </div>
              </div>
            </div>
            <ReplacePreviousRow
              outputs={replaceableOutputs}
              checked={replacePrevious}
              disabled={building}
              labelTemplate={t.buildModal.replacePreviousLabel}
              hint={t.buildModal.replacePreviousHint}
              fmt={fmt}
              onChange={setReplacePrevious}
            />

            <div className="divide-y divide-line-subtle border-y border-line-subtle">
              <ToggleRow
                checked={options.enablePreload}
                onChange={(v) => onOptionsChange({ ...options, enablePreload: v })}
                title={t.buildModal.enablePreload}
                desc={t.buildModal.enablePreloadDesc}
              />
              <ToggleRow
                checked={options.patchValveRc}
                onChange={(v) => onOptionsChange({ ...options, patchValveRc: v })}
                title={t.buildModal.patchValveRc}
                badge={
                  valveRcPaused ? (
                    <Badge tone="neutral">{t.buildModal.valveRcPausedBadge}</Badge>
                  ) : undefined
                }
                muted={valveRcPaused}
                desc={
                  hasValveConflict && !valveRcOverrideAllowed
                    ? `${t.buildModal.patchValveRcDesc} ${fmt(
                        t.buildModal.valveRcConflictToggleNote,
                        { mods: envInfo!.valveRcConflicts.join(', ') }
                      )}`
                    : t.buildModal.patchValveRcDesc
                }
              />
              {hasValveConflict && (
                <div className="my-2 rounded-[8px] bg-status-err-soft border border-status-err-line px-3 py-0.5">
                  <ToggleRow
                    checked={valveRcOverrideAllowed}
                    onChange={setValveRcOverrideAllowed}
                    title={t.buildModal.valveRcOverrideLabel}
                    desc={fmt(t.buildModal.valveRcOverrideDesc, {
                      mods: envInfo!.valveRcConflicts.join(', '),
                    })}
                  />
                </div>
              )}
              <ToggleRow
                checked={options.disableTracers}
                onChange={(v) => onOptionsChange({ ...options, disableTracers: v })}
                title={t.buildModal.disableTracers}
                desc={t.buildModal.disableTracersDesc}
              />
              <ToggleRow
                checked={options.hideErrors}
                onChange={(v) => onOptionsChange({ ...options, hideErrors: v })}
                title={t.buildModal.hideErrors}
                desc={t.buildModal.hideErrorsDesc}
              />
              <ToggleRow
                checked={options.applySpyIdleFixes && Boolean(envInfo?.hasSpyIdleFixes)}
                onChange={(v) => onOptionsChange({ ...options, applySpyIdleFixes: v })}
                disabled={Boolean(envInfo && !envInfo.hasSpyIdleFixes)}
                title={t.buildModal.applySpyFixes}
                desc={
                  envInfo && !envInfo.hasSpyIdleFixes
                    ? t.buildModal.spyFixesMissingHint
                    : t.buildModal.applySpyFixesDesc
                }
              />
              <ToggleRow
                checked={options.forceRedecompile}
                onChange={(v) => onOptionsChange({ ...options, forceRedecompile: v })}
                title={t.buildModal.forceRedecompile}
                desc={t.buildModal.forceRedecompileDesc}
              />
              {envInfo && (
                <div className="flex items-center justify-between gap-2 pb-2.5">
                  <span className="text-[11px] text-fg-muted font-mono tabular-nums">
                    {fmt(t.buildModal.cacheSizeLabel, {
                      size: formatBytes(envInfo.decompileCacheSizeBytes ?? 0),
                    })}
                  </span>
                  <Button
                    variant="secondary"
                    size="xs"
                    disabled={building || cacheBusy || (envInfo.decompileCacheSizeBytes ?? 0) === 0}
                    onClick={async () => {
                      setCacheBusy(true);
                      try {
                        const freed = await clearDecompileCache();
                        onToast(
                          fmt(t.buildModal.cacheClearedToast, {
                            size: formatBytes(freed),
                          })
                        );
                        await refreshEnv();
                      } catch (err) {
                        onToast(String(err));
                      } finally {
                        setCacheBusy(false);
                      }
                    }}
                  >
                    {t.buildModal.clearCacheBtn}
                  </Button>
                </div>
              )}
              <ToggleRow
                checked={options.useX86Tools}
                onChange={(v) => onOptionsChange({ ...options, useX86Tools: v })}
                title={t.buildModal.useX86Tools}
                desc={t.buildModal.useX86ToolsDesc}
              />
            </div>

            <div
              className={`flex items-center justify-between gap-3 ${
                envInfo && !envInfo.crowbarPath
                  ? 'rounded-[8px] border border-status-err-line bg-status-err-soft/50 px-3 py-2'
                  : ''
              }`}
            >
              <div className="min-w-0 flex-1 space-y-0.5">
                <span className="text-xs text-fg-secondary">{t.buildModal.crowbarOverride}</span>
                {options.crowbarPathOverride && (
                  <div
                    title={options.crowbarPathOverride}
                    className="text-[11px] font-mono text-fg-muted truncate"
                  >
                    {options.crowbarPathOverride}
                  </div>
                )}
              </div>
              <div className="flex items-center gap-1.5 shrink-0">
                {options.crowbarPathOverride && (
                  <Button
                    variant="ghost"
                    size="iconSm"
                    aria-label={t.buildModal.clearCrowbar}
                    title={t.buildModal.clearCrowbar}
                    onClick={() => onOptionsChange({ ...options, crowbarPathOverride: null })}
                  >
                    <X className="w-3.5 h-3.5" strokeWidth={1.5} />
                  </Button>
                )}
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={async () => {
                    const exe = await pickCrowbarExe(t.dialogs.pickCrowbar);
                    if (exe) onOptionsChange({ ...options, crowbarPathOverride: exe });
                  }}
                >
                  {t.buildModal.browse}
                </Button>
              </div>
            </div>
          </section>

          {/* Toolchain */}
          {envInfo && (
            <section className="pt-5 border-t border-line-subtle space-y-2.5">
              <div className="flex items-center gap-2 text-xs font-medium text-fg-primary">
                <Wrench className="w-4 h-4 text-fg-muted" strokeWidth={1.5} />
                {t.buildModal.toolchainTitle}
              </div>
              <div className="grid grid-cols-3 gap-2">
                <StatusChip
                  label="studiomdl"
                  ok={Boolean(envInfo.studiomdlPath)}
                  sub={envInfo.studiomdlArch ?? undefined}
                  okLabel={t.buildModal.ready}
                  failLabel={t.buildModal.missing}
                />
                <StatusChip
                  label="vpk.exe"
                  ok={Boolean(envInfo.vpkToolPath)}
                  sub={envInfo.vpkToolArch ?? undefined}
                  okLabel={t.buildModal.ready}
                  failLabel={t.buildModal.missing}
                />
                <StatusChip
                  label="Crowbar"
                  ok={Boolean(envInfo.crowbarPath)}
                  okLabel={t.buildModal.ready}
                  failLabel={t.buildModal.missing}
                />
              </div>
              <div className="grid grid-cols-2 gap-2">
                <StatusChip
                  label={t.buildModal.preloadAssetLabel}
                  ok={envInfo.hasPreloadAssets}
                  okLabel={t.buildModal.ready}
                  failLabel={t.buildModal.missing}
                  failTone="warn"
                />
                <StatusChip
                  label={t.buildModal.spyFixesAssetLabel}
                  ok={envInfo.hasSpyIdleFixes}
                  okLabel={t.buildModal.ready}
                  failLabel={t.buildModal.missing}
                  failTone="warn"
                />
              </div>
            </section>
          )}
        </>
      )}

      {/* Progress */}
      {(building || progress) && !buildResult && !buildError && (
        <section className="pt-4 border-t border-line-subtle space-y-2">
          <div className="flex items-center justify-between text-xs gap-2">
            <span className="text-fg-primary flex items-center gap-2 min-w-0 truncate">
              {building && (
                <Loader2 className="w-3.5 h-3.5 animate-spin text-accent shrink-0" strokeWidth={1.5} />
              )}
              <span className="truncate">{progress?.message}</span>
            </span>
            <span className="font-mono tabular-nums text-fg-muted shrink-0">
              {Math.round(progress?.percent ?? 0)}%
            </span>
          </div>
          <div className="h-1.5 rounded-full bg-surface-active overflow-hidden">
            <div
              className="h-full bg-accent transition-[width] duration-200 ease-[var(--ease-studio)]"
              style={{ width: `${Math.min(100, Math.max(0, progress?.percent ?? 0))}%` }}
            />
          </div>
        </section>
      )}

      {/* Done */}
      {buildResult && (
        <div className="rounded-[8px] bg-status-ok-soft border border-status-ok-line p-4 space-y-3">
          <div className="flex items-center gap-2 text-sm font-medium text-status-ok">
            <CheckCircle2 className="w-4 h-4 shrink-0" strokeWidth={1.5} />
            {t.buildModal.doneTitle}
          </div>
          <div className="text-xs text-fg-secondary tabular-nums">
            {fmt(t.buildModal.doneStats, {
              classes: buildResult.classesCompiled.length,
              size: formatBytes(buildResult.vpkSizeBytes),
              time: `${(buildResult.durationMs / 1000).toFixed(1)}s`,
            })}
          </div>
          {buildResult.removedPreviousPaths && buildResult.removedPreviousPaths.length > 0 && (
            <div className="text-[11px] font-mono text-fg-secondary break-words">
              {fmt(t.buildModal.removedPreviousNote, {
                files: buildResult.removedPreviousPaths
                  .map((p) => p.split(/[\\/]/).pop() ?? p)
                  .join(', '),
              })}
            </div>
          )}
          {buildResult.classSources && buildResult.classSources.length > 0 && (
            <BuildPlanSummary
              title={t.buildModal.buildPlanDoneTitle}
              sources={buildResult.classSources}
              overrides={[]}
              getClassName={getClassName}
              labels={{
                stock: t.buildModal.sourceStock,
                fixed: t.buildModal.sourceFixed,
                hub: t.buildModal.sourceHub,
                hubSubMdls: t.buildModal.sourceHubSubMdls,
                skippedShort: t.buildModal.sourceSkippedShort,
                skippedTooltip: t.buildModal.sourceSkippedTooltip,
                standaloneBadge: t.buildModal.sourceStandaloneBadge,
                modifiedGroups: t.buildModal.sourceModifiedGroups,
                overridesTitle: t.buildModal.layerOverridesTitle,
                overrideEntry: t.buildModal.layerOverrideEntry,
              }}
              fmt={fmt}
            />
          )}
          <div className="flex flex-wrap gap-2">
            <Button variant="primary" size="sm" onClick={() => void onReloadViewport()}>
              <RefreshCw className="w-4 h-4" strokeWidth={1.5} />
              {t.buildModal.reloadViewport}
            </Button>
            <Button
              variant="secondary"
              size="sm"
              onClick={() => void revealInExplorer(buildResult.outputPath)}
            >
              <FolderOpen className="w-4 h-4 text-fg-muted" strokeWidth={1.5} />
              {t.buildModal.openFolder}
            </Button>
          </div>
        </div>
      )}

      {/* Error */}
      {buildError && (
        <div className="rounded-[8px] bg-status-err-soft border border-status-err-line p-4 space-y-1.5">
          <div className="text-xs font-medium text-status-err">
            {t.buildModal.errorTitle}
          </div>
          <div className="text-xs font-mono text-fg-primary break-words select-text">
            {buildError}
          </div>
          {!options.useX86Tools && /studiomdl\s*\(x64\)\s*failed/i.test(buildError) && (
            <div className="flex flex-wrap items-center justify-between gap-2 pt-1.5 border-t border-status-err-line/60">
              <span className="text-[11px] text-fg-secondary">{t.buildModal.tryX86Hint}</span>
              <Button
                variant="secondary"
                size="xs"
                disabled={building}
                onClick={() => {
                  onOptionsChange({ ...options, useX86Tools: true });
                  setTab('advanced');
                }}
              >
                {t.buildModal.useX86Tools}
              </Button>
            </div>
          )}
        </div>
      )}

      {/* Collapsible Logs */}
      {logs.length > 0 && (
        <section className="pt-4 border-t border-line-subtle">
          <div className="flex items-center justify-between gap-2">
            <button
              type="button"
              aria-expanded={showLogs}
              onClick={() => setShowLogs((v) => !v)}
              className="text-xs text-fg-secondary hover:text-fg-primary flex items-center gap-1.5 cursor-pointer tabular-nums"
            >
              <ChevronDown
                className={`w-3.5 h-3.5 transition-transform duration-150 ${
                  showLogs ? 'rotate-180' : ''
                }`}
                strokeWidth={1.5}
              />
              {showLogs ? t.buildModal.hideLogs : t.buildModal.showLogs} ({logs.length})
            </button>
            <Button variant="ghost" size="xs" onClick={() => void copyLogs()}>
              <Copy className="w-3.5 h-3.5 text-fg-muted" strokeWidth={1.5} />
              {t.importExport.copy}
            </Button>
          </div>
          <Collapsible open={showLogs}>
            <div className="pt-2">
              <LogViewer
                maxHeightClass="max-h-44"
                autoScroll={showLogs}
                entries={logs.map((l) => ({
                  level: l.level,
                  prefix: `[${l.source}]`,
                  text: l.line,
                }))}
              />
            </div>
          </Collapsible>
        </section>
      )}
    </ModalShell>
  );
}

function BuildPlanSummary({
  title,
  sources,
  overrides,
  getClassName,
  labels,
  fmt,
}: {
  title: string;
  sources: ClassBuildSource[];
  overrides: Array<{ cls: string; winner: string; overridden: string }>;
  getClassName: (id: string, fallback: string) => string;
  labels: {
    stock: string;
    fixed: string;
    hub: string;
    hubSubMdls: string;
    skippedShort: string;
    skippedTooltip: string;
    standaloneBadge: string;
    modifiedGroups: string;
    overridesTitle: string;
    overrideEntry: string;
  };
  fmt: (template: string, vars: Record<string, string | number>) => string;
}) {
  return (
    <div className="rounded-[8px] bg-surface-base border border-line-subtle px-3 py-2.5 space-y-2">
      <div className="flex items-center justify-between gap-2">
        <span className="text-[11px] font-medium text-fg-secondary">{title}</span>
        <span className="text-[11px] font-mono tabular-nums text-fg-muted">
          {sources.length}
        </span>
      </div>
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-1.5">
        {sources.map((src) => {
          const isFixed = src.sourceKind === 'fixed';
          const isHub = src.sourceKind === 'custom_hub';
          const isStock = src.sourceKind === 'stock';
          const sourceText = isStock
            ? labels.stock
            : isFixed
              ? src.sourceName === 'stock'
                ? labels.fixed
                : src.sourceName
              : src.sourceName;
          return (
            <div
              key={src.classId}
              className="px-2 py-1.5 rounded-[6px] bg-surface-overlay/70 border border-line-subtle/80 flex items-center justify-between gap-2 min-w-0"
              title={[
                src.sourceName,
                src.modifiedGroups > 0
                  ? fmt(labels.modifiedGroups, { count: src.modifiedGroups })
                  : '',
                src.standaloneModels.length > 0
                  ? src.standaloneModels.map((p) => p.split('/').pop() ?? p).join(', ')
                  : '',
                ...src.skippedPacks.map((s) =>
                  fmt(labels.skippedTooltip, { name: s.name, reason: s.reason })
                ),
              ]
                .filter(Boolean)
                .join(' · ')}
            >
              <span className="flex items-center gap-1.5 min-w-0 shrink-0">
                <Tf2ClassIcon
                  classId={src.classId}
                  className="w-3.5 h-3.5 shrink-0 text-fg-muted"
                />
                <span className="text-[11px] font-medium text-fg-primary truncate">
                  {getClassName(src.classId, src.classId)}
                </span>
                {src.modifiedGroups > 0 && (
                  <span className="w-1.5 h-1.5 rounded-full bg-accent shrink-0" />
                )}
              </span>
              <span className="flex items-center gap-1 min-w-0 justify-end">
                <span
                  className={`text-[11px] font-mono truncate max-w-[110px] ${
                    isStock
                      ? 'text-fg-muted'
                      : isFixed || isHub
                        ? 'text-accent-ink'
                        : 'text-fg-secondary'
                  }`}
                >
                  {sourceText}
                </span>
                {isFixed && (
                  <Badge tone="accent">{labels.fixed}</Badge>
                )}
                {isHub && (
                  <Badge tone="accent">
                    {src.hubSubMdlCount > 0
                      ? fmt(labels.hubSubMdls, { count: src.hubSubMdlCount })
                      : labels.hub}
                  </Badge>
                )}
                {src.standaloneModels.length > 0 && (
                  <Badge tone="ok">
                    {fmt(labels.standaloneBadge, { count: src.standaloneModels.length })}
                  </Badge>
                )}
                {src.skippedPacks.length > 0 && (
                  <Badge tone="warn">{labels.skippedShort}</Badge>
                )}
              </span>
            </div>
          );
        })}
      </div>
      {overrides.length > 0 && (
        <div className="pt-1.5 border-t border-line-subtle/70 text-[11px] text-fg-muted space-y-0.5">
          <div className="text-fg-secondary">{labels.overridesTitle}</div>
          {overrides.map((ov) => (
            <div key={ov.cls} className="font-mono break-words leading-snug">
              {fmt(labels.overrideEntry, {
                cls: getClassName(ov.cls, ov.cls),
                winner: ov.winner,
                overridden: ov.overridden,
              })}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

function OutputNameField({
  value,
  autoEnabled,
  suggestedName,
  disabled,
  label,
  autoToggleLabel,
  applyBtnLabel,
  hint,
  onChange,
  onApplySuggested,
  onToggleAuto,
}: {
  value: string;
  autoEnabled: boolean;
  suggestedName: string;
  disabled: boolean;
  label: string;
  autoToggleLabel: string;
  applyBtnLabel: string;
  hint: string;
  onChange: (next: string) => void;
  onApplySuggested: () => void;
  onToggleAuto: (next: boolean) => void;
}) {
  return (
    <div className="space-y-1.5">
      <div className="flex items-center justify-between gap-2">
        <span className="text-[11px] text-fg-muted">{label}</span>
        <div className="flex items-center gap-2">
          {!autoEnabled && value !== suggestedName && (
            <Button
              variant="accentGhost"
              size="xs"
              className="h-5 px-1.5 text-[11px]"
              disabled={disabled}
              onClick={onApplySuggested}
            >
              {applyBtnLabel}
            </Button>
          )}
          <label className="inline-flex items-center gap-1.5 text-[11px] text-fg-secondary cursor-pointer select-none">
            <span>{autoToggleLabel}</span>
            <Switch
              checked={autoEnabled}
              ariaLabel={autoToggleLabel}
              disabled={disabled}
              onChange={onToggleAuto}
            />
          </label>
        </div>
      </div>
      <input
        type="text"
        value={value}
        disabled={disabled}
        onChange={(e) => onChange(e.target.value)}
        className="w-full h-8 bg-surface-base border border-line-subtle hover:border-line-default rounded-[8px] px-2.5 text-xs font-mono text-fg-primary disabled:opacity-50"
      />
      {(autoEnabled || value !== suggestedName) && (
        <div className="text-[11px] text-fg-muted leading-snug truncate" title={suggestedName}>
          {autoEnabled ? hint : `${applyBtnLabel}: ${suggestedName}`}
        </div>
      )}
    </div>
  );
}

function ReplacePreviousRow({
  outputs,
  checked,
  disabled,
  labelTemplate,
  hint,
  fmt,
  onChange,
}: {
  outputs: LegacyStudioOutput[];
  checked: boolean;
  disabled: boolean;
  labelTemplate: string;
  hint: string;
  fmt: (template: string, vars: Record<string, string | number>) => string;
  onChange: (next: boolean) => void;
}) {
  if (outputs.length === 0) return null;
  return (
    <div className="rounded-[8px] bg-surface-base border border-line-subtle px-3 py-2 flex items-start justify-between gap-3">
      <div className="min-w-0 space-y-0.5">
        <div className="text-xs text-fg-primary font-mono break-words leading-snug">
          {fmt(labelTemplate, {
            files: outputs.map((o) => o.name).join(', '),
          })}
        </div>
        <div className="text-[11px] text-fg-muted leading-snug">{hint}</div>
      </div>
      <div className="pt-0.5 shrink-0">
        <Switch
          checked={checked}
          ariaLabel={fmt(labelTemplate, {
            files: outputs.map((o) => o.name).join(', '),
          })}
          disabled={disabled}
          onChange={onChange}
        />
      </div>
    </div>
  );
}

function ToggleRow({
  checked,
  onChange,
  title,
  desc,
  badge,
  muted,
  disabled,
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
  title: string;
  desc: string;
  badge?: ReactNode;
  muted?: boolean;
  disabled?: boolean;
}) {
  return (
    <div className={`flex items-start justify-between gap-4 py-2.5 ${muted || disabled ? 'opacity-70' : ''}`}>
      <div className="min-w-0 space-y-0.5">
        <div className="text-xs text-fg-primary leading-snug flex items-center gap-2 flex-wrap">
          <span>{title}</span>
          {badge}
        </div>
        <div className="text-[11px] text-fg-muted leading-snug">{desc}</div>
      </div>
      <div className="pt-0.5 shrink-0">
        <Switch checked={checked} ariaLabel={title} disabled={disabled} onChange={onChange} />
      </div>
    </div>
  );
}

function StatusChip({
  label,
  ok,
  sub,
  okLabel,
  failLabel,
  failTone = 'err',
}: {
  label: string;
  ok: boolean;
  sub?: string;
  okLabel: string;
  failLabel: string;
  failTone?: 'err' | 'warn';
}) {
  return (
    <div className="px-3 py-2 rounded-[8px] bg-surface-base border border-line-subtle flex items-center justify-between gap-2">
      <span className="font-mono text-xs text-fg-primary truncate">{label}</span>
      <Badge tone={ok ? 'ok' : failTone}>
        {ok ? `${okLabel}${sub ? ` · ${sub}` : ''}` : failLabel}
      </Badge>
    </div>
  );
}
