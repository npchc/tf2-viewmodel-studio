use crate::vpk_fs::{normalize_vpk_path, Tf2Filesystem};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocalizedWeaponName {
    pub en: Option<String>,
    pub ru: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WeaponMetadata {
    pub used_by_classes: Vec<String>,
    pub item_slot: Option<String>,
    pub item_class: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ItemsGameIndex {
    pub minmode_offsets: HashMap<String, [f32; 3]>,
    pub weapon_names: HashMap<String, LocalizedWeaponName>,
    pub weapon_meta: HashMap<String, WeaponMetadata>,
    /// Models whose `items_game.txt` definition (or inherited prefab) sets
    /// `"flip_viewmodel" "1"` (e.g. Sniper's Huntsman & Fortified Compound).
    pub flip_viewmodel_models: HashSet<String>,
}

/// Parses TF2's `scripts/items/items_game.txt` plus `tf/resource/tf_english.txt`
/// and `tf/resource/tf_russian.txt` to extract official per-weapon
/// `min_viewmodel_offset` vectors and localized weapon display names.
pub fn load_items_game_index(vfs: &Tf2Filesystem, tf_dir: &Path) -> ItemsGameIndex {
    let Ok((bytes, _)) = vfs.read_file("scripts/items/items_game.txt") else {
        return ItemsGameIndex::default();
    };
    let text = String::from_utf8_lossy(&bytes);
    let en_tokens = load_resource_tokens(&tf_dir.join("resource/tf_english.txt"));
    let ru_tokens = load_resource_tokens(&tf_dir.join("resource/tf_russian.txt"));
    parse_items_game_index(&text, &en_tokens, &ru_tokens)
}

/// Parses TF2's `scripts/items/items_game.txt` to extract official per-weapon
/// `min_viewmodel_offset` vectors (`[forward, right, up]` in Source Hammer units).
/// Handles both `prefabs` and `items` blocks deterministically with multi-level
/// `prefab` inheritance.
pub fn load_minmode_offsets(vfs: &Tf2Filesystem) -> HashMap<String, [f32; 3]> {
    let Ok((bytes, _)) = vfs.read_file("scripts/items/items_game.txt") else {
        return HashMap::new();
    };
    let text = String::from_utf8_lossy(&bytes);
    let empty = HashMap::new();
    parse_items_game_index(&text, &empty, &empty).minmode_offsets
}

#[derive(Default)]
struct RawItemBlock {
    model_player: Option<String>,
    min_offset: Option<[f32; 3]>,
    item_name: Option<String>,
    item_slot: Option<String>,
    item_class: Option<String>,
    used_by_classes: Vec<String>,
    prefab: Option<String>,
    flip_viewmodel: Option<bool>,
}

fn normalize_tf2_class_id(raw: &str) -> Option<String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "scout" => Some("scout".to_string()),
        "soldier" => Some("soldier".to_string()),
        "pyro" => Some("pyro".to_string()),
        "demoman" => Some("demoman".to_string()),
        "heavy" | "heavyweapons" => Some("heavy".to_string()),
        "engineer" => Some("engineer".to_string()),
        "medic" => Some("medic".to_string()),
        "sniper" => Some("sniper".to_string()),
        "spy" => Some("spy".to_string()),
        _ => None,
    }
}

fn push_unique_class(target: &mut Vec<String>, cls: String) {
    if !target.iter().any(|existing| existing == &cls) {
        target.push(cls);
    }
}

