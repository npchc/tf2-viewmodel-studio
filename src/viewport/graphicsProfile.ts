import type { DetectedTf2Graphics, GraphicsMode } from '../types';

export interface EffectiveGraphicsProfile {
  mode: GraphicsMode;
  maxTextureSize: 128 | 256 | 512 | 1024;
  filterTextures: boolean;
  anisotropy: number;
  phong: boolean;
  bumpmap: boolean;
  specular: boolean;
  rimlight: boolean;
  dxlevel: number;
  picmip: number;
}

export function picmipToMaxTextureSize(picmip: number): 128 | 256 | 512 | 1024 {
  if (picmip <= 0) return 1024;
  if (picmip === 1) return 512;
  if (picmip === 2) return 256;
  return 128;
}

export const HIGH_GRAPHICS_PROFILE: EffectiveGraphicsProfile = {
  mode: 'high',
  maxTextureSize: 1024,
  filterTextures: true,
  anisotropy: 8,
  phong: true,
  bumpmap: true,
  specular: true,
  rimlight: true,
  dxlevel: 95,
  picmip: -1,
};

export const LOW_GRAPHICS_PROFILE: EffectiveGraphicsProfile = {
  mode: 'low',
  maxTextureSize: 256,
  filterTextures: true,
  anisotropy: 1,
  phong: false,
  bumpmap: false,
  specular: false,
  rimlight: false,
  dxlevel: 81,
  picmip: 2,
};

export function resolveEffectiveGraphics(
  mode: GraphicsMode,
  detected: DetectedTf2Graphics | null
): EffectiveGraphicsProfile {
  if (mode === 'high') return HIGH_GRAPHICS_PROFILE;
  if (mode === 'low') return LOW_GRAPHICS_PROFILE;

  const picmip = detected?.matPicmip?.value ?? HIGH_GRAPHICS_PROFILE.picmip;
  const dxlevel = detected?.matDxlevel?.value ?? HIGH_GRAPHICS_PROFILE.dxlevel;
  const isDx8 = dxlevel <= 85;
  const filterTextures = detected?.matFiltertextures?.value ?? true;
  const forceAniso = detected?.matForceaniso?.value;

  return {
    mode: 'auto',
    maxTextureSize: picmipToMaxTextureSize(picmip),
    filterTextures,
    anisotropy: filterTextures
      ? forceAniso !== undefined
        ? Math.max(1, Math.min(16, forceAniso))
        : 8
      : 1,
    phong: isDx8 ? false : (detected?.matPhong?.value ?? true),
    bumpmap: isDx8 ? false : (detected?.matBumpmap?.value ?? true),
    specular: detected?.matSpecular?.value ?? true,
    rimlight: isDx8 ? false : (detected?.rRimlight?.value ?? true),
    dxlevel,
    picmip,
  };
}

export interface GraphicsSummaryEntry {
  token: string;
  source: string;
}

export function buildDetectedGraphicsSummary(
  detected: DetectedTf2Graphics | null
): GraphicsSummaryEntry[] {
  if (!detected) return [];
  const entries: GraphicsSummaryEntry[] = [];
  if (detected.matDxlevel) {
    entries.push({
      token: `dx${detected.matDxlevel.value}`,
      source: detected.matDxlevel.source,
    });
  }
  if (detected.matPhong) {
    entries.push({
      token: `phong ${detected.matPhong.value ? '1' : '0'}`,
      source: detected.matPhong.source,
    });
  }
  if (detected.matBumpmap) {
    entries.push({
      token: `bump ${detected.matBumpmap.value ? '1' : '0'}`,
      source: detected.matBumpmap.source,
    });
  }
  if (detected.matPicmip) {
    entries.push({
      token: `picmip ${detected.matPicmip.value}`,
      source: detected.matPicmip.source,
    });
  }
  if (detected.matFiltertextures) {
    entries.push({
      token: `filter ${detected.matFiltertextures.value ? '1' : '0'}`,
      source: detected.matFiltertextures.source,
    });
  }
  if (detected.matForceaniso) {
    entries.push({
      token: `aniso ${detected.matForceaniso.value}`,
      source: detected.matForceaniso.source,
    });
  }
  if (detected.matSpecular) {
    entries.push({
      token: `spec ${detected.matSpecular.value ? '1' : '0'}`,
      source: detected.matSpecular.source,
    });
  }
  if (detected.rRimlight) {
    entries.push({
      token: `rim ${detected.rRimlight.value ? '1' : '0'}`,
      source: detected.rRimlight.source,
    });
  }
  return entries;
}
