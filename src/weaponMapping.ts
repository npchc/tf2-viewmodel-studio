import type {
  ClassCatalog,
  VpkWeaponEntry,
  WeaponGroupDef,
} from './types';

export type NormalizedSlot = 'primary' | 'secondary' | 'melee' | 'pda';

export interface WeaponCatalogHit {
  classId: string;
  groupTag: string;
  groupLabel: string;
  slot: string;
  isInspect: boolean;
}

export interface ResolvedWeaponTarget {
  classId: string;
  groupTag: string;
  kind: 'same-group' | 'same-class' | 'other-class';
  source: 'catalog' | 'heuristic';
}

export function normalizeModelPath(path: string): string {
  return path.trim().replace(/\\/g, '/').toLowerCase();
}

export function canonicalModelAlias(path: string): string {
  const norm = normalizeModelPath(path);
  if (norm.startsWith('models/workshop/')) {
    return `models/${norm.slice('models/workshop/'.length)}`;
  }
  if (norm.startsWith('models/workshop_partner/')) {
    return `models/${norm.slice('models/workshop_partner/'.length)}`;
  }
  return norm;
}

export function modelsMatch(
  a: string | null | undefined,
  b: string | null | undefined
): boolean {
  if (!a || !b) return false;
  return (
    normalizeModelPath(a) === normalizeModelPath(b) ||
    canonicalModelAlias(a) === canonicalModelAlias(b)
  );
}

export function normalizeItemSlot(
  raw: string | null | undefined
): NormalizedSlot | null {
  switch (raw?.trim().toLowerCase()) {
    case 'primary':
      return 'primary';
    case 'secondary':
      return 'secondary';
    case 'melee':
      return 'melee';
    case 'pda':
    case 'pda2':
    case 'building':
      return 'pda';
    default:
      return null;
  }
}

export function getEffectiveGroupSlot(
  group: WeaponGroupDef | undefined
): NormalizedSlot | null {
  if (!group) return null;
  const direct = normalizeItemSlot(group.slot);
  if (direct) return direct;

  if (group.slot === 'Inspect') {
    const tag = group.tag.toLowerCase();
    if (
      tag.includes('primary') ||
      tag.includes('flamethrower') ||
      tag.includes('glauncher') ||
      tag.includes('minigun') ||
      tag.includes('shotgun') ||
      tag.includes('syringe') ||
      tag.includes('revolver')
    ) {
      return 'primary';
    }
    if (
      tag.includes('secondary') ||
      tag.includes('flaregun') ||
      tag.includes('sblauncher') ||
      tag.includes('medigun') ||
      tag.includes('smg')
    ) {
      return 'secondary';
    }
    if (
      tag.includes('melee') ||
      tag.includes('wrench') ||
      tag.includes('knive') ||
      tag.includes('knife')
    ) {
      return 'melee';
    }
  }
  return null;
}

export function buildWeaponGroupIndex(
  catalog: ClassCatalog[]
): Map<string, WeaponCatalogHit[]> {
  const index = new Map<string, WeaponCatalogHit[]>();

  const pushHit = (mdl: string | null | undefined, hit: WeaponCatalogHit) => {
    if (!mdl) return;
    const key = canonicalModelAlias(mdl);
    const list = index.get(key) ?? [];
    if (
      !list.some(
        (existing) =>
          existing.classId === hit.classId && existing.groupTag === hit.groupTag
      )
    ) {
      list.push(hit);
    }
    index.set(key, list);
  };

  for (const cls of catalog) {
    for (const grp of cls.groups) {
      const hit: WeaponCatalogHit = {
        classId: cls.id,
        groupTag: grp.tag,
        groupLabel: grp.label,
        slot: grp.slot,
        isInspect: grp.slot === 'Inspect',
      };
      pushHit(grp.weaponMdl, hit);
      for (const variant of grp.variants) {
        pushHit(variant.weaponMdl, hit);
      }
    }
  }

  // Keep non-Inspect groups ahead of Inspect groups for deterministic targeting
  for (const list of index.values()) {
    list.sort((a, b) => Number(a.isInspect) - Number(b.isInspect));
  }
  return index;
}

function getAllClassMeleeTag(cls: ClassCatalog): string | null {
  const match = cls.groups.find(
    (g) => g.tag === 'allclassmelee' || g.tag === 'meleeallclass'
  );
  return match?.tag ?? null;
}

