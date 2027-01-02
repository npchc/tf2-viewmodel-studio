import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { open, save } from '@tauri-apps/plugin-dialog';
import type {
  AnimVpkInfo,
  BuildLogEvent,
  BuildProgressEvent,
  BuildRequest,
  BuildResult,
  BuildStatusSnapshot,
  ClassCatalog,
  CompilerEnvInfo,
  DetectedTf2Graphics,
  GroupSettings,
  HudPreviewPayload,
  HudSourceInfo,
  HudTextureAsset,
  MapEnvironmentPayload,
  SequenceKeyframesPayload,
  Tf2InstallInfo,
  ViewmodelRigPayload,
  VpkWeaponEntry,
  WorkspaceState,
} from './types';

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export async function detectTf2(): Promise<Tf2InstallInfo | null> {
  return invoke<Tf2InstallInfo | null>('detect_tf2');
}

export async function mountTf2(
  tf2Root: string,
  includeCustom: boolean,
  outputVpkName?: string | null
): Promise<Tf2InstallInfo> {
  return invoke<Tf2InstallInfo>('mount_tf2', {
    tf2Root,
    includeCustom,
    outputVpkName: outputVpkName ?? null,
  });
}

export async function getCatalog(): Promise<ClassCatalog[]> {
  return invoke<ClassCatalog[]>('get_catalog');
}

export async function loadViewmodelRig(params: {
  classId: string;
  armsMdl: string;
  weaponMdl: string | null;
  teamSkin: number;
}): Promise<ViewmodelRigPayload> {
  return invoke<ViewmodelRigPayload>('load_viewmodel_rig_cmd', params);
}

export async function loadSequenceKeyframes(params: {
  armsMdl: string;
  weaponMdl: string | null;
  sequence: string | null;
}): Promise<SequenceKeyframesPayload> {
  return invoke<SequenceKeyframesPayload>('load_sequence_keyframes_cmd', params);
}

export async function listVpkWeapons(): Promise<VpkWeaponEntry[]> {
  return invoke<VpkWeaponEntry[]>('list_vpk_weapons');
}

export async function detectTf2Graphics(params?: {
  rescanCustom?: boolean;
  includeCustom?: boolean;
  outputVpkName?: string | null;
}): Promise<DetectedTf2Graphics> {
  return invoke<DetectedTf2Graphics>('detect_tf2_graphics_cmd', {
    rescanCustom: params?.rescanCustom ?? false,
    includeCustom: params?.includeCustom ?? true,
    outputVpkName: params?.outputVpkName ?? null,
  });
}

export async function listInstalledHuds(): Promise<HudSourceInfo[]> {
  return invoke<HudSourceInfo[]>('list_installed_huds_cmd');
}

export async function loadHudPreview(
  hudId: string,
  minmode: boolean
): Promise<HudPreviewPayload> {
  return invoke<HudPreviewPayload>('load_hud_preview_cmd', { hudId, minmode });
}

export async function loadClassEmblems(): Promise<Record<string, HudTextureAsset>> {
  return invoke<Record<string, HudTextureAsset>>('load_class_emblems_cmd');
}

export async function loadMapEnvironment(
  mapId: string
): Promise<MapEnvironmentPayload> {
  return invoke<MapEnvironmentPayload>('load_map_environment_cmd', { mapId });
}

export async function parseHorsieFile(
  content: string
): Promise<Record<string, GroupSettings>> {
  return invoke<Record<string, GroupSettings>>('parse_horsie_file', { content });
}

export async function exportHorsieFile(
  classId: string,
  groups: Record<string, GroupSettings>,
  originalTemplate: string | null
): Promise<string> {
  return invoke<string>('export_horsie_file', {
    classId,
    groups,
    originalTemplate,
  });
}

export async function pickTf2Folder(title?: string): Promise<string | null> {
  const selected = await open({
    directory: true,
    multiple: false,
    title: title ?? 'Select Team Fortress 2 Root Folder (contains tf/)',
  });
  return typeof selected === 'string' ? selected : null;
}

export async function openHorsieSettingsDialog(title?: string): Promise<{
  path: string;
  content: string;
} | null> {
  const selected = await open({
    multiple: false,
    title: title ?? 'Open Horsie settings_<class>.txt',
    filters: [{ name: 'Horsie Settings', extensions: ['txt'] }],
  });
  if (typeof selected !== 'string') return null;
  const content = await invoke<string>('read_text_file', { path: selected });
  return { path: selected, content };
}

