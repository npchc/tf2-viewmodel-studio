import * as THREE from 'three';
import type {
  AnimationRole,
  AspectRatioMode,
  GroupSequenceRoles,
  GroupSettings,
} from '../types';

export const VIEWMODEL_FOV_MIN = 54;
export const VIEWMODEL_FOV_MAX = 130;

/**
 * Converts Source Engine 4:3 horizontal FOV (`viewmodel_fov`, `fov_desired`)
 * to vertical FOV in degrees, matching Source SDK 2013 `ScaleFOVByWidthRatio`.
 */
export function sourceFov43ToVerticalDeg(fov43Deg: number): number {
  const clamped = Math.max(20, Math.min(175, fov43Deg));
  const halfTan = Math.tan((clamped * Math.PI) / 360);
  return (2 * Math.atan(halfTan * 0.75) * 180) / Math.PI;
}

export function verticalFovToHorizontalDeg(vFovDeg: number, aspect: number): number {
  const halfTanV = Math.tan((vFovDeg * Math.PI) / 360);
  return (2 * Math.atan(halfTanV * aspect) * 180) / Math.PI;
}

export function aspectModeToRatio(mode: AspectRatioMode): number | null {
  switch (mode) {
    case '16:9':
      return 16 / 9;
    case '16:10':
      return 16 / 10;
    case '4:3':
      return 4 / 3;
    case '21:9':
      return 21 / 9;
    case 'fill':
      return null;
  }
}

/**
 * Exact Horsie / Valve `studiomdl.exe` `$append <seq> origin X Y Z angles X Y Z`
 * transform verified empirically against real TF2 `studiomdl.exe` output
 * (max rotation error <= 0.0004, max translation error <= 0.015 on combined multi-axis):
 *
 * Local origin shift (Source units -> Three.js camera space):
 * - `X_position`: +RIGHT (`+X`), -LEFT (`-X`)
 * - `Y_position`: +FORWARD/AWAY (`-Z`), -BACKWARD/CLOSER (`+Z`)
 * - `Z_position`: +DOWN (`-Y`), -UP (`+Y`)
 *
 * Angles (degrees), intrinsic Euler order `'YZX'` (`R_y(yaw) * R_z(roll) * R_x(pitch)`):
 * - `X_rotation` (Pitch): +pitches barrel DOWN (`-rotX`)
 * - `Y_rotation` (Roll):  +rolls CCW from viewer (`+rotZ`)
 * - `Z_rotation` (Yaw):   +yaws barrel LEFT / CCW from above (`+rotY`)
 *
 * Composition order in `studiomdl.exe` is `M = R * T(localPos)`:
 * the origin offset is rotated by `R` around the camera origin `(0, 0, 0)`.
 * Equivalent Three.js `Object3D` transform: `position = R * localPos`, `quaternion = R`.
 */
export function horsieTransformToThree(settings: GroupSettings): {
  position: THREE.Vector3;
  euler: THREE.Euler;
  quaternion: THREE.Quaternion;
  localPosition: THREE.Vector3;
} {
  const localPosition = new THREE.Vector3(
    settings.xPosition,
    -settings.zPosition,
    -settings.yPosition
  );

  const deg = Math.PI / 180;
  const euler = new THREE.Euler(
    -settings.xRotation * deg,
    settings.zRotation * deg,
    settings.yRotation * deg,
    'YZX'
  );
  const quaternion = new THREE.Quaternion().setFromEuler(euler);
  const position = localPosition.clone().applyQuaternion(quaternion);

  return { position, euler, quaternion, localPosition };
}

/**
 * Exact inverse of `horsieTransformToThree`: converts Three.js `Object3D`
 * world-relative transform (`M = T(position) * R`) back into `studiomdl`
 * `$append origin/angles` parameters (`M = R * T(localPos)`).
 */
export function threeTransformToHorsie(
  position: THREE.Vector3,
  eulerOrQuat: THREE.Euler | THREE.Quaternion
): Pick<
  GroupSettings,
  'xPosition' | 'yPosition' | 'zPosition' | 'xRotation' | 'yRotation' | 'zRotation'
> {
  const q =
    eulerOrQuat instanceof THREE.Quaternion
      ? eulerOrQuat.clone()
      : new THREE.Quaternion().setFromEuler(eulerOrQuat);
  const qInv = q.clone().invert();
  const localPos = position.clone().applyQuaternion(qInv);
  const yzx = new THREE.Euler().setFromQuaternion(q, 'YZX');
  const radToDeg = 180 / Math.PI;
  const r2 = (n: number) => {
    const v = Math.round(n * 100) / 100;
    return Object.is(v, -0) ? 0 : v;
  };

  return {
    xPosition: r2(localPos.x),
    yPosition: r2(-localPos.z),
    zPosition: r2(-localPos.y),
    xRotation: r2(-yzx.x * radToDeg),
    yRotation: r2(yzx.z * radToDeg),
    zRotation: r2(yzx.y * radToDeg),
  };
}

/**
 * Converts Valve's official `items_game.txt` `min_viewmodel_offset` vector
 * `[forward, right, up]` (Source units) into Three.js camera-space shift.
 */
export function valveMinmodeToThree(offset: [number, number, number]): THREE.Vector3 {
  return new THREE.Vector3(offset[1], offset[2], -offset[0]);
}

