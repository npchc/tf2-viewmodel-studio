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
import { isTauriRuntime } from '../api';
import { useI18n } from '../i18n';
import type { PresetScope, StoredPreset, Tf2InstallInfo } from '../types';
import { PresetSwitcher } from './PresetSwitcher';
import { BrandMark, Button } from './ui';
import { WindowControls } from './WindowControls';

export interface StudioHeaderProps {
  installInfo: Tf2InstallInfo | null;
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
  windowMaximized?: boolean;
  windowFocused?: boolean;
}

export function StudioHeader({
  installInfo,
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
  windowMaximized = false,
  windowFocused = true,
}: StudioHeaderProps) {
  const { t, fmt, uiMode } = useI18n();
  const inTauri = isTauriRuntime();

  return (
    <header
      data-tauri-drag-region
      className={`h-12 pl-3 ${
        inTauri ? 'pr-0' : 'pr-3'
      } border-b border-line-subtle bg-surface-base flex items-center shrink-0 z-40 select-none`}
    >
      {/* Left: Sidebar Toggle + Flat Brand Mark */}
      <div className="flex items-center gap-2 min-w-0 h-full">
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

        <div
          data-tauri-drag-region
          className={`flex items-center gap-2.5 min-w-0 h-full pr-2 transition-opacity duration-150 ${
            windowFocused ? 'opacity-100' : 'opacity-75'
          }`}
        >
          <BrandMark className="w-6 h-6 text-fg-primary shrink-0 pointer-events-none" />
          <div className="flex items-center gap-2 min-w-0 pointer-events-none">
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

      {/* Draggable Spacer */}
      <div data-tauri-drag-region className="flex-1 h-full min-w-2" />

      {/* Right: Focused Action Bar + Native-style Window Controls */}
      <div className="flex items-center h-full shrink-0">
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

        {inTauri && (
          <>
            <div className="w-[1px] h-5 bg-line-subtle ml-2" aria-hidden="true" />
            <WindowControls isMaximized={windowMaximized} isFocused={windowFocused} />
          </>
        )}
      </div>
    </header>
  );
}