function inferGroupTagHeuristic(
  entry: VpkWeaponEntry,
  cls: ClassCatalog
): string | null {
  const itemClass = entry.itemClass?.toLowerCase() ?? '';
  const path = normalizeModelPath(entry.path);
  const hasTag = (tag: string) => cls.groups.some((g) => g.tag === tag);
  const pick = (tag: string) => (hasTag(tag) ? tag : null);

  if (itemClass === 'saxxy' || itemClass === 'tf_weapon_melee') {
    return getAllClassMeleeTag(cls);
  }

  switch (cls.id) {
    case 'scout':
      if (itemClass === 'tf_weapon_lunchbox_drink' || itemClass === 'tf_weapon_jar_milk') {
        return path.includes('breadmonster') ? pick('breadjar') : pick('drinks');
      }
      if (itemClass === 'tf_weapon_cleaver') return pick('cleaver');
      if (itemClass.startsWith('tf_weapon_pistol')) return pick('pistols');
      if (
        itemClass === 'tf_weapon_soda_popper' ||
        path.includes('double_barrel') ||
        path.includes('soda_popper')
      ) {
        return pick('doublebarrels');
      }
      if (path.includes('shortstop')) return pick('shortstop');
      if (
        itemClass === 'tf_weapon_scattergun' ||
        itemClass === 'tf_weapon_handgun_scout_primary'
      ) {
        return pick('scatterguns');
      }
      if (
        itemClass === 'tf_weapon_bat_wood' ||
        itemClass === 'tf_weapon_bat_giftwrap' ||
        path.includes('wooden_bat') ||
        path.includes('giftwrap')
      ) {
        return pick('sandman');
      }
      if (itemClass.startsWith('tf_weapon_bat')) return pick('melee');
      break;
    case 'soldier':
      if (
        itemClass.startsWith('tf_weapon_rocketlauncher') ||
        itemClass === 'tf_weapon_particle_cannon'
      ) {
        return path.includes('bet_rocketlauncher')
          ? pick('original')
          : pick('rocketlaunchers');
      }
      if (itemClass.startsWith('tf_weapon_shotgun')) return pick('shotguns');
      if (itemClass === 'tf_weapon_raygun') return pick('bison');
      if (itemClass === 'tf_weapon_buff_item') {
        return path.includes('warhorn') || path.includes('conch')
          ? pick('concheror')
          : pick('buffbannerbb');
      }
      if (itemClass === 'tf_weapon_shovel' || itemClass === 'tf_weapon_katana') {
        return pick('melee');
      }
      break;
    case 'pyro':
      if (
        itemClass === 'tf_weapon_flamethrower' ||
        itemClass === 'tf_weapon_rocketlauncher_fireball'
      ) {
        return pick('flamethrowers');
      }
      if (itemClass.startsWith('tf_weapon_flaregun')) {
        return path.includes('manmelter') ? pick('manmelter') : pick('flareguns');
      }
      if (itemClass.startsWith('tf_weapon_shotgun')) return pick('shotguns');
      if (itemClass === 'tf_weapon_rocketpack') return pick('thermalthruster');
      if (itemClass === 'tf_weapon_jar_gas') return pick('gaspasser');
      if (itemClass === 'tf_weapon_slap') return pick('hothand');
      if (itemClass === 'tf_weapon_fireaxe') return pick('fireaxe');
      break;
    case 'demoman':
      if (itemClass === 'tf_weapon_grenadelauncher' || itemClass === 'tf_weapon_cannon') {
        return pick('grenadelaunchers');
      }
      if (itemClass === 'tf_weapon_pipebomblauncher') return pick('stickybomblaunchers');
      if (itemClass === 'tf_weapon_sword' || itemClass === 'tf_weapon_katana') {
        return pick('swords');
      }
      if (itemClass === 'tf_weapon_bottle') return pick('melee');
      break;
    case 'heavy':
      if (itemClass === 'tf_weapon_minigun') return pick('miniguns');
      if (itemClass.startsWith('tf_weapon_shotgun')) return pick('shotguns');
      if (itemClass === 'tf_weapon_lunchbox') return pick('sandwich');
      if (itemClass === 'tf_weapon_fists') {
        if (path.includes('breadmonster')) return pick('breadbite');
        if (
          path.includes('glove') ||
          path.includes('apoco') ||
          path.includes('kgb') ||
          path.includes('gru') ||
          path.includes('steel') ||
          path.includes('holiday') ||
          path.includes('eviction')
        ) {
          return pick('boxinggloves');
        }
        return pick('melee');
      }
      break;
    case 'engineer':
      if (
        itemClass.startsWith('tf_weapon_shotgun') ||
        itemClass === 'tf_weapon_sentry_revenge'
      ) {
        return pick('shotguns');
      }
      if (itemClass === 'tf_weapon_drg_pomson') return pick('pomson');
      if (itemClass.startsWith('tf_weapon_pistol') || itemClass === 'tf_weapon_mechanical_arm') {
        return pick('pistols');
      }
      if (itemClass === 'tf_weapon_laser_pointer') return pick('wrangler');
      if (itemClass === 'tf_weapon_wrench') {
        if (path.includes('gunslinger')) return pick('gunslinger');
        if (path.includes('spikewrench')) return pick('southernhospitality');
        return pick('wrenches');
      }
      if (itemClass === 'tf_weapon_pda_engineer_build') return pick('buildpda');
      if (itemClass === 'tf_weapon_pda_engineer_destroy') return pick('destroypda');
      if (itemClass === 'tf_weapon_builder') return pick('toolbox');
      break;
    case 'medic':
      if (itemClass === 'tf_weapon_syringegun_medic' || itemClass === 'tf_weapon_crossbow') {
        return pick('syringecrossbow');
      }
      if (itemClass === 'tf_weapon_medigun') return pick('mediguns');
      if (itemClass === 'tf_weapon_bonesaw') return pick('melee');
      break;
    case 'sniper':
      if (itemClass.startsWith('tf_weapon_sniperrifle')) return pick('sniperrifles');
      if (itemClass === 'tf_weapon_compound_bow') return pick('huntsman');
      if (itemClass === 'tf_weapon_smg' || itemClass === 'tf_weapon_charged_smg') {
        return pick('smgs');
      }
      if (itemClass === 'tf_weapon_jar') {
        return path.includes('breadmonster') ? pick('breadjar') : pick('jarate');
      }
      if (itemClass === 'tf_weapon_club') return pick('melee');
      break;
    case 'spy':
      if (itemClass === 'tf_weapon_revolver') return pick('revolvers');
      if (itemClass === 'tf_weapon_sapper' || itemClass === 'tf_weapon_builder') {
        if (path.includes('sd_sapper')) return pick('redtaperecorder');
        if (path.includes('breadmonster')) return pick('snackattack');
        return pick('sapper');
      }
      if (itemClass === 'tf_weapon_knife') {
        if (
          path.includes('kunai') ||
          path.includes('eternal_reward') ||
          path.includes('big_earner') ||
          path.includes('voodoo')
        ) {
          return pick('kunaiyerbigearner');
        }
        if (path.includes('sharp_dresser') || path.includes('acr_hookblade')) {
          return pick('sharpdresser');
        }
        return pick('butterfly');
      }
      if (
        itemClass === 'tf_weapon_invis' ||
        path.includes('v_watch') ||
        path.includes('v_ttg_watch') ||
        path.includes('v_hm_watch')
      ) {
        if (path.includes('leather')) return pick('cloakanddagger');
        if (path.includes('pocket')) return pick('deadringer');
        if (
          itemClass === 'tf_weapon_invis' ||
          path.includes('v_watch_spy') ||
          path.includes('v_ttg_watch') ||
          path.includes('v_hm_watch')
        ) {
          return pick('inviswatch');
        }
      }
      if (itemClass === 'tf_weapon_pda_spy' || path.includes('v_pda_spy')) {
        return pick('disguisekit');
      }
      break;
    default:
      break;
  }

  return null;
}

