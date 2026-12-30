import * as THREE from 'three';
import type { BackdropMode, MapEnvironmentPayload } from '../types';
import type { EffectiveGraphicsProfile } from './graphicsProfile';

export type MapBackdropMode = Exclude<BackdropMode, 'studio' | 'grid'>;

export const MAP_BACKDROP_MODES: readonly MapBackdropMode[] = ['badwater', 'process'];

export const ALL_BACKDROP_MODES: readonly BackdropMode[] = [
  'studio',
  'grid',
  ...MAP_BACKDROP_MODES,
];

export function isMapBackdrop(mode: BackdropMode): mode is MapBackdropMode {
  return mode !== 'studio' && mode !== 'grid';
}

export interface StudioLightingRig {
  hemiSky: THREE.Color;
  hemiGround: THREE.Color;
  hemiIntensity: number;
  keyColor: THREE.Color;
  keyPosition: THREE.Vector3;
  keyIntensity: number;
  fillColor: THREE.Color;
  fillPosition: THREE.Vector3;
  fillIntensity: number;
  rimColor: THREE.Color;
  rimPosition: THREE.Vector3;
  rimIntensity: number;
  exposure: number;
  backgroundIntensity: number;
}

export function createStudioEnvMap(renderer: THREE.WebGLRenderer): THREE.Texture {
  const pmrem = new THREE.PMREMGenerator(renderer);
  pmrem.compileEquirectangularShader();

  const envScene = new THREE.Scene();
  envScene.background = new THREE.Color(0x282b30);

  const skyGeo = new THREE.SphereGeometry(20, 16, 12);
  const skyMat = new THREE.MeshBasicMaterial({
    color: 0x3b424c,
    side: THREE.BackSide,
  });
  envScene.add(new THREE.Mesh(skyGeo, skyMat));

  const cardGeo = new THREE.PlaneGeometry(14, 14);
  const keyCard = new THREE.Mesh(
    cardGeo,
    new THREE.MeshBasicMaterial({ color: 0xfff0d8, side: THREE.DoubleSide })
  );
  keyCard.position.set(10, 12, 10);
  keyCard.lookAt(0, 0, 0);
  envScene.add(keyCard);

  const fillCard = new THREE.Mesh(
    cardGeo,
    new THREE.MeshBasicMaterial({ color: 0x9ec5fe, side: THREE.DoubleSide })
  );
  fillCard.position.set(-12, 5, -4);
  fillCard.lookAt(0, 0, 0);
  envScene.add(fillCard);

  const bounceCard = new THREE.Mesh(
    new THREE.PlaneGeometry(18, 18),
    new THREE.MeshBasicMaterial({ color: 0x4b3c30, side: THREE.DoubleSide })
  );
  bounceCard.position.set(0, -10, 0);
  bounceCard.lookAt(0, 0, 0);
  envScene.add(bounceCard);

  const rimCard = new THREE.Mesh(
    new THREE.PlaneGeometry(10, 6),
    new THREE.MeshBasicMaterial({ color: 0xfde68a, side: THREE.DoubleSide })
  );
  rimCard.position.set(0, 4, -12);
  rimCard.lookAt(0, 0, 0);
  envScene.add(rimCard);

  const rt = pmrem.fromScene(envScene, 0.04);

  skyGeo.dispose();
  skyMat.dispose();
  cardGeo.dispose();
  envScene.traverse((obj) => {
    if (obj instanceof THREE.Mesh) {
      obj.geometry.dispose();
      if (obj.material instanceof THREE.Material) obj.material.dispose();
    }
  });
  pmrem.dispose();

  return rt.texture;
}

function decodeBase64ToUint8(b64: string): Uint8Array {
  const binary = atob(b64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) {
    bytes[i] = binary.charCodeAt(i);
  }
  return bytes;
}

