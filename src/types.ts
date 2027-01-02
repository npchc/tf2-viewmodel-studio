export interface Tf2InstallInfo {
  tf2Root: string;
  tfDir: string;
  hasMiscVpk: boolean;
  hasTexturesVpk: boolean;
  hasStudiomdl: boolean;
  hasVpkTool: boolean;
  studiomdlPath?: string | null;
  studiomdlArch?: string | null;
  vpkToolPath?: string | null;
  vpkToolArch?: string | null;
  customVpks: string[];
  customDirs?: string[];
}

export type AnimationRole =
  | 'idle'
  | 'draw'
  | 'attack'
  | 'secondaryAttack'
  | 'reload'
  | 'backstab'
  | 'backstabReady'
  | 'other';

export interface GroupSequenceRoles {
  idle: string;
  draw: string | null;
  attack: string | null;
  secondaryAttack: string | null;
  reload: string | null;
  backstab: string | null;
  backstabReady: string | null;
}

export interface WeaponPreviewVariant {
  label: string;
  weaponMdl: string;
  rolesOverride?: Partial<GroupSequenceRoles>;
}

export interface VpkWeaponEntry {
  path: string;
  nameEn: string | null;
  nameRu: string | null;
  usedByClasses: string[];
  itemSlot: string | null;
  itemClass: string | null;
}

export interface WeaponGroupDef {
  tag: string;
  label: string;
  slot: string;
  weaponMdl: string | null;
  defaultSequence: string;
  roles: GroupSequenceRoles;
  variants: WeaponPreviewVariant[];
  extraKeys: string[];
  standaloneVModels?: string[];
}

export interface ClassCatalog {
  id: string;
  name: string;
  settingsFilename: string;
  armsMdl: string;
  groups: WeaponGroupDef[];
}

export interface GroupSettings {
  xPosition: number;
  yPosition: number;
  zPosition: number;
  xRotation: number;
  yRotation: number;
  zRotation: number;
  hidden: boolean;
  extra: Record<string, string>;
}

export interface SequenceSummary {
  index: number;
  name: string;
  activity: string;
  fps: number;
  numFrames: number;
  looping?: boolean;
}

export interface ExportedMaterial {
  name: string;
  color: [number, number, number];
  translucent: boolean;
  alphaTest: boolean;
  noCull: boolean;
  width: number;
  height: number;
  rgbaBase64: string | null;
  bumpWidth?: number;
  bumpHeight?: number;
  bumpRgbaBase64?: string | null;
  phong?: boolean;
  phongBoost?: number;
  phongExponent?: number;
  rimlight?: boolean;
  rimlightBoost?: number;
  hasEnvmap?: boolean;
  envmapTint?: [number, number, number];
}

export interface RigBone {
  name: string;
  poseToBone: number[];
  isLeftArm: boolean;
  isRightArm?: boolean;
}

export interface RigSubMesh {
  materialIndex: number;
  positions: number[];
  normals: number[];
  uvs: number[];
  skinIndices: number[];
  skinWeights: number[];
  indices: number[];
}

export interface RigModel {
  name: string;
  sourceArchive: string;
  materials: ExportedMaterial[];
  bones: RigBone[];
  submeshes: RigSubMesh[];
}

export interface ViewmodelRigPayload {
  armsModel: RigModel;
  weaponModel: RigModel | null;
  sequences: SequenceSummary[];
  animSourceArchive?: string | null;
  minmodeOffset: [number, number, number];
  minmodeSource: string;
  flipViewmodel?: boolean;
}

export interface SequenceKeyframesPayload {
  sequenceName: string;
  fps: number;
  numFrames: number;
  looping?: boolean;
  armsBoneCount: number;
  weaponBoneCount: number;
  armsFrames: number[];
  weaponFrames: number[];
  animBoneCount?: number;
  animParents?: number[];
  animFrames?: number[];
  armsParents?: number[];
  armsAnimMatch?: number[];
  armsBindLocal?: number[];
  weaponParents?: number[];
  weaponMatchSource?: number[];
  weaponMatchIndex?: number[];
  weaponBindLocal?: number[];
}

export type AspectRatioMode = '16:9' | '16:10' | '4:3' | '21:9' | 'fill';
export type GizmoMode = 'translate' | 'rotate' | 'off';
export type BackdropMode = 'studio' | 'grid' | 'badwater' | 'process';
export type CrosshairMode = 'none' | 'dot' | 'cross' | 'circle';
export type GraphicsMode = 'auto' | 'high' | 'low';

