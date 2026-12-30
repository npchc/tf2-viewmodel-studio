import React, { useCallback, useEffect, useRef, useState } from 'react';
import {
  ChevronDown,
  ChevronUp,
  Eye,
  FlipHorizontal2,
  Ghost,
  LayoutTemplate,
  Minimize2,
  Move,
  Pause,
  Play,
  RefreshCw,
  Rotate3d,
  RotateCcw,
  Slash,
  SplitSquareHorizontal,
} from 'lucide-react';
import { useI18n } from '../i18n';
import type {
  AnimationRole,
  AspectRatioMode,
  BackdropMode,
  CameraSettings,
  CrosshairMode,
  DetectedTf2Graphics,
  GizmoMode,
  GraphicsMode,
  GroupSequenceRoles,
  GroupSettings,
  HudSourceInfo,
  SequenceSummary,
} from '../types';
import { ALL_BACKDROP_MODES, isMapBackdrop } from '../viewport/environment';
import { buildDetectedGraphicsSummary } from '../viewport/graphicsProfile';
import {
  evaluateHorsieLiveBehavior,
  VIEWMODEL_FOV_MAX,
  VIEWMODEL_FOV_MIN,
} from '../viewport/sourceMath';
import { Button, Collapsible, Popover, SegmentedControl, Select, Switch } from './ui';

const ANIM_BAR_COLLAPSED_KEY = 'tf2vm_anim_bar_collapsed';
const SPEED_STEPS = [0.25, 0.5, 1, 1.5] as const;

export interface ViewportTopBarProps {
  camera: CameraSettings;
  hudSources: HudSourceInfo[];
  hudLoading?: boolean;
  detectedGraphics: DetectedTf2Graphics | null;
  graphicsLoading?: boolean;
  graphicsError?: boolean;
  mapEnvLoading?: boolean;
  mapEnvError?: boolean;
  compareStock: boolean;
  canResetTransform: boolean;
  onRefreshGraphics: () => void;
  onToggleCompareStock: () => void;
  onResetTransform: () => void;
  onChange: (patch: Partial<CameraSettings>) => void;
}

