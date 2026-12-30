import {
  createDefaultGroupSettings,
  getDefaultExtraValue,
  type GroupSettings,
  type PresetCameraSnapshot,
  type PresetPayload,
  type PresetScope,
  type SparseGroupSettings,
  type StoredPreset,
} from './types';

export const PRESET_PREFIX_RAW = 'TF2VM1:';
export const PRESET_PREFIX_ZIP = 'TF2VM1Z:';

const MAX_CODE_LENGTH = 131_072; // 128 KB encoded string
const MAX_DECODED_BYTES = 524_288; // 512 KB JSON payload
const MAX_NAME_LEN = 80;
const MAX_DESC_LEN = 240;

interface WirePresetV1 {
  v: 1;
  name: string;
  description?: string;
  scope: PresetScope;
  tags?: string[];
  classId?: string;
  groupTag?: string;
  group?: SparseGroupSettings;
  classSettings?: Record<string, SparseGroupSettings>;
  settingsByClass?: Record<string, Record<string, SparseGroupSettings>>;
  camera?: PresetCameraSnapshot;
}

export interface DecodedPreset {
  name: string;
  description: string;
  scope: PresetScope;
  tags: string[];
  payload: PresetPayload;
  format: 'raw' | 'compressed';
}

function clampFinite(v: unknown, min: number, max: number): number | undefined {
  if (typeof v !== 'number' || !Number.isFinite(v)) return undefined;
  return Math.max(min, Math.min(max, Math.round(v * 1000) / 1000));
}

function roundIfNonZero(v: number): number | undefined {
  if (!Number.isFinite(v) || Math.abs(v) <= 0.001) return undefined;
  return Math.round(v * 1000) / 1000;
}

export function compactGroupSettings(s: GroupSettings): SparseGroupSettings {
  const out: SparseGroupSettings = {};
  const xp = roundIfNonZero(s.xPosition);
  const yp = roundIfNonZero(s.yPosition);
  const zp = roundIfNonZero(s.zPosition);
  const xr = roundIfNonZero(s.xRotation);
  const yr = roundIfNonZero(s.yRotation);
  const zr = roundIfNonZero(s.zRotation);
  if (xp !== undefined) out.xPosition = xp;
  if (yp !== undefined) out.yPosition = yp;
  if (zp !== undefined) out.zPosition = zp;
  if (xr !== undefined) out.xRotation = xr;
  if (yr !== undefined) out.yRotation = yr;
  if (zr !== undefined) out.zRotation = zr;
  if (s.hidden) out.hidden = true;

  const extra: Record<string, string> = {};
  for (const [k, v] of Object.entries(s.extra)) {
    if (v !== getDefaultExtraValue(k)) {
      extra[k] = v;
    }
  }
  if (Object.keys(extra).length > 0) {
    out.extra = extra;
  }
  return out;
}

export function isSparseGroupEmpty(s: SparseGroupSettings): boolean {
  return (
    s.xPosition === undefined &&
    s.yPosition === undefined &&
    s.zPosition === undefined &&
    s.xRotation === undefined &&
    s.yRotation === undefined &&
    s.zRotation === undefined &&
    !s.hidden &&
    (!s.extra || Object.keys(s.extra).length === 0)
  );
}

export function compactClassSettings(
  groups: Record<string, GroupSettings>
): Record<string, SparseGroupSettings> {
  const out: Record<string, SparseGroupSettings> = {};
  for (const [tag, settings] of Object.entries(groups)) {
    const compacted = compactGroupSettings(settings);
    if (!isSparseGroupEmpty(compacted)) {
      out[tag] = compacted;
    }
  }
  return out;
}

export function compactAllSettings(
  byClass: Record<string, Record<string, GroupSettings>>
): Record<string, Record<string, SparseGroupSettings>> {
  const out: Record<string, Record<string, SparseGroupSettings>> = {};
  for (const [clsId, groups] of Object.entries(byClass)) {
    const compacted = compactClassSettings(groups);
    if (Object.keys(compacted).length > 0) {
      out[clsId] = compacted;
    }
  }
  return out;
}

