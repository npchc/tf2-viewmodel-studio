import { RotateCcw } from 'lucide-react';
import { useI18n } from '../i18n';
import type { CameraSettings, HudPreviewPayload, ViewmodelRigPayload } from '../types';
import type { ArmRemovalSide, LiveHorsiePreviewState } from '../viewport/sourceMath';
import { Tf2HudOverlay } from './Tf2HudOverlay';
import { Button } from './ui';

export interface ViewportOverlaysProps {
  cameraSettings: CameraSettings;
  frameWidth: number;
  frameHeight: number;
  effectiveHFov: number;
  rig: ViewmodelRigPayload | null;
  classId: string;
  classNameLabel: string;
  weaponLabel: string;
  hudData: HudPreviewPayload | null;
  liveBehavior: LiveHorsiePreviewState;
  removeArmSide: ArmRemovalSide;
  loading: boolean;
  error: string | null;
  compareStock?: boolean;
  modelPicker?: React.ReactNode;
  companionPicker?: React.ReactNode;
  onRetry?: () => void;
}

export function ViewportOverlays({
  cameraSettings,
  frameWidth,
  frameHeight,
  effectiveHFov,
  rig,
  classId,
  classNameLabel,
  weaponLabel,
  hudData,
  liveBehavior,
  removeArmSide,
  loading,
  error,
  compareStock = false,
  modelPicker,
  companionPicker,
  onRetry,
}: ViewportOverlaysProps) {
  const { t, uiMode, fmt } = useI18n();

  const roleLabel = t.roles[liveBehavior.role] ?? liveBehavior.role;
  const localizedStatus =
    liveBehavior.statusKind === 'hidden'
      ? fmt(t.viewport.statusHidden, { role: roleLabel })
      : liveBehavior.statusKind === 'keptVisible'
        ? fmt(t.viewport.statusKeptVisible, { role: roleLabel })
        : liveBehavior.statusKind === 'static'
          ? liveBehavior.role === 'idle'
            ? t.viewport.statusStaticIdle
            : fmt(t.viewport.statusStatic, { role: roleLabel })
          : null;

  const isMinmodeFallback =
    cameraSettings.minViewmodels && rig !== null && rig.minmodeSource !== 'items_game.txt';

  const hasActiveFlags =
    cameraSettings.minViewmodels ||
    cameraSettings.flipViewmodels ||
    removeArmSide !== 'none';

  const customAnimSource =
    rig?.animSourceArchive?.startsWith('custom/')
      ? rig.animSourceArchive.slice('custom/'.length)
      : null;

  const showTelemetry = uiMode === 'pro' || hasActiveFlags || customAnimSource !== null;

  return (
    <>
      {cameraSettings.showHud && (
        <div className="absolute inset-0 overflow-hidden isolate z-0 pointer-events-none">
          <Tf2HudOverlay
            classId={classId}
            classNameLabel={classNameLabel}
            weaponLabel={weaponLabel}
            teamSkin={cameraSettings.teamSkin}
            frameWidth={frameWidth}
            frameHeight={frameHeight}
            hudData={hudData}
          />
        </div>
      )}

      {cameraSettings.crosshair !== 'none' && (
        <div className="pointer-events-none absolute inset-0 z-10 flex items-center justify-center" aria-hidden="true">
          {cameraSettings.crosshair === 'dot' && (
            <div className="w-1.5 h-1.5 rounded-full bg-status-ok ring-1 ring-black/60" />
          )}
          {cameraSettings.crosshair === 'cross' && (
            <div className="relative w-5 h-5">
              <div className="absolute left-1/2 top-0 -translate-x-1/2 w-[2px] h-1.5 bg-status-ok ring-1 ring-black/40" />
              <div className="absolute left-1/2 bottom-0 -translate-x-1/2 w-[2px] h-1.5 bg-status-ok ring-1 ring-black/40" />
              <div className="absolute top-1/2 left-0 -translate-y-1/2 h-[2px] w-1.5 bg-status-ok ring-1 ring-black/40" />
              <div className="absolute top-1/2 right-0 -translate-y-1/2 h-[2px] w-1.5 bg-status-ok ring-1 ring-black/40" />
            </div>
          )}
          {cameraSettings.crosshair === 'circle' && (
            <div className="w-6 h-6 rounded-full border border-status-ok/90 flex items-center justify-center ring-1 ring-black/40">
              <div className="w-1 h-1 rounded-full bg-status-ok" />
            </div>
          )}
        </div>
      )}

      {compareStock && (
        <div className="pointer-events-none absolute bottom-3 left-1/2 -translate-x-1/2 z-20">
          <div className="animate-studio-badge bg-accent-soft border border-accent-line text-accent-ink text-[11px] font-medium px-2.5 py-0.5 rounded-[6px] whitespace-nowrap">
            {t.viewport.compareStockBadge}
          </div>
        </div>
      )}

      {!compareStock && localizedStatus && (
        <div className="pointer-events-none absolute bottom-3 left-1/2 -translate-x-1/2 z-20">
          <div
            className={`animate-studio-badge px-3 py-1 rounded-[6px] text-xs font-medium border ${
              !liveBehavior.visible
                ? 'bg-surface-void/88 border-status-err-line text-status-err'
                : 'bg-surface-void/88 border-accent-line text-accent-ink'
            }`}
          >
            {localizedStatus}
          </div>
        </div>
      )}

      {(showTelemetry || modelPicker || companionPicker) && (
        <div className="pointer-events-none absolute top-2.5 left-3 z-20 flex flex-col items-start gap-1.5 max-w-[calc(100%-24px)]">
          {showTelemetry && (
            <div className="pointer-events-none flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[11px] font-mono text-fg-secondary bg-surface-void/72 px-2.5 py-1 rounded-[6px] border border-line-subtle tabular-nums">
              {uiMode === 'pro' && (
                <>
                  <span className="text-fg-primary">
                    {cameraSettings.aspectRatio === 'fill'
                      ? `${frameWidth}×${frameHeight}`
                      : cameraSettings.aspectRatio}
                  </span>
                  <span className="text-fg-muted/60">·</span>
                  <span>FOV {cameraSettings.viewmodelFov}</span>
                  <span className="text-fg-muted/60">·</span>
                  <span className="text-fg-muted">hFOV {effectiveHFov.toFixed(1)}°</span>
                </>
              )}
              {cameraSettings.minViewmodels && rig && (
                <>
                  {uiMode === 'pro' && <span className="text-fg-muted/60">·</span>}
                  <span
                    className={`pointer-events-auto ${isMinmodeFallback ? 'text-status-warn' : 'text-accent-ink'}`}
                    title={isMinmodeFallback ? t.viewport.minmodeDefaultWarn : rig.minmodeSource}
                  >
                    {uiMode === 'pro'
                      ? `MIN [${rig.minmodeOffset.join(' ')}]${isMinmodeFallback ? '*' : ''}`
                      : t.viewport.minmode}
                  </span>
                </>
              )}
              {cameraSettings.flipViewmodels && (
                <>
                  {(uiMode === 'pro' || (cameraSettings.minViewmodels && rig)) && (
                    <span className="text-fg-muted/60">·</span>
                  )}
                  <span className="text-fg-primary">{t.viewport.flip}</span>
                </>
              )}
              {removeArmSide !== 'none' && (
                <>
                  {(uiMode === 'pro' ||
                    (cameraSettings.minViewmodels && rig) ||
                    cameraSettings.flipViewmodels) && (
                    <span className="text-fg-muted/60">·</span>
                  )}
                  <span className="text-status-warn">
                    {removeArmSide === 'right'
                      ? t.viewport.statusArmRight
                      : t.viewport.statusArmLeft}
                  </span>
                </>
              )}
              {customAnimSource && (
                <>
                  {(uiMode === 'pro' || hasActiveFlags) && (
                    <span className="text-fg-muted/60">·</span>
                  )}
                  <span
                    className="pointer-events-auto text-accent-ink truncate max-w-[200px]"
                    title={fmt(t.viewport.animSourceTooltip, { source: customAnimSource })}
                  >
                    {fmt(t.viewport.animSourceCustom, { source: customAnimSource })}
                  </span>
                </>
              )}
            </div>
          )}
          {(modelPicker || companionPicker) && (
            <div className="pointer-events-auto flex flex-wrap items-center gap-1.5">
              {modelPicker}
              {companionPicker}
            </div>
          )}
        </div>
      )}

      {loading && (
        <div className="animate-studio-fade absolute inset-0 z-30 bg-surface-void/52 flex items-center justify-center">
          <div className="flex items-center gap-2.5 px-3.5 py-2 rounded-[8px] bg-surface-raised border border-line-default text-xs text-fg-primary shadow-[0_8px_24px_rgba(0,0,0,0.45)]">
            <span className="w-3.5 h-3.5 rounded-full border-2 border-accent border-t-transparent animate-spin" />
            <span>{t.viewport.loading}</span>
          </div>
        </div>
      )}

      {error && !loading && (
        <div className="absolute inset-0 z-30 bg-surface-void/82 flex items-center justify-center p-6">
          <div className="max-w-md w-full rounded-[12px] bg-surface-raised border border-status-err-line p-4 space-y-3">
            <div className="space-y-1">
              <div className="text-sm font-medium text-status-err">{t.viewport.noModel}</div>
              <div className="font-mono text-xs text-fg-secondary break-words leading-relaxed select-text">
                {error}
              </div>
            </div>
            {onRetry && (
              <div className="flex justify-end pt-1 border-t border-line-subtle">
                <Button variant="secondary" size="sm" onClick={onRetry}>
                  <RotateCcw className="w-3.5 h-3.5" strokeWidth={1.5} />
                  {t.viewport.retry}
                </Button>
              </div>
            )}
          </div>
        </div>
      )}
    </>
  );
}
