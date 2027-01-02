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

test('Spy standalone v_models map to watch and disguise kit groups without false positives', () => {
  const mkGroup = (tag: string, label: string, weaponMdl: string, variants: { label: string; weaponMdl: string }[] = []) => ({
    tag,
    label,
    slot: 'PDA',
    weaponMdl,
    defaultSequence: 'idle',
    roles: {
      idle: 'idle',
      draw: 'draw',
      attack: null,
      secondaryAttack: null,
      reload: null,
      backstab: null,
      backstabReady: null,
    },
    variants,
    extraKeys: [],
    standaloneVModels: [weaponMdl, ...variants.map((v) => v.weaponMdl)],
  });

  const spyCatalog: ClassCatalog[] = [
    {
      id: 'spy',
      name: 'Spy',
      settingsFilename: 'settings_spy.txt',
      armsMdl: 'models/weapons/c_models/c_spy_arms.mdl',
      groups: [
        mkGroup('inviswatch', 'Invis Watch', 'models/weapons/v_models/v_watch_spy.mdl', [
          { label: 'Invis Watch', weaponMdl: 'models/weapons/v_models/v_watch_spy.mdl' },
          { label: "Enthusiast's Timepiece", weaponMdl: 'models/weapons/v_models/v_ttg_watch_spy.mdl' },
          { label: 'The Quackenbirdt', weaponMdl: 'models/workshop_partner/weapons/v_models/v_hm_watch/v_hm_watch.mdl' },
        ]),
        mkGroup('cloakanddagger', 'Cloak and Dagger', 'models/weapons/v_models/v_watch_leather_spy.mdl'),
        mkGroup('deadringer', 'Dead Ringer', 'models/weapons/v_models/v_watch_pocket_spy.mdl'),
        mkGroup('disguisekit', 'Disguise Kit', 'models/weapons/v_models/v_pda_spy.mdl'),
      ],
    },
  ];
  const index = buildWeaponGroupIndex(spyCatalog);

  const cases: Array<[string, string | null, string]> = [
    ['models/weapons/v_models/v_watch_spy.mdl', 'tf_weapon_invis', 'inviswatch'],
    ['models/weapons/v_models/v_ttg_watch_spy.mdl', 'tf_weapon_invis', 'inviswatch'],
    ['models/workshop_partner/weapons/v_models/v_hm_watch/v_hm_watch.mdl', 'tf_weapon_invis', 'inviswatch'],
    ['models/weapons/v_models/v_watch_leather_spy.mdl', 'tf_weapon_invis', 'cloakanddagger'],
    ['models/weapons/v_models/v_watch_pocket_spy.mdl', 'tf_weapon_invis', 'deadringer'],
    ['models/weapons/v_models/v_pda_spy.mdl', 'tf_weapon_pda_spy', 'disguisekit'],
  ];
  for (const [path, itemClass, expectedTag] of cases) {
    const resolved = resolveWeaponTargetGroup(
      { path, nameEn: null, nameRu: null, usedByClasses: ['spy'], itemSlot: 'pda2', itemClass },
      spyCatalog,
      index,
      'spy',
      'inviswatch'
    );
    assert.equal(resolved?.classId, 'spy', path);
    assert.equal(resolved?.groupTag, expectedTag, path);
  }

  // Heuristic match without catalog hit
  const customWatch = resolveWeaponTargetGroup(
    {
      path: 'models/weapons/v_models/v_watch_pocket_custom.mdl',
      nameEn: null,
      nameRu: null,
      usedByClasses: ['spy'],
      itemSlot: 'pda2',
      itemClass: null,
    },
    spyCatalog,
    index,
    'spy',
    'inviswatch'
  );
  assert.equal(customWatch?.groupTag, 'deadringer');
  assert.equal(customWatch?.source, 'heuristic');

  // Custom/renamed tf_weapon_invis path still resolves to shared inviswatch group
  const customInvis = resolveWeaponTargetGroup(
    {
      path: 'models/weapons/v_models/v_custom_cloak.mdl',
      nameEn: null,
      nameRu: null,
      usedByClasses: ['spy'],
      itemSlot: 'pda2',
      itemClass: 'tf_weapon_invis',
    },
    spyCatalog,
    index,
    'spy',
    'inviswatch'
  );
  assert.equal(customInvis?.groupTag, 'inviswatch');
  assert.equal(customInvis?.source, 'heuristic');

  // Unrelated item containing "watch" + "pocket" must not falsely match deadringer
  const unrelated = resolveWeaponTargetGroup(
    {
      path: 'models/weapons/c_models/c_stopwatch_pocket/c_stopwatch_pocket.mdl',
      nameEn: null,
      nameRu: null,
      usedByClasses: ['spy'],
      itemSlot: 'misc',
      itemClass: 'tf_wearable',
    },
    spyCatalog,
    index,
    'spy',
    'inviswatch'
  );
  assert.equal(unrelated, null);
});