export async function saveHorsieSettingsDialog(
  defaultFilename: string,
  content: string,
  title?: string
): Promise<string | null> {
  const target = await save({
    defaultPath: defaultFilename,
    title: title ?? 'Save Horsie settings_<class>.txt',
    filters: [{ name: 'Horsie Settings', extensions: ['txt'] }],
  });
  if (!target) return null;
  await invoke('write_text_file', { path: target, content });
  return target;
}

export async function inspectCompilerEnv(params: {
  outputVpkName: string | null;
  outputDir: string | null;
  crowbarOverride: string | null;
  useX86Tools: boolean;
}): Promise<CompilerEnvInfo> {
  return invoke<CompilerEnvInfo>('inspect_compiler_env', params);
}

export async function inspectAnimVpk(path: string): Promise<AnimVpkInfo> {
  return invoke<AnimVpkInfo>('inspect_anim_vpk', { path });
}

export async function startVpkBuild(request: BuildRequest): Promise<number> {
  return invoke<number>('start_vpk_build', { request });
}

export async function getVpkBuildStatus(): Promise<BuildStatusSnapshot> {
  return invoke<BuildStatusSnapshot>('get_vpk_build_status');
}

export async function cancelVpkBuild(): Promise<void> {
  return invoke<void>('cancel_vpk_build');
}

export async function clearDecompileCache(): Promise<number> {
  return invoke<number>('clear_decompile_cache_cmd');
}

export async function exportCompatibilityReport(outputVpkName?: string | null): Promise<string> {
  return invoke<string>('export_compatibility_report_cmd', {
    outputVpkName: outputVpkName ?? null,
  });
}

export async function saveCompatibilityReportDialog(
  content: string,
  title?: string
): Promise<string | null> {
  const target = await save({
    defaultPath: 'tf2-viewmodel-compatibility-report.md',
    title: title ?? 'Save Compatibility Report',
    filters: [{ name: 'Markdown Report', extensions: ['md', 'txt'] }],
  });
  if (!target) return null;
  await invoke('write_text_file', { path: target, content });
  return target;
}

export async function updateAutoexecPreload(params: {
  enablePreload: boolean;
  disableTracers: boolean;
  hideErrors: boolean;
  outputVpkName?: string | null;
}): Promise<string> {
  return invoke<string>('update_autoexec_preload', {
    enablePreload: params.enablePreload,
    disableTracers: params.disableTracers,
    hideErrors: params.hideErrors,
    outputVpkName: params.outputVpkName ?? null,
  });
}

export async function removeAutoexecPreload(): Promise<string | null> {
  return invoke<string | null>('remove_autoexec_preload');
}

export async function loadWorkspaceState(): Promise<WorkspaceState | null> {
  return invoke<WorkspaceState | null>('load_workspace_state');
}

export async function saveWorkspaceState(state: WorkspaceState): Promise<void> {
  return invoke<void>('save_workspace_state', { state });
}

export async function revealInExplorer(path: string): Promise<void> {
  return invoke<void>('reveal_in_explorer', { path });
}

export async function onBuildProgress(
  handler: (event: BuildProgressEvent) => void
): Promise<UnlistenFn> {
  return listen<BuildProgressEvent>('build:progress', (e) => handler(e.payload));
}

export async function onBuildLog(
  handler: (event: BuildLogEvent) => void
): Promise<UnlistenFn> {
  return listen<BuildLogEvent>('build:log', (e) => handler(e.payload));
}

export async function onBuildDone(
  handler: (result: BuildResult) => void
): Promise<UnlistenFn> {
  return listen<BuildResult>('build:done', (e) => handler(e.payload));
}

export async function onBuildError(
  handler: (error: string) => void
): Promise<UnlistenFn> {
  return listen<string>('build:error', (e) => handler(e.payload));
}

export async function pickVpkFiles(
  multiple: boolean,
  title: string
): Promise<string[]> {
  const selected = await open({
    multiple,
    title,
    filters: [{ name: 'Valve Pak', extensions: ['vpk'] }],
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export async function pickOutputDir(title?: string): Promise<string | null> {
  const selected = await open({
    directory: true,
    multiple: false,
    title: title ?? 'Select Output Folder for Compiled VPK',
  });
  return typeof selected === 'string' ? selected : null;
}

export async function pickCrowbarExe(title?: string): Promise<string | null> {
  const selected = await open({
    multiple: false,
    title: title ?? 'Locate CrowbarDecompiler.exe',
    filters: [{ name: 'Executable', extensions: ['exe'] }],
  });
  return typeof selected === 'string' ? selected : null;
}