export const ViewportTopBar: React.FC<ViewportTopBarProps> = ({
  camera,
  hudSources,
  hudLoading = false,
  detectedGraphics,
  graphicsLoading = false,
  graphicsError = false,
  mapEnvLoading = false,
  mapEnvError = false,
  compareStock,
  canResetTransform,
  onRefreshGraphics,
  onToggleCompareStock,
  onResetTransform,
  onChange,
}) => {
  const { t, uiMode, fmt } = useI18n();
  const [viewOpen, setViewOpen] = useState(false);
  const [graphicsOpen, setGraphicsOpen] = useState(false);

  const graphicsSummary = buildDetectedGraphicsSummary(detectedGraphics);
  const graphicsSourcesTitle = Array.from(
    new Set(graphicsSummary.map((e) => e.source))
  ).join('\n');

  const showGraphicsBody = uiMode === 'pro' || graphicsOpen;

  const backdropLabels: Record<BackdropMode, string> = {
    studio: t.viewport.backdropStudio,
    grid: t.viewport.backdropGrid,
    badwater: t.viewport.backdropBadwater,
    process: t.viewport.backdropProcess,
  };

  const crosshairLabels: Record<CrosshairMode, string> = {
    cross: t.viewport.crosshairCross,
    dot: t.viewport.crosshairDot,
    circle: t.viewport.crosshairCircle,
    none: t.viewport.crosshairNone,
  };

  const fovPct =
    ((camera.viewmodelFov - VIEWMODEL_FOV_MIN) /
      (VIEWMODEL_FOV_MAX - VIEWMODEL_FOV_MIN)) *
    100;

  return (
    <div className="@container relative z-30 h-11 px-2.5 border-b border-line-subtle bg-surface-base flex items-center justify-between gap-1.5 shrink-0">
      {/* Left: Gizmo + Reset Transform + FOV */}
      <div className="flex items-center gap-2 min-w-0 shrink-0">
        <div className="flex items-center gap-1 shrink-0">
          <SegmentedControl<GizmoMode>
            value={camera.gizmoMode}
            onChange={(gizmoMode) => onChange({ gizmoMode })}
            ariaLabel={t.viewport.gizmoModeAria}
            options={[
              {
                value: 'translate',
                label: <Move className="w-3.5 h-3.5" strokeWidth={1.5} />,
                title: t.viewport.gizmoMove,
                ariaLabel: t.viewport.gizmoMove,
              },
              {
                value: 'rotate',
                label: <Rotate3d className="w-3.5 h-3.5" strokeWidth={1.5} />,
                title: t.viewport.gizmoRotate,
                ariaLabel: t.viewport.gizmoRotate,
              },
              {
                value: 'off',
                label: <Slash className="w-3.5 h-3.5" strokeWidth={1.5} />,
                title: t.viewport.gizmoOff,
                ariaLabel: t.viewport.gizmoOff,
              },
            ]}
          />

          <Button
            variant="ghost"
            size="iconSm"
            disabled={!canResetTransform}
            title={t.viewport.resetTransform}
            aria-label={t.viewport.resetTransform}
            onClick={onResetTransform}
          >
            <RotateCcw className="w-3.5 h-3.5" strokeWidth={1.5} />
          </Button>
        </div>

        <div className="flex items-center gap-1 shrink-0">
          <span className="hidden @[560px]:inline text-xs text-fg-muted shrink-0">
            {t.viewport.fovLabel}
          </span>
          <div className="relative w-14 @[620px]:w-16 @[860px]:w-20 @[920px]:w-24 h-4 flex items-center">
            <div className="w-full h-1 rounded-full bg-surface-active overflow-hidden pointer-events-none">
              <div
                className="h-full bg-accent/85 rounded-full"
                style={{ width: `${Math.max(0, Math.min(100, fovPct))}%` }}
              />
            </div>
            <input
              type="range"
              min={VIEWMODEL_FOV_MIN}
              max={VIEWMODEL_FOV_MAX}
              step={1}
              value={camera.viewmodelFov}
              aria-label={t.viewport.fovLabel}
              onChange={(e) => onChange({ viewmodelFov: parseInt(e.target.value, 10) })}
              className="studio-range absolute inset-0 w-full h-full"
            />
          </div>
          <span className="text-xs font-mono tabular-nums text-fg-primary w-6 text-right shrink-0">
            {camera.viewmodelFov}
          </span>
        </div>
      </div>

      {/* Right: Unified Monochrome/Accent Quick Toggles + View Popover */}
      <div className="flex items-center gap-0.5 @[620px]:gap-1 shrink-0">
        <Button
          variant="ghost"
          size="sm"
          active={camera.showGhost}
          onClick={() => onChange({ showGhost: !camera.showGhost })}
          title={t.viewport.ghostTooltip}
          aria-pressed={camera.showGhost}
          aria-label={t.viewport.ghost}
          className="h-7 px-1.5 gap-1 @[900px]:px-2 @[900px]:gap-1.5"
        >
          <Ghost className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
          <span className="hidden @[780px]:inline">{t.viewport.ghost}</span>
        </Button>

        <Button
          variant="ghost"
          size="sm"
          active={compareStock}
          onClick={onToggleCompareStock}
          title={t.viewport.compareStockTooltip}
          aria-pressed={compareStock}
          aria-label={t.viewport.compareStock}
          className="h-7 px-1.5 gap-1 @[900px]:px-2 @[900px]:gap-1.5"
        >
          <SplitSquareHorizontal className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
          <span className="hidden @[780px]:inline">{t.viewport.compareStock}</span>
        </Button>

        <Button
          variant="ghost"
          size="sm"
          active={camera.minViewmodels}
          onClick={() => onChange({ minViewmodels: !camera.minViewmodels })}
          title={t.viewport.minmodeTooltip}
          aria-pressed={camera.minViewmodels}
          aria-label={t.viewport.minmode}
          className="h-7 px-1.5 gap-1 @[900px]:px-2 @[900px]:gap-1.5"
        >
          <Minimize2 className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
          <span className="hidden @[780px]:inline">{t.viewport.minmode}</span>
        </Button>

        <Button
          variant="ghost"
          size="sm"
          active={camera.flipViewmodels}
          onClick={() => onChange({ flipViewmodels: !camera.flipViewmodels })}
          title={t.viewport.flipTooltip}
          aria-pressed={camera.flipViewmodels}
          aria-label={t.viewport.flip}
          className="h-7 px-1.5 gap-1 @[900px]:px-2 @[900px]:gap-1.5"
        >
          <FlipHorizontal2 className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
          <span className="hidden @[780px]:inline">{t.viewport.flip}</span>
        </Button>

        <Button
          variant="ghost"
          size="sm"
          active={camera.showHud}
          onClick={() => onChange({ showHud: !camera.showHud })}
          title={t.viewport.hudTooltip}
          aria-pressed={camera.showHud}
          aria-label={t.viewport.hud}
          className="h-7 px-1.5 gap-1 @[900px]:px-2 @[900px]:gap-1.5"
        >
          <LayoutTemplate className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
          <span className="hidden @[780px]:inline">{t.viewport.hud}</span>
        </Button>

        <div className="w-[1px] h-4 bg-line-subtle mx-0.5 @[620px]:mx-1 shrink-0" aria-hidden="true" />

        <Popover
          open={viewOpen}
          onClose={() => setViewOpen(false)}
          widthClass="w-[272px]"
          trigger={
            <Button
              variant="secondary"
              size="sm"
              onClick={() => setViewOpen((v) => !v)}
              aria-expanded={viewOpen}
              className="h-7 px-2 gap-1"
            >
              <Eye className="w-3.5 h-3.5 text-fg-muted shrink-0" strokeWidth={1.5} />
              <span>{t.viewport.scenePopover}</span>
              <ChevronDown
                className={`w-3.5 h-3.5 text-fg-muted shrink-0 transition-transform duration-150 ${
                  viewOpen ? 'rotate-180' : ''
                }`}
                strokeWidth={1.5}
              />
            </Button>
          }
        >
          <div className="space-y-3">
            {/* Group 1: Picture */}
            <div className="space-y-3">
              <div className="text-[11px] font-medium text-fg-muted">
                {t.viewport.scenePictureSection}
              </div>

              {/* Team Skin (RED / BLU reserved strictly here & HUD) */}
              <div className="flex items-center justify-between gap-2">
                <span className="text-xs text-fg-secondary">{t.viewport.teamPalette}</span>
                <div className="inline-flex items-center p-0.5 rounded-[8px] bg-surface-sunken border border-line-subtle gap-0.5">
                  <button
                    type="button"
                    aria-pressed={camera.teamSkin === 0}
                    onClick={() => onChange({ teamSkin: 0 })}
                    className={`h-6 px-2.5 rounded-[6px] text-[11px] font-medium transition-colors cursor-pointer ${
                      camera.teamSkin === 0
                        ? 'bg-team-red text-fg-primary'
                        : 'text-fg-secondary hover:text-fg-primary'
                    }`}
                  >
                    {t.viewport.teamRed}
                  </button>
                  <button
                    type="button"
                    aria-pressed={camera.teamSkin === 1}
                    onClick={() => onChange({ teamSkin: 1 })}
                    className={`h-6 px-2.5 rounded-[6px] text-[11px] font-medium transition-colors cursor-pointer ${
                      camera.teamSkin === 1
                        ? 'bg-team-blu text-fg-primary'
                        : 'text-fg-secondary hover:text-fg-primary'
                    }`}
                  >
                    {t.viewport.teamBlu}
                  </button>
                </div>
              </div>

              {/* Aspect Ratio */}
              <div className="flex items-center justify-between gap-3">
                <span className="text-xs text-fg-secondary shrink-0">
                  {t.viewport.aspectRatio}
                </span>
                <Select<AspectRatioMode>
                  value={camera.aspectRatio}
                  size="xs"
                  className="w-[120px]"
                  ariaLabel={t.viewport.aspectRatio}
                  onChange={(aspectRatio) => onChange({ aspectRatio })}
                  options={[
                    { value: '16:9', label: '16:9' },
                    { value: '16:10', label: '16:10' },
                    { value: '4:3', label: '4:3' },
                    { value: '21:9', label: '21:9' },
                    { value: 'fill', label: t.viewport.aspectFill },
                  ]}
                />
              </div>

              {/* Crosshair */}
              <div className="space-y-1.5 pt-2 border-t border-line-subtle">
                <span className="text-xs text-fg-secondary">{t.viewport.crosshair}</span>
                <SegmentedControl<CrosshairMode>
                  fullWidth
                  size="xs"
                  value={camera.crosshair}
                  ariaLabel={t.viewport.crosshair}
                  onChange={(crosshair) => onChange({ crosshair })}
                  options={(['cross', 'dot', 'circle', 'none'] as CrosshairMode[]).map(
                    (mode) => ({ value: mode, label: crosshairLabels[mode] })
                  )}
                />
              </div>

              {/* HUD Source & Minmode */}
              <div className="space-y-2 pt-2 border-t border-line-subtle">
                <div className="flex items-center justify-between gap-2">
                  <span className="text-xs text-fg-secondary shrink-0">
                    {t.viewport.hudSource}
                  </span>
                  {hudLoading && (
                    <span className="text-[11px] text-fg-muted">{t.viewport.hudLoading}</span>
                  )}
                </div>
                <Select<string>
                  value={camera.hudSourceId}
                  size="xs"
                  className="w-full"
                  ariaLabel={t.viewport.hudSource}
                  onChange={(hudSourceId) => onChange({ hudSourceId, showHud: true })}
                  options={
                    hudSources.length > 0
                      ? hudSources.map((src) => ({
                          value: src.id,
                          label:
                            src.kind === 'stock'
                              ? t.viewport.hudStock
                              : `${src.name} [${t.viewport.hudCustomBadge}]`,
                        }))
                      : [{ value: 'stock', label: t.viewport.hudStock }]
                  }
                />
                <div className="flex items-center justify-between gap-2 pt-0.5">
                  <span className="text-[11px] text-fg-secondary">
                    {t.viewport.hudMinmode}
                  </span>
                  <Switch
                    checked={camera.hudMinmode}
                    onChange={(hudMinmode) => onChange({ hudMinmode, showHud: true })}
                    ariaLabel={t.viewport.hudMinmode}
                  />
                </div>
              </div>

              {/* Backdrop */}
              <div className="space-y-2 pt-2 border-t border-line-subtle">
                <div className="flex items-center justify-between gap-2">
                  <span className="text-xs text-fg-secondary">{t.viewport.backdrop}</span>
                  {mapEnvLoading && (
                    <span className="text-[11px] text-fg-muted">{t.viewport.mapEnvLoading}</span>
                  )}
                </div>
                <div className="grid grid-cols-2 gap-1">
                  {ALL_BACKDROP_MODES.map((mode) => {
                    const active = camera.backdrop === mode;
                    return (
                      <button
                        key={mode}
                        type="button"
                        aria-pressed={active}
                        onClick={() => onChange({ backdrop: mode })}
                        className={`h-7 px-1.5 rounded-[6px] text-[11px] font-medium border truncate transition-[background-color,border-color,color,opacity,transform,scale] duration-150 ease-[var(--ease-studio)] active:scale-[0.98] cursor-pointer ${
                          active
                            ? 'bg-accent-soft border-accent-line text-accent-ink'
                            : 'bg-surface-sunken border-line-subtle text-fg-secondary hover:text-fg-primary hover:bg-surface-overlay'
                        }`}
                      >
                        {backdropLabels[mode]}
                      </button>
                    );
                  })}
                </div>
                {isMapBackdrop(camera.backdrop) && mapEnvError && (
                  <div className="text-[11px] text-status-warn leading-snug">
                    {t.viewport.mapEnvError}
                  </div>
                )}
              </div>
            </div>

            {/* Group 2: Preview Graphics (expanded in Pro, collapsible in Simple) */}
            <div className="pt-2.5 border-t border-line-subtle">
              {uiMode === 'pro' ? (
                <div className="flex items-center justify-between gap-2">
                  <span className="text-[11px] font-medium text-fg-muted">
                    {t.viewport.sceneGraphicsToggle}
                  </span>
                  <button
                    type="button"
                    onClick={onRefreshGraphics}
                    disabled={graphicsLoading}
                    title={t.viewport.graphicsRefresh}
                    aria-label={t.viewport.graphicsRefresh}
                    className="w-5 h-5 inline-flex items-center justify-center rounded-[6px] text-fg-muted hover:text-fg-primary hover:bg-surface-overlay disabled:opacity-40 transition-colors cursor-pointer"
                  >
                    <RefreshCw
                      className={`w-3 h-3 ${graphicsLoading ? 'animate-spin' : ''}`}
                      strokeWidth={1.5}
                    />
                  </button>
                </div>
              ) : (
                <button
                  type="button"
                  onClick={() => setGraphicsOpen((v) => !v)}
                  aria-expanded={graphicsOpen}
                  className="w-[calc(100%+0.5rem)] h-6 px-1 -mx-1 rounded-[6px] flex items-center justify-between gap-2 text-[11px] font-medium text-fg-muted hover:text-fg-primary hover:bg-surface-overlay/60 transition-[background-color,border-color,color,opacity,transform,scale] duration-150 ease-[var(--ease-studio)] active:scale-[0.98] cursor-pointer"
                >
                  <span className="truncate">{t.viewport.sceneGraphicsToggle}</span>
                  <ChevronDown
                    className={`w-3.5 h-3.5 shrink-0 transition-transform duration-150 ${
                      graphicsOpen ? 'rotate-180' : ''
                    }`}
                    strokeWidth={1.5}
                  />
                </button>
              )}

              <Collapsible open={showGraphicsBody} className="-mx-1" innerClassName="px-1">
                <div className="space-y-1.5 pt-2 pb-0.5">
                  {uiMode === 'simple' && (
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-xs text-fg-secondary">
                        {t.viewport.graphicsMode}
                      </span>
                      <button
                        type="button"
                        onClick={onRefreshGraphics}
                        disabled={graphicsLoading}
                        title={t.viewport.graphicsRefresh}
                        aria-label={t.viewport.graphicsRefresh}
                        className="w-5 h-5 inline-flex items-center justify-center rounded-[6px] text-fg-muted hover:text-fg-primary hover:bg-surface-overlay disabled:opacity-40 transition-colors cursor-pointer"
                      >
                        <RefreshCw
                          className={`w-3 h-3 ${graphicsLoading ? 'animate-spin' : ''}`}
                          strokeWidth={1.5}
                        />
                      </button>
                    </div>
                  )}

                  <SegmentedControl<GraphicsMode>
                    fullWidth
                    size="xs"
                    value={camera.graphicsMode}
                    ariaLabel={t.viewport.graphicsMode}
                    onChange={(graphicsMode) => onChange({ graphicsMode })}
                    options={[
                      { value: 'auto', label: t.viewport.graphicsAuto },
                      { value: 'high', label: t.viewport.graphicsHigh },
                      { value: 'low', label: t.viewport.graphicsLow },
                    ]}
                  />
                  {camera.graphicsMode === 'auto' && (
                    <div className="space-y-0.5 pt-0.5">
                      <div
                        className={`text-[11px] font-mono leading-snug break-words ${
                          graphicsError ? 'text-status-err' : 'text-fg-muted'
                        }`}
                        title={graphicsSourcesTitle || undefined}
                      >
                        {graphicsError
                          ? t.viewport.graphicsError
                          : graphicsSummary.length > 0
                            ? graphicsSummary.map((e) => e.token).join(' · ')
                            : t.viewport.graphicsNoOverrides}
                      </div>
                      {!graphicsError && graphicsSummary.length > 0 && (
                        <div
                          className="text-[11px] text-fg-muted/80 truncate"
                          title={graphicsSourcesTitle}
                        >
                          {Array.from(new Set(graphicsSummary.map((e) => e.source))).join(', ')}
                        </div>
                      )}
                      {detectedGraphics?.warnings.some((w) => w.startsWith('mastercomfig')) && (
                        <div className="text-[11px] text-status-warn leading-snug">
                          {fmt(t.viewport.graphicsMastercomfigNote, {
                            preset: detectedGraphics.mastercomfigPreset ?? 'modules.cfg',
                          })}
                        </div>
                      )}
                    </div>
                  )}
                </div>
              </Collapsible>
            </div>
          </div>
        </Popover>
      </div>
    </div>
  );
};