fn resolve_prefab_fields(
    prefabs: &BTreeMap<String, RawItemBlock>,
    prefab_list: &str,
    mdl: &mut Option<String>,
    off: &mut Option<[f32; 3]>,
    name: &mut Option<String>,
    slot: &mut Option<String>,
    item_class: &mut Option<String>,
    classes: &mut Vec<String>,
    flip_vm: &mut Option<bool>,
    visited: &mut HashSet<String>,
    depth: u8,
) {
    if depth > 6
        || (mdl.is_some()
            && off.is_some()
            && name.is_some()
            && slot.is_some()
            && item_class.is_some()
            && !classes.is_empty()
            && flip_vm.is_some())
    {
        return;
    }
    for pf_name in prefab_list.split_whitespace() {
        let key = pf_name.to_ascii_lowercase();
        if !visited.insert(key.clone()) {
            continue;
        }
        if let Some(pf) = prefabs.get(&key) {
            if mdl.is_none() {
                *mdl = pf.model_player.clone();
            }
            if off.is_none() {
                *off = pf.min_offset;
            }
            if name.is_none() {
                *name = pf.item_name.clone();
            }
            if slot.is_none() {
                *slot = pf.item_slot.clone();
            }
            if item_class.is_none() {
                *item_class = pf.item_class.clone();
            }
            if flip_vm.is_none() {
                *flip_vm = pf.flip_viewmodel;
            }
            if classes.is_empty() && !pf.used_by_classes.is_empty() {
                for cls in &pf.used_by_classes {
                    push_unique_class(classes, cls.clone());
                }
            }
            if mdl.is_none()
                || off.is_none()
                || name.is_none()
                || slot.is_none()
                || item_class.is_none()
                || classes.is_empty()
                || flip_vm.is_none()
            {
                if let Some(parent_pf) = &pf.prefab {
                    resolve_prefab_fields(
                        prefabs,
                        parent_pf,
                        mdl,
                        off,
                        name,
                        slot,
                        item_class,
                        classes,
                        flip_vm,
                        visited,
                        depth + 1,
                    );
                }
            }
        }
    }
}

fn merge_weapon_meta_entry(
    map: &mut HashMap<String, WeaponMetadata>,
    model_path: &str,
    incoming: &WeaponMetadata,
) {
    if incoming.used_by_classes.is_empty()
        && incoming.item_slot.is_none()
        && incoming.item_class.is_none()
    {
        return;
    }
    let merge_into = |entry: &mut WeaponMetadata| {
        if entry.item_slot.is_none() {
            entry.item_slot = incoming.item_slot.clone();
        }
        if entry.item_class.is_none() {
            entry.item_class = incoming.item_class.clone();
        }
        for cls in &incoming.used_by_classes {
            push_unique_class(&mut entry.used_by_classes, cls.clone());
        }
    };
    if let Some(stripped) = model_path
        .strip_prefix("models/workshop/")
        .or_else(|| model_path.strip_prefix("models/workshop_partner/"))
    {
        let alias = format!("models/{stripped}");
        merge_into(map.entry(alias).or_default());
    }
    merge_into(map.entry(model_path.to_string()).or_default());
}

