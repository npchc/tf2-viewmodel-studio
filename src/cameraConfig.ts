import type { CameraSettings, DetectedViewmodelSettings } from './types';
import { VIEWMODEL_FOV_MAX, VIEWMODEL_FOV_MIN } from './viewport/sourceMath';

export function extractCameraPatchFromDetected(
  source:
    | Partial<
        Pick<
          DetectedViewmodelSettings,
          'viewmodelFov' | 'fovDesired' | 'minViewmodels' | 'flipViewmodels'
        >
      >
    | null
    | undefined
): Partial<CameraSettings> {
  const patch: Partial<CameraSettings> = {};
  if (!source) return patch;
  if (source.viewmodelFov) {
    patch.viewmodelFov = Math.round(
      Math.max(VIEWMODEL_FOV_MIN, Math.min(VIEWMODEL_FOV_MAX, source.viewmodelFov.value))
    );
  }
  if (source.fovDesired) {
    patch.fovDesired = Math.round(Math.max(75, Math.min(90, source.fovDesired.value)));
  }
  if (source.minViewmodels) {
    patch.minViewmodels = source.minViewmodels.value;
  }
  if (source.flipViewmodels) {
    patch.flipViewmodels = source.flipViewmodels.value;
  }
  return patch;
}

export function summarizeDetectedVm(
  source: DetectedViewmodelSettings,
  minLabel: string,
  flipLabel: string
): { summary: string[]; sources: string[] } {
  const summary: string[] = [];
  const srcSet = new Set<string>();
  if (source.viewmodelFov) {
    summary.push(`FOV ${Math.round(source.viewmodelFov.value)}`);
    srcSet.add(source.viewmodelFov.source.replace(/^tf\/cfg\//, ''));
  }
  if (source.fovDesired) {
    summary.push(`fov_desired ${source.fovDesired.value}`);
    srcSet.add(source.fovDesired.source.replace(/^tf\/cfg\//, ''));
  }
  if (source.minViewmodels?.value) {
    summary.push(minLabel);
    srcSet.add(source.minViewmodels.source.replace(/^tf\/cfg\//, ''));
  } else if (source.minViewmodels) {
    srcSet.add(source.minViewmodels.source.replace(/^tf\/cfg\//, ''));
  }
  if (source.flipViewmodels?.value) {
    summary.push(flipLabel);
    srcSet.add(source.flipViewmodels.source.replace(/^tf\/cfg\//, ''));
  } else if (source.flipViewmodels) {
    srcSet.add(source.flipViewmodels.source.replace(/^tf\/cfg\//, ''));
  }
  return { summary, sources: Array.from(srcSet) };
}

export function patchDiffersFromCamera(
  patch: Partial<CameraSettings>,
  camera: CameraSettings
): boolean {
  if (patch.viewmodelFov !== undefined && patch.viewmodelFov !== camera.viewmodelFov) {
    return true;
  }
  if (patch.fovDesired !== undefined && patch.fovDesired !== camera.fovDesired) {
    return true;
  }
  if (patch.minViewmodels !== undefined && patch.minViewmodels !== camera.minViewmodels) {
    return true;
  }
  if (patch.flipViewmodels !== undefined && patch.flipViewmodels !== camera.flipViewmodels) {
    return true;
  }
  return false;
}
