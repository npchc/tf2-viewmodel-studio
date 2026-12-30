import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { createDefaultGroupSettings } from '../src/types';
import {
  aspectModeToRatio,
  detectAnimationRole,
  evaluateHorsieLiveBehavior,
  getArmRemovalSide,
  horsieTransformToThree,
  sourceFov43ToVerticalDeg,
  threeTransformToHorsie,
  valveMinmodeToThree,
  verticalFovToHorizontalDeg,
} from '../src/viewport/sourceMath';

const approx = (actual: number, expected: number, eps = 1e-2) => {
  assert.ok(
    Math.abs(actual - expected) <= eps,
    `expected ${expected} ± ${eps}, got ${actual}`
  );
};

test('source 4:3 FOV round-trips through vertical FOV', () => {
  const vFov = sourceFov43ToVerticalDeg(90);
  approx(vFov, 73.739795, 1e-4);
  approx(verticalFovToHorizontalDeg(vFov, 4 / 3), 90, 1e-4);
  assert.equal(aspectModeToRatio('16:9'), 16 / 9);
  assert.equal(aspectModeToRatio('fill'), null);
});

test('horsieTransformToThree uses YZX Euler and R * T composition and round-trips', () => {
  const s = createDefaultGroupSettings();
  s.xPosition = 2.5;
  s.yPosition = -4.25;
  s.zPosition = 1.75;
  s.xRotation = 12;
  s.yRotation = -18;
  s.zRotation = 25;

  const { position, euler, quaternion, localPosition } = horsieTransformToThree(s);
  assert.equal(euler.order, 'YZX');
  assert.deepEqual(localPosition.toArray(), [2.5, -1.75, 4.25]);

  // Verify M = R * T(localPos), NOT T(localPos) * R
  const rotatedLocal = localPosition.clone().applyQuaternion(quaternion);
  approx(position.x, rotatedLocal.x, 1e-6);
  approx(position.y, rotatedLocal.y, 1e-6);
  approx(position.z, rotatedLocal.z, 1e-6);

  const back = threeTransformToHorsie(position, quaternion);
  approx(back.xPosition, s.xPosition, 0.02);
  approx(back.yPosition, s.yPosition, 0.02);
  approx(back.zPosition, s.zPosition, 0.02);
  approx(back.xRotation, s.xRotation, 0.02);
  approx(back.yRotation, s.yRotation, 0.02);
  approx(back.zRotation, s.zRotation, 0.02);
});

test('valveMinmodeToThree maps [forward, right, up] to camera space', () => {
  const v = valveMinmodeToThree([10, -2, -6]);
  assert.deepEqual(v.toArray(), [-2, -6, -10]);
  assert.ok(v instanceof THREE.Vector3);
});

test('detectAnimationRole prioritizes explicit roles then sequence heuristics', () => {
  const roles = {
    idle: 'custom_rest',
    draw: 'sg_draw',
    attack: null,
    secondaryAttack: null,
    reload: null,
    backstab: null,
    backstabReady: null,
  };
  assert.equal(detectAnimationRole('custom_rest', roles), 'idle');
  assert.equal(detectAnimationRole('knife_backstab_down', undefined), 'backstabReady');
  assert.equal(detectAnimationRole('knife_backstab', undefined), 'backstab');
  assert.equal(detectAnimationRole('sg_reload_end', undefined), 'reload');
});

test('evaluateHorsieLiveBehavior handles Hidden, Keep_*_visible, Static_*, and Spy instant backstab', () => {
  const s = createDefaultGroupSettings();
  s.hidden = true;
  s.extra['Keep_backstab_detection_visible(y/n)'] = 'y';
  s.extra['Instant_backstab_detection(y/n)'] = 'y';

  const hiddenDown = evaluateHorsieLiveBehavior('backstabReady', s, 'knife_backstab_down');
  assert.equal(hiddenDown.visible, false);
  assert.equal(hiddenDown.statusKind, 'hidden');

  const keptIdle = evaluateHorsieLiveBehavior('backstabReady', s, 'knife_backstab_idle');
  assert.equal(keptIdle.visible, true);
  assert.equal(keptIdle.statusKind, 'keptVisible');

  s.hidden = false;
  s.extra['Static_idle(y/n)'] = 'y';
  const staticIdle = evaluateHorsieLiveBehavior('idle', s, 'sg_idle');
  assert.equal(staticIdle.frozenToIdle, true);
  assert.equal(staticIdle.statusKind, 'static');
});

test('getArmRemovalSide supports Sniper Remove_right_arm and standard Remove_left_arm', () => {
  const s = createDefaultGroupSettings();
  assert.equal(getArmRemovalSide('scout', s), 'none');

  s.extra['Remove_left_arm(y/n)'] = 'y';
  assert.equal(getArmRemovalSide('scout', s), 'left');

  s.extra['Remove_right_arm(y/n)'] = 'y';
  assert.equal(getArmRemovalSide('scout', s), 'left');
  assert.equal(getArmRemovalSide('sniper', s), 'right');
});