fn parse_items_game_index(
    text: &str,
    en_tokens: &HashMap<String, String>,
    ru_tokens: &HashMap<String, String>,
) -> ItemsGameIndex {
    let mut prefabs: BTreeMap<String, RawItemBlock> = BTreeMap::new();
    let mut items: Vec<RawItemBlock> = Vec::new();

    // Lightweight brace-depth state machine over KeyValues lines
    let mut section: u8 = 0; // 0 = other, 1 = prefabs, 2 = items
    let mut depth: i32 = 0;
    let mut pending_key: Option<String> = None;
    let mut current_block_key: Option<String> = None;
    let mut current_block = RawItemBlock::default();
    let mut in_entry = false;
    let mut in_used_by_classes = false;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        let line_no_comment = line.split("//").next().unwrap_or("").trim();
        if line_no_comment.is_empty() {
            continue;
        }

        if line_no_comment == "{" {
            depth += 1;
            if depth == 2 {
                section = match pending_key.as_deref() {
                    Some("prefabs") => 1,
                    Some("items") => 2,
                    _ => 0,
                };
            } else if depth == 3 && section != 0 {
                in_entry = true;
                in_used_by_classes = false;
                current_block_key = pending_key.clone();
                current_block = RawItemBlock::default();
            } else if depth == 4 && in_entry && pending_key.as_deref() == Some("used_by_classes") {
                in_used_by_classes = true;
            }
            pending_key = None;
            continue;
        }

        if line_no_comment == "}" {
            if depth == 4 && in_used_by_classes {
                in_used_by_classes = false;
            } else if depth == 3 && in_entry {
                if section == 1 {
                    if let Some(k) = current_block_key.take() {
                        prefabs.insert(k, std::mem::take(&mut current_block));
                    }
                } else if section == 2 {
                    items.push(std::mem::take(&mut current_block));
                }
                in_entry = false;
                in_used_by_classes = false;
            } else if depth == 2 {
                section = 0;
            }
            depth = (depth - 1).max(0);
            pending_key = None;
            continue;
        }

        if let Some((k, v_opt)) = parse_kv_line(line_no_comment) {
            if let Some(v) = v_opt {
                if in_used_by_classes && depth == 4 {
                    if v.trim() != "0" {
                        if let Some(cls) = normalize_tf2_class_id(&k) {
                            push_unique_class(&mut current_block.used_by_classes, cls);
                        }
                    }
                } else if in_entry {
                    match k.as_str() {
                        "model_player" => {
                            if current_block.model_player.is_none() && !v.is_empty() {
                                current_block.model_player = Some(normalize_vpk_path(&v));
                            }
                        }
                        "prefab" => {
                            if current_block.prefab.is_none() && !v.is_empty() {
                                current_block.prefab = Some(v);
                            }
                        }
                        "item_name" => {
                            if current_block.item_name.is_none() && !v.is_empty() {
                                current_block.item_name = Some(v);
                            }
                        }
                        "item_slot" => {
                            if depth == 3 && current_block.item_slot.is_none() && !v.is_empty() {
                                current_block.item_slot = Some(v.trim().to_ascii_lowercase());
                            }
                        }
                        "item_class" => {
                            if depth == 3 && current_block.item_class.is_none() && !v.is_empty() {
                                current_block.item_class = Some(v.trim().to_ascii_lowercase());
                            }
                        }
                        "min_viewmodel_offset" => {
                            if let Some(vec3) = parse_vec3(&v) {
                                current_block.min_offset = Some(vec3);
                            }
                        }
                        "flip_viewmodel" => {
                            if depth == 3 && current_block.flip_viewmodel.is_none() {
                                current_block.flip_viewmodel = Some(v.trim() == "1");
                            }
                        }
                        _ => {}
                    }
                }
                pending_key = None;
            } else {
                pending_key = Some(k);
            }
        }
    }

    let mut minmode_offsets: HashMap<String, [f32; 3]> = HashMap::new();
    let mut weapon_names: HashMap<String, LocalizedWeaponName> = HashMap::new();
    let mut weapon_meta: HashMap<String, WeaponMetadata> = HashMap::new();
    let mut flip_viewmodel_models: HashSet<String> = HashSet::new();

    // Register prefabs in deterministic sorted key order (stock weapon prefabs first)
    for pf in prefabs.values() {
        let mut mdl = pf.model_player.clone();
        let mut off = pf.min_offset;
        let mut name = pf.item_name.clone();
        let mut slot = pf.item_slot.clone();
        let mut item_class = pf.item_class.clone();
        let mut classes = pf.used_by_classes.clone();
        let mut flip_vm = pf.flip_viewmodel;
        if mdl.is_none()
            || off.is_none()
            || name.is_none()
            || slot.is_none()
            || item_class.is_none()
            || classes.is_empty()
            || flip_vm.is_none()
        {
            if let Some(parent_pf) = &pf.prefab {
                let mut visited = HashSet::new();
                resolve_prefab_fields(
                    &prefabs,
                    parent_pf,
                    &mut mdl,
                    &mut off,
                    &mut name,
                    &mut slot,
                    &mut item_class,
                    &mut classes,
                    &mut flip_vm,
                    &mut visited,
                    0,
                );
            }
        }
        if let Some(m) = mdl {
            if let Some(o) = off {
                insert_with_workshop_alias(&mut minmode_offsets, &m, o);
            }
            if flip_vm == Some(true) {
                insert_set_with_workshop_alias(&mut flip_viewmodel_models, &m);
            }
            if let Some(raw_name) = name {
                if let Some(localized) = resolve_localized_name(&raw_name, en_tokens, ru_tokens) {
                    insert_with_workshop_alias(&mut weapon_names, &m, localized);
                }
            }
            merge_weapon_meta_entry(
                &mut weapon_meta,
                &m,
                &WeaponMetadata {
                    used_by_classes: classes,
                    item_slot: slot,
                    item_class,
                },
            );
        }
    }

    // Resolve items (with multi-level space-separated prefab inheritance)
    for item in items {
        let mut mdl = item.model_player;
        let mut off = item.min_offset;
        let mut name = item.item_name;
        let mut slot = item.item_slot;
        let mut item_class = item.item_class;
        let mut classes = item.used_by_classes;
        let mut flip_vm = item.flip_viewmodel;

        if mdl.is_none()
            || off.is_none()
            || name.is_none()
            || slot.is_none()
            || item_class.is_none()
            || classes.is_empty()
            || flip_vm.is_none()
        {
            if let Some(pf_list) = &item.prefab {
                let mut visited = HashSet::new();
                resolve_prefab_fields(
                    &prefabs,
                    pf_list,
                    &mut mdl,
                    &mut off,
                    &mut name,
                    &mut slot,
                    &mut item_class,
                    &mut classes,
                    &mut flip_vm,
                    &mut visited,
                    0,
                );
            }
        }

        if let Some(m) = mdl {
            // Prefer first definition (stock weapon appears before reskins/festives)
            if let Some(o) = off {
                insert_with_workshop_alias(&mut minmode_offsets, &m, o);
            }
            if flip_vm == Some(true) {
                insert_set_with_workshop_alias(&mut flip_viewmodel_models, &m);
            }
            if let Some(raw_name) = name {
                if let Some(localized) = resolve_localized_name(&raw_name, en_tokens, ru_tokens) {
                    insert_with_workshop_alias(&mut weapon_names, &m, localized);
                }
            }
            merge_weapon_meta_entry(
                &mut weapon_meta,
                &m,
                &WeaponMetadata {
                    used_by_classes: classes,
                    item_slot: slot,
                    item_class,
                },
            );
        }
    }

    ItemsGameIndex {
        minmode_offsets,
        weapon_names,
        weapon_meta,
        flip_viewmodel_models,
    }
}

