import {
  Hammer,
  HelpCircle,
  PanelLeftClose,
  PanelLeftOpen,
  PanelRightClose,
  PanelRightOpen,
  Settings,
  Undo2,
} from 'lucide-react';
import { useI18n } from '../i18n';
import type { PresetScope, StoredPreset, Tf2InstallInfo } from '../types';
import { PresetSwitcher } from './PresetSwitcher';
import { BrandMark, Button } from './ui';

export interface StudioHeaderProps {
  installInfo: Tf2InstallInfo | null;
  includeCustom: boolean;
  sidebarOpen: boolean;
  inspectorOpen: boolean;
  canBuild: boolean;
  canOpenPresets: boolean;
  vpkDirty: boolean;
  hasUndo: boolean;
  undoCount?: number;
  userPresets: StoredPreset[];
  activePreset: StoredPreset | null;
  activePresetDirty: boolean;
  onToggleSidebar: () => void;
  onToggleInspector: () => void;
  onLocateTf2: () => void;
  onUndo: () => void;
  onSelectPreset: (preset: StoredPreset) => void;
  onUpdateActivePreset: () => void;
  onCreatePreset: (params: {
    name: string;
    scope: PresetScope;
    includeCamera: boolean;
  }) => void;
  onRenamePreset: (preset: StoredPreset, newName: string) => void;
  onDeletePreset: (id: string) => void;
  onCopyPresetCode: (preset: StoredPreset) => Promise<void> | void;
  onResetAllToStock: () => void;
  onOpenPresets: () => void;
  onOpenBuild: () => void;
  onOpenSettings: () => void;
  onOpenShortcuts: () => void;
}