export function resolveWeaponTargetGroup(
  entry: VpkWeaponEntry,
  catalog: ClassCatalog[],
  groupIndex: Map<string, WeaponCatalogHit[]>,
  currentClassId: string,
  currentGroupTag: string
): ResolvedWeaponTarget | null {
  const key = canonicalModelAlias(entry.path);
  const hits = groupIndex.get(key) ?? [];

  if (hits.length > 0) {
    const exactMatch = hits.find(
      (h) => h.classId === currentClassId && h.groupTag === currentGroupTag
    );
    if (exactMatch) {
      return {
        classId: currentClassId,
        groupTag: currentGroupTag,
        kind: 'same-group',
        source: 'catalog',
      };
    }

    const sameClassHit = hits.find(
      (h) => h.classId === currentClassId && !h.isInspect
    );
    if (sameClassHit) {
      return {
        classId: currentClassId,
        groupTag: sameClassHit.groupTag,
        kind: 'same-class',
        source: 'catalog',
      };
    }

    const otherHit = hits.find((h) => !h.isInspect) ?? hits[0];
    return {
      classId: otherHit.classId,
      groupTag: otherHit.groupTag,
      kind: 'other-class',
      source: 'catalog',
    };
  }

  // Fallback: infer Horsie animation group from items_game.txt metadata
  const currentClass = catalog.find((c) => c.id === currentClassId);
  if (
    currentClass &&
    entry.usedByClasses.includes(currentClassId)
  ) {
    const inferredTag = inferGroupTagHeuristic(entry, currentClass);
    if (inferredTag) {
      return {
        classId: currentClassId,
        groupTag: inferredTag,
        kind: inferredTag === currentGroupTag ? 'same-group' : 'same-class',
        source: 'heuristic',
      };
    }
  }

  for (const clsId of entry.usedByClasses) {
    if (clsId === currentClassId) continue;
    const cls = catalog.find((c) => c.id === clsId);
    if (!cls) continue;
    const inferredTag = inferGroupTagHeuristic(entry, cls);
    if (inferredTag) {
      return {
        classId: cls.id,
        groupTag: inferredTag,
        kind: 'other-class',
        source: 'heuristic',
      };
    }
  }

  return null;
}