export interface SkyboxFaceTexture {
  width: number;
  height: number;
  rgbaBase64: string;
}

export interface MapEnvironmentPayload {
  mapId: string;
  skyName: string;
  faceSize: number;
  textures: SkyboxFaceTexture[];
  faceIndices: [number, number, number, number, number, number];
}

export interface DetectedGraphicsValue<T> {
  value: T;
  source: string;
}

export interface DetectedViewmodelSettings {
  viewmodelFov: DetectedGraphicsValue<number> | null;
  fovDesired: DetectedGraphicsValue<number> | null;
  minViewmodels: DetectedGraphicsValue<boolean> | null;
  flipViewmodels: DetectedGraphicsValue<boolean> | null;
  rDrawviewmodel: DetectedGraphicsValue<boolean> | null;
}

export interface DetectedTf2Graphics {
  matPhong: DetectedGraphicsValue<boolean> | null;
  matBumpmap: DetectedGraphicsValue<boolean> | null;
  matPicmip: DetectedGraphicsValue<number> | null;
  matFiltertextures: DetectedGraphicsValue<boolean> | null;
  matSpecular: DetectedGraphicsValue<boolean> | null;
  rRimlight: DetectedGraphicsValue<boolean> | null;
  matDxlevel: DetectedGraphicsValue<number> | null;
  matForceaniso: DetectedGraphicsValue<number> | null;
  viewmodelFov?: DetectedGraphicsValue<number> | null;
  fovDesired?: DetectedGraphicsValue<number> | null;
  minViewmodels?: DetectedGraphicsValue<boolean> | null;
  flipViewmodels?: DetectedGraphicsValue<boolean> | null;
  rDrawviewmodel?: DetectedGraphicsValue<boolean> | null;
  viewmodelByClass?: Record<string, DetectedViewmodelSettings>;
  mastercomfigPreset: string | null;
  sourcesScanned: string[];
  warnings: string[];
}

export interface HudSourceInfo {
  id: string;
  name: string;
  kind: 'stock' | 'custom_dir' | 'custom_vpk' | string;
  folderName: string | null;
  uiVersion: string | null;
}

export interface HudFontDef {
  key: string;
  family: string;
  tall480: number;
  weight: number;
  dropshadow: boolean;
  outline: boolean;
  italic: boolean;
}

export interface HudFontAsset {
  family: string;
  mime: string;
  dataBase64: string;
}

export interface HudTextureAsset {
  id: string;
  width: number;
  height: number;
  rgbaBase64: string;
}

export interface HudElement {
  fieldName: string;
  controlName: string;
  xpos: string;
  ypos: string;
  wide: string;
  tall: string;
  zpos: number;
  visible: boolean;
  enabled: boolean;
  pinToSibling: string | null;
  pinCornerToSibling: string | null;
  pinToSiblingCorner: string | null;
  labelText: string | null;
  font: string | null;
  textAlignment: string | null;
  textInsetX: number;
  textInsetY: number;
  fgColor: [number, number, number, number] | null;
  bgColor: [number, number, number, number] | null;
  fillColor: [number, number, number, number] | null;
  drawColor: [number, number, number, number] | null;
  borderColor: [number, number, number, number] | null;
  alpha: number;
  paintBackground: boolean;
  paintBackgroundType: number;
  image: string | null;
  imageRed: string | null;
  imageBlu: string | null;
  scaleImage: boolean;
  children: HudElement[];
}

export interface HudPanel {
  id: string;
  xpos: string;
  ypos: string;
  wide: string;
  tall: string;
  zpos: number;
  visible: boolean;
  elements: HudElement[];
}

export interface HudKillfeedConfig {
  visible: boolean;
  xpos: string;
  ypos: string;
  wide: string;
  tall: string;
  lineHeight: number;
  lineSpacing: number;
  cornerRadius: number;
  rightJustify: boolean;
  textFont: string | null;
  teamRed: [number, number, number, number];
  teamBlue: [number, number, number, number];
  baseBg: [number, number, number, number];
  localBg: [number, number, number, number];
  localFg: [number, number, number, number];
}

