import React from 'react';
import {
  AlertTriangle,
  Bookmark,
  Download,
  FileText,
  FolderOpen,
  Globe,
  Keyboard,
  Layers,
  RotateCcw,
  Settings,
  SlidersHorizontal,
  Upload,
} from 'lucide-react';
import {
  extractCameraPatchFromDetected,
  patchDiffersFromCamera,
  summarizeDetectedVm,
} from '../cameraConfig';
import { useI18n, type Language, type UiMode } from '../i18n';
import type {
  CameraSettings,
  DetectedTf2Graphics,
  DetectedViewmodelSettings,
  Tf2InstallInfo,
} from '../types';
import { VIEWMODEL_FOV_MAX, VIEWMODEL_FOV_MIN } from '../viewport/sourceMath';
import { Button, ModalShell, PrecisionSlider, Switch } from './ui';

interface SettingsModalProps {
  open?: boolean;
  camera: CameraSettings;
  installInfo: Tf2InstallInfo | null;
  includeCustom: boolean;
  detectedGraphics?: DetectedTf2Graphics | null;
  activeClassId?: string | null;
  activeClassLabel?: string;
  onCameraChange: (patch: Partial<CameraSettings>) => void;
  onApplyDetectedVm?: (patch: Partial<CameraSettings>, toastMsg: string) => void;
  onResetCamera: () => void;
  onPickFolder: () => Promise<void>;
  onToggleCustom: () => Promise<void>;
  onOpenImport: () => void;
  onOpenExport: () => void;
  onOpenPresets: () => void;
  onOpenShortcuts: () => void;
  onExportCompatReport?: () => Promise<void> | void;
  onClose: () => void;
}

