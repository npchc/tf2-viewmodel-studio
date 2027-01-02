import React, { useCallback, useEffect, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import * as THREE from 'three';
import { TransformControls } from 'three/examples/jsm/controls/TransformControls.js';
import { ViewportOverlays } from '../components/ViewportOverlays';
import {
  buildCubeTextureFromPayload,
  createStudioEnvMap,
  getStudioLighting,
  isMapBackdrop,
} from './environment';
import type { EffectiveGraphicsProfile } from './graphicsProfile';
import type {
  CameraSettings,
  ExportedMaterial,
  GroupSettings,
  HudPreviewPayload,
  MapEnvironmentPayload,
  RigModel,
  SequenceKeyframesPayload,
  ViewmodelRigPayload,
} from '../types';
import {
  type ArmRemovalSide,
  aspectModeToRatio,
  horsieTransformToThree,
  type LiveHorsiePreviewState,
  sourceFov43ToVerticalDeg,
  threeTransformToHorsie,
  valveMinmodeToThree,
  verticalFovToHorizontalDeg,
} from './sourceMath';

interface ViewmodelViewportProps {
  rig: ViewmodelRigPayload | null;
  keyframes: SequenceKeyframesPayload | null;
  idleKeyframes: SequenceKeyframesPayload | null;
  loading: boolean;
  error: string | null;
  classId: string;
  classNameLabel: string;
  weaponLabel: string;
  hudData: HudPreviewPayload | null;
  groupSettings: GroupSettings;
  cameraSettings: CameraSettings;
  mapEnv: MapEnvironmentPayload | null;
  graphicsProfile: EffectiveGraphicsProfile;
  liveBehavior: LiveHorsiePreviewState;
  removeArmSide: ArmRemovalSide;
  playing: boolean;
  scrubFrame: number | null;
  compareStock?: boolean;
  companionRig?: ViewmodelRigPayload | null;
  companionKeyframes?: SequenceKeyframesPayload | null;
  companionSettings?: GroupSettings | null;
  companionLiveBehavior?: LiveHorsiePreviewState | null;
  companionRemoveArmSide?: ArmRemovalSide;
  modelPicker?: React.ReactNode;
  companionPicker?: React.ReactNode;
  onFrameTick: (frame: number) => void;
  onRetry?: () => void;
  onGizmoDragStart?: () => void;
  onGizmoDragEnd?: () => void;
  onTransformChange: (
    patch: Partial<
      Pick<
        GroupSettings,
        'xPosition' | 'yPosition' | 'zPosition' | 'xRotation' | 'yRotation' | 'zRotation'
      >
    >
  ) => void;
}

interface SkeletonBundle {
  bones: THREE.Bone[];
  skeleton: THREE.Skeleton;
  leftArmFlags: boolean[];
  rightArmFlags: boolean[];
  boneCount: number;
}

interface MaskedMeshEntry {
  mesh: THREE.SkinnedMesh;
  fullIndices: Uint32Array;
  maskedLeftIndices: Uint32Array;
  maskedRightIndices: Uint32Array;
}

function decodeBase64ToUint8(b64: string): Uint8Array {
  const binary = atob(b64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) {
    bytes[i] = binary.charCodeAt(i);
  }
  return bytes;
}

interface ManagedMaterial {
  material: THREE.MeshStandardMaterial;
  meta: ExportedMaterial;
  baseRgba: Uint8Array | null;
  baseWidth: number;
  baseHeight: number;
  bumpRgba: Uint8Array | null;
  bumpWidth: number;
  bumpHeight: number;
  diffuseCache: Map<number, THREE.DataTexture>;
  bumpCache: Map<number, THREE.DataTexture>;
}

function downsampleRgbaToMax(
  src: Uint8Array,
  srcW: number,
  srcH: number,
  maxDim: number,
  isNormal: boolean
): { data: Uint8Array; width: number; height: number } {
  let data = src;
  let w = srcW;
  let h = srcH;

  while (Math.max(w, h) > maxDim && (w > 1 || h > 1)) {
    const nw = Math.max(1, w >> 1);
    const nh = Math.max(1, h >> 1);
    const next = new Uint8Array(nw * nh * 4);

    for (let y = 0; y < nh; y++) {
      const sy0 = Math.min(h - 1, y * 2);
      const sy1 = Math.min(h - 1, sy0 + 1);
      for (let x = 0; x < nw; x++) {
        const sx0 = Math.min(w - 1, x * 2);
        const sx1 = Math.min(w - 1, sx0 + 1);

        const i00 = (sy0 * w + sx0) * 4;
        const i10 = (sy0 * w + sx1) * 4;
        const i01 = (sy1 * w + sx0) * 4;
        const i11 = (sy1 * w + sx1) * 4;
        const dst = (y * nw + x) * 4;

        if (isNormal) {
          // 4 samples in [0, 255] sum to [0, 1020]; / 510 - 1 maps cleanly to [-1, +1].
          const nx = (data[i00] + data[i10] + data[i01] + data[i11]) / 510 - 1;
          const ny = (data[i00 + 1] + data[i10 + 1] + data[i01 + 1] + data[i11 + 1]) / 510 - 1;
          const nz = (data[i00 + 2] + data[i10 + 2] + data[i01 + 2] + data[i11 + 2]) / 510 - 1;
          const len = Math.hypot(nx, ny, nz) || 1;
          next[dst] = Math.max(0, Math.min(255, Math.round((nx / len * 0.5 + 0.5) * 255)));
          next[dst + 1] = Math.max(0, Math.min(255, Math.round((ny / len * 0.5 + 0.5) * 255)));
          next[dst + 2] = Math.max(0, Math.min(255, Math.round((nz / len * 0.5 + 0.5) * 255)));
          next[dst + 3] = 255;
        } else {
          next[dst] = (data[i00] + data[i10] + data[i01] + data[i11]) >> 2;
          next[dst + 1] = (data[i00 + 1] + data[i10 + 1] + data[i01 + 1] + data[i11 + 1]) >> 2;
          next[dst + 2] = (data[i00 + 2] + data[i10 + 2] + data[i01 + 2] + data[i11 + 2]) >> 2;
          next[dst + 3] = (data[i00 + 3] + data[i10 + 3] + data[i01 + 3] + data[i11 + 3]) >> 2;
        }
      }
    }

    data = next;
    w = nw;
    h = nh;
  }

  return { data, width: w, height: h };
}

function getOrCreateCachedTexture(
  cache: Map<number, THREE.DataTexture>,
  src: Uint8Array | null,
  srcW: number,
  srcH: number,
  maxDim: number,
  isNormal: boolean,
  filterTextures: boolean,
  anisotropy: number
): THREE.DataTexture | null {
  if (!src || srcW <= 0 || srcH <= 0) return null;

  const bucket = Math.min(maxDim, Math.max(srcW, srcH));
  let tex = cache.get(bucket);
  if (!tex) {
    const level = downsampleRgbaToMax(src, srcW, srcH, maxDim, isNormal);
    tex = new THREE.DataTexture(level.data, level.width, level.height, THREE.RGBAFormat);
    tex.colorSpace = isNormal ? THREE.NoColorSpace : THREE.SRGBColorSpace;
    tex.flipY = false;
    tex.wrapS = THREE.RepeatWrapping;
    tex.wrapT = THREE.RepeatWrapping;
    cache.set(bucket, tex);
  }

  const desiredMag = filterTextures ? THREE.LinearFilter : THREE.NearestFilter;
  const desiredMin = filterTextures
    ? THREE.LinearMipmapLinearFilter
    : THREE.NearestFilter;
  const desiredMipmaps = filterTextures;
  const desiredAniso = filterTextures ? anisotropy : 1;

  if (
    tex.magFilter !== desiredMag ||
    tex.minFilter !== desiredMin ||
    tex.generateMipmaps !== desiredMipmaps ||
    tex.anisotropy !== desiredAniso
  ) {
    tex.magFilter = desiredMag;
    tex.minFilter = desiredMin;
    tex.generateMipmaps = desiredMipmaps;
    tex.anisotropy = desiredAniso;
    tex.needsUpdate = true;
  }

  return tex;
}

function applyProfileToManagedMaterial(
  entry: ManagedMaterial,
  profile: EffectiveGraphicsProfile,
  envMap: THREE.Texture | null,
  maxGpuAniso: number
) {
  const { material, meta } = entry;
  const effectiveAniso = Math.max(1, Math.min(profile.anisotropy, maxGpuAniso));

  const nextMap = getOrCreateCachedTexture(
    entry.diffuseCache,
    entry.baseRgba,
    entry.baseWidth,
    entry.baseHeight,
    profile.maxTextureSize,
    false,
    profile.filterTextures,
    effectiveAniso
  );

  const nextNormal = profile.bumpmap
    ? getOrCreateCachedTexture(
        entry.bumpCache,
        entry.bumpRgba,
        entry.bumpWidth,
        entry.bumpHeight,
        Math.min(profile.maxTextureSize, 512),
        true,
        profile.filterTextures,
        effectiveAniso
      )
    : null;

  const hasVmtPhong = Boolean(meta.phong);
  const phongBoost = meta.phongBoost ?? 1.0;
  const phongExp = meta.phongExponent ?? 5.0;
  const hasEnv = Boolean(meta.hasEnvmap);
  const tint = meta.envmapTint ?? [1, 1, 1];
  const envTintMag = Math.max(0, (tint[0] + tint[1] + tint[2]) / 3);

  // Only bind envMap when the VMT actually declares $envmap (keeps matte skin/hands clean).
  const nextEnvMap = profile.specular && hasEnv ? envMap : null;

  if (profile.phong) {
    if (hasVmtPhong) {
      const r = 1 - Math.log2(Math.max(0.5, phongExp) + 1) / 7.5;
      material.roughness = Math.max(0.22, Math.min(0.74, r));
      // Australium / bright tinted cubemap materials are genuinely metallic;
      // mixed metal+wood weapons with low $envmaptint stay moderate so wood doesn't darken.
      const isStrongMetal = hasEnv && phongExp >= 50 && envTintMag >= 1.0;
      material.metalness = isStrongMetal
        ? 0.82
        : hasEnv
          ? Math.max(0.12, Math.min(0.42, 0.12 + envTintMag * 0.28 + phongBoost * 0.02))
          : Math.max(0.03, Math.min(0.18, 0.03 + phongBoost * 0.025));
      material.envMapIntensity =
        profile.specular && hasEnv
          ? Math.max(0.05, Math.min(1.15, envTintMag * 1.1))
          : 0;
    } else {
      material.roughness = hasEnv ? 0.42 : 0.84;
      material.metalness = hasEnv ? Math.max(0.18, Math.min(0.65, envTintMag * 0.5)) : 0.02;
      material.envMapIntensity =
        profile.specular && hasEnv ? Math.max(0.05, Math.min(1.0, envTintMag)) : 0;
    }
  } else {
    // Low / DX8 / mat_phong 0: flat matte diffuse without phong highlights.
    material.roughness = 0.95;
    material.metalness = 0.0;
    material.envMapIntensity =
      profile.specular && hasEnv ? Math.max(0.04, Math.min(0.32, envTintMag * 0.4)) : 0;
  }

  let needsUpdate = false;
  if (material.map !== nextMap) {
    material.map = nextMap;
    needsUpdate = true;
  }
  if (material.normalMap !== nextNormal) {
    material.normalMap = nextNormal;
    needsUpdate = true;
  }
  if (material.envMap !== nextEnvMap) {
    material.envMap = nextEnvMap;
    needsUpdate = true;
  }
  if (nextNormal) {
    // Source Engine VTF normal maps use DirectX (-Y green) with flipY = false,
    // which matches Three.js getTangentFrame directly with normalScale (1, 1).
    material.normalScale.set(1, 1);
  }
  if (needsUpdate) {
    material.needsUpdate = true;
  }
}

function disposeManagedMaterial(entry: ManagedMaterial) {
  for (const tex of entry.diffuseCache.values()) tex.dispose();
  for (const tex of entry.bumpCache.values()) tex.dispose();
  entry.diffuseCache.clear();
  entry.bumpCache.clear();
  entry.material.dispose();
}

function buildThreeMaterials(
  mats: ExportedMaterial[],
  ghost: boolean,
  profile: EffectiveGraphicsProfile,
  envMap: THREE.Texture | null,
  maxGpuAniso: number
): { materials: THREE.Material[]; managed: ManagedMaterial[] } {
  if (ghost) {
    return {
      materials: mats.map(
        () =>
          new THREE.MeshBasicMaterial({
            color: 0x38bdf8,
            transparent: true,
            opacity: 0.14,
            depthWrite: false,
            side: THREE.FrontSide,
          })
      ),
      managed: [],
    };
  }

  const managed: ManagedMaterial[] = [];
  const materials = mats.map((m) => {
    const baseRgba =
      m.rgbaBase64 && m.width > 0 && m.height > 0
        ? decodeBase64ToUint8(m.rgbaBase64)
        : null;
    const bumpRgba =
      m.bumpRgbaBase64 && (m.bumpWidth ?? 0) > 0 && (m.bumpHeight ?? 0) > 0
        ? decodeBase64ToUint8(m.bumpRgbaBase64)
        : null;

    const color = new THREE.Color(m.color[0], m.color[1], m.color[2]);
    // Modern Three.js reverses gl.frontFace automatically for negative-determinant
    // parents (cl_flipviewmodels), so we keep FrontSide unless the VMT specifies $nocull.
    const mat = new THREE.MeshStandardMaterial({
      color,
      roughness: 0.56,
      metalness: 0.14,
      transparent: m.translucent,
      alphaTest: m.alphaTest ? 0.5 : 0,
      side: m.noCull ? THREE.DoubleSide : THREE.FrontSide,
    });

    const entry: ManagedMaterial = {
      material: mat,
      meta: m,
      baseRgba,
      baseWidth: m.width,
      baseHeight: m.height,
      bumpRgba,
      bumpWidth: m.bumpWidth ?? 0,
      bumpHeight: m.bumpHeight ?? 0,
      diffuseCache: new Map(),
      bumpCache: new Map(),
    };
    applyProfileToManagedMaterial(entry, profile, envMap, maxGpuAniso);
    managed.push(entry);
    return mat;
  });

  return { materials, managed };
}

function createSkeletonBundle(model: RigModel): SkeletonBundle {
  const bones: THREE.Bone[] = [];
  const inverses: THREE.Matrix4[] = [];
  const leftArmFlags: boolean[] = [];
  const rightArmFlags: boolean[] = [];

  for (const rb of model.bones) {
    const bone = new THREE.Bone();
    bone.name = rb.name;
    bones.push(bone);

    const inv = new THREE.Matrix4();
    inv.fromArray(rb.poseToBone);
    inverses.push(inv);

    leftArmFlags.push(rb.isLeftArm);
    rightArmFlags.push(Boolean(rb.isRightArm));
  }

  if (bones.length === 0) {
    bones.push(new THREE.Bone());
    inverses.push(new THREE.Matrix4());
    leftArmFlags.push(false);
    rightArmFlags.push(false);
  }

  const skeleton = new THREE.Skeleton(bones, inverses);
  return {
    bones,
    skeleton,
    leftArmFlags,
    rightArmFlags,
    boneCount: model.bones.length,
  };
}

function buildMaskedIndices(
  full: number[],
  skinIndices: number[],
  skinWeights: number[],
  flags: boolean[]
): Uint32Array {
  const vertCount = Math.floor(skinIndices.length / 4);
  const removedVert = new Uint8Array(vertCount);
  let anyRemoved = false;

  for (let v = 0; v < vertCount; v++) {
    let wRemoved = 0;
    const base = v * 4;
    for (let k = 0; k < 4; k++) {
      const bi = skinIndices[base + k];
      if (flags[bi]) {
        wRemoved += skinWeights[base + k];
      }
    }
    if (wRemoved >= 0.45) {
      removedVert[v] = 1;
      anyRemoved = true;
    }
  }

  if (!anyRemoved) {
    return Uint32Array.from(full);
  }

  const out: number[] = [];
  for (let i = 0; i + 2 < full.length; i += 3) {
    const a = full[i];
    const b = full[i + 1];
    const c = full[i + 2];
    if (removedVert[a] || removedVert[b] || removedVert[c]) {
      continue;
    }
    out.push(a, b, c);
  }
  return Uint32Array.from(out);
}

function buildSkinnedGroup(
  model: RigModel,
  bundle: SkeletonBundle,
  ghost: boolean,
  profile: EffectiveGraphicsProfile,
  envMap: THREE.Texture | null,
  maxGpuAniso: number
): { group: THREE.Group; entries: MaskedMeshEntry[]; managed: ManagedMaterial[] } {
  const group = new THREE.Group();
  group.name = model.name;
  const { materials, managed } = buildThreeMaterials(
    model.materials,
    ghost,
    profile,
    envMap,
    maxGpuAniso
  );
  const identityBind = new THREE.Matrix4();
  const entries: MaskedMeshEntry[] = [];

  for (const sub of model.submeshes) {
    const geom = new THREE.BufferGeometry();
    geom.setAttribute(
      'position',
      new THREE.Float32BufferAttribute(sub.positions, 3)
    );
    geom.setAttribute(
      'normal',
      new THREE.Float32BufferAttribute(sub.normals, 3)
    );
    geom.setAttribute('uv', new THREE.Float32BufferAttribute(sub.uvs, 2));
    geom.setAttribute(
      'skinIndex',
      new THREE.Uint16BufferAttribute(sub.skinIndices, 4)
    );
    geom.setAttribute(
      'skinWeight',
      new THREE.Float32BufferAttribute(sub.skinWeights, 4)
    );

    const fullIndices = Uint32Array.from(sub.indices);
    geom.setIndex(new THREE.BufferAttribute(fullIndices, 1));

    let mat = materials[sub.materialIndex];
    if (!mat) {
      const fallbackMat = new THREE.MeshStandardMaterial({ color: 0x888888, roughness: 0.6 });
      mat = fallbackMat;
      if (!ghost) {
        managed.push({
          material: fallbackMat,
          meta: {
            name: 'fallback',
            color: [0.53, 0.53, 0.53],
            translucent: false,
            alphaTest: false,
            noCull: false,
            width: 0,
            height: 0,
            rgbaBase64: null,
          },
          baseRgba: null,
          baseWidth: 0,
          baseHeight: 0,
          bumpRgba: null,
          bumpWidth: 0,
          bumpHeight: 0,
          diffuseCache: new Map(),
          bumpCache: new Map(),
        });
      }
    }
    const mesh = new THREE.SkinnedMesh(geom, mat);
    mesh.bindMode = THREE.DetachedBindMode;
    mesh.bind(bundle.skeleton, identityBind);
    mesh.frustumCulled = false;
    group.add(mesh);

    if (!ghost) {
      entries.push({
        mesh,
        fullIndices,
        maskedLeftIndices: buildMaskedIndices(
          sub.indices,
          sub.skinIndices,
          sub.skinWeights,
          bundle.leftArmFlags
        ),
        maskedRightIndices: buildMaskedIndices(
          sub.indices,
          sub.skinIndices,
          sub.skinWeights,
          bundle.rightArmFlags
        ),
      });
    }
  }

  return { group, entries, managed };
}

function applyArmMask(entries: MaskedMeshEntry[], side: ArmRemovalSide) {
  for (const entry of entries) {
    const target =
      side === 'left'
        ? entry.maskedLeftIndices
        : side === 'right'
          ? entry.maskedRightIndices
          : entry.fullIndices;
    if (entry.mesh.geometry.index?.array === target) continue;
    entry.mesh.geometry.setIndex(new THREE.BufferAttribute(target, 1));
  }
}

function applyMinmodePosition(
  root: THREE.Group,
  rig: ViewmodelRigPayload | null,
  enabled: boolean
): THREE.Vector3 {
  if (enabled && rig) {
    const [mf, mr, mu] = rig.minmodeOffset;
    const mv = valveMinmodeToThree([mf, rig.flipViewmodel ? -mr : mr, mu]);
    root.position.copy(mv);
    return mv;
  }
  root.position.set(0, 0, 0);
  return new THREE.Vector3(0, 0, 0);
}

function clearSkinnedRig(
  customRoot: THREE.Group,
  managedMaterialsRef: React.MutableRefObject<ManagedMaterial[]>,
  armsSkeletonRef: React.MutableRefObject<SkeletonBundle | null>,
  weaponSkeletonRef: React.MutableRefObject<SkeletonBundle | null>,
  maskedEntriesRef: React.MutableRefObject<MaskedMeshEntry[]>
) {
  while (customRoot.children.length > 0) {
    const child = customRoot.children[0];
    customRoot.remove(child);
    disposeObject3D(child, true);
  }
  for (const entry of managedMaterialsRef.current) {
    disposeManagedMaterial(entry);
  }
  managedMaterialsRef.current = [];
  armsSkeletonRef.current?.skeleton.dispose();
  weaponSkeletonRef.current?.skeleton.dispose();
  armsSkeletonRef.current = null;
  weaponSkeletonRef.current = null;
  maskedEntriesRef.current = [];
}

function populateSkinnedRig(
  customRoot: THREE.Group,
  rig: ViewmodelRigPayload,
  activeProfile: EffectiveGraphicsProfile,
  envMap: THREE.Texture | null,
  maxGpuAniso: number
): {
  armsBundle: SkeletonBundle;
  weaponBundle: SkeletonBundle | null;
  entries: MaskedMeshEntry[];
  managed: ManagedMaterial[];
  itemFlipX: number;
} {
  const armsBundle = createSkeletonBundle(rig.armsModel);
  const weaponBundle = rig.weaponModel
    ? createSkeletonBundle(rig.weaponModel)
    : null;
  const itemFlipX = rig.flipViewmodel ? -1 : 1;
  const itemFlip = new THREE.Group();
  itemFlip.scale.set(itemFlipX, 1, 1);

  const armsBuilt = buildSkinnedGroup(
    rig.armsModel,
    armsBundle,
    false,
    activeProfile,
    envMap,
    maxGpuAniso
  );
  itemFlip.add(armsBuilt.group);
  const entries: MaskedMeshEntry[] = [...armsBuilt.entries];
  const managed: ManagedMaterial[] = [...armsBuilt.managed];

  if (rig.weaponModel && weaponBundle) {
    const wpBuilt = buildSkinnedGroup(
      rig.weaponModel,
      weaponBundle,
      false,
      activeProfile,
      envMap,
      maxGpuAniso
    );
    itemFlip.add(wpBuilt.group);
    entries.push(...wpBuilt.entries);
    managed.push(...wpBuilt.managed);
  }

  customRoot.add(itemFlip);
  return { armsBundle, weaponBundle, entries, managed, itemFlipX };
}

function disposeObject3D(root: THREE.Object3D, skipMaterials = false) {
  root.traverse((obj) => {
    if (obj instanceof THREE.Mesh) {
      obj.geometry.dispose();
      if (!skipMaterials) {
        const mats = Array.isArray(obj.material) ? obj.material : [obj.material];
        for (const m of mats) {
          if (m instanceof THREE.MeshStandardMaterial && m.map) {
            m.map.dispose();
          }
          m.dispose();
        }
      }
    }
  });
}

// Scratch buffers for allocation-free 60fps local-space FK + bonemerge
const _p0 = new THREE.Vector3();
const _p1 = new THREE.Vector3();
const _q0 = new THREE.Quaternion();
const _q1 = new THREE.Quaternion();
const _s1 = new THREE.Vector3(1, 1, 1);
const _localMat = new THREE.Matrix4();
const _animWorldPool: THREE.Matrix4[] = [];
const _armsWorldPool: THREE.Matrix4[] = [];

function ensurePool(pool: THREE.Matrix4[], count: number) {
  while (pool.length < count) {
    pool.push(new THREE.Matrix4());
  }
}

function applyPoseFromWorldFallback(
  bundle: SkeletonBundle | null,
  frames: number[],
  numFrames: number,
  floatFrame: number
) {
  if (!bundle || bundle.boneCount === 0 || frames.length === 0 || numFrames <= 0) {
    return;
  }

  const maxF = Math.max(0, numFrames - 1);
  const clamped = Math.max(0, Math.min(maxF, floatFrame));
  const f0 = Math.floor(clamped);
  const f1 = Math.min(maxF, f0 + 1);
  const alpha = clamped - f0;

  const stride = bundle.boneCount * 7;
  const base0 = f0 * stride;
  const base1 = f1 * stride;

  for (let b = 0; b < bundle.boneCount; b++) {
    const bone = bundle.bones[b];
    const o0 = base0 + b * 7;
    const o1 = base1 + b * 7;

    _p0.set(frames[o0], frames[o0 + 1], frames[o0 + 2]);
    _q0.set(frames[o0 + 3], frames[o0 + 4], frames[o0 + 5], frames[o0 + 6]);

    if (alpha > 1e-4 && f1 !== f0) {
      _p1.set(frames[o1], frames[o1 + 1], frames[o1 + 2]);
      _q1.set(frames[o1 + 3], frames[o1 + 4], frames[o1 + 5], frames[o1 + 6]);
      bone.position.lerpVectors(_p0, _p1, alpha);
      bone.quaternion.slerpQuaternions(_q0, _q1, alpha);
    } else {
      bone.position.copy(_p0);
      bone.quaternion.copy(_q0);
    }

    bone.scale.set(1, 1, 1);
    bone.updateMatrix();
    bone.matrixWorld.copy(bone.matrix);
  }
}

/**
 * Exact Source Engine `Studio_BuildMatrices` local-space interpolation + FK + bonemerge.
 * Prevents limb/weapon shrinkage on fast swings, knife spins, and reload flicks.
 */
function applyLocalFkPose(
  kf: SequenceKeyframesPayload,
  armsBundle: SkeletonBundle | null,
  weaponBundle: SkeletonBundle | null,
  floatFrame: number
) {
  if (
    !kf.animFrames ||
    !kf.animParents ||
    !kf.animBoneCount ||
    !kf.armsParents ||
    !kf.armsAnimMatch ||
    !kf.armsBindLocal
  ) {
    applyPoseFromWorldFallback(armsBundle, kf.armsFrames, kf.numFrames, floatFrame);
    applyPoseFromWorldFallback(weaponBundle, kf.weaponFrames, kf.numFrames, floatFrame);
    return;
  }

  const maxF = Math.max(0, kf.numFrames - 1);
  const clamped = Math.max(0, Math.min(maxF, floatFrame));
  const f0 = Math.floor(clamped);
  const f1 = Math.min(maxF, f0 + 1);
  const alpha = clamped - f0;

  const animCount = kf.animBoneCount;
  const animFrames = kf.animFrames;
  const animParents = kf.animParents;
  const stride = animCount * 7;
  const base0 = f0 * stride;
  const base1 = f1 * stride;

  ensurePool(_animWorldPool, animCount);

  for (let b = 0; b < animCount; b++) {
    const o0 = base0 + b * 7;
    _p0.set(animFrames[o0], animFrames[o0 + 1], animFrames[o0 + 2]);
    _q0.set(
      animFrames[o0 + 3],
      animFrames[o0 + 4],
      animFrames[o0 + 5],
      animFrames[o0 + 6]
    );
    if (alpha > 1e-4 && f1 !== f0) {
      const o1 = base1 + b * 7;
      _p1.set(animFrames[o1], animFrames[o1 + 1], animFrames[o1 + 2]);
      _q1.set(
        animFrames[o1 + 3],
        animFrames[o1 + 4],
        animFrames[o1 + 5],
        animFrames[o1 + 6]
      );
      _p0.lerp(_p1, alpha);
      _q0.slerp(_q1, alpha);
    }
    _localMat.compose(_p0, _q0, _s1);
    const parent = animParents[b];
    if (parent >= 0 && parent < b) {
      _animWorldPool[b].multiplyMatrices(_animWorldPool[parent], _localMat);
    } else {
      _animWorldPool[b].copy(_localMat);
    }
  }

  // Bonemerge arms
  const armsCount = armsBundle?.boneCount ?? 0;
  ensurePool(_armsWorldPool, armsCount);
  if (armsBundle && armsCount > 0) {
    for (let b = 0; b < armsCount; b++) {
      const match = kf.armsAnimMatch[b];
      if (match >= 0 && match < animCount) {
        _armsWorldPool[b].copy(_animWorldPool[match]);
      } else {
        const o = b * 7;
        _p0.set(kf.armsBindLocal[o], kf.armsBindLocal[o + 1], kf.armsBindLocal[o + 2]);
        _q0.set(
          kf.armsBindLocal[o + 3],
          kf.armsBindLocal[o + 4],
          kf.armsBindLocal[o + 5],
          kf.armsBindLocal[o + 6]
        );
        _localMat.compose(_p0, _q0, _s1);
        const parent = kf.armsParents[b];
        if (parent >= 0 && parent < b) {
          _armsWorldPool[b].multiplyMatrices(_armsWorldPool[parent], _localMat);
        } else {
          _armsWorldPool[b].copy(_localMat);
        }
      }
      armsBundle.bones[b].matrixWorld.copy(_armsWorldPool[b]);
    }
  }

  // Bonemerge weapon
  if (
    weaponBundle &&
    weaponBundle.boneCount > 0 &&
    kf.weaponParents &&
    kf.weaponMatchSource &&
    kf.weaponMatchIndex &&
    kf.weaponBindLocal
  ) {
    const wpCount = weaponBundle.boneCount;
    for (let b = 0; b < wpCount; b++) {
      const src = kf.weaponMatchSource[b];
      const idx = kf.weaponMatchIndex[b];
      const target = weaponBundle.bones[b].matrixWorld;
      if (src === 1 && idx >= 0 && idx < animCount) {
        target.copy(_animWorldPool[idx]);
      } else if (src === 2 && idx >= 0 && idx < armsCount) {
        target.copy(_armsWorldPool[idx]);
      } else {
        const o = b * 7;
        _p0.set(
          kf.weaponBindLocal[o],
          kf.weaponBindLocal[o + 1],
          kf.weaponBindLocal[o + 2]
        );
        _q0.set(
          kf.weaponBindLocal[o + 3],
          kf.weaponBindLocal[o + 4],
          kf.weaponBindLocal[o + 5],
          kf.weaponBindLocal[o + 6]
        );
        _localMat.compose(_p0, _q0, _s1);
        const parent = kf.weaponParents[b];
        if (parent >= 0 && parent < b) {
          target.multiplyMatrices(weaponBundle.bones[parent].matrixWorld, _localMat);
        } else {
          target.copy(_localMat);
        }
      }
    }
  }
}

function getBackdropStyle(mode: CameraSettings['backdrop']): React.CSSProperties {
  if (mode === 'grid') {
    return {
      backgroundColor: '#141417',
      backgroundImage:
        'linear-gradient(rgba(237,237,239,0.045) 1px, transparent 1px), linear-gradient(90deg, rgba(237,237,239,0.045) 1px, transparent 1px)',
      backgroundSize: '32px 32px',
      backgroundPosition: 'center center',
    };
  }
  return {
    background:
      'radial-gradient(ellipse at 50% 34%, #222227 0%, #141417 58%, #0e0e10 100%)',
  };
}

// Visible default pivot anchor in Three.js camera space so gizmo is never clipped at (0,0,0).
const DEFAULT_GIZMO_ANCHOR = new THREE.Vector3(7, -7, -24);

function flipQuatX(q: THREE.Quaternion): THREE.Quaternion {
  return new THREE.Quaternion(q.x, -q.y, -q.z, q.w);
}

export const ViewmodelViewport: React.FC<ViewmodelViewportProps> = ({
  rig,
  keyframes,
  idleKeyframes,
  loading,
  error,
  classId,
  classNameLabel,
  weaponLabel,
  hudData,
  groupSettings,
  cameraSettings,
  mapEnv,
  graphicsProfile,
  liveBehavior,
  removeArmSide,
  playing,
  scrubFrame,
  compareStock = false,
  companionRig = null,
  companionKeyframes = null,
  companionSettings = null,
  companionLiveBehavior = null,
  companionRemoveArmSide = 'none',
  modelPicker,
  companionPicker,
  onFrameTick,
  onRetry,
  onGizmoDragStart,
  onGizmoDragEnd,
  onTransformChange,
}) => {
  const outerRef = useRef<HTMLDivElement | null>(null);
  const frameElRef = useRef<HTMLDivElement | null>(null);
  const mountRef = useRef<HTMLDivElement | null>(null);
  const [frameSize, setFrameSize] = useState({ width: 960, height: 540 });
  const frameSizeRef = useRef({ width: 960, height: 540 });
  const lastCanvasSizeRef = useRef({ width: 0, height: 0 });
  const lastResizeRenderTsRef = useRef(0);
  const renderSceneRef = useRef<(() => void) | null>(null);
  const viewmodelFovRef = useRef(cameraSettings.viewmodelFov);
  const fovDesiredRef = useRef(cameraSettings.fovDesired);
  viewmodelFovRef.current = cameraSettings.viewmodelFov;
  fovDesiredRef.current = cameraSettings.fovDesired;

  // Three.js scene refs
  const rendererRef = useRef<THREE.WebGLRenderer | null>(null);
  const sceneRef = useRef<THREE.Scene | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const skySceneRef = useRef<THREE.Scene | null>(null);
  const skyCameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const hasSkyBackgroundRef = useRef(false);
  const studioEnvMapRef = useRef<THREE.Texture | null>(null);
  const mapGpuCacheRef = useRef<Map<string, THREE.CubeTexture>>(new Map());
  const hemiLightRef = useRef<THREE.HemisphereLight | null>(null);
  const keyLightRef = useRef<THREE.DirectionalLight | null>(null);
  const fillLightRef = useRef<THREE.DirectionalLight | null>(null);
  const rimLightRef = useRef<THREE.DirectionalLight | null>(null);
  const managedMaterialsRef = useRef<ManagedMaterial[]>([]);
  const companionManagedMaterialsRef = useRef<ManagedMaterial[]>([]);
  const graphicsProfileRef = useRef<EffectiveGraphicsProfile>(graphicsProfile);
  const removeArmSideRef = useRef<ArmRemovalSide>(removeArmSide);
  const companionRemoveArmSideRef = useRef<ArmRemovalSide>(companionRemoveArmSide);
  graphicsProfileRef.current = graphicsProfile;
  removeArmSideRef.current = removeArmSide;
  companionRemoveArmSideRef.current = companionRemoveArmSide;
  const flipRootRef = useRef<THREE.Group | null>(null);
  const minmodeRootRef = useRef<THREE.Group | null>(null);
  const customRootRef = useRef<THREE.Group | null>(null);
  const ghostRootRef = useRef<THREE.Group | null>(null);
  const companionMinmodeRootRef = useRef<THREE.Group | null>(null);
  const companionCustomRootRef = useRef<THREE.Group | null>(null);
  const gizmoProxyRef = useRef<THREE.Object3D | null>(null);
  const gridRef = useRef<THREE.GridHelper | null>(null);
  const controlsRef = useRef<TransformControls | null>(null);

  // Drag session state for flip-safe, pivot-centered TransformControls
  const draggingRef = useRef(false);
  const dragStartProxyPosRef = useRef(new THREE.Vector3());
  const dragStartProxyQuatRef = useRef(new THREE.Quaternion());
  const dragStartCustomPosRef = useRef(new THREE.Vector3());
  const dragStartCustomQuatRef = useRef(new THREE.Quaternion());
  const dragStartPivotInCustomRef = useRef(new THREE.Vector3());

  // Skeleton, masked indices & animation refs for zero-overhead 60fps loop
  const armsSkeletonRef = useRef<SkeletonBundle | null>(null);
  const weaponSkeletonRef = useRef<SkeletonBundle | null>(null);
  const maskedEntriesRef = useRef<MaskedMeshEntry[]>([]);
  const companionArmsSkeletonRef = useRef<SkeletonBundle | null>(null);
  const companionWeaponSkeletonRef = useRef<SkeletonBundle | null>(null);
  const companionMaskedEntriesRef = useRef<MaskedMeshEntry[]>([]);
  const keyframesRef = useRef<SequenceKeyframesPayload | null>(null);
  const idleKeyframesRef = useRef<SequenceKeyframesPayload | null>(null);
  const companionKeyframesRef = useRef<SequenceKeyframesPayload | null>(null);
  const playingRef = useRef(playing);
  const speedRef = useRef(cameraSettings.playbackSpeed);
  const frozenToIdleRef = useRef(liveBehavior.frozenToIdle);
  const companionFrozenToIdleRef = useRef(Boolean(companionLiveBehavior?.frozenToIdle));
  const flipRef = useRef(cameraSettings.flipViewmodels);
  const minmodeVecRef = useRef(new THREE.Vector3());
  const gizmoAnchorRef = useRef(DEFAULT_GIZMO_ANCHOR.clone());
  const floatFrameRef = useRef(0);
  const companionFloatFrameRef = useRef(0);
  const lastReportedFrameRef = useRef(-1);
  const compareStockRef = useRef(compareStock);
  const onGizmoDragStartRef = useRef(onGizmoDragStart);
  const onGizmoDragEndRef = useRef(onGizmoDragEnd);
  const onFrameTickRef = useRef(onFrameTick);
  const onTransformChangeRef = useRef(onTransformChange);

  keyframesRef.current = keyframes;
  idleKeyframesRef.current = idleKeyframes;
  companionKeyframesRef.current = companionKeyframes;
  playingRef.current = playing;
  speedRef.current = cameraSettings.playbackSpeed;
  frozenToIdleRef.current = liveBehavior.frozenToIdle;
  companionFrozenToIdleRef.current = Boolean(companionLiveBehavior?.frozenToIdle);
  flipRef.current = cameraSettings.flipViewmodels;
  onFrameTickRef.current = onFrameTick;
  onTransformChangeRef.current = onTransformChange;

  useEffect(() => {
    compareStockRef.current = compareStock;
  }, [compareStock]);

  useEffect(() => {
    onGizmoDragStartRef.current = onGizmoDragStart;
  }, [onGizmoDragStart]);

  useEffect(() => {
    onGizmoDragEndRef.current = onGizmoDragEnd;
  }, [onGizmoDragEnd]);

  // Reset playhead when sequence changes
  useEffect(() => {
    floatFrameRef.current = 0;
    lastReportedFrameRef.current = 0;
  }, [keyframes?.sequenceName]);

  useEffect(() => {
    companionFloatFrameRef.current = 0;
  }, [
    companionRig?.armsModel.name,
    companionRig?.weaponModel?.name,
    companionKeyframes?.sequenceName,
  ]);

  // Apply explicit user scrub frame
  useEffect(() => {
    if (scrubFrame !== null) {
      floatFrameRef.current = scrubFrame;
      lastReportedFrameRef.current = scrubFrame;
    }
  }, [scrubFrame]);

  // Sync frame container, WebGL buffer, camera projection, and redraw in the
  // same frame as ResizeObserver so pane toggles and drags never flash or stretch.
  const applyViewportSize = useCallback((width: number, height: number) => {
    const frameEl = frameElRef.current;
    if (frameEl) {
      frameEl.style.width = `${width}px`;
      frameEl.style.height = `${height}px`;
    }

    const renderer = rendererRef.current;
    const camera = cameraRef.current;
    const skyCamera = skyCameraRef.current;
    if (!renderer || !camera) return;

    const changed =
      lastCanvasSizeRef.current.width !== width ||
      lastCanvasSizeRef.current.height !== height;
    if (!changed) return;

    lastCanvasSizeRef.current = { width, height };
    renderer.setSize(width, height, true);
    const aspect = width / Math.max(1, height);
    camera.aspect = aspect;
    camera.fov = sourceFov43ToVerticalDeg(viewmodelFovRef.current);
    camera.updateProjectionMatrix();

    if (skyCamera) {
      skyCamera.aspect = aspect;
      skyCamera.fov = sourceFov43ToVerticalDeg(fovDesiredRef.current);
      skyCamera.updateProjectionMatrix();
    }

    if (renderSceneRef.current) {
      renderSceneRef.current();
      lastResizeRenderTsRef.current = performance.now();
    }
  }, []);

  // Compute exact aspect-ratio frame inside outer container
  useEffect(() => {
    const outer = outerRef.current;
    if (!outer) return;

    const recalc = (syncReact: boolean) => {
      const rect = outer.getBoundingClientRect();
      const availW = Math.max(280, rect.width - 20);
      const availH = Math.max(220, rect.height - 20);
      const targetAspect = aspectModeToRatio(cameraSettings.aspectRatio);

      let w = availW;
      let h = availH;
      if (targetAspect) {
        h = w / targetAspect;
        if (h > availH) {
          h = availH;
          w = h * targetAspect;
        }
      }

      const nextW = Math.floor(w);
      const nextH = Math.floor(h);
      if (
        frameSizeRef.current.width === nextW &&
        frameSizeRef.current.height === nextH
      ) {
        return;
      }
      frameSizeRef.current = { width: nextW, height: nextH };
      applyViewportSize(nextW, nextH);
      // Commit HUD/overlay React state synchronously inside ResizeObserver so
      // Tf2HudOverlay, crosshair, and telemetry never lag 1 frame behind WebGL.
      if (syncReact) {
        flushSync(() => {
          setFrameSize({ width: nextW, height: nextH });
        });
      } else {
        setFrameSize({ width: nextW, height: nextH });
      }
    };

    recalc(false);
    const ro = new ResizeObserver(() => recalc(true));
    ro.observe(outer);
    return () => ro.disconnect();
  }, [cameraSettings.aspectRatio, applyViewportSize]);

  // Helper to place gizmoProxy in visible scene space matching customRoot
  const syncGizmoProxyToCustom = () => {
    const proxy = gizmoProxyRef.current;
    const customRoot = customRootRef.current;
    if (!proxy || !customRoot) return;

    const anchor = gizmoAnchorRef.current;
    const posInMinmode = anchor
      .clone()
      .applyQuaternion(customRoot.quaternion)
      .add(customRoot.position)
      .add(minmodeVecRef.current);

    if (flipRef.current) {
      posInMinmode.x = -posInMinmode.x;
      proxy.quaternion.copy(flipQuatX(customRoot.quaternion));
    } else {
      proxy.quaternion.copy(customRoot.quaternion);
    }
    proxy.position.copy(posInMinmode);
  };

  // Initialize Three.js WebGL scene + 60fps animation loop once
  useEffect(() => {
    const mount = mountRef.current;
    if (!mount) return;

    const scene = new THREE.Scene();
    sceneRef.current = scene;

    // Dedicated skybox pass rendered at `fov_desired` so changing `viewmodel_fov`
    // only zooms the weapon (matching TF2 world vs viewmodel projection).
    const skyScene = new THREE.Scene();
    skySceneRef.current = skyScene;
    const skyCamera = new THREE.PerspectiveCamera(74, 16 / 9, 0.1, 10);
    skyCamera.position.set(0, 0, 0);
    skyCamera.lookAt(0, 0, -1);
    skyCameraRef.current = skyCamera;

    // Match Source Engine CViewRender::DrawViewModels zNearViewmodel = 1.0f
    const camera = new THREE.PerspectiveCamera(42, 16 / 9, 1.0, 400);
    camera.position.set(0, 0, 0);
    camera.lookAt(0, 0, -10);
    cameraRef.current = camera;

    const renderer = new THREE.WebGLRenderer({
      antialias: true,
      alpha: true,
      powerPreference: 'high-performance',
    });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    renderer.toneMapping = THREE.ACESFilmicToneMapping;
    renderer.toneMappingExposure = 1.08;
    mount.innerHTML = '';
    mount.appendChild(renderer.domElement);
    rendererRef.current = renderer;

    const studioEnv = createStudioEnvMap(renderer);
    studioEnvMapRef.current = studioEnv;

    const hemi = new THREE.HemisphereLight(0xdbeafe, 0x3f2e24, 1.1);
    scene.add(hemi);
    hemiLightRef.current = hemi;

    const keyLight = new THREE.DirectionalLight(0xfff4e0, 1.75);
    keyLight.position.set(14, 24, 18);
    scene.add(keyLight);
    keyLightRef.current = keyLight;

    const fillLight = new THREE.DirectionalLight(0x93c5fd, 0.65);
    fillLight.position.set(-20, 8, -10);
    scene.add(fillLight);
    fillLightRef.current = fillLight;

    const rimLight = new THREE.DirectionalLight(0xfbbf24, 0.65);
    rimLight.position.set(0, -10, -24);
    scene.add(rimLight);
    rimLightRef.current = rimLight;

    const grid = new THREE.GridHelper(240, 24, 0x3f3f46, 0x27272a);
    grid.position.set(0, -34, -40);
    scene.add(grid);
    gridRef.current = grid;

    const flipRoot = new THREE.Group();
    const minmodeRoot = new THREE.Group();
    const customRoot = new THREE.Group();
    const ghostRoot = new THREE.Group();
    const companionMinmodeRoot = new THREE.Group();
    const companionCustomRoot = new THREE.Group();

    minmodeRoot.add(customRoot);
    minmodeRoot.add(ghostRoot);
    companionMinmodeRoot.add(companionCustomRoot);
    flipRoot.add(minmodeRoot);
    flipRoot.add(companionMinmodeRoot);
    scene.add(flipRoot);

    // Independent proxy in positive-determinant scene space so TransformControls
    // works identically whether cl_flipviewmodels is ON or OFF and is always visible.
    const gizmoProxy = new THREE.Object3D();
    gizmoProxy.position.copy(DEFAULT_GIZMO_ANCHOR);
    scene.add(gizmoProxy);

    flipRootRef.current = flipRoot;
    minmodeRootRef.current = minmodeRoot;
    customRootRef.current = customRoot;
    ghostRootRef.current = ghostRoot;
    companionMinmodeRootRef.current = companionMinmodeRoot;
    companionCustomRootRef.current = companionCustomRoot;
    gizmoProxyRef.current = gizmoProxy;

    const controls = new TransformControls(camera, renderer.domElement);
    controls.setSize(0.5);
    controls.setSpace('world');
    controls.attach(gizmoProxy);
    scene.add(controls.getHelper());
    controlsRef.current = controls;

    controls.addEventListener('dragging-changed', (ev) => {
      const active = Boolean(ev.value);
      draggingRef.current = active;
      if (active) {
        if (customRootRef.current && gizmoProxyRef.current) {
          dragStartProxyPosRef.current.copy(gizmoProxyRef.current.position);
          dragStartProxyQuatRef.current.copy(gizmoProxyRef.current.quaternion);
          dragStartCustomPosRef.current.copy(customRootRef.current.position);
          dragStartCustomQuatRef.current.copy(customRootRef.current.quaternion);
          dragStartPivotInCustomRef.current.copy(gizmoAnchorRef.current);
        }
        onGizmoDragStartRef.current?.();
      } else {
        onGizmoDragEndRef.current?.();
      }
    });

    controls.addEventListener('objectChange', () => {
      if (!draggingRef.current || !customRootRef.current || !gizmoProxyRef.current) return;

      const isFlipped = flipRef.current;
      const proxyPos = gizmoProxyRef.current.position;
      const proxyQuat = gizmoProxyRef.current.quaternion;

      // Delta in unflipped camera space
      const deltaPos = proxyPos.clone().sub(dragStartProxyPosRef.current);
      if (isFlipped) deltaPos.x = -deltaPos.x;

      const startQ = dragStartProxyQuatRef.current;
      const rawDeltaQ = proxyQuat.clone().multiply(startQ.clone().invert());
      const deltaQ = isFlipped ? flipQuatX(rawDeltaQ) : rawDeltaQ;

      const newCustomQuat = deltaQ.multiply(dragStartCustomQuatRef.current).normalize();

      // Rotate around the visible weapon pivot instead of flying around camera (0,0,0)
      const oldWorldPivot = dragStartPivotInCustomRef.current
        .clone()
        .applyQuaternion(dragStartCustomQuatRef.current)
        .add(dragStartCustomPosRef.current);
      const newWorldPivot = oldWorldPivot.clone().add(deltaPos);
      const newCustomPos = newWorldPivot.sub(
        dragStartPivotInCustomRef.current.clone().applyQuaternion(newCustomQuat)
      );

      customRootRef.current.position.copy(newCustomPos);
      customRootRef.current.quaternion.copy(newCustomQuat);

      const patch = threeTransformToHorsie(newCustomPos, newCustomQuat);
      onTransformChangeRef.current(patch);
    });

    const renderScene = () => {
      if (hasSkyBackgroundRef.current && skySceneRef.current && skyCameraRef.current) {
        renderer.autoClear = false;
        renderer.clear();
        renderer.render(skySceneRef.current, skyCameraRef.current);
        renderer.clearDepth();
        renderer.render(scene, camera);
      } else {
        renderer.autoClear = true;
        renderer.render(scene, camera);
      }
    };
    renderSceneRef.current = renderScene;
    lastCanvasSizeRef.current = { width: 0, height: 0 };
    applyViewportSize(frameSizeRef.current.width, frameSizeRef.current.height);

    let rafId = 0;
    let lastTs = performance.now();

    const renderLoop = (now: number) => {
      rafId = requestAnimationFrame(renderLoop);
      const dt = Math.min(0.1, Math.max(0, (now - lastTs) / 1000));
      lastTs = now;

      const activeKf = keyframesRef.current;
      const idleKf = idleKeyframesRef.current;
      const isStaticFreeze = !compareStockRef.current && frozenToIdleRef.current;

      if (isStaticFreeze && idleKf) {
        applyLocalFkPose(
          idleKf,
          armsSkeletonRef.current,
          weaponSkeletonRef.current,
          0
        );
      } else if (activeKf) {
        if (playingRef.current && activeKf.numFrames > 1) {
          const fps = activeKf.fps > 0.01 ? activeKf.fps : 30;
          const nextF = floatFrameRef.current + dt * fps * speedRef.current;
          floatFrameRef.current = nextF % activeKf.numFrames;
          const intF = Math.floor(floatFrameRef.current);
          if (intF !== lastReportedFrameRef.current) {
            lastReportedFrameRef.current = intF;
            onFrameTickRef.current(intF);
          }
        }
        applyLocalFkPose(
          activeKf,
          armsSkeletonRef.current,
          weaponSkeletonRef.current,
          floatFrameRef.current
        );
      }

      const compKf = companionKeyframesRef.current;
      if (
        compKf &&
        companionCustomRootRef.current?.visible &&
        (companionArmsSkeletonRef.current || companionWeaponSkeletonRef.current)
      ) {
        if (companionFrozenToIdleRef.current) {
          applyLocalFkPose(
            compKf,
            companionArmsSkeletonRef.current,
            companionWeaponSkeletonRef.current,
            0
          );
        } else {
          if (playingRef.current && compKf.numFrames > 1) {
            const fps = compKf.fps > 0.01 ? compKf.fps : 30;
            companionFloatFrameRef.current =
              (companionFloatFrameRef.current + dt * fps * speedRef.current) %
              compKf.numFrames;
          }
          applyLocalFkPose(
            compKf,
            companionArmsSkeletonRef.current,
            companionWeaponSkeletonRef.current,
            companionFloatFrameRef.current
          );
        }
      }

      // Skip duplicate render if ResizeObserver already rendered after this frame's start timestamp.
      if (now > lastResizeRenderTsRef.current) {
        renderScene();
      }
    };

    rafId = requestAnimationFrame(renderLoop);

    return () => {
      cancelAnimationFrame(rafId);
      renderSceneRef.current = null;
      lastCanvasSizeRef.current = { width: 0, height: 0 };
      controls.detach();
      controls.dispose();
      armsSkeletonRef.current?.skeleton.dispose();
      weaponSkeletonRef.current?.skeleton.dispose();
      companionArmsSkeletonRef.current?.skeleton.dispose();
      companionWeaponSkeletonRef.current?.skeleton.dispose();
      for (const entry of managedMaterialsRef.current) {
        disposeManagedMaterial(entry);
      }
      managedMaterialsRef.current = [];
      for (const entry of companionManagedMaterialsRef.current) {
        disposeManagedMaterial(entry);
      }
      companionManagedMaterialsRef.current = [];
      for (const cubeTexture of mapGpuCacheRef.current.values()) {
        cubeTexture.dispose();
      }
      mapGpuCacheRef.current.clear();
      studioEnvMapRef.current?.dispose();
      studioEnvMapRef.current = null;
      disposeObject3D(scene, true);
      renderer.dispose();
    };
  }, []);

  // Update viewmodel camera FOV and TF2 skybox world FOV
  useEffect(() => {
    const camera = cameraRef.current;
    const skyCamera = skyCameraRef.current;
    if (!camera) return;

    camera.fov = sourceFov43ToVerticalDeg(cameraSettings.viewmodelFov);
    camera.updateProjectionMatrix();

    if (skyCamera) {
      skyCamera.fov = sourceFov43ToVerticalDeg(cameraSettings.fovDesired);
      skyCamera.updateProjectionMatrix();
    }

    renderSceneRef.current?.();
  }, [cameraSettings.viewmodelFov, cameraSettings.fovDesired]);

  // Update grid & gizmo state
  useEffect(() => {
    const controls = controlsRef.current;
    const grid = gridRef.current;
    if (grid) {
      grid.visible = cameraSettings.backdrop === 'grid';
    }
    if (controls) {
      const helper = controls.getHelper();
      if (compareStock || cameraSettings.gizmoMode === 'off' || !liveBehavior.visible) {
        controls.enabled = false;
        helper.visible = false;
      } else {
        controls.enabled = true;
        helper.visible = true;
        controls.setMode(cameraSettings.gizmoMode);
        controls.setSpace(cameraSettings.gizmoMode === 'rotate' ? 'local' : 'world');
      }
    }
  }, [cameraSettings.backdrop, cameraSettings.gizmoMode, liveBehavior.visible, compareStock]);

  // Build GPU SkinnedMesh rigs whenever rig or ghost changes (NO rebuild on flip!)
  useEffect(() => {
    const customRoot = customRootRef.current;
    const ghostRoot = ghostRootRef.current;
    if (!customRoot || !ghostRoot) return;

    clearSkinnedRig(
      customRoot,
      managedMaterialsRef,
      armsSkeletonRef,
      weaponSkeletonRef,
      maskedEntriesRef
    );
    while (ghostRoot.children.length > 0) {
      const child = ghostRoot.children[0];
      ghostRoot.remove(child);
      disposeObject3D(child);
    }

    if (!rig) return;

    const maxGpuAniso = rendererRef.current?.capabilities.getMaxAnisotropy() ?? 1;
    const activeProfile = graphicsProfileRef.current;
    const envMap = studioEnvMapRef.current;
    const built = populateSkinnedRig(
      customRoot,
      rig,
      activeProfile,
      envMap,
      maxGpuAniso
    );
    armsSkeletonRef.current = built.armsBundle;
    weaponSkeletonRef.current = built.weaponBundle;
    maskedEntriesRef.current = built.entries;
    managedMaterialsRef.current = built.managed;

    // Always build Ghost meshes once per rig so toggling Ghost is a 0ms visibility flip.
    const ghostItemFlip = new THREE.Group();
    ghostItemFlip.scale.set(built.itemFlipX, 1, 1);
    ghostItemFlip.add(
      buildSkinnedGroup(
        rig.armsModel,
        built.armsBundle,
        true,
        activeProfile,
        envMap,
        maxGpuAniso
      ).group
    );
    if (rig.weaponModel && built.weaponBundle) {
      ghostItemFlip.add(
        buildSkinnedGroup(
          rig.weaponModel,
          built.weaponBundle,
          true,
          activeProfile,
          envMap,
          maxGpuAniso
        ).group
      );
    }
    ghostRoot.add(ghostItemFlip);

    // Re-apply current arm mask immediately without making removeArmSide rebuild the rig.
    applyArmMask(
      built.entries,
      compareStockRef.current ? 'none' : removeArmSideRef.current
    );
  }, [rig]);

  // Build optional companion GPU SkinnedMesh rig (e.g. Revolver/Knife/Sapper paired with Spy watch)
  useEffect(() => {
    const compCustomRoot = companionCustomRootRef.current;
    if (!compCustomRoot) return;

    clearSkinnedRig(
      compCustomRoot,
      companionManagedMaterialsRef,
      companionArmsSkeletonRef,
      companionWeaponSkeletonRef,
      companionMaskedEntriesRef
    );

    if (!companionRig) return;

    const maxGpuAniso = rendererRef.current?.capabilities.getMaxAnisotropy() ?? 1;
    const built = populateSkinnedRig(
      compCustomRoot,
      companionRig,
      graphicsProfileRef.current,
      studioEnvMapRef.current,
      maxGpuAniso
    );
    companionArmsSkeletonRef.current = built.armsBundle;
    companionWeaponSkeletonRef.current = built.weaponBundle;
    companionMaskedEntriesRef.current = built.entries;
    companionManagedMaterialsRef.current = built.managed;

    applyArmMask(built.entries, companionRemoveArmSideRef.current);
  }, [companionRig]);

  // Sync optional TF2 skybox backdrop and consistent studio lighting for active graphics profile
  useEffect(() => {
    const renderer = rendererRef.current;
    const skyScene = skySceneRef.current;
    if (!renderer || !skyScene) return;

    const mapActive =
      isMapBackdrop(cameraSettings.backdrop) &&
      mapEnv !== null &&
      mapEnv.mapId === cameraSettings.backdrop;

    if (mapActive && mapEnv) {
      let cubeTexture = mapGpuCacheRef.current.get(mapEnv.mapId);
      if (!cubeTexture) {
        cubeTexture = buildCubeTextureFromPayload(mapEnv);
        mapGpuCacheRef.current.set(mapEnv.mapId, cubeTexture);
      }
      skyScene.background = cubeTexture;
      hasSkyBackgroundRef.current = true;
    } else {
      skyScene.background = null;
      hasSkyBackgroundRef.current = false;
    }

    const rigLights = getStudioLighting(graphicsProfile);
    skyScene.backgroundIntensity = rigLights.backgroundIntensity;
    if (hemiLightRef.current) {
      hemiLightRef.current.color.copy(rigLights.hemiSky);
      hemiLightRef.current.groundColor.copy(rigLights.hemiGround);
      hemiLightRef.current.intensity = rigLights.hemiIntensity;
    }
    if (keyLightRef.current) {
      keyLightRef.current.color.copy(rigLights.keyColor);
      keyLightRef.current.position.copy(rigLights.keyPosition);
      keyLightRef.current.intensity = rigLights.keyIntensity;
    }
    if (fillLightRef.current) {
      fillLightRef.current.color.copy(rigLights.fillColor);
      fillLightRef.current.position.copy(rigLights.fillPosition);
      fillLightRef.current.intensity = rigLights.fillIntensity;
    }
    if (rimLightRef.current) {
      rimLightRef.current.color.copy(rigLights.rimColor);
      rimLightRef.current.position.copy(rigLights.rimPosition);
      rimLightRef.current.intensity = rigLights.rimIntensity;
    }
    renderer.toneMappingExposure = rigLights.exposure;

    const maxGpuAniso = renderer.capabilities.getMaxAnisotropy() ?? 1;
    const envMap = studioEnvMapRef.current;
    for (const entry of managedMaterialsRef.current) {
      applyProfileToManagedMaterial(entry, graphicsProfile, envMap, maxGpuAniso);
    }
    for (const entry of companionManagedMaterialsRef.current) {
      applyProfileToManagedMaterial(entry, graphicsProfile, envMap, maxGpuAniso);
    }
  }, [cameraSettings.backdrop, mapEnv, graphicsProfile]);

  // Swap masked triangle indices in 0ms on arm-removal toggle or stock compare (zero stretched polygons!)
  useEffect(() => {
    applyArmMask(maskedEntriesRef.current, compareStock ? 'none' : removeArmSide);
  }, [removeArmSide, compareStock]);

  // Swap companion masked indices using the companion group's saved arm-removal setting
  useEffect(() => {
    applyArmMask(companionMaskedEntriesRef.current, companionRemoveArmSide);
  }, [companionRemoveArmSide]);

  // Apply companion minmode vector, visibility, and saved transform (kept intact in Compare Stock)
  useEffect(() => {
    const compMinmodeRoot = companionMinmodeRootRef.current;
    const compCustomRoot = companionCustomRootRef.current;
    if (!compMinmodeRoot || !compCustomRoot) return;

    if (!companionRig) {
      compCustomRoot.visible = false;
      return;
    }

    applyMinmodePosition(compMinmodeRoot, companionRig, cameraSettings.minViewmodels);

    compCustomRoot.visible = companionLiveBehavior?.visible ?? true;
    if (companionSettings) {
      const { position, quaternion } = horsieTransformToThree(companionSettings);
      compCustomRoot.position.copy(position);
      compCustomRoot.quaternion.copy(quaternion);
    } else {
      compCustomRoot.position.set(0, 0, 0);
      compCustomRoot.quaternion.identity();
    }
  }, [
    companionRig,
    companionSettings,
    companionLiveBehavior?.visible,
    cameraSettings.minViewmodels,
  ]);

  // Apply flip, official Valve minmode vector, live visibility, exact studiomdl transform, and sync gizmo
  useEffect(() => {
    const flipRoot = flipRootRef.current;
    const minmodeRoot = minmodeRootRef.current;
    const customRoot = customRootRef.current;
    const ghostRoot = ghostRootRef.current;
    if (!flipRoot || !minmodeRoot || !customRoot || !ghostRoot) return;

    flipRoot.scale.set(cameraSettings.flipViewmodels ? -1 : 1, 1, 1);

    const mv = applyMinmodePosition(minmodeRoot, rig, cameraSettings.minViewmodels);
    minmodeVecRef.current.copy(mv);

    if (compareStock) {
      customRoot.visible = true;
      ghostRoot.visible = false;
      customRoot.position.set(0, 0, 0);
      customRoot.quaternion.identity();
      syncGizmoProxyToCustom();
    } else {
      customRoot.visible = liveBehavior.visible;
      ghostRoot.visible = cameraSettings.showGhost;

      if (!draggingRef.current) {
        const { position, quaternion } = horsieTransformToThree(groupSettings);
        customRoot.position.copy(position);
        customRoot.quaternion.copy(quaternion);
        syncGizmoProxyToCustom();
      }
    }
  }, [
    rig,
    groupSettings,
    cameraSettings.flipViewmodels,
    cameraSettings.minViewmodels,
    cameraSettings.showGhost,
    liveBehavior.visible,
    compareStock,
  ]);

  const vFov = sourceFov43ToVerticalDeg(cameraSettings.viewmodelFov);
  const actualAspect = frameSize.width / Math.max(1, frameSize.height);
  const effHFov = verticalFovToHorizontalDeg(vFov, actualAspect);
  const isLetterboxed = cameraSettings.aspectRatio !== 'fill';

  return (
    <div
      ref={outerRef}
      className="relative flex-1 flex items-center justify-center bg-surface-void overflow-hidden select-none"
    >
      <div
        ref={frameElRef}
        className={`relative ${
          isLetterboxed ? 'border-x border-line-subtle shadow-[0_0_0_1px_rgba(0,0,0,0.4)]' : ''
        }`}
        style={{
          width: frameSize.width,
          height: frameSize.height,
          ...getBackdropStyle(cameraSettings.backdrop),
        }}
      >
        <div className="relative w-full h-full overflow-hidden isolate z-0">
          <div ref={mountRef} className="w-full h-full" />
        </div>

        <ViewportOverlays
          cameraSettings={cameraSettings}
          frameWidth={frameSize.width}
          frameHeight={frameSize.height}
          effectiveHFov={effHFov}
          rig={rig}
          classId={classId}
          classNameLabel={classNameLabel}
          weaponLabel={weaponLabel}
          hudData={hudData}
          liveBehavior={liveBehavior}
          removeArmSide={removeArmSide}
          compareStock={compareStock}
          modelPicker={modelPicker}
          companionPicker={companionPicker}
          loading={loading}
          error={error}
          onRetry={onRetry}
        />
      </div>
    </div>
  );
};
