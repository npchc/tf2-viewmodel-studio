import assert from 'node:assert/strict';
import test from 'node:test';
import type { ClassCatalog, VpkWeaponEntry } from '../src/types';
import {
  buildWeaponGroupIndex,
  canonicalModelAlias,
  getEffectiveGroupSlot,
  isNonHorsieItem,
  matchesClassAndSlot,
  modelsMatch,
  normalizeItemSlot,
  resolveWeaponTargetGroup,
} from '../src/weaponMapping';

const sampleCatalog: ClassCatalog[] = [
  {
    id: 'scout',
    name: 'Scout',
    settingsFilename: 'settings_scout.txt',
    armsMdl: 'models/weapons/c_models/c_scout_arms.mdl',
    groups: [
      {
        tag: 'scatterguns',
        label: 'Scatterguns',
        slot: 'Primary',
        weaponMdl: 'models/weapons/c_models/c_scattergun.mdl',
        defaultSequence: 'sg_idle',
        roles: {
          idle: 'sg_idle',
          draw: 'sg_draw',
          attack: null,
          secondaryAttack: null,
          reload: null,
          backstab: null,
          backstabReady: null,
        },
        variants: [],
        extraKeys: [],
      },
      {
        tag: 'inspect_primary',
        label: 'Inspect Primary',
        slot: 'Inspect',
        weaponMdl: 'models/weapons/c_models/c_scattergun.mdl',
        defaultSequence: 'primary_inspect_idle',
        roles: {
          idle: 'primary_inspect_idle',
          draw: null,
          attack: null,
          secondaryAttack: null,
          reload: null,
          backstab: null,
          backstabReady: null,
        },
        variants: [],
        extraKeys: [],
      },
      {
        tag: 'pistols',
        label: 'Pistols',
        slot: 'Secondary',
        weaponMdl: 'models/weapons/c_models/c_pistol/c_pistol.mdl',
        defaultSequence: 'p_idle',
        roles: {
          idle: 'p_idle',
          draw: null,
          attack: null,
          secondaryAttack: null,
          reload: null,
          backstab: null,
          backstabReady: null,
        },
        variants: [],
        extraKeys: [],
      },
    ],
  },
];

test('canonicalModelAlias and modelsMatch normalize workshop paths and slashes', () => {
  const a = 'models\\workshop\\weapons\\c_models\\c_demo_saber\\c_demo_saber.mdl';
  const b = 'models/weapons/c_models/c_demo_saber/c_demo_saber.mdl';
  assert.equal(canonicalModelAlias(a), b);
  assert.equal(modelsMatch(a, b), true);
  assert.equal(modelsMatch(a, null), false);
});

test('slot helpers normalize standard and Inspect slots', () => {
  assert.equal(normalizeItemSlot('PDA2'), 'pda');
  assert.equal(normalizeItemSlot('taunt'), null);
  assert.equal(getEffectiveGroupSlot(sampleCatalog[0].groups[1]), 'primary');
});

test('buildWeaponGroupIndex keeps non-Inspect hits ahead of Inspect hits', () => {
  const index = buildWeaponGroupIndex(sampleCatalog);
  const entry: VpkWeaponEntry = {
    path: 'models/weapons/c_models/c_scattergun.mdl',
    nameEn: 'Scattergun',
    nameRu: null,
    usedByClasses: ['scout'],
    itemSlot: 'primary',
    itemClass: 'tf_weapon_scattergun',
  };
  const resolved = resolveWeaponTargetGroup(entry, sampleCatalog, index, 'scout', 'pistols');
  assert.deepEqual(resolved, {
    classId: 'scout',
    groupTag: 'scatterguns',
    kind: 'same-class',
    source: 'catalog',
  });
});

test('resolveWeaponTargetGroup falls back to heuristics for unlisted weapons', () => {
  const index = buildWeaponGroupIndex(sampleCatalog);
  const unlisted: VpkWeaponEntry = {
    path: 'models/workshop/weapons/c_models/c_custom_pistol/c_custom_pistol.mdl',
    nameEn: 'Custom Pistol',
    nameRu: null,
    usedByClasses: ['scout'],
    itemSlot: 'secondary',
    itemClass: 'tf_weapon_pistol',
  };
  const resolved = resolveWeaponTargetGroup(unlisted, sampleCatalog, index, 'scout', 'scatterguns');
  assert.deepEqual(resolved, {
    classId: 'scout',
    groupTag: 'pistols',
    kind: 'same-class',
    source: 'heuristic',
  });
});

test('isNonHorsieItem and matchesClassAndSlot filter non-viewmodel items', () => {
  const grapple: VpkWeaponEntry = {
    path: 'models/weapons/c_models/c_grappling_hook/c_grappling_hook.mdl',
    nameEn: 'Grappling Hook',
    nameRu: null,
    usedByClasses: ['scout'],
    itemSlot: 'action',
    itemClass: 'tf_weapon_grapplinghook',
  };
  assert.equal(isNonHorsieItem(grapple), true);
  assert.equal(matchesClassAndSlot(grapple, 'scout', 'primary'), false);
});
