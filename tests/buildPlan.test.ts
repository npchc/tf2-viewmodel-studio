import assert from 'node:assert/strict';
import test from 'node:test';
import {
  buildAutoVpkName,
  computeBuildPlan,
  computeWinningVpkName,
  extractPriorityPrefix,
  MAX_AUTO_VPK_STEM_LEN,
  sanitizePackToken,
} from '../src/buildPlan.ts';
import type { AnimVpkInfo, ClassCatalog, GroupSettings } from '../src/types.ts';
import { DEFAULT_BUILD_OPTIONS, createDefaultGroupSettings } from '../src/types.ts';

const MOCK_CATALOG: ClassCatalog[] = [
  {
    id: 'scout',
    name: 'Scout',
    animationsMdl: 'models/weapons/c_models/c_scout_animations.mdl',
    armsMdl: 'models/weapons/c_models/c_scout_arms.mdl',
    groups: [
      {
        tag: 'scatterguns',
        label: 'Scatterguns',
        slot: 'Primary',
        previewModel: null,
        extraKeys: [],
        sequenceRoles: { idle: 'f_idle' },
        variants: [],
      },
    ],
  },
  {
    id: 'sniper',
    name: 'Sniper',
    animationsMdl: 'models/weapons/c_models/c_sniper_animations.mdl',
    armsMdl: 'models/weapons/c_models/c_sniper_arms.mdl',
    groups: [
      {
        tag: 'sniperrifles',
        label: 'Sniper Rifles',
        slot: 'Primary',
        previewModel: null,
        extraKeys: [],
        sequenceRoles: { idle: 'idle' },
        variants: [],
      },
    ],
  },
  {
    id: 'spy',
    name: 'Spy',
    animationsMdl: 'models/weapons/c_models/c_spy_animations.mdl',
    armsMdl: 'models/weapons/c_models/c_spy_arms.mdl',
    groups: [
      {
        tag: 'inviswatch',
        label: 'Invis Watch',
        slot: 'PDA',
        previewModel: 'models/weapons/v_models/v_watch_spy.mdl',
        standaloneVModels: [
          'models/weapons/v_models/v_watch_spy.mdl',
          'models/workshop_partner/weapons/v_models/v_hm_watch/v_hm_watch.mdl',
        ],
        extraKeys: [],
        sequenceRoles: { idle: 'idle' },
        variants: [],
      },
    ],
  },
];

function makeModified(extra?: Partial<GroupSettings>): GroupSettings {
  return { ...createDefaultGroupSettings([]), xPosition: 2, ...extra };
}

test('extractPriorityPrefix preserves leading ! bangs and defaults to __', () => {
  assert.equal(extractPriorityPrefix("__Horsie'sViewmodelEditor.vpk"), '__');
  assert.equal(extractPriorityPrefix('!TF2VM_stock.vpk'), '!');
  assert.equal(extractPriorityPrefix('!!!custom.vpk'), '!!!');
  assert.equal(extractPriorityPrefix('plain.vpk'), '__');
});

test('sanitizePackToken normalizes names, strips versions, and hashes non-ASCII', () => {
  assert.equal(sanitizePackToken('Fixed_Viewmodels_v3.vpk', true), 'fixed');
  assert.equal(sanitizePackToken('!Kylul_Anims_AIO_v1.2.vpk'), 'kylul-anims-ai');
  assert.equal(sanitizePackToken('__paysus_scout_dir.vpk'), 'paysus-scout');
  const ruA = sanitizePackToken('анимации_скаут.vpk');
  const ruB = sanitizePackToken('анимации_солдат.vpk');
  assert.match(ruA, /^pack-[0-9a-f]{4}$/);
  assert.match(ruB, /^pack-[0-9a-f]{4}$/);
  assert.notEqual(ruA, ruB);
});