export function expandGroupSettings(
  sparse: SparseGroupSettings | undefined,
  extraKeys: string[],
  preserveExisting?: GroupSettings
): GroupSettings {
  const base = createDefaultGroupSettings(extraKeys);
  const nextExtra: Record<string, string> = { ...base.extra };
  if (preserveExisting) {
    for (const [k, v] of Object.entries(preserveExisting.extra)) {
      if (k in nextExtra || extraKeys.length === 0) {
        nextExtra[k] = v;
      }
    }
  }
  if (sparse?.extra) {
    const allowedKeys = new Set(extraKeys);
    for (const [k, v] of Object.entries(sparse.extra)) {
      if (typeof v !== 'string') continue;
      if (allowedKeys.size === 0 || allowedKeys.has(k)) {
        nextExtra[k] = v;
      }
    }
  }
  return {
    xPosition: sparse?.xPosition ?? 0,
    yPosition: sparse?.yPosition ?? 0,
    zPosition: sparse?.zPosition ?? 0,
    xRotation: sparse?.xRotation ?? 0,
    yRotation: sparse?.yRotation ?? 0,
    zRotation: sparse?.zRotation ?? 0,
    hidden: Boolean(sparse?.hidden),
    extra: nextExtra,
  };
}

function sanitizeSparseGroup(raw: unknown): SparseGroupSettings {
  if (!raw || typeof raw !== 'object') {
    throw new Error('Invalid group settings object in preset');
  }
  const obj = raw as Record<string, unknown>;
  const out: SparseGroupSettings = {};

  const xp = clampFinite(obj.xPosition, -100, 100);
  const yp = clampFinite(obj.yPosition, -100, 100);
  const zp = clampFinite(obj.zPosition, -100, 100);
  const xr = clampFinite(obj.xRotation, -360, 360);
  const yr = clampFinite(obj.yRotation, -360, 360);
  const zr = clampFinite(obj.zRotation, -360, 360);

  if (xp !== undefined && Math.abs(xp) > 0.001) out.xPosition = xp;
  if (yp !== undefined && Math.abs(yp) > 0.001) out.yPosition = yp;
  if (zp !== undefined && Math.abs(zp) > 0.001) out.zPosition = zp;
  if (xr !== undefined && Math.abs(xr) > 0.001) out.xRotation = xr;
  if (yr !== undefined && Math.abs(yr) > 0.001) out.yRotation = yr;
  if (zr !== undefined && Math.abs(zr) > 0.001) out.zRotation = zr;
  if (obj.hidden === true) out.hidden = true;

  if (obj.extra && typeof obj.extra === 'object') {
    const extra: Record<string, string> = {};
    for (const [k, v] of Object.entries(obj.extra as Record<string, unknown>)) {
      if (k.length > 80 || typeof v !== 'string' || v.length > 48) continue;
      extra[k] = v;
    }
    if (Object.keys(extra).length > 0) out.extra = extra;
  }
  return out;
}

function sanitizeCamera(raw: unknown): PresetCameraSnapshot | undefined {
  if (!raw || typeof raw !== 'object') return undefined;
  const obj = raw as Record<string, unknown>;
  const out: PresetCameraSnapshot = {};
  const vmFov = clampFinite(obj.viewmodelFov, 0.1, 164);
  const fov = clampFinite(obj.fovDesired, 75, 90);
  if (vmFov !== undefined) out.viewmodelFov = vmFov;
  if (fov !== undefined) out.fovDesired = fov;
  if (typeof obj.minViewmodels === 'boolean') out.minViewmodels = obj.minViewmodels;
  if (typeof obj.flipViewmodels === 'boolean') out.flipViewmodels = obj.flipViewmodels;
  return Object.keys(out).length > 0 ? out : undefined;
}

function bytesToBase64Url(bytes: Uint8Array): string {
  let binary = '';
  const chunkSize = 0x8000;
  for (let i = 0; i < bytes.length; i += chunkSize) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunkSize));
  }
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function base64UrlToBytes(input: string): Uint8Array {
  const clean = input.replace(/\s+/g, '');
  if (!/^[A-Za-z0-9\-_]+$/.test(clean)) {
    throw new Error('Preset code contains invalid characters');
  }
  const padded = clean.replace(/-/g, '+').replace(/_/g, '/');
  const padLen = (4 - (padded.length % 4)) % 4;
  const binary = atob(padded + '='.repeat(padLen));
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) {
    bytes[i] = binary.charCodeAt(i);
  }
  return bytes;
}

