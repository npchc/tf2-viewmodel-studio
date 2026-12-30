import React from 'react';
import { Eye, EyeOff, Globe, Layers, RotateCcw } from 'lucide-react';
import { useI18n } from '../i18n';
import type { ExtraKeyMeta } from '../i18n/types';
import type { GroupSettings, ViewmodelRigPayload, WeaponGroupDef } from '../types';
import { Badge, Button, PrecisionSlider, Select, Switch } from './ui';

interface InspectorPanelProps {
  classId: string;
  groupDef: WeaponGroupDef | undefined;
  activeClassName?: string;
  settings: GroupSettings;
  rig: ViewmodelRigPayload | null;
  onChange: (next: GroupSettings) => void;
  onResetGroup: () => void;
  onResetPosition: () => void;
  onResetRotation: () => void;
  onApplyToClass?: () => void;
  onApplyToAllClasses?: () => void;
}

function isLivePreviewedKey(key: string): boolean {
  return (
    key === 'Remove_left_arm(y/n)' ||
    key === 'Remove_right_arm(y/n)' ||
    key === 'Instant_backstab_detection(y/n)' ||
    key.startsWith('Static_') ||
    key === 'More_static_idle(y/n)' ||
    (key.startsWith('Keep_') &&
      !key.includes('tracers') &&
      !key.includes('beam') &&
      !key.includes('flames'))
  );
}

const CATEGORY_ORDER: ExtraKeyMeta['category'][] = [
  'arms',
  'static',
  'keepVisible',
  'effects',
  'spy',
  'misc',
];