export interface HudPreviewPayload {
  hudId: string;
  hudName: string;
  minmode: boolean;
  panels: HudPanel[];
  killfeed: HudKillfeedConfig;
  fonts: Record<string, HudFontDef>;
  fontAssets: HudFontAsset[];
  textures: HudTextureAsset[];
  classPortraits: Record<string, string>;
  killicons: Record<string, string>;
  warnings: string[];
}

export interface CameraSettings {
  viewmodelFov: number;
  fovDesired: number;
  aspectRatio: AspectRatioMode;
  flipViewmodels: boolean;
  minViewmodels: boolean;
  showGhost: boolean;
  showHud: boolean;
  hudSourceId: string;
  hudMinmode: boolean;
  teamSkin: 0 | 1;
  gizmoMode: GizmoMode;
  backdrop: BackdropMode;
  crosshair: CrosshairMode;
  graphicsMode: GraphicsMode;
  playbackSpeed: number;
}

export function createDefaultGroupSettings(extraKeys: string[] = []): GroupSettings {
  const extra: Record<string, string> = {};
  for (const k of extraKeys) {
    if (
      k === 'Keep_tracers_visible(y/n)' ||
      k === 'Keep_beam_visible(y/n)' ||
      k === 'Keep_flames_visible(y/n)'
    ) {
      extra[k] = 'y';
    } else if (k.startsWith('Choose_normal_attack')) {
      extra[k] = 'poke';
    } else {
      extra[k] = 'n';
    }
  }
  return {
    xPosition: 0,
    yPosition: 0,
    zPosition: 0,
    xRotation: 0,
    yRotation: 0,
    zRotation: 0,
    hidden: false,
    extra,
  };
}

export function isGroupModified(s: GroupSettings | undefined): boolean {
  if (!s) return false;
  if (
    Math.abs(s.xPosition) > 0.001 ||
    Math.abs(s.yPosition) > 0.001 ||
    Math.abs(s.zPosition) > 0.001 ||
    Math.abs(s.xRotation) > 0.001 ||
    Math.abs(s.yRotation) > 0.001 ||
    Math.abs(s.zRotation) > 0.001 ||
    s.hidden
  ) {
    return true;
  }
  for (const [k, v] of Object.entries(s.extra)) {
    const def =
      k === 'Keep_tracers_visible(y/n)' ||
      k === 'Keep_beam_visible(y/n)' ||
      k === 'Keep_flames_visible(y/n)'
        ? 'y'
        : k.startsWith('Choose_normal_attack')
          ? 'poke'
          : 'n';
    if (v !== def) return true;
  }
  return false;
}

export const DEFAULT_OUTPUT_VPK_NAME = "__Horsie'sViewmodelEditor.vpk";

export interface CustomAnimPack {
  path: string;
  enabled: boolean;
  skipIncompatible?: boolean;
}

export interface BuildOptions {
  outputVpkName: string;
  outputDir: string | null;
  fixedVmVpk: string | null;
  customAnimVpks: CustomAnimPack[];
  useStockAnimations?: boolean;
  autoNameFromLayers?: boolean;
  enablePreload: boolean;
  patchValveRc: boolean;
  disableTracers: boolean;
  hideErrors: boolean;
  applySpyIdleFixes: boolean;
  forceRedecompile: boolean;
  crowbarPathOverride: string | null;
  useX86Tools: boolean;
}

export const DEFAULT_BUILD_OPTIONS: BuildOptions = {
  outputVpkName: DEFAULT_OUTPUT_VPK_NAME,
  outputDir: null,
  fixedVmVpk: null,
  customAnimVpks: [],
  autoNameFromLayers: false,
  enablePreload: true,
  patchValveRc: true,
  disableTracers: false,
  hideErrors: false,
  applySpyIdleFixes: true,
  forceRedecompile: false,
  crowbarPathOverride: null,
  useX86Tools: false,
};

export type ClassSourceKind = 'stock' | 'fixed' | 'custom' | 'custom_hub';

export interface SkippedPackInfo {
  name: string;
  reason: string;
}

export interface ClassBuildSource {
  classId: string;
  sourceKind: ClassSourceKind;
  sourceName: string;
  sourcePath?: string | null;
  skippedPacks: SkippedPackInfo[];
  modifiedGroups: number;
  standaloneModels: string[];
  hubSubMdlCount: number;
}

