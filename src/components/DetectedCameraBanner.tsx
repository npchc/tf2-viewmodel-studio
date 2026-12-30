import React from 'react';
import { SlidersHorizontal } from 'lucide-react';
import { summarizeDetectedVm } from '../cameraConfig';
import { useI18n } from '../i18n';
import type { DetectedTf2Graphics, DetectedViewmodelSettings } from '../types';
import { Button } from './ui';

export interface DetectedCameraBannerProps {
  detected: DetectedTf2Graphics;
  onApply: () => void;
  onDismiss: () => void;
}

export const DetectedCameraBanner: React.FC<DetectedCameraBannerProps> = ({
  detected,
  onApply,
  onDismiss,
}) => {
  const { t } = useI18n();

  const vm: DetectedViewmodelSettings = {
    viewmodelFov: detected.viewmodelFov ?? null,
    fovDesired: detected.fovDesired ?? null,
    minViewmodels: detected.minViewmodels ?? null,
    flipViewmodels: detected.flipViewmodels ?? null,
    rDrawviewmodel: detected.rDrawviewmodel ?? null,
  };
  const { summary, sources } = summarizeDetectedVm(
    vm,
    t.settings.detectedVmMinOn,
    t.settings.detectedVmFlipOn
  );
  const summaryText = summary.join(' · ');
  const sourcesText = sources.join(', ');
  const detailsTitle = [
    ...summary,
    ...(sourcesText ? [sourcesText] : []),
  ].join(' · ');

  return (
    <div
      role="status"
      className="@container animate-studio-slide-down bg-surface-base border-b border-line-subtle px-3 py-1.5 flex items-center justify-between gap-2.5 flex-nowrap shrink-0"
    >
      <div className="flex items-center gap-2 min-w-0 flex-1">
        <SlidersHorizontal
          className="w-3.5 h-3.5 text-accent-ink/80 shrink-0"
          strokeWidth={1.5}
          aria-hidden="true"
        />
        <div className="flex flex-col @[760px]:flex-row @[760px]:items-baseline @[760px]:gap-2 min-w-0 flex-1">
          <span className="text-xs font-medium text-fg-primary truncate @[760px]:shrink-0 leading-snug">
            {t.detectedBanner.title}
          </span>
          {(summaryText || sourcesText) && (
            <span
              title={detailsTitle}
              className={`text-[11px] font-mono text-fg-muted truncate leading-snug ${
                summaryText ? '' : 'hidden @[640px]:inline'
              }`}
            >
              {summaryText}
              {sourcesText && (
                <span className="hidden @[640px]:inline">
                  {summaryText ? ' · ' : ''}
                  {sourcesText}
                </span>
              )}
            </span>
          )}
        </div>
      </div>
      <div className="flex items-center gap-1.5 shrink-0 flex-nowrap">
        <Button variant="primary" size="xs" onClick={onApply}>
          {t.detectedBanner.apply}
        </Button>
        <Button variant="ghost" size="xs" onClick={onDismiss}>
          {t.detectedBanner.dismiss}
        </Button>
      </div>
    </div>
  );
};