export function StudioHeader({
  installInfo,
  includeCustom,
  sidebarOpen,
  inspectorOpen,
  canBuild,
  canOpenPresets,
  vpkDirty,
  hasUndo,
  undoCount,
  userPresets,
  activePreset,
  activePresetDirty,
  onToggleSidebar,
  onToggleInspector,
  onUndo,
  onSelectPreset,
  onUpdateActivePreset,
  onCreatePreset,
  onRenamePreset,
  onDeletePreset,
  onCopyPresetCode,
  onResetAllToStock,
  onOpenPresets,
  onOpenBuild,
  onOpenSettings,
  onOpenShortcuts,
}: StudioHeaderProps) {
  const { t, fmt, uiMode } = useI18n();

  return (
    <header className="h-12 px-3 border-b border-line-subtle bg-surface-base flex items-center justify-between gap-3 shrink-0 z-40">
      {/* Left: Sidebar Toggle + Flat Brand Mark */}
      <div className="flex items-center gap-2 min-w-0">
        {installInfo && (
          <Button
            variant="ghost"
            size="icon"
            onClick={onToggleSidebar}
            title={sidebarOpen ? t.app.collapseSidebar : t.app.expandSidebar}
            aria-label={sidebarOpen ? t.app.collapseSidebar : t.app.expandSidebar}
            aria-pressed={sidebarOpen}
          >
            {sidebarOpen ? (
              <PanelLeftClose className="w-4 h-4" strokeWidth={1.5} />
            ) : (
              <PanelLeftOpen className="w-4 h-4" strokeWidth={1.5} />
            )}
          </Button>
        )}

        <div className="flex items-center gap-2.5 min-w-0">
          <BrandMark className="w-6 h-6 text-fg-primary shrink-0" />
          <div className="flex items-center gap-2 min-w-0">
            <h1 className="text-[13px] font-medium text-fg-primary truncate">
              {t.app.name}
            </h1>
            {uiMode === 'pro' && (
              <span className="hidden lg:inline-flex items-center px-1.5 py-0.5 rounded-[6px] bg-surface-overlay border border-line-subtle text-[11px] font-mono text-fg-muted leading-none shrink-0">
                {t.app.subtitlePro}
              </span>
            )}
          </div>
        </div>
      </div>

      {/* Center: Compact TF2 Status */}
      {installInfo && (
        <div className="hidden sm:flex items-center justify-center min-w-0">
          <button
            type="button"
            onClick={onOpenSettings}
            title={installInfo.tf2Root}
            className="h-7 px-2.5 rounded-[8px] bg-surface-sunken hover:bg-surface-overlay border border-line-subtle text-xs text-fg-secondary hover:text-fg-primary flex items-center gap-2 max-w-[260px] truncate transition-colors duration-150 cursor-pointer"
          >
            <span className="w-1.5 h-1.5 rounded-full bg-status-ok shrink-0" aria-hidden="true" />
            <span className="truncate">{t.app.tf2Connected}</span>
            {includeCustom && installInfo.customVpks.length > 0 && (
              <span className="text-[11px] font-mono text-fg-muted tabular-nums shrink-0">
                +{installInfo.customVpks.length}
              </span>
            )}
          </button>
        </div>
      )}

      {/* Right: Focused Action Bar */}
      <div className="flex items-center gap-1.5 shrink-0">
        {installInfo && (
          <>
            {hasUndo && (
              <Button
                variant="secondary"
                size="sm"
                onClick={onUndo}
                title={
                  undoCount && undoCount > 1
                    ? fmt(t.app.undoCountTooltip, { count: undoCount })
                    : t.app.undoTooltip
                }
              >
                <Undo2 className="w-4 h-4 text-accent-ink" strokeWidth={1.5} />
                <span className="hidden md:inline">{t.app.undo}</span>
              </Button>
            )}

            <PresetSwitcher
              disabled={!canOpenPresets}
              userPresets={userPresets}
              activePreset={activePreset}
              activePresetDirty={activePresetDirty}
              onSelectPreset={onSelectPreset}
              onUpdateActivePreset={onUpdateActivePreset}
              onCreatePreset={onCreatePreset}
              onRenamePreset={onRenamePreset}
              onDeletePreset={onDeletePreset}
              onCopyPresetCode={onCopyPresetCode}
              onResetAllToStock={onResetAllToStock}
              onOpenPresetsModal={onOpenPresets}
            />

            <div className="w-[1px] h-5 bg-line-subtle mx-0.5 hidden md:block" aria-hidden="true" />

            <Button
              variant="primary"
              size="sm"
              disabled={!canBuild}
              onClick={onOpenBuild}
              title={vpkDirty ? t.app.unbuiltChanges : t.app.buildModTooltip}
              className="px-3"
            >
              <Hammer className="w-4 h-4" strokeWidth={1.5} />
              <span>{t.app.buildMod}</span>
              {vpkDirty && (
                <span
                  className="w-1.5 h-1.5 rounded-full bg-fg-primary shrink-0"
                  aria-hidden="true"
                />
              )}
            </Button>
          </>
        )}

        <Button
          variant="ghost"
          size="icon"
          onClick={onOpenSettings}
          title={t.app.settings}
          aria-label={t.app.settings}
        >
          <Settings className="w-4 h-4" strokeWidth={1.5} />
        </Button>

        <Button
          variant="ghost"
          size="icon"
          onClick={onOpenShortcuts}
          title={t.app.shortcuts}
          aria-label={t.app.shortcuts}
        >
          <HelpCircle className="w-4 h-4" strokeWidth={1.5} />
        </Button>

        {installInfo && (
          <Button
            variant="ghost"
            size="icon"
            onClick={onToggleInspector}
            title={inspectorOpen ? t.app.collapseInspector : t.app.expandInspector}
            aria-label={inspectorOpen ? t.app.collapseInspector : t.app.expandInspector}
            aria-pressed={inspectorOpen}
          >
            {inspectorOpen ? (
              <PanelRightClose className="w-4 h-4" strokeWidth={1.5} />
            ) : (
              <PanelRightOpen className="w-4 h-4" strokeWidth={1.5} />
            )}
          </Button>
        )}
      </div>
    </header>
  );
}