fn resolve_localized_name(
    raw: &str,
    en_tokens: &HashMap<String, String>,
    ru_tokens: &HashMap<String, String>,
) -> Option<LocalizedWeaponName> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(token) = trimmed.strip_prefix('#') {
        let key = token.to_ascii_lowercase();
        let en = en_tokens.get(&key).cloned();
        let ru = ru_tokens.get(&key).cloned();
        if en.is_some() || ru.is_some() {
            return Some(LocalizedWeaponName { en, ru });
        }
        return None;
    }
    Some(LocalizedWeaponName {
        en: Some(trimmed.to_string()),
        ru: None,
    })
}

fn decode_text_auto(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) && bytes.len() >= 2 {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u16s);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) && bytes.len() >= 2 {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u16s);
    }
    let slice = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    String::from_utf8_lossy(slice).into_owned()
}

fn load_resource_tokens(path: &Path) -> HashMap<String, String> {
    let Ok(bytes) = fs::read(path) else {
        return HashMap::new();
    };
    let text = decode_text_auto(&bytes);
    parse_resource_tokens(&text)
}

fn parse_resource_tokens(text: &str) -> HashMap<String, String> {
    let mut tokens = HashMap::new();
    let mut depth: i32 = 0;
    let mut in_tokens = false;
    let mut pending_key: Option<String> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        if line == "{" {
            depth += 1;
            if depth == 2 && pending_key.as_deref() == Some("tokens") {
                in_tokens = true;
            }
            pending_key = None;
            continue;
        }
        if line == "}" {
            if depth == 2 {
                in_tokens = false;
            }
            depth = (depth - 1).max(0);
            pending_key = None;
            continue;
        }

        if let Some((k, v_opt)) = parse_kv_line(line) {
            if let Some(v) = v_opt {
                if in_tokens && depth == 2 && !v.is_empty() {
                    tokens.entry(k).or_insert(v);
                }
                pending_key = None;
            } else {
                pending_key = Some(k);
            }
        }
    }

    tokens
}

