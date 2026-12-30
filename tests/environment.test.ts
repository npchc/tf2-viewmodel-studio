import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { buildCubeTextureFromPayload } from '../src/viewport/environment';
import type { MapEnvironmentPayload } from '../src/types';

function encodeRgbaBase64(pixels: Uint8Array): string {
  return Buffer.from(pixels).toString('base64');
}

test('buildCubeTextureFromPayload wraps all 6 faces in THREE.DataTexture with expected orientation', () => {
  const size = 2;
  // Build 6 distinct 2x2 faces: left pixel != right pixel so horizontal flip is observable.
  const makeFace = (rLeft: number, rRight: number, tag: number) =>
    new Uint8Array([
      rLeft, tag, 0, 255, rRight, tag, 0, 255,
      rLeft, tag, 1, 255, rRight, tag, 1, 255,
    ]);

  // Canonical Source order: [ft, bk, lf, rt, up, dn]
  const payload: MapEnvironmentPayload = {
    mapId: 'badwater',
    skyName: 'sky_hydro_01',
    faceSize: size,
    textures: [
      { width: size, height: size, rgbaBase64: encodeRgbaBase64(makeFace(10, 20, 1)) }, // ft
      { width: size, height: size, rgbaBase64: encodeRgbaBase64(makeFace(30, 40, 2)) }, // bk
      { width: size, height: size, rgbaBase64: encodeRgbaBase64(makeFace(50, 60, 3)) }, // lf
      { width: size, height: size, rgbaBase64: encodeRgbaBase64(makeFace(70, 80, 4)) }, // rt
      { width: size, height: size, rgbaBase64: encodeRgbaBase64(makeFace(90, 100, 5)) }, // up
      { width: size, height: size, rgbaBase64: encodeRgbaBase64(makeFace(110, 120, 6)) }, // dn
    ],
    faceIndices: [0, 1, 2, 3, 4, 5],
  };

  const cube = buildCubeTextureFromPayload(payload);
  assert.equal(cube.colorSpace, THREE.SRGBColorSpace);
  assert.equal(cube.format, THREE.RGBAFormat);
  assert.equal(cube.type, THREE.UnsignedByteType);
  assert.equal(cube.flipY, false);
  assert.equal(cube.image.length, 6);

  // WebGL CubeTexture order: [+X: lf(flipped), -X: rt(flipped), +Y: up, -Y: dn, +Z: bk(flipped), -Z: ft(flipped)]
  const expected: Array<[number, number, number]> = [
    [60, 50, 3],
    [80, 70, 4],
    [90, 100, 5],
    [110, 120, 6],
    [40, 30, 2],
    [20, 10, 1],
  ];

  for (let i = 0; i < 6; i++) {
    const face = cube.image[i] as THREE.DataTexture;
    assert.equal(face.isDataTexture, true, `face ${i} must be a THREE.DataTexture`);
    assert.equal(face.format, THREE.RGBAFormat);
    assert.equal(face.type, THREE.UnsignedByteType);
    assert.equal(face.image.width, size);
    assert.equal(face.image.height, size);
    const data = face.image.data as Uint8Array;
    assert.deepEqual([data[0], data[4], data[1]], expected[i]);
  }
});