export const InspectorPanel: React.FC<InspectorPanelProps> = ({
  classId,
  groupDef,
  activeClassName,
  settings,
  rig,
  onChange,
  onResetGroup,
  onResetPosition,
  onResetRotation,
  onApplyToClass,
  onApplyToAllClasses,
}) => {
  const { t, uiMode, fmt, getGroupLabel, getExtraMeta } = useI18n();
  const extraKeys = groupDef?.extraKeys ?? Object.keys(settings.extra);

  const isPositionZero =
    Math.abs(settings.xPosition) <= 0.001 &&
    Math.abs(settings.yPosition) <= 0.001 &&
    Math.abs(settings.zPosition) <= 0.001;
  const isRotationZero =
    Math.abs(settings.xRotation) <= 0.001 &&
    Math.abs(settings.yRotation) <= 0.001 &&
    Math.abs(settings.zRotation) <= 0.001;

  const toggleExtra = (key: string) => {
    const cur = settings.extra[key] ?? 'n';
    onChange({
      ...settings,
      extra: {
        ...settings.extra,
        [key]: cur.toLowerCase() === 'y' ? 'n' : 'y',
      },
    });
  };

  const setExtraValue = (key: string, value: string) => {
    onChange({
      ...settings,
      extra: {
        ...settings.extra,
        [key]: value,
      },
    });
  };

  const groupedExtra = CATEGORY_ORDER.map((cat) => ({
    cat,
    keys: extraKeys.filter((k) => getExtraMeta(k).category === cat),
  })).filter((g) => g.keys.length > 0);

  const categoryTitles: Record<ExtraKeyMeta['category'], string> = {
    arms: t.inspector.catArms,
    static: t.inspector.catStatic,
    keepVisible: t.inspector.catKeepVisible,
    effects: t.inspector.catEffects,
    spy: t.inspector.catSpy,
    misc: t.inspector.catMisc,
  };

  const triangleCount = rig
    ? rig.armsModel.submeshes.reduce((a, m) => a + m.indices.length / 3, 0) +
      (rig.weaponModel?.submeshes.reduce((a, m) => a + m.indices.length / 3, 0) ?? 0)
    : 0;

  const groupTitle = groupDef
    ? getGroupLabel(classId, groupDef.tag, groupDef.label)
    : t.inspector.selectGroup;

  return (
    <aside className="flex-1 min-h-0 bg-surface-sunken flex flex-col overflow-hidden">
      {/* Header */}
      <div className="px-4 py-3 border-b border-line-subtle flex items-center justify-between gap-2 shrink-0">
        <div className="min-w-0">
          <div className="text-[13px] font-medium text-fg-primary truncate leading-snug">
            {groupTitle}
          </div>
          {uiMode === 'pro' && groupDef && (
            <div className="text-[11px] font-mono text-fg-muted truncate leading-tight">
              &amp;::{groupDef.tag}
            </div>
          )}
        </div>
        <Button
          variant="secondary"
          size="xs"
          onClick={onResetGroup}
          title={t.inspector.resetTooltip}
          className="h-7 px-2"
        >
          <RotateCcw className="w-3.5 h-3.5 text-fg-muted" strokeWidth={1.5} />
          <span>{t.inspector.reset}</span>
        </Button>
      </div>

      {/* Scrollable Controls */}
      <div className="flex-1 overflow-y-auto px-4 py-4 space-y-5">
        {/* Position */}
        <section className="space-y-3">
          <div className="flex items-center justify-between gap-2">
            <h3 className="text-xs font-medium text-fg-secondary">
              {t.inspector.positionTitle}
            </h3>
            <div className="flex items-center gap-2">
              <span className="text-[11px] font-mono text-fg-muted">
                {uiMode === 'pro' ? '$origin' : t.inspector.positionUnit}
              </span>
              <Button
                variant="ghost"
                size="xs"
                onClick={onResetPosition}
                disabled={isPositionZero}
                title={t.inspector.resetPositionTooltip}
                className="h-6 px-1.5"
              >
                <RotateCcw className="w-3 h-3" strokeWidth={1.5} />
                <span>{t.inspector.resetPosition}</span>
              </Button>
            </div>
          </div>
          <PrecisionSlider
            axis="x"
            label="X"
            hint={t.inspector.axisLeftRight}
            value={settings.xPosition}
            min={-30}
            max={30}
            step={0.5}
            decimals={1}
            resetLabel={t.inspector.resetAxis}
            onChange={(xPosition) => onChange({ ...settings, xPosition })}
          />
          <PrecisionSlider
            axis="y"
            label="Y"
            hint={t.inspector.axisCloserAway}
            value={settings.yPosition}
            min={-30}
            max={30}
            step={0.5}
            decimals={1}
            resetLabel={t.inspector.resetAxis}
            onChange={(yPosition) => onChange({ ...settings, yPosition })}
          />
          <PrecisionSlider
            axis="z"
            label="Z"
            hint={t.inspector.axisUpDown}
            value={settings.zPosition}
            min={-30}
            max={30}
            step={0.5}
            decimals={1}
            resetLabel={t.inspector.resetAxis}
            onChange={(zPosition) => onChange({ ...settings, zPosition })}
          />
        </section>

        {/* Rotation */}
        <section className="space-y-3 pt-4 border-t border-line-subtle">
          <div className="flex items-center justify-between gap-2">
            <h3 className="text-xs font-medium text-fg-secondary">
              {t.inspector.rotationTitle}
            </h3>
            <div className="flex items-center gap-2">
              <span className="text-[11px] font-mono text-fg-muted">
                {uiMode === 'pro' ? 'angles (YZX)' : t.inspector.rotationUnit}
              </span>
              <Button
                variant="ghost"
                size="xs"
                onClick={onResetRotation}
                disabled={isRotationZero}
                title={t.inspector.resetRotationTooltip}
                className="h-6 px-1.5"
              >
                <RotateCcw className="w-3 h-3" strokeWidth={1.5} />
                <span>{t.inspector.resetRotation}</span>
              </Button>
            </div>
          </div>
          <PrecisionSlider
            axis="x"
            label="X"
            hint={t.inspector.axisPitch}
            value={settings.xRotation}
            min={-90}
            max={90}
            step={0.5}
            decimals={1}
            unit="°"
            resetLabel={t.inspector.resetAxis}
            onChange={(xRotation) => onChange({ ...settings, xRotation })}
          />
          <PrecisionSlider
            axis="y"
            label="Y"
            hint={t.inspector.axisRoll}
            value={settings.yRotation}
            min={-90}
            max={90}
            step={0.5}
            decimals={1}
            unit="°"
            resetLabel={t.inspector.resetAxis}
            onChange={(yRotation) => onChange({ ...settings, yRotation })}
          />
          <PrecisionSlider
            axis="z"
            label="Z"
            hint={t.inspector.axisYaw}
            value={settings.zRotation}
            min={-90}
            max={90}
            step={0.5}
            decimals={1}
            unit="°"
            resetLabel={t.inspector.resetAxis}
            onChange={(zRotation) => onChange({ ...settings, zRotation })}
          />
        </section>

        {/* Batch Apply */}
        {(onApplyToClass || onApplyToAllClasses) && (
          <div className="pt-3 border-t border-line-subtle grid grid-cols-2 gap-1.5">
            {onApplyToClass && (
              <Button
                variant="secondary"
                size="xs"
                onClick={onApplyToClass}
                title={fmt(t.inspector.applyToClassHint, {
                  className: activeClassName ?? '',
                })}
                className="h-7 justify-center"
              >
                <Layers className="w-3.5 h-3.5 text-fg-muted" strokeWidth={1.5} />
                <span className="truncate">{t.inspector.applyToClass}</span>
              </Button>
            )}
            {onApplyToAllClasses && (
              <Button
                variant="accentGhost"
                size="xs"
                onClick={onApplyToAllClasses}
                title={t.inspector.applyToAllHint}
                className="h-7 justify-center"
              >
                <Globe className="w-3.5 h-3.5" strokeWidth={1.5} />
                <span className="truncate">{t.inspector.applyToAll}</span>
              </Button>
            )}
          </div>
        )}

        {/* Visibility & Behavior */}
        <section className="space-y-3 pt-4 border-t border-line-subtle">
          <h3 className="text-xs font-medium text-fg-secondary">
            {t.inspector.behaviorTitle}
          </h3>

          <button
            type="button"
            aria-pressed={settings.hidden}
            onClick={() => onChange({ ...settings, hidden: !settings.hidden })}
            title={t.inspector.hideViewmodelDesc}
            className={`w-full flex items-center justify-between px-3 py-2.5 rounded-[8px] border text-xs font-medium transition-[background-color,border-color,color,opacity,transform,scale] duration-150 ease-[var(--ease-studio)] active:scale-[0.98] cursor-pointer ${
              settings.hidden
                ? 'bg-status-err-soft border-status-err-line text-status-err'
                : 'bg-surface-base border-line-subtle text-fg-primary hover:bg-surface-overlay hover:border-line-default'
            }`}
          >
            <span className="flex items-center gap-2 min-w-0">
              {settings.hidden ? (
                <EyeOff className="w-4 h-4 shrink-0" strokeWidth={1.5} />
              ) : (
                <Eye className="w-4 h-4 text-fg-muted shrink-0" strokeWidth={1.5} />
              )}
              <span className="truncate">{t.inspector.hideViewmodel}</span>
            </span>
            <Badge tone={settings.hidden ? 'err' : 'neutral'}>
              {settings.hidden ? t.inspector.badgeOn : t.inspector.badgeOff}
            </Badge>
          </button>

          {groupedExtra.map(({ cat, keys }) => {
            const isKeepVisDisabled = cat === 'keepVisible' && !settings.hidden;
            return (
              <div key={cat} className="space-y-1.5 pt-2">
                <div className="text-[11px] font-medium text-fg-muted">
                  {categoryTitles[cat]}
                </div>
                {isKeepVisDisabled && (
                  <p className="text-[11px] text-fg-muted leading-snug">
                    {t.inspector.keepVisibleHint}
                  </p>
                )}
                <div
                  className={`divide-y divide-line-subtle border-y border-line-subtle ${
                    isKeepVisDisabled ? 'opacity-45' : ''
                  }`}
                >
                  {keys.map((key) => {
                    const val = settings.extra[key] ?? 'n';
                    const meta = getExtraMeta(key);

                    if (key.startsWith('Choose_normal_attack')) {
                      return (
                        <div
                          key={key}
                          title={uiMode === 'pro' ? `${meta.desc}\n(${key})` : meta.desc}
                          className="flex items-center justify-between gap-2 py-2.5"
                        >
                          <span className="text-xs text-fg-primary">
                            {t.inspector.normalAttackLabel}
                          </span>
                          <Select
                            value={val}
                            size="xs"
                            className="w-[152px] shrink-0"
                            ariaLabel={t.inspector.normalAttackLabel}
                            onChange={(next) => setExtraValue(key, next)}
                            options={[
                              { value: 'poke', label: t.inspector.attackPoke },
                              { value: 'horizontal_swipe', label: t.inspector.attackHorizontal },
                              { value: 'diagonal_swipe', label: t.inspector.attackDiagonal },
                            ]}
                          />
                        </div>
                      );
                    }

                    const checked = val.toLowerCase() === 'y';
                    const isLive = isLivePreviewedKey(key);

                    return (
                      <div
                        key={key}
                        title={uiMode === 'pro' ? `${meta.desc}\n(${key})` : meta.desc}
                        className="flex items-start justify-between gap-3 py-2"
                      >
                        <div className="min-w-0 flex-1 space-y-0.5">
                          <div className="flex items-center gap-1.5 flex-wrap">
                            <span className="text-xs text-fg-primary leading-snug">
                              {meta.label}
                            </span>
                            {uiMode === 'pro' && (
                              <Badge tone={isLive ? 'accent' : 'neutral'}>
                                {isLive ? t.inspector.badgeLive : t.inspector.badgeBuild}
                              </Badge>
                            )}
                          </div>
                          {uiMode === 'simple' && meta.desc && (
                            <p className="text-[11px] text-fg-muted leading-snug">
                              {meta.desc}
                            </p>
                          )}
                        </div>
                        <div className="pt-0.5 shrink-0">
                          <Switch
                            checked={checked}
                            ariaLabel={meta.label}
                            onChange={() => toggleExtra(key)}
                          />
                        </div>
                      </div>
                    );
                  })}
                </div>
              </div>
            );
          })}
        </section>
      </div>

      {/* Asset Diagnostics Footer (Pro mode) */}
      {uiMode === 'pro' && (
        <div className="px-4 py-2 border-t border-line-subtle bg-surface-void/60 text-[11px] font-mono text-fg-muted flex items-center justify-between gap-2 shrink-0">
          <span
            className="truncate"
            title={
              rig
                ? fmt(t.inspector.diagMinmodeSource, {
                    source:
                      rig.minmodeSource === 'items_game.txt'
                        ? t.inspector.diagMinmodeOfficial
                        : t.inspector.diagMinmodeDefault,
                  })
                : ''
            }
          >
            {rig ? rig.armsModel.sourceArchive : t.inspector.diagNoModel}
          </span>
          <span className="tabular-nums shrink-0">
            {triangleCount > 0
              ? fmt(t.inspector.diagTris, {
                  count: Math.round(triangleCount).toLocaleString(),
                })
              : '—'}
          </span>
        </div>
      )}
    </aside>
  );
};