fn insert_set_with_workshop_alias(set: &mut HashSet<String>, model_path: &str) {
    if let Some(stripped) = model_path
        .strip_prefix("models/workshop/")
        .or_else(|| model_path.strip_prefix("models/workshop_partner/"))
    {
        set.insert(format!("models/{stripped}"));
    }
    set.insert(model_path.to_string());
}

/// Inserts exact model path plus `models/weapons/...` alias when `items_game.txt`
/// references `models/workshop/weapons/...` or `models/workshop_partner/weapons/...`.
fn insert_with_workshop_alias<T: Clone>(
    map: &mut HashMap<String, T>,
    model_path: &str,
    value: T,
) {
    if let Some(stripped) = model_path
        .strip_prefix("models/workshop/")
        .or_else(|| model_path.strip_prefix("models/workshop_partner/"))
    {
        let alias = format!("models/{stripped}");
        map.entry(alias).or_insert_with(|| value.clone());
    }
    map.entry(model_path.to_string()).or_insert(value);
}

/// Returns the canonical `models/weapons/...` alias for workshop model paths.
pub fn canonical_weapon_alias(path: &str) -> String {
    let norm = normalize_vpk_path(path);
    if let Some(stripped) = norm
        .strip_prefix("models/workshop/")
        .or_else(|| norm.strip_prefix("models/workshop_partner/"))
    {
        return format!("models/{stripped}");
    }
    norm
}

/// Filters out non-held/redundant TF2 `c_models` entries (projectiles, props,
/// festivizer bulb attachments, cosmetics, broken/exploded alternates, watch parts).
/// Keeps playable festive weapon models (`*_xmas.mdl`, `c_xms_*.mdl`).
pub fn is_previewable_weapon_mdl(path: &str) -> bool {
    let p = normalize_vpk_path(path);
    let fname = p.rsplit('/').next().unwrap_or(&p);
    if fname.starts_with("w_") || fname.starts_with("v_") || fname.starts_with("plate_") {
        return false;
    }
    if p.contains("/parts/") || p.contains("/c_bread/c_bread_") {
        return false;
    }
    const EXCLUDED_SUBSTRS: &[&str] = &[
        "_arms.mdl",
        "_animations.mdl",
        "_festivizer.mdl",
        "_arrow.mdl",
        "_grenade.mdl",
        "_rocket.mdl",
        "_ball.mdl",
        "_projectile.mdl",
        "_proj.mdl",
        "_bolt.mdl",
        "_pickup.mdl",
        "_shell.mdl",
        "_gib",
        "_loot",
        "_flag",
        "_dummy",
        "_backpack",
        "_shield",
        "_wearable",
        "_cosmetic",
        "_hat",
        "_head.",
        "_screen.mdl",
        "_dart.mdl",
        "_pilotlight.mdl",
        "_parachute.mdl",
        "_broken.mdl",
        "_exploded.mdl",
        "_pack.mdl",
        "_pack_open.mdl",
        "_defensepack.mdl",
        "_warpack.mdl",
        "_warbanner.mdl",
        "_buffpack.mdl",
        "_festivized.mdl",
    ];
    !EXCLUDED_SUBSTRS.iter().any(|s| p.contains(s))
}