export interface AnimationBottomBarProps {
  sequences: SequenceSummary[];
  roles: GroupSequenceRoles | undefined;
  groupSettings: GroupSettings;
  activeSequence: string;
  frame: number;
  numFrames: number;
  fps: number;
  playing: boolean;
  playbackSpeed: number;
  onSelectSequence: (seq: string, autoPlay?: boolean) => void;
  onFrameChange: (frame: number) => void;
  onTogglePlay: () => void;
  onSpeedChange: (speed: number) => void;
}

export const AnimationBottomBar: React.FC<AnimationBottomBarProps> = ({
  sequences,
  roles,
  groupSettings,
  activeSequence,
  frame,
  numFrames,
  fps,
  playing,
  playbackSpeed,
  onSelectSequence,
  onFrameChange,
  onTogglePlay,
  onSpeedChange,
}) => {
  const { t, uiMode, fmt } = useI18n();
  const [collapsed, setCollapsed] = useState<boolean>(() => {
    try {
      return localStorage.getItem(ANIM_BAR_COLLAPSED_KEY) === '1';
    } catch {
      return false;
    }
  });
  const pillsRef = useRef<HTMLDivElement>(null);
  const [pillsOverflow, setPillsOverflow] = useState({ left: false, right: false });

  const updatePillsOverflow = useCallback(() => {
    const el = pillsRef.current;
    if (!el) {
      setPillsOverflow((prev) =>
        prev.left || prev.right ? { left: false, right: false } : prev
      );
      return;
    }
    const left = el.scrollLeft > 1;
    const right = el.scrollLeft + el.clientWidth < el.scrollWidth - 1;
    setPillsOverflow((prev) =>
      prev.left === left && prev.right === right ? prev : { left, right }
    );
  }, []);

  const handleSetCollapsed = (next: boolean) => {
    setCollapsed(next);
    try {
      localStorage.setItem(ANIM_BAR_COLLAPSED_KEY, next ? '1' : '0');
    } catch {
      // ignore storage errors
    }
  };

  const handleCycleSpeed = () => {
    const idx = SPEED_STEPS.findIndex((s) => Math.abs(s - playbackSpeed) < 0.01);
    const next = SPEED_STEPS[(idx + 1) % SPEED_STEPS.length];
    onSpeedChange(next);
  };

  const maxFrame = Math.max(0, numFrames - 1);
  const clampedFrame = Math.min(frame, maxFrame);
  const progressPct = maxFrame > 0 ? (clampedFrame / maxFrame) * 100 : 0;
  const fullFrameText = fmt(t.viewport.frameCounter, {
    cur: clampedFrame,
    max: maxFrame,
    fps: Math.round(fps),
  });
  const compactFrameText = `${clampedFrame}/${maxFrame}`;

  const allQuickButtons: {
    role: AnimationRole;
    label: string;
    seq: string | null | undefined;
  }[] = [
    { role: 'idle', label: t.roles.idle, seq: roles?.idle },
    { role: 'draw', label: t.roles.draw, seq: roles?.draw },
    { role: 'attack', label: t.roles.attack, seq: roles?.attack },
    { role: 'secondaryAttack', label: t.roles.secondaryAttack, seq: roles?.secondaryAttack },
    { role: 'reload', label: t.roles.reload, seq: roles?.reload },
    { role: 'backstabReady', label: t.roles.backstabReady, seq: roles?.backstabReady },
    { role: 'backstab', label: t.roles.backstab, seq: roles?.backstab },
  ];
  const quickButtons = allQuickButtons.filter((b) => Boolean(b.seq));
  const quickButtonsKey = quickButtons.map((b) => b.role).join(',');
  useEffect(() => {
    if (collapsed) return;
    updatePillsOverflow();
    const el = pillsRef.current;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(updatePillsOverflow);
    observer.observe(el);
    return () => observer.disconnect();
  }, [collapsed, quickButtonsKey, uiMode, updatePillsOverflow]);

  const pillsMaskImage =
    pillsOverflow.left && pillsOverflow.right
      ? 'linear-gradient(to right, transparent, black 16px, black calc(100% - 20px), transparent)'
      : pillsOverflow.right
        ? 'linear-gradient(to right, black calc(100% - 24px), transparent)'
        : pillsOverflow.left
          ? 'linear-gradient(to right, transparent, black 16px)'
          : undefined;

  const activeQuick = quickButtons.find(
    (b) => b.seq!.toLowerCase() === activeSequence.toLowerCase()
  );
  const collapsedLabel = activeQuick
    ? uiMode === 'pro'
      ? `${activeQuick.label} · ${activeSequence}`
      : activeQuick.label
    : activeSequence || '—';

  if (collapsed) {
    return (
      <div className="h-7 px-2.5 border-t border-line-subtle bg-surface-base flex items-center justify-between gap-2 shrink-0">
        <div className="flex items-center gap-2 min-w-0">
          <Button
            variant="ghost"
            size="iconSm"
            onClick={onTogglePlay}
            disabled={maxFrame === 0}
            title={t.viewport.playPause}
            aria-label={t.viewport.playPause}
            className="h-5 w-5 rounded-[6px]"
          >
            {playing ? (
              <Pause className="w-3 h-3" strokeWidth={1.5} />
            ) : (
              <Play className="w-3 h-3" strokeWidth={1.5} />
            )}
          </Button>
          <span
            className="text-[11px] font-medium text-fg-secondary truncate"
            title={collapsedLabel}
          >
            {collapsedLabel}
          </span>
        </div>

        <div className="flex items-center gap-2 shrink-0">
          <span
            className="text-[11px] font-mono tabular-nums text-fg-muted shrink-0"
            title={fullFrameText}
          >
            {compactFrameText}
          </span>
          <Button
            variant="ghost"
            size="iconSm"
            onClick={() => handleSetCollapsed(false)}
            title={t.viewport.expandAnimBar}
            aria-label={t.viewport.expandAnimBar}
            className="h-5 w-5 rounded-[6px]"
          >
            <ChevronUp className="w-3.5 h-3.5" strokeWidth={1.5} />
          </Button>
        </div>
      </div>
    );
  }

  return (
    <div className="@container h-10 px-2.5 border-t border-line-subtle bg-surface-base flex items-center gap-2 shrink-0">
      <Button
        variant="secondary"
        size="iconSm"
        onClick={onTogglePlay}
        disabled={maxFrame === 0}
        title={t.viewport.playPause}
        aria-label={t.viewport.playPause}
      >
        {playing ? (
          <Pause className="w-3.5 h-3.5" strokeWidth={1.5} />
        ) : (
          <Play className="w-3.5 h-3.5" strokeWidth={1.5} />
        )}
      </Button>

      {quickButtons.length > 0 && (
        <div
          ref={pillsRef}
          onScroll={updatePillsOverflow}
          style={
            pillsMaskImage
              ? { maskImage: pillsMaskImage, WebkitMaskImage: pillsMaskImage }
              : undefined
          }
          className="flex items-center gap-1 overflow-x-auto min-w-0 shrink max-w-[62%] [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
          role="group"
          aria-label={t.viewport.animRole}
        >
          {quickButtons.map((btn) => {
            const seqName = btn.seq!;
            const isActive = activeSequence.toLowerCase() === seqName.toLowerCase();
            const behavior = evaluateHorsieLiveBehavior(
              btn.role,
              groupSettings,
              seqName
            );

            return (
              <button
                key={btn.role}
                type="button"
                aria-pressed={isActive}
                onClick={() => onSelectSequence(seqName, true)}
                title={uiMode === 'pro' ? seqName : btn.label}
                className={`h-7 px-1.5 @[640px]:px-2 rounded-[8px] text-[11px] @[640px]:text-xs font-medium flex items-center gap-1 @[640px]:gap-1.5 border whitespace-nowrap shrink-0 transition-[background-color,border-color,color,opacity,transform,scale] duration-150 ease-[var(--ease-studio)] active:scale-[0.98] cursor-pointer ${
                  isActive
                    ? 'bg-accent-soft border-accent-line text-accent-ink'
                    : 'bg-surface-sunken border-line-subtle text-fg-secondary hover:text-fg-primary hover:bg-surface-overlay'
                }`}
              >
                <span>{btn.label}</span>
                {!behavior.visible && (
                  <span className="w-1.5 h-1.5 rounded-full bg-status-err shrink-0" aria-hidden="true" />
                )}
                {behavior.visible && behavior.frozenToIdle && (
                  <span className="w-1.5 h-1.5 rounded-full bg-status-warn shrink-0" aria-hidden="true" />
                )}
              </button>
            );
          })}
        </div>
      )}

      {uiMode === 'pro' && sequences.length > 0 && (
        <Select
          value={activeSequence}
          size="xs"
          mono
          placement="top"
          className="w-36 hidden xl:block shrink-0"
          ariaLabel={t.viewport.allSequences}
          onChange={(seq) => onSelectSequence(seq, true)}
          options={sequences.map((s) => ({
            value: s.name,
            label: `${s.name} (${s.numFrames}f)`,
          }))}
        />
      )}

      <div className="relative flex-1 min-w-[44px] h-4 flex items-center">
        <div className="w-full h-1 rounded-full bg-surface-active overflow-hidden pointer-events-none">
          <div
            className="h-full bg-accent/85 rounded-full"
            style={{ width: `${progressPct}%` }}
          />
        </div>
        <input
          type="range"
          min={0}
          max={maxFrame}
          step={1}
          value={clampedFrame}
          aria-label={t.viewport.timelineAria}
          onChange={(e) => onFrameChange(parseInt(e.target.value, 10))}
          disabled={maxFrame === 0}
          className="studio-range absolute inset-0 w-full h-full"
        />
      </div>

      <button
        type="button"
        onClick={handleCycleSpeed}
        title={t.viewport.speedTooltip}
        aria-label={`${t.viewport.speedTooltip}: ${playbackSpeed}x`}
        className="h-6 min-w-[38px] px-1.5 rounded-[6px] bg-surface-sunken hover:bg-surface-overlay border border-line-subtle text-[11px] font-mono tabular-nums text-fg-secondary hover:text-fg-primary transition-[background-color,border-color,color,opacity,transform,scale] duration-150 ease-[var(--ease-studio)] active:scale-[0.98] cursor-pointer shrink-0"
      >
        {playbackSpeed}x
      </button>

      <div
        className="text-[11px] font-mono tabular-nums text-fg-muted hidden md:block shrink-0 text-right"
        title={fullFrameText}
      >
        <span className="@[920px]:hidden">{compactFrameText}</span>
        <span className="hidden @[920px]:inline">{fullFrameText}</span>
      </div>

      <Button
        variant="ghost"
        size="iconSm"
        onClick={() => handleSetCollapsed(true)}
        title={t.viewport.collapseAnimBar}
        aria-label={t.viewport.collapseAnimBar}
      >
        <ChevronDown className="w-3.5 h-3.5" strokeWidth={1.5} />
      </Button>
    </div>
  );
};