function flipRgbaHorizontal(src: Uint8Array, w: number, h: number): Uint8Array {
  const out = new Uint8Array(src.length);
  const rowBytes = w * 4;
  for (let y = 0; y < h; y++) {
    const rowOff = y * rowBytes;
    for (let x = 0; x < w; x++) {
      const s = rowOff + x * 4;
      const d = rowOff + (w - 1 - x) * 4;
      out[d] = src[s];
      out[d + 1] = src[s + 1];
      out[d + 2] = src[s + 2];
      out[d + 3] = src[s + 3];
    }
  }
  return out;
}

/**
 * Builds a WebGL `CubeTexture` from a TF2 skybox payload.
 *
 * Rust sends `faceIndices` in canonical Source order `[ft, bk, lf, rt, up, dn]`.
 * Horizontal ring (viewer inside) is `rt | ft | lf | bk`, mapping to WebGL CubeMap faces
 * `[+X, -X, +Y, -Y, +Z, -Z]` as `[lf, rt, up, dn, bk, ft]` with side faces horizontally flipped.
 */
export function buildCubeTextureFromPayload(
  payload: MapEnvironmentPayload
): THREE.CubeTexture {
  const decodedRaw = payload.textures.map((t) => ({
    width: t.width,
    height: t.height,
    data: decodeBase64ToUint8(t.rgbaBase64),
  }));

  const flippedCache = new Map<number, Uint8Array>();
  const getFlipped = (idx: number): Uint8Array => {
    const hit = flippedCache.get(idx);
    if (hit) return hit;
    const tex = decodedRaw[idx];
    const flp = flipRgbaHorizontal(tex.data, tex.width, tex.height);
    flippedCache.set(idx, flp);
    return flp;
  };

  const [ftIdx, bkIdx, lfIdx, rtIdx, upIdx, dnIdx] = payload.faceIndices;
  const size = payload.faceSize;

  const makeFace = (data: Uint8Array): THREE.DataTexture =>
    new THREE.DataTexture(
      data,
      size,
      size,
      THREE.RGBAFormat,
      THREE.UnsignedByteType
    );

  // Three.js 0.188 checks `image[0].isDataTexture` to upload raw RGBA faces via texSubImage2D.
  const faces = [
    makeFace(getFlipped(lfIdx)), // +X
    makeFace(getFlipped(rtIdx)), // -X
    makeFace(decodedRaw[upIdx].data), // +Y
    makeFace(decodedRaw[dnIdx].data), // -Y
    makeFace(getFlipped(bkIdx)), // +Z
    makeFace(getFlipped(ftIdx)), // -Z
  ];

  const cubeTex = new THREE.CubeTexture(faces);
  cubeTex.colorSpace = THREE.SRGBColorSpace;
  cubeTex.format = THREE.RGBAFormat;
  cubeTex.type = THREE.UnsignedByteType;
  cubeTex.flipY = false;
  cubeTex.generateMipmaps = true;
  cubeTex.minFilter = THREE.LinearMipmapLinearFilter;
  cubeTex.magFilter = THREE.LinearFilter;
  cubeTex.needsUpdate = true;
  return cubeTex;
}

export function getStudioLighting(
  profile: EffectiveGraphicsProfile
): StudioLightingRig {
  const isPhong = profile.phong;
  return {
    hemiSky: new THREE.Color(0xdbeafe),
    hemiGround: new THREE.Color(0x3f2e24),
    hemiIntensity: isPhong ? 1.1 : 1.38,
    keyColor: new THREE.Color(0xfff4e0),
    keyPosition: new THREE.Vector3(14, 24, 18),
    keyIntensity: isPhong ? 1.75 : 1.35,
    fillColor: new THREE.Color(0x93c5fd),
    fillPosition: new THREE.Vector3(-20, 8, -10),
    fillIntensity: isPhong ? 0.65 : 0.85,
    rimColor: new THREE.Color(0xfbbf24),
    rimPosition: new THREE.Vector3(0, -10, -24),
    rimIntensity: profile.rimlight ? (isPhong ? 0.65 : 0.35) : 0,
    exposure: isPhong ? 1.08 : 1.02,
    backgroundIntensity: 0.88,
  };
}