/// Deduplicates `models/workshop/...` / `models/workshop_partner/...` aliases against
/// canonical `models/weapons/...`, preferring `models/weapons/...` when both exist.
pub fn dedup_weapon_models(raw_paths: Vec<String>) -> Vec<String> {
    let mut by_canonical: BTreeMap<String, String> = BTreeMap::new();
    for raw in raw_paths {
        if !is_previewable_weapon_mdl(&raw) {
            continue;
        }
        let norm = normalize_vpk_path(&raw);
        let key = canonical_weapon_alias(&norm);
        let is_canonical = norm.starts_with("models/weapons/");
        match by_canonical.get(&key) {
            None => {
                by_canonical.insert(key, norm);
            }
            Some(existing) => {
                if is_canonical && !existing.starts_with("models/weapons/") {
                    by_canonical.insert(key, norm);
                }
            }
        }
    }
    by_canonical.into_values().collect()
}

fn parse_kv_line(line: &str) -> Option<(String, Option<String>)> {
        let mut chars = line.chars().peekable();
    let mut tokens: Vec<String> = Vec::with_capacity(2);

    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
            continue;
        }
        if c == '/' {
            break;
        }
        if c == '"' {
            chars.next();
            let mut s = String::new();
            while let Some(ch) = chars.next() {
                if ch == '\\' {
                    if let Some(escaped) = chars.next() {
                        s.push(escaped);
                    }
                    continue;
                }
                if ch == '"' {
                    break;
                }
                s.push(ch);
            }
            tokens.push(s);
        } else {
            let mut s = String::new();
            while let Some(&ch) = chars.peek() {
                if ch.is_whitespace() || ch == '"' || ch == '/' {
                    break;
                }
                s.push(ch);
                chars.next();
            }
            if !s.is_empty() {
                tokens.push(s);
            }
        }
        if tokens.len() >= 2 {
            break;
        }
    }

    match tokens.len() {
        1 => Some((tokens[0].to_ascii_lowercase(), None)),
        2 => Some((tokens[0].to_ascii_lowercase(), Some(tokens[1].clone()))),
        _ => None,
    }
}

