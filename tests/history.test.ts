import assert from 'node:assert/strict';
import test from 'node:test';
import { MAX_HISTORY_SIZE, popHistory, pushHistory, type HistorySnapshot } from '../src/history';
import { createDefaultGroupSettings } from '../src/types';

function makeSnapshot(x: number): HistorySnapshot {
  const g = createDefaultGroupSettings();
  g.xPosition = x;
  return {
    settingsByClass: { scout: { scatterguns: g } },
    camera: {
      viewmodelFov: 70,
      fovDesired: 90,
      flipViewmodels: false,
      minViewmodels: false,
      aspectRatio: '16:9',
      showGhost: false,
      showGizmo: true,
      showHud: false,
      hudSourceId: 'stock',
      hudMinmode: false,
      teamSkin: 0,
      gizmoMode: 'translate',
      backdrop: 'studio',
      crosshair: 'cross',
      graphicsMode: 'auto',
      playbackSpeed: 1,
    },
    activePresetId: null,
  };
}

test('pushHistory coalesces rapid updates with the same key inside windowMs', () => {
  let stack = pushHistory([], makeSnapshot(1), { coalesceKey: 'xp', now: 1000, windowMs: 500 });
  stack = pushHistory(stack, makeSnapshot(2), { coalesceKey: 'xp', now: 1200, windowMs: 500 });
  assert.equal(stack.length, 1);
  assert.equal(stack[0].snapshot.settingsByClass.scout.scatterguns.xPosition, 1);

  stack = pushHistory(stack, makeSnapshot(3), { coalesceKey: 'xp', now: 2000, windowMs: 500 });
  assert.equal(stack.length, 2);
});

test('pushHistory caps stack at MAX_HISTORY_SIZE and popHistory handles empty stack', () => {
  let stack: ReturnType<typeof pushHistory> = [];
  for (let i = 0; i < MAX_HISTORY_SIZE + 5; i++) {
    stack = pushHistory(stack, makeSnapshot(i), { now: i * 1000 });
  }
  assert.equal(stack.length, MAX_HISTORY_SIZE);

  const popped = popHistory(stack);
  assert.equal(popped.snapshot?.settingsByClass.scout.scatterguns.xPosition, MAX_HISTORY_SIZE + 4);
  assert.equal(popped.stack.length, MAX_HISTORY_SIZE - 1);

  assert.deepEqual(popHistory([]), { snapshot: null, stack: [] });
});