/**
 * Classifies a sequence name into its Horsie animation role (`idle`, `draw`,
 * `attack`, `secondaryAttack`, `reload`, `backstab`, `backstabReady`, or `other`).
 */
export function detectAnimationRole(
  sequenceName: string,
  roles: GroupSequenceRoles | undefined
): AnimationRole {
  const seq = sequenceName.toLowerCase();
  if (roles) {
    if (roles.idle.toLowerCase() === seq) return 'idle';
    if (roles.draw?.toLowerCase() === seq) return 'draw';
    if (roles.attack?.toLowerCase() === seq) return 'attack';
    if (roles.secondaryAttack?.toLowerCase() === seq) return 'secondaryAttack';
    if (roles.reload?.toLowerCase() === seq) return 'reload';
    if (roles.backstab?.toLowerCase() === seq) return 'backstab';
    if (roles.backstabReady?.toLowerCase() === seq) return 'backstabReady';
  }

  if (seq.includes('backstab_idle') || seq.includes('backstab_up') || seq.includes('backstab_down')) {
    return 'backstabReady';
  }
  if (seq.includes('backstab')) return 'backstab';
  if (seq.includes('reload')) return 'reload';
  if (seq.includes('draw')) return 'draw';
  if (seq.includes('alt_fire') || seq.includes('super')) return 'secondaryAttack';
  if (seq.includes('fire') || seq.includes('swing') || seq.includes('stab') || seq.includes('throw')) {
    return 'attack';
  }
  if (seq.includes('idle')) return 'idle';
  return 'other';
}

export type LiveStatusKind = 'hidden' | 'keptVisible' | 'static' | null;

export interface LiveHorsiePreviewState {
  visible: boolean;
  frozenToIdle: boolean;
  statusKind: LiveStatusKind;
  role: AnimationRole;
  statusBadge: string | null;
}

/**
 * Computes exact Horsie live preview behavior (visibility & static animation freeze)
 * for the currently playing animation role and sequence name.
 */
export function evaluateHorsieLiveBehavior(
  role: AnimationRole,
  settings: GroupSettings,
  sequenceName?: string
): LiveHorsiePreviewState {
  const isYes = (key: string) => (settings.extra[key] ?? 'n').toLowerCase() === 'y';
  const seqLower = (sequenceName ?? '').toLowerCase();

  // Visibility check: Hidden=y hides everything EXCEPT roles with Keep_*_visible=y.
  // Matches qc_patcher.rs: Spy `backstab_detect_seq_down` is forced hidden when
  // Instant_backstab_detection(y/n)=y.
  let visible = true;
  if (settings.hidden) {
    visible = false;
    if (role === 'idle' && isYes('Keep_idle_visible(y/n)')) visible = true;
    else if (role === 'draw' && isYes('Keep_draw_visible(y/n)')) visible = true;
    else if (role === 'attack' && isYes('Keep_attack_visible(y/n)')) visible = true;
    else if (role === 'secondaryAttack' && isYes('Keep_secondary_attack_visible(y/n)')) {
      visible = true;
    } else if (role === 'reload' && isYes('Keep_reload_visible(y/n)')) visible = true;
    else if (role === 'backstab' && isYes('Keep_backstab_visible(y/n)')) visible = true;
    else if (role === 'backstabReady' && isYes('Keep_backstab_detection_visible(y/n)')) {
      const isDown = seqLower.includes('backstab_down');
      const instantDet = isYes('Instant_backstab_detection(y/n)');
      if (!(isDown && instantDet)) visible = true;
    }
  }

  // Static check: freezes animation bones to idle pose frame 0
  let frozenToIdle = false;
  if (
    role === 'idle' &&
    (isYes('More_static_idle(y/n)') || isYes('Static_idle(y/n)'))
  ) {
    frozenToIdle = true;
  } else if (role === 'draw' && isYes('Static_draw(y/n)')) frozenToIdle = true;
  else if (role === 'attack' && isYes('Static_attack(y/n)')) frozenToIdle = true;
  else if (role === 'secondaryAttack' && isYes('Static_secondary_attack(y/n)')) {
    frozenToIdle = true;
  } else if (role === 'reload' && isYes('Static_reload(y/n)')) frozenToIdle = true;
  else if (role === 'backstab' && isYes('Static_backstab(y/n)')) frozenToIdle = true;
  else if (role === 'backstabReady' && isYes('Static_backstab_detection(y/n)')) {
    frozenToIdle = true;
  }

  let statusKind: LiveStatusKind = null;
  let statusBadge: string | null = null;
  if (!visible) {
    statusKind = 'hidden';
    statusBadge = `HIDDEN (${role})`;
  } else if (settings.hidden) {
    statusKind = 'keptVisible';
    statusBadge = `KEPT VISIBLE (${role})`;
  } else if (frozenToIdle) {
    statusKind = 'static';
    statusBadge = `STATIC (${role} → idle pose)`;
  }

  return { visible, frozenToIdle, statusKind, role, statusBadge };
}

export type ArmRemovalSide = 'none' | 'left' | 'right';

export function getArmRemovalSide(
  classId: string | undefined,
  settings: GroupSettings
): ArmRemovalSide {
  const isYes = (k: string) => (settings.extra[k] ?? 'n').toLowerCase() === 'y';
  if (classId === 'sniper' && isYes('Remove_right_arm(y/n)')) {
    return 'right';
  }
  if (isYes('Remove_left_arm(y/n)')) {
    return 'left';
  }
  return 'none';
}