fn parse_vec3(raw: &str) -> Option<[f32; 3]> {
    let nums: Vec<f32> = raw
        .split_whitespace()
        .filter_map(|p| p.parse::<f32>().ok())
        .collect();
    if nums.len() >= 3 {
        Some([nums[0], nums[1], nums[2]])
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::steam::detect_tf2_install;
    use std::path::Path;

    #[test]
    fn test_parse_real_tf2_items_game_minmode_offsets() {
        let Some(info) = detect_tf2_install() else {
            return;
        };
        let vfs = Tf2Filesystem::mount(Path::new(&info.tf2_root), false).expect("mount");
        let map = load_minmode_offsets(&vfs);
        assert!(
            map.len() > 80,
            "expected >80 weapon min_viewmodel_offset entries, got {}",
            map.len()
        );
        let ft = map
            .get("models/weapons/c_models/c_flamethrower/c_flamethrower.mdl")
            .copied();
        assert_eq!(ft, Some([10.0, 0.0, -10.0]));
        println!("Loaded {} official TF2 min_viewmodel_offset entries!", map.len());
    }

    #[test]
    fn test_parse_real_tf2_items_game_flip_viewmodel() {
        let Some(info) = detect_tf2_install() else {
            return;
        };
        let vfs = Tf2Filesystem::mount(Path::new(&info.tf2_root), false).expect("mount");
        let index = load_items_game_index(&vfs, Path::new(&info.tf_dir));
        assert!(
            index
                .flip_viewmodel_models
                .contains("models/weapons/c_models/c_bow/c_bow.mdl"),
            "Huntsman must have flip_viewmodel=true from items_game.txt"
        );
        assert!(
            index
                .flip_viewmodel_models
                .contains("models/workshop_partner/weapons/c_models/c_bow_thief/c_bow_thief.mdl"),
            "Fortified Compound must inherit flip_viewmodel=true from weapon_huntsman prefab"
        );
        assert!(
            !index
                .flip_viewmodel_models
                .contains("models/weapons/c_models/c_sniperrifle/c_sniperrifle.mdl"),
            "Sniper Rifle must not be flagged flip_viewmodel"
        );
    }

    #[test]
    fn test_parse_resource_tokens_utf16le_bom() {
        let sample = "\"lang\"\n{\n\"Tokens\"\n{\n\"TF_Weapon_GrenadeLauncher\" \"Гранатомёт\"\n\"TF_Weapon_Cannon\" \"Пушка без лафета\"\n}\n}\n";
        let mut bytes = vec![0xFF, 0xFE];
        for u in sample.encode_utf16() {
            bytes.extend_from_slice(&u.to_le_bytes());
        }
        let decoded = decode_text_auto(&bytes);
        let tokens = parse_resource_tokens(&decoded);
        assert_eq!(
            tokens.get("tf_weapon_grenadelauncher").map(|s| s.as_str()),
            Some("Гранатомёт")
        );
        assert_eq!(
            tokens.get("tf_weapon_cannon").map(|s| s.as_str()),
            Some("Пушка без лафета")
        );
    }

    #[test]
    fn test_load_real_tf2_weapon_names() {
        let Some(info) = detect_tf2_install() else {
            return;
        };
        let vfs = Tf2Filesystem::mount(Path::new(&info.tf2_root), false).expect("mount");
        let idx = load_items_game_index(&vfs, Path::new(&info.tf_dir));
        assert!(
            idx.weapon_names.len() > 80,
            "expected >80 localized weapon names, got {}",
            idx.weapon_names.len()
        );
        let gl = idx
            .weapon_names
            .get("models/weapons/c_models/c_grenadelauncher/c_grenadelauncher.mdl")
            .expect("grenade launcher name");
        assert!(gl.en.is_some() && gl.ru.is_some());
        let ib = idx
            .weapon_names
            .get("models/workshop/weapons/c_models/c_quadball/c_quadball.mdl")
            .expect("iron bomber name");
        assert!(ib.en.is_some() && ib.ru.is_some());
        let lc = idx
            .weapon_names
            .get("models/weapons/c_models/c_demo_cannon/c_demo_cannon.mdl")
            .expect("loose cannon name");
        assert!(lc.en.is_some() && lc.ru.is_some());

        let shotgun_meta = idx
            .weapon_meta
            .get("models/weapons/c_models/c_shotgun/c_shotgun.mdl")
            .expect("shotgun meta");
        assert!(shotgun_meta.used_by_classes.contains(&"soldier".to_string()));
        assert!(shotgun_meta.used_by_classes.contains(&"pyro".to_string()));
        assert!(shotgun_meta.used_by_classes.contains(&"heavy".to_string()));
        assert!(shotgun_meta.used_by_classes.contains(&"engineer".to_string()));
        assert!(shotgun_meta.item_class.is_some());

        let bonk_meta = idx
            .weapon_meta
            .get("models/weapons/c_models/c_energy_drink/c_energy_drink.mdl")
            .expect("bonk meta");
        assert!(bonk_meta.used_by_classes.contains(&"scout".to_string()));
        assert_eq!(bonk_meta.item_slot.as_deref(), Some("secondary"));
        assert_eq!(bonk_meta.item_class.as_deref(), Some("tf_weapon_lunchbox_drink"));
    }

    #[test]
    fn test_dedup_weapon_models_prefers_canonical_and_keeps_unique_workshop() {
        let out = dedup_weapon_models(vec![
            "models/workshop/weapons/c_models/c_lochnload/c_lochnload.mdl".into(),
            "models/weapons/c_models/c_lochnload/c_lochnload.mdl".into(),
            "models/workshop/weapons/c_models/c_quadball/c_quadball.mdl".into(),
            "models/weapons/c_models/c_grenadelauncher/c_grenadelauncher_xmas.mdl".into(),
            "models/weapons/c_models/c_bottle/c_bottle_festivizer.mdl".into(),
            "models/weapons/c_models/c_bottle/c_bottle_broken.mdl".into(),
        ]);
        assert_eq!(
            out,
            vec![
                "models/weapons/c_models/c_grenadelauncher/c_grenadelauncher_xmas.mdl",
                "models/weapons/c_models/c_lochnload/c_lochnload.mdl",
                "models/workshop/weapons/c_models/c_quadball/c_quadball.mdl",
            ]
        );
    }
}