export interface BuildRequest extends BuildOptions {
  classes: string[];
  settingsByClass: Record<string, Record<string, GroupSettings>>;
  replacePreviousPaths?: string[];
}

export interface BuildProgressEvent {
  stage: string;
  stepIndex: number;
  totalSteps: number;
  classId: string | null;
  message: string;
  percent: number;
}

export interface BuildLogEvent {
  level: 'info' | 'warn' | 'error';
  line: string;
  source: string;
}

export interface BuildResult {
  outputPath: string;
  vpkSizeBytes: number;
  classesCompiled: string[];
  warnings: string[];
  durationMs: number;
  replacedExisting: boolean;
  valveRcPatched: boolean;
  classSources?: ClassBuildSource[];
  removedPreviousPaths?: string[];
}

export interface BuildStatusSnapshot {
  runId: number;
  isBuilding: boolean;
  lastProgress: BuildProgressEvent | null;
  lastResult: BuildResult | null;
  lastError: string | null;
}

export interface CompilerEnvInfo {
  studiomdlPath: string | null;
  studiomdlArch: string | null;
  vpkToolPath: string | null;
  vpkToolArch: string | null;
  crowbarPath: string | null;
  hasPreloadAssets: boolean;
  hasSpyIdleFixes: boolean;
  defaultOutputDir: string | null;
  valveRcConflicts: string[];
  existingOutputExists: boolean;
  existingOutputLocked: boolean;
  customAnimConflicts: string[];
  detectedAnimPacks: AnimVpkInfo[];
  outputPriorityConflicts: string[];
  mastercomfigDetected: boolean;
  casualPreloaderDetected?: boolean;
  casualPreloaderSources?: string[];
  casualPreloaderMergedStudio?: boolean;
  recommendedAutoexecPath: string | null;
  autoexecBlockInstalled: boolean;
  autoexecHasPreloadExec: boolean;
  otherStudioOutputs?: LegacyStudioOutput[];
  replaceableStudioOutputs?: LegacyStudioOutput[];
  outputInCustomDir?: boolean;
  nestedCustomDirs?: string[];
  decompileCacheSizeBytes?: number;
}

export interface LegacyStudioOutput {
  name: string;
  path: string;
}

export interface AnimVpkInfo {
  path: string;
  name: string;
  classes: string[];
  incompatibleClasses?: string[];
  isFixedViewmodels?: boolean;
}

export interface WorkspaceState {
  settingsByClass: Record<string, Record<string, GroupSettings>>;
  templatesByClass: Record<string, string>;
  buildOptions: BuildOptions | null;
  userPresets?: StoredPreset[];
  activePresetId?: string | null;
  language?: 'ru' | 'en';
  uiMode?: 'simple' | 'pro';
  camera?: CameraSettings;
  previewModelsByGroup?: Record<string, string>;
  spyWatchCompanionGroup?: string | null;
}

export type PresetScope = 'group' | 'class' | 'full';

export type PresetCameraSnapshot = Partial<
  Pick<CameraSettings, 'viewmodelFov' | 'fovDesired' | 'minViewmodels' | 'flipViewmodels'>
>;

export interface SparseGroupSettings {
  xPosition?: number;
  yPosition?: number;
  zPosition?: number;
  xRotation?: number;
  yRotation?: number;
  zRotation?: number;
  hidden?: boolean;
  extra?: Record<string, string>;
}

export interface PresetPayload {
  scope: PresetScope;
  classId?: string;
  groupTag?: string;
  group?: SparseGroupSettings;
  classSettings?: Record<string, SparseGroupSettings>;
  settingsByClass?: Record<string, Record<string, SparseGroupSettings>>;
  camera?: PresetCameraSnapshot;
}

export interface StoredPreset {
  id: string;
  name: string;
  description: string;
  scope: PresetScope;
  builtIn?: boolean;
  createdAt: string;
  updatedAt: string;
  tags?: string[];
  payload: PresetPayload;
}

export function getDefaultExtraValue(key: string): string {
  if (
    key === 'Keep_tracers_visible(y/n)' ||
    key === 'Keep_beam_visible(y/n)' ||
    key === 'Keep_flames_visible(y/n)'
  ) {
    return 'y';
  }
  if (key.startsWith('Choose_normal_attack')) {
    return 'poke';
  }
  return 'n';
}