export function matchesInspectBaseGroup(
  catalog: ClassCatalog[],
  classId: string,
  inspectGroup: WeaponGroupDef,
  resolvedGroupTag: string
): boolean {
  if (inspectGroup.slot !== 'Inspect') return false;
  const cls = catalog.find((c) => c.id === classId);
  if (!cls) return false;
  const baseGrp = cls.groups.find((g) => g.tag === resolvedGroupTag);
  if (!baseGrp || baseGrp.slot === 'Inspect') return false;
  return modelsMatch(baseGrp.weaponMdl, inspectGroup.weaponMdl);
}

export function buildAllCatalogModelAliases(
  catalog: ClassCatalog[]
): Set<string> {
  const aliases = new Set<string>();
  for (const cls of catalog) {
    for (const grp of cls.groups) {
      if (grp.weaponMdl) {
        aliases.add(canonicalModelAlias(grp.weaponMdl));
      }
      for (const variant of grp.variants) {
        aliases.add(canonicalModelAlias(variant.weaponMdl));
      }
    }
  }
  return aliases;
}

const NON_HORSIE_SLOTS = new Set(['action', 'taunt', 'misc', 'head']);

const NON_HORSIE_ITEM_CLASSES = new Set([
  'tf_weapon_grapplinghook',
  'tf_weapon_spellbook',
  'tf_weapon_passtime_gun',
  'tf_powerup_bottle',
  'tf_weapon_parachute',
  'tf_wearable',
  'tf_wearable_demoshield',
  'tf_wearable_razorback',
  'tf_wearable_robot_arm',
  'tf_wearable_vm',
  'tool',
]);

const NON_HORSIE_PATH_PARTS = [
  'grappling_hook',
  'passtime',
  'spellbook',
  'stattrack',
  'rocketboots',
  'c_targe',
  'persian_shield',
  'wheel_shield',
];

export function isNonHorsieItem(entry: VpkWeaponEntry): boolean {
  const slot = entry.itemSlot?.trim().toLowerCase() ?? '';
  if (slot && NON_HORSIE_SLOTS.has(slot)) {
    return true;
  }
  const itemClass = entry.itemClass?.trim().toLowerCase() ?? '';
  if (itemClass && NON_HORSIE_ITEM_CLASSES.has(itemClass)) {
    return true;
  }
  const path = normalizeModelPath(entry.path);
  return NON_HORSIE_PATH_PARTS.some((part) => path.includes(part));
}

export function matchesClassAndSlot(
  entry: VpkWeaponEntry,
  classId: string,
  effectiveSlot: NormalizedSlot | null
): boolean {
  if (!entry.usedByClasses.includes(classId)) {
    return false;
  }
  if (!effectiveSlot) {
    return true;
  }
  const entrySlot = normalizeItemSlot(entry.itemSlot);
  if (!entrySlot) {
    return false;
  }
  return entrySlot === effectiveSlot;
}
