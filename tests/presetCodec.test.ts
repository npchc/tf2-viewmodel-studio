import assert from 'node:assert/strict';
import test from 'node:test';
import {
  PRESET_PREFIX_RAW,
  PRESET_PREFIX_ZIP,
  compactClassSettings,
  compactGroupSettings,
  decodePresetCode,
  encodePresetCode,
  expandGroupSettings,
  isSparseGroupEmpty,
} from '../src/presetCodec';
import { createDefaultGroupSettings } from '../src/types';

test('compactGroupSettings omits defaults and round-trips via expandGroupSettings', () => {
  const def = createDefaultGroupSettings();
  assert.equal(isSparseGroupEmpty(compactGroupSettings(def)), true);

  const modified = createDefaultGroupSettings();
  modified.xPosition = -3.25;
  modified.hidden = true;
  modified.extra['Remove_left_arm(y/n)'] = 'y';

  const sparse = compactGroupSettings(modified);
  assert.equal(sparse.xPosition, -3.25);
  assert.equal(sparse.hidden, true);
  assert.deepEqual(sparse.extra, { 'Remove_left_arm(y/n)': 'y' });

  const restored = expandGroupSettings(sparse, ['Remove_left_arm(y/n)', 'Static_idle(y/n)']);
  assert.equal(restored.xPosition, -3.25);
  assert.equal(restored.hidden, true);
  assert.equal(restored.extra['Remove_left_arm(y/n)'], 'y');
  assert.equal(restored.extra['Static_idle(y/n)'], 'n');
});

test('encodePresetCode and decodePresetCode round-trip raw TF2VM1: payloads', async () => {
  const s = createDefaultGroupSettings();
  s.xPosition = 1.5;
  s.zRotation = -10;
  const code = await encodePresetCode({
    name: 'Test Group',
    description: 'Compact scout offset',
    scope: 'group',
    tags: ['compact'],
    payload: {
      classId: 'scout',
      groupTag: 'scatterguns',
      group: compactGroupSettings(s),
    },
  });

  assert.ok(code.startsWith(PRESET_PREFIX_RAW));
  const decoded = await decodePresetCode(code);
  assert.equal(decoded.format, 'raw');
  assert.equal(decoded.name, 'Test Group');
  assert.equal(decoded.scope, 'group');
  assert.equal(decoded.payload.classId, 'scout');
  assert.equal(decoded.payload.group?.xPosition, 1.5);
  assert.equal(decoded.payload.group?.zRotation, -10);
});

test('encodePresetCode compresses large full presets with TF2VM1Z: and round-trips', async () => {
  const clsMap: Record<string, ReturnType<typeof createDefaultGroupSettings>> = {};
  for (let i = 0; i < 18; i++) {
    const g = createDefaultGroupSettings();
    g.xPosition = i * 0.5;
    g.yPosition = -i * 0.25;
    g.xRotation = i;
    g.extra[`Extra_flag_${i}(y/n)`] = 'y';
    clsMap[`group_${i}`] = g;
  }

  const code = await encodePresetCode({
    name: 'Large Full Preset',
    description: 'Triggers deflate-raw compression',
    scope: 'class',
    tags: ['full'],
    payload: {
      classId: 'soldier',
      classSettings: compactClassSettings(clsMap),
    },
  });

  assert.ok(code.startsWith(PRESET_PREFIX_ZIP));
  const decoded = await decodePresetCode(code);
  assert.equal(decoded.format, 'compressed');
  assert.equal(decoded.payload.classSettings?.group_17?.xPosition, 8.5);
});

test('decodePresetCode rejects empty, invalid prefix, and corrupted payloads', async () => {
  await assert.rejects(() => decodePresetCode('   '));
  await assert.rejects(() => decodePresetCode('BADPREFIX:abc'));
  await assert.rejects(() => decodePresetCode('TF2VM1:%%%notbase64%%%'));
  await assert.rejects(() => decodePresetCode('TF2VM1:' + 'A'.repeat(140_000)));
});