async function deflateRaw(bytes: Uint8Array): Promise<Uint8Array | null> {
  if (typeof CompressionStream === 'undefined') return null;
  try {
    const stream = new CompressionStream('deflate-raw');
    const writer = stream.writable.getWriter();
    await writer.write(bytes as unknown as BufferSource);
    await writer.close();
    const buffer = await new Response(stream.readable).arrayBuffer();
    return new Uint8Array(buffer);
  } catch {
    return null;
  }
}

async function inflateRaw(bytes: Uint8Array): Promise<Uint8Array> {
  if (typeof DecompressionStream === 'undefined') {
    throw new Error('This runtime does not support compressed TF2VM1Z presets');
  }
  const stream = new DecompressionStream('deflate-raw');
  const writer = stream.writable.getWriter();
  await writer.write(bytes as unknown as BufferSource);
  await writer.close();

  const reader = stream.readable.getReader();
  const chunks: Uint8Array[] = [];
  let total = 0;
  while (true) {
    const { done, value } = await reader.read();
    if (done) break;
    if (value) {
      total += value.byteLength;
      if (total > MAX_DECODED_BYTES) {
        throw new Error('Decompressed preset exceeds maximum allowed size (512 KB)');
      }
      chunks.push(value);
    }
  }
  const merged = new Uint8Array(total);
  let offset = 0;
  for (const c of chunks) {
    merged.set(c, offset);
    offset += c.byteLength;
  }
  return merged;
}

export async function encodePresetCode(
  preset: Pick<StoredPreset, 'name' | 'description' | 'scope' | 'tags' | 'payload'>
): Promise<string> {
  const wire: WirePresetV1 = {
    v: 1,
    name: preset.name.trim().slice(0, MAX_NAME_LEN) || 'Unnamed Preset',
    scope: preset.scope,
  };
  const desc = preset.description.trim().slice(0, MAX_DESC_LEN);
  if (desc) wire.description = desc;
  if (preset.tags && preset.tags.length > 0) {
    wire.tags = preset.tags.slice(0, 8).map((t) => t.slice(0, 24));
  }
  if (preset.payload.classId) wire.classId = preset.payload.classId;
  if (preset.payload.groupTag) wire.groupTag = preset.payload.groupTag;
  if (preset.payload.group) wire.group = preset.payload.group;
  if (preset.payload.classSettings) wire.classSettings = preset.payload.classSettings;
  if (preset.payload.settingsByClass) wire.settingsByClass = preset.payload.settingsByClass;
  if (preset.payload.camera && Object.keys(preset.payload.camera).length > 0) {
    wire.camera = preset.payload.camera;
  }

  const jsonBytes = new TextEncoder().encode(JSON.stringify(wire));
  if (jsonBytes.byteLength > 256) {
    const compressed = await deflateRaw(jsonBytes);
    if (compressed && compressed.byteLength + 1 < jsonBytes.byteLength) {
      return PRESET_PREFIX_ZIP + bytesToBase64Url(compressed);
    }
  }
  return PRESET_PREFIX_RAW + bytesToBase64Url(jsonBytes);
}