export const SettingsModal: React.FC<SettingsModalProps> = ({
  open = true,
  camera,
  installInfo,
  includeCustom,
  detectedGraphics,
  activeClassId,
  activeClassLabel,
  onCameraChange,
  onApplyDetectedVm,
  onResetCamera,
  onPickFolder,
  onToggleCustom,
  onOpenImport,
  onOpenExport,
  onOpenPresets,
  onOpenShortcuts,
  onExportCompatReport,
  onClose,
}) => {
  const { language, setLanguage, uiMode, setUiMode, t, fmt } = useI18n();

  const globalVm: DetectedViewmodelSettings = {
    viewmodelFov: detectedGraphics?.viewmodelFov ?? null,
    fovDesired: detectedGraphics?.fovDesired ?? null,
    minViewmodels: detectedGraphics?.minViewmodels ?? null,
    flipViewmodels: detectedGraphics?.flipViewmodels ?? null,
    rDrawviewmodel: detectedGraphics?.rDrawviewmodel ?? null,
  };
  const globalPatch = extractCameraPatchFromDetected(globalVm);
  const hasGlobalVm = Object.keys(globalPatch).length > 0;
  const globalDiffers = hasGlobalVm && patchDiffersFromCamera(globalPatch, camera);
  const globalInfo = summarizeDetectedVm(
    globalVm,
    t.settings.detectedVmMinOn,
    t.settings.detectedVmFlipOn
  );

  const classVm =
    activeClassId && detectedGraphics?.viewmodelByClass
      ? detectedGraphics.viewmodelByClass[activeClassId] ?? null
      : null;
  const classPatch = extractCameraPatchFromDetected(classVm);
  const hasClassVm = Object.keys(classPatch).length > 0;
  const classDiffers = hasClassVm && patchDiffersFromCamera(classPatch, camera);
  const classInfo = classVm
    ? summarizeDetectedVm(classVm, t.settings.detectedVmMinOn, t.settings.detectedVmFlipOn)
    : null;

  const hiddenVmSource =
    classVm?.rDrawviewmodel != null
      ? classVm.rDrawviewmodel.value === false
        ? classVm.rDrawviewmodel.source
        : null
      : globalVm.rDrawviewmodel?.value === false
        ? globalVm.rDrawviewmodel.source
        : null;

  const langOptions: { id: Language; label: string; native: string }[] = [
    { id: 'ru', label: 'RU', native: 'Русский' },
    { id: 'en', label: 'EN', native: 'English' },
  ];

  const modeOptions: { id: UiMode; title: string; desc: string }[] = [
    { id: 'simple', title: t.settings.uiModeSimple, desc: t.settings.uiModeSimpleDesc },
    { id: 'pro', title: t.settings.uiModePro, desc: t.settings.uiModeProDesc },
  ];

  return (
    <ModalShell
      open={open}
      onClose={onClose}
      title={t.settings.title}
      icon={<Settings className="w-4 h-4" strokeWidth={1.5} />}
      maxWidth="max-w-xl"
      closeAriaLabel={t.settings.close}
      footer={
        <>
          <span />
          <Button variant="secondary" size="sm" onClick={onClose}>
            {t.settings.close}
          </Button>
        </>
      }
    >
      {/* Language */}
      <section className="space-y-2.5">
        <div className="flex items-center gap-2 text-xs font-medium text-fg-primary">
          <Globe className="w-4 h-4 text-fg-muted" strokeWidth={1.5} />
          {t.settings.language}
        </div>
        <p className="text-xs text-fg-muted leading-snug">{t.settings.languageDesc}</p>
        <div className="grid grid-cols-2 gap-2">
          {langOptions.map((opt) => {
            const active = language === opt.id;
            return (
              <button
                key={opt.id}
                type="button"
                aria-pressed={active}
                onClick={() => setLanguage(opt.id)}
                className={`h-10 px-3 rounded-[8px] border text-left flex items-center justify-between transition-colors cursor-pointer ${
                  active
                    ? 'bg-accent-soft border-accent-line text-accent-ink'
                    : 'bg-surface-base border-line-subtle text-fg-secondary hover:bg-surface-overlay hover:text-fg-primary'
                }`}
              >
                <span className="text-[13px] font-medium">{opt.native}</span>
                <span className="text-[11px] font-mono opacity-80">{opt.label}</span>
              </button>
            );
          })}
        </div>
      </section>

      {/* UI Mode */}
      <section className="space-y-2.5 pt-5 border-t border-line-subtle">
        <div className="flex items-center gap-2 text-xs font-medium text-fg-primary">
          <SlidersHorizontal className="w-4 h-4 text-fg-muted" strokeWidth={1.5} />
          {t.settings.uiMode}
        </div>
        <div className="grid grid-cols-2 gap-2">
          {modeOptions.map((opt) => {
            const active = uiMode === opt.id;
            return (
              <button
                key={opt.id}
                type="button"
                aria-pressed={active}
                onClick={() => setUiMode(opt.id)}
                className={`p-3 rounded-[8px] border text-left transition-colors cursor-pointer ${
                  active
                    ? 'bg-accent-soft border-accent-line text-fg-primary'
                    : 'bg-surface-base border-line-subtle text-fg-secondary hover:bg-surface-overlay hover:text-fg-primary'
                }`}
              >
                <div className="text-[13px] font-medium">{opt.title}</div>
                <div className="text-xs text-fg-muted mt-1 leading-snug">
                  {opt.desc}
                </div>
              </button>
            );
          })}
        </div>
      </section>

      {/* Camera Defaults */}
      <section className="space-y-3.5 pt-5 border-t border-line-subtle">
        <div className="flex items-center justify-between gap-2">
          <h3 className="text-xs font-medium text-fg-primary">
            {t.settings.cameraSection}
          </h3>
          <Button variant="ghost" size="xs" onClick={onResetCamera}>
            <RotateCcw className="w-3.5 h-3.5 text-fg-muted" strokeWidth={1.5} />
            {t.settings.resetCamera}
          </Button>
        </div>

        <PrecisionSlider
          label={uiMode === 'pro' ? t.settings.viewmodelFov : t.settings.viewmodelFovSimple}
          value={camera.viewmodelFov}
          min={VIEWMODEL_FOV_MIN}
          max={VIEWMODEL_FOV_MAX}
          step={1}
          defaultValue={70}
          decimals={0}
          unit="°"
          resetLabel={t.inspector.resetAxis}
          onChange={(viewmodelFov) => onCameraChange({ viewmodelFov })}
        />

        {uiMode === 'pro' && (
          <div className="space-y-1">
            <PrecisionSlider
              label={t.settings.fovDesired}
              value={Math.max(75, Math.min(90, camera.fovDesired))}
              min={75}
              max={90}
              step={1}
              defaultValue={90}
              decimals={0}
              unit="°"
              resetLabel={t.inspector.resetAxis}
              onChange={(fovDesired) => onCameraChange({ fovDesired })}
            />
            <p className="text-[11px] text-fg-muted">{t.settings.fovDesiredHint}</p>
          </div>
        )}

        {(hasGlobalVm || hasClassVm || hiddenVmSource) && (
          <div className="rounded-[8px] bg-surface-base border border-line-subtle px-3 py-2.5 space-y-2">
            {(hasGlobalVm || hasClassVm) && (
              <div className="space-y-1.5">
                <div className="text-xs font-medium text-fg-primary">
                  {t.settings.detectedVmTitle}
                </div>
                {hasGlobalVm && (
                  <div className="text-[11px] text-fg-muted leading-snug">
                    {globalInfo.summary.length > 0 ? `${globalInfo.summary.join(' · ')} · ` : ''}
                    {fmt(t.settings.detectedVmSources, {
                      sources: globalInfo.sources.join(', '),
                    })}
                  </div>
                )}
                {hasClassVm && classInfo && activeClassLabel && (
                  <div className="text-[11px] text-fg-secondary leading-snug">
                    {activeClassLabel}:{' '}
                    {classInfo.summary.length > 0 ? `${classInfo.summary.join(' · ')} · ` : ''}
                    {classInfo.sources.join(', ')}
                  </div>
                )}
                <div className="flex flex-wrap gap-2 pt-0.5">
                  {hasGlobalVm && (
                    <Button
                      variant={globalDiffers ? 'primary' : 'secondary'}
                      size="xs"
                      className="h-7"
                      disabled={!globalDiffers}
                      onClick={() => {
                        if (onApplyDetectedVm) {
                          onApplyDetectedVm(globalPatch, t.settings.detectedVmAppliedToast);
                        } else {
                          onCameraChange(globalPatch);
                        }
                      }}
                    >
                      {t.settings.detectedVmApplyGlobal}
                    </Button>
                  )}
                  {hasClassVm && activeClassLabel && (
                    <Button
                      variant={classDiffers ? 'secondary' : 'ghost'}
                      size="xs"
                      className="h-7"
                      disabled={!classDiffers}
                      onClick={() => {
                        const msg = fmt(t.settings.detectedVmClassAppliedToast, {
                          class: activeClassLabel,
                        });
                        if (onApplyDetectedVm) {
                          onApplyDetectedVm(classPatch, msg);
                        } else {
                          onCameraChange(classPatch);
                        }
                      }}
                    >
                      {fmt(t.settings.detectedVmApplyClass, { class: activeClassLabel })}
                    </Button>
                  )}
                </div>
              </div>
            )}
            {hiddenVmSource && (
              <div className="flex items-start gap-2 rounded-[6px] bg-status-warn-soft border border-status-warn-line px-2.5 py-2 text-[11px] text-status-warn leading-snug">
                <AlertTriangle className="w-3.5 h-3.5 shrink-0 mt-0.5" strokeWidth={1.5} />
                <span>
                  {fmt(t.settings.detectedVmHiddenWarn, {
                    source: hiddenVmSource.replace(/^tf\/cfg\//, ''),
                  })}
                </span>
              </div>
            )}
          </div>
        )}
      </section>

      {/* TF2 Path & Custom Overlay */}
      <section className="space-y-3 pt-5 border-t border-line-subtle">
        <h3 className="text-xs font-medium text-fg-primary">
          {t.settings.tf2Section}
        </h3>

        <div className="flex items-center justify-between gap-3 py-2 border-y border-line-subtle">
          <div className="min-w-0">
            <div className="text-[11px] text-fg-muted">{t.settings.tf2Path}</div>
            <div
              title={installInfo?.tf2Root ?? undefined}
              className="text-xs font-mono text-fg-primary truncate mt-0.5"
            >
              {installInfo?.tf2Root ?? '—'}
            </div>
          </div>
          <Button variant="secondary" size="sm" onClick={() => void onPickFolder()}>
            <FolderOpen className="w-4 h-4 text-fg-muted" strokeWidth={1.5} />
            {t.settings.changeFolder}
          </Button>
        </div>

        <div className="flex items-center justify-between gap-3">
          <div className="min-w-0">
            <div className="text-xs text-fg-primary flex items-center gap-2">
              <Layers className="w-4 h-4 text-fg-muted shrink-0" strokeWidth={1.5} />
              <span>{t.settings.customOverlayToggle}</span>
              {installInfo && (
                <span className="text-[11px] font-mono text-fg-muted tabular-nums">
                  ({installInfo.customVpks.length})
                </span>
              )}
            </div>
            <p className="text-[11px] text-fg-muted mt-0.5 leading-snug pl-6">
              {t.settings.customOverlayHint}
            </p>
          </div>
          <Switch
            size="md"
            checked={includeCustom}
            ariaLabel={t.settings.customOverlayToggle}
            onChange={() => void onToggleCustom()}
          />
        </div>
      </section>

      {/* Workspace Tools */}
      <section className="space-y-2.5 pt-5 border-t border-line-subtle">
        <h3 className="text-xs font-medium text-fg-primary">
          {t.settings.toolsSection}
        </h3>
        <div className="grid grid-cols-2 gap-2">
          <Button
            variant="secondary"
            size="md"
            className="justify-start"
            onClick={() => {
              onClose();
              onOpenPresets();
            }}
          >
            <Bookmark className="w-4 h-4 text-fg-muted" strokeWidth={1.5} />
            <span className="truncate">{t.settings.openPresets}</span>
          </Button>
          <Button
            variant="secondary"
            size="md"
            className="justify-start"
            onClick={() => {
              onClose();
              onOpenImport();
            }}
          >
            <Upload className="w-4 h-4 text-fg-muted" strokeWidth={1.5} />
            <span className="truncate">{t.settings.openImport}</span>
          </Button>
          <Button
            variant="secondary"
            size="md"
            className="justify-start"
            onClick={() => {
              onClose();
              onOpenExport();
            }}
          >
            <Download className="w-4 h-4 text-fg-muted" strokeWidth={1.5} />
            <span className="truncate">{t.settings.openExport}</span>
          </Button>
          <Button
            variant="secondary"
            size="md"
            className="justify-start"
            onClick={() => {
              onClose();
              onOpenShortcuts();
            }}
          >
            <Keyboard className="w-4 h-4 text-fg-muted" strokeWidth={1.5} />
            <span className="truncate">{t.settings.openShortcuts}</span>
          </Button>
          {onExportCompatReport && installInfo && (
            <Button
              variant="secondary"
              size="md"
              className="justify-start col-span-2"
              onClick={() => void onExportCompatReport()}
            >
              <FileText className="w-4 h-4 text-fg-muted" strokeWidth={1.5} />
              <span className="truncate">{t.settings.exportCompatReport}</span>
            </Button>
          )}
        </div>
      </section>
    </ModalShell>
  );
};