test('computeBuildPlan resolves priority order, skips, modified groups, and standalone models', () => {
  const fixed: AnimVpkInfo = {
    path: 'C:/tf/custom/!fixed_viewmodels.vpk',
    name: '!fixed_viewmodels.vpk',
    classes: ['scout', 'sniper', 'spy'],
    incompatibleClasses: [],
    isFixedViewmodels: true,
  };
  const custom: AnimVpkInfo = {
    path: 'C:/tf/custom/paysus_aio.vpk',
    name: 'paysus_aio.vpk',
    classes: ['scout', 'sniper'],
    incompatibleClasses: ['sniper'],
    isFixedViewmodels: false,
  };
  const plan = computeBuildPlan({
    catalog: MOCK_CATALOG,
    settingsByClass: {
      scout: { scatterguns: makeModified() },
      spy: { inviswatch: makeModified() },
    },
    selectedClasses: ['scout', 'sniper', 'spy'],
    options: { ...DEFAULT_BUILD_OPTIONS },
    detectedPacks: [fixed, custom],
    packMetaByPath: {
      [fixed.path]: fixed,
      [custom.path]: custom,
    },
  });

  const byId = Object.fromEntries(plan.classes.map((c) => [c.classId, c]));
  assert.equal(byId.scout.sourceKind, 'custom');
  assert.equal(byId.scout.sourceName, 'paysus_aio.vpk');
  assert.equal(byId.scout.modifiedGroups, 1);

  assert.equal(byId.sniper.sourceKind, 'fixed');
  assert.equal(byId.sniper.sourceName, '!fixed_viewmodels.vpk');
  assert.equal(byId.sniper.skippedPacks.length, 1);
  assert.equal(byId.sniper.skippedPacks[0].name, 'paysus_aio.vpk');

  assert.equal(byId.spy.sourceKind, 'fixed');
  assert.equal(byId.spy.standaloneModels.length, 2);
  assert.equal(plan.hasOverrides, true);
  assert.equal(plan.hasSkipped, true);
  assert.equal(plan.hasStandalone, true);
  assert.deepEqual(
    plan.usedPackTokens.map((t) => t.token),
    ['paysus-aio', 'fixed']
  );

  const auto = buildAutoVpkName(plan, '!!custom.vpk');
  assert.equal(auto, '!!TF2VM_paysus-aio+fixed+vmodel.vpk');
});

test('buildAutoVpkName respects stock fallback, +N folding, and stem length limit', () => {
  assert.equal(
    buildAutoVpkName({ usedPackTokens: [], hasStandalone: false }, '__out.vpk'),
    '__TF2VM_stock.vpk'
  );
  assert.equal(
    buildAutoVpkName({ usedPackTokens: [], hasStandalone: true }, '!out.vpk'),
    '!TF2VM_stock+vmodel.vpk'
  );

  const many = {
    usedPackTokens: [
      { token: 'very-long-one', name: 'a.vpk', kind: 'custom' as const },
      { token: 'very-long-two', name: 'b.vpk', kind: 'custom' as const },
      { token: 'very-long-three', name: 'c.vpk', kind: 'custom' as const },
      { token: 'very-long-four', name: 'd.vpk', kind: 'custom' as const },
      { token: 'very-long-five', name: 'e.vpk', kind: 'custom' as const },
    ],
    hasStandalone: false,
  };
  const name = buildAutoVpkName(many, '!!!!old.vpk');
  assert.ok(name.startsWith('!!!!TF2VM_'));
  assert.ok(name.endsWith('.vpk'));
  assert.ok(name.slice(0, -4).length <= MAX_AUTO_VPK_STEM_LEN);
  assert.match(name, /\+\d+\.vpk$/);
});

test('computeWinningVpkName handles priority conflicts and rejects space-prefixed mods', () => {
  assert.equal(
    computeWinningVpkName('__TF2VM_fixed.vpk', ['custom/!other.vpk']),
    '!!__TF2VM_fixed.vpk'
  );
  assert.equal(
    computeWinningVpkName('!TF2VM_fixed.vpk', ['custom/ leading.vpk']),
    null
  );
});