export async function decodePresetCode(rawInput: string): Promise<DecodedPreset> {
  const trimmed = rawInput.trim();
  if (!trimmed) {
    throw new Error('Paste a preset code starting with TF2VM1: or TF2VM1Z:');
  }
  if (trimmed.length > MAX_CODE_LENGTH) {
    throw new Error('Preset code is too large (max 128 KB)');
  }

  let format: 'raw' | 'compressed';
  let b64: string;
  if (trimmed.startsWith(PRESET_PREFIX_ZIP)) {
    format = 'compressed';
    b64 = trimmed.slice(PRESET_PREFIX_ZIP.length);
  } else if (trimmed.startsWith(PRESET_PREFIX_RAW)) {
    format = 'raw';
    b64 = trimmed.slice(PRESET_PREFIX_RAW.length);
  } else {
    throw new Error('Invalid prefix. Expected TF2VM1: or TF2VM1Z:');
  }

  if (!b64) {
    throw new Error('Preset code payload is empty');
  }

  let jsonBytes: Uint8Array;
  try {
    const rawBytes = base64UrlToBytes(b64);
    jsonBytes = format === 'compressed' ? await inflateRaw(rawBytes) : rawBytes;
  } catch (err) {
    throw new Error(
      `Failed decoding preset payload: ${err instanceof Error ? err.message : String(err)}`
    );
  }

  if (jsonBytes.byteLength > MAX_DECODED_BYTES) {
    throw new Error('Decoded preset exceeds maximum allowed size (512 KB)');
  }

  let parsed: unknown;
  try {
    parsed = JSON.parse(new TextDecoder().decode(jsonBytes));
  } catch {
    throw new Error('Preset payload is not valid JSON');
  }

  if (!parsed || typeof parsed !== 'object') {
    throw new Error('Preset payload must be an object');
  }

  const obj = parsed as Record<string, unknown>;
  if (obj.v !== 1) {
    throw new Error(`Unsupported preset format version: ${String(obj.v)}`);
  }

  const scope = obj.scope;
  if (scope !== 'group' && scope !== 'class' && scope !== 'full') {
    throw new Error(`Invalid preset scope: ${String(scope)}`);
  }

  const name =
    typeof obj.name === 'string' && obj.name.trim()
      ? obj.name.trim().slice(0, MAX_NAME_LEN)
      : 'Imported Preset';
  const description =
    typeof obj.description === 'string'
      ? obj.description.trim().slice(0, MAX_DESC_LEN)
      : '';
  const tags = Array.isArray(obj.tags)
    ? obj.tags.filter((t): t is string => typeof t === 'string').slice(0, 8)
    : [];

  const payload: PresetPayload = { scope };
  if (typeof obj.classId === 'string' && /^[a-z_]{1,24}$/.test(obj.classId)) {
    payload.classId = obj.classId;
  }
  if (typeof obj.groupTag === 'string' && /^[a-zA-Z0-9_]{1,64}$/.test(obj.groupTag)) {
    payload.groupTag = obj.groupTag;
  }
  const camera = sanitizeCamera(obj.camera);
  if (camera) payload.camera = camera;

  if (scope === 'group') {
    payload.group = obj.group ? sanitizeSparseGroup(obj.group) : {};
  } else if (scope === 'class') {
    if (!obj.classSettings || typeof obj.classSettings !== 'object') {
      throw new Error('Class preset is missing classSettings');
    }
    const cs: Record<string, SparseGroupSettings> = {};
    for (const [tag, val] of Object.entries(obj.classSettings as Record<string, unknown>)) {
      if (tag.length > 64) continue;
      cs[tag] = sanitizeSparseGroup(val);
    }
    payload.classSettings = cs;
  } else {
    if (!obj.settingsByClass || typeof obj.settingsByClass !== 'object') {
      throw new Error('Full preset is missing settingsByClass');
    }
    const sbc: Record<string, Record<string, SparseGroupSettings>> = {};
    for (const [clsId, groups] of Object.entries(
      obj.settingsByClass as Record<string, unknown>
    )) {
      if (clsId.length > 24 || !groups || typeof groups !== 'object') continue;
      const cs: Record<string, SparseGroupSettings> = {};
      for (const [tag, val] of Object.entries(groups as Record<string, unknown>)) {
        if (tag.length > 64) continue;
        cs[tag] = sanitizeSparseGroup(val);
      }
      if (Object.keys(cs).length > 0) sbc[clsId] = cs;
    }
    payload.settingsByClass = sbc;
  }

  return { name, description, scope, tags, payload, format };
}

export function summarizePresetPayload(payload: PresetPayload): {
  classes: number;
  groups: number;
  hasCamera: boolean;
} {
  const hasCamera = Boolean(payload.camera && Object.keys(payload.camera).length > 0);
  if (payload.scope === 'group') {
    return { classes: 0, groups: 1, hasCamera };
  }
  if (payload.scope === 'class') {
    return {
      classes: 1,
      groups: Object.keys(payload.classSettings ?? {}).length,
      hasCamera,
    };
  }
  const byClass = payload.settingsByClass ?? {};
  const classKeys = Object.keys(byClass);
  const groups = classKeys.reduce(
    (sum, cls) => sum + Object.keys(byClass[cls] ?? {}).length,
    0
  );
  return { classes: classKeys.length, groups, hasCamera };
}
