use crate::compiler::pipeline::{clear_decompile_cache, decompile_cache_size_bytes, run_build};
use crate::compiler::qc_patcher::{
    has_malformed_cfg_markers, has_marked_cfg_block, has_preload_exec_line,
    strip_marked_cfg_block, try_patch_marked_cfg_block,
};
use crate::compiler::tools::{find_crowbar_path, find_preload_assets, find_spy_idle_fixes};
use crate::compiler::{
    sanitize_vpk_name, AnimVpkInfo, BuildFinishGuard, BuildRequest, BuildRuntimeState,
    BuildStatusSnapshot,
    CompilerEnvInfo, LegacyStudioOutput, DEFAULT_OUTPUT_VPK_NAME,
};
use crate::horsie::catalog::{build_horsie_catalog, ClassCatalog};
use crate::horsie::compiler_rules::load_compiler_rules;
use crate::horsie::settings::{parse_horsie_settings, serialize_horsie_settings, GroupSettings};
use crate::source::environment::{load_map_environment, MapEnvironmentPayload};
use crate::source::graphics::{detect_tf2_graphics, DetectedTf2Graphics};
use crate::source::hud::{
    list_installed_huds, load_class_emblems, load_hud_preview, HudPreviewPayload, HudSourceInfo,
    HudTextureAsset,
};
use crate::source::items_game::{
    canonical_weapon_alias, dedup_weapon_models, load_items_game_index, LocalizedWeaponName,
    WeaponMetadata,
};
use crate::source::{
    load_sequence_keyframes, load_viewmodel, load_viewmodel_rig, SequenceKeyframesPayload,
    ViewmodelPayload, ViewmodelRigPayload,
};
use crate::steam::{detect_tf2_install, inspect_tf2_root, is_file_locked, resolve_bin_tool, Tf2InstallInfo};
use crate::vpk_fs::{
    compare_custom_names, detect_casual_preloader, inspect_anim_source, scan_custom_anim_sources,
    scan_nested_custom_dirs, scan_other_studio_outputs, scan_studio_vpks_in_dir, Tf2Filesystem,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceState {
    pub settings_by_class: HashMap<String, HashMap<String, GroupSettings>>,
    pub templates_by_class: HashMap<String, String>,
    pub build_options: Option<serde_json::Value>,
    #[serde(default)]
    pub user_presets: Vec<serde_json::Value>,
    #[serde(default)]
    pub active_preset_id: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub ui_mode: Option<String>,
    #[serde(default)]
    pub camera: Option<serde_json::Value>,
    #[serde(default)]
    pub preview_models_by_group: HashMap<String, String>,
    #[serde(default)]
    pub spy_watch_companion_group: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VpkWeaponEntry {
    pub path: String,
    pub name_en: Option<String>,
    pub name_ru: Option<String>,
    pub used_by_classes: Vec<String>,
    pub item_slot: Option<String>,
    pub item_class: Option<String>,
}

pub struct AppState {
    pub vfs: Mutex<Option<Tf2Filesystem>>,
    pub stock_vfs: Mutex<Option<Tf2Filesystem>>,
    pub install_info: Mutex<Option<Tf2InstallInfo>>,
    pub minmode_offsets: Mutex<HashMap<String, [f32; 3]>>,
    pub flip_viewmodel_models: Mutex<HashSet<String>>,
    pub weapon_names: Mutex<HashMap<String, LocalizedWeaponName>>,
    pub weapon_meta: Mutex<HashMap<String, WeaponMetadata>>,
    pub env_cache: Mutex<HashMap<String, MapEnvironmentPayload>>,
    pub build_state: Arc<BuildRuntimeState>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            vfs: Mutex::new(None),
            stock_vfs: Mutex::new(None),
            install_info: Mutex::new(None),
            minmode_offsets: Mutex::new(HashMap::new()),
            flip_viewmodel_models: Mutex::new(HashSet::new()),
            weapon_names: Mutex::new(HashMap::new()),
            weapon_meta: Mutex::new(HashMap::new()),
            env_cache: Mutex::new(HashMap::new()),
            build_state: Arc::new(BuildRuntimeState::default()),
        }
    }
}

fn ensure_stock_vfs_ready(state: &AppState) -> Result<(), String> {
    if state.stock_vfs.lock().unwrap().is_some() {
        return Ok(());
    }
    let root_str = state
        .install_info
        .lock()
        .unwrap()
        .as_ref()
        .map(|i| i.tf2_root.clone())
        .ok_or_else(|| "TF2 directory is not mounted yet.".to_string())?;
    let mounted = Tf2Filesystem::mount(Path::new(&root_str), false).map_err(|e| e.to_string())?;
    *state.stock_vfs.lock().unwrap() = Some(mounted);
    Ok(())
}

#[tauri::command]
pub fn detect_tf2() -> Option<Tf2InstallInfo> {
    detect_tf2_install()
}

#[tauri::command]
pub fn mount_tf2(
    state: State<'_, AppState>,
    tf2_root: String,
    include_custom: bool,
    output_vpk_name: Option<String>,
) -> Result<Tf2InstallInfo, String> {
    let root = Path::new(&tf2_root);
    let info = inspect_tf2_root(root)
        .ok_or_else(|| format!("Invalid TF2 directory (tf/tf2_misc_dir.vpk not found): {tf2_root}"))?;

    // Always exclude Studio/Horsie compiled output VPKs (by marker + default + configured name)
    // from the live preview VFS so baked offsets are never double-applied on top of live sliders.
    let mut exclusions = vec![DEFAULT_OUTPUT_VPK_NAME];
    if let Some(ref custom_out) = output_vpk_name {
        let trimmed = custom_out.trim();
        if !trimmed.is_empty() {
            exclusions.push(trimmed);
        }
    }
    let vfs = Tf2Filesystem::mount_with_exclusions(root, include_custom, &exclusions)
        .map_err(|e| e.to_string())?;
    let index = load_items_game_index(&vfs, Path::new(&info.tf_dir));
    *state.minmode_offsets.lock().unwrap() = index.minmode_offsets;
    *state.flip_viewmodel_models.lock().unwrap() = index.flip_viewmodel_models;
    *state.weapon_names.lock().unwrap() = index.weapon_names;
    *state.weapon_meta.lock().unwrap() = index.weapon_meta;
    *state.vfs.lock().unwrap() = Some(vfs);
    *state.stock_vfs.lock().unwrap() = None;
    *state.install_info.lock().unwrap() = Some(info.clone());
    state.env_cache.lock().unwrap().clear();
    Ok(info)
}

#[tauri::command]
pub fn get_catalog() -> Vec<ClassCatalog> {
    build_horsie_catalog()
}

#[tauri::command]
pub fn load_viewmodel_rig_cmd(
    state: State<'_, AppState>,
    class_id: String,
    arms_mdl: String,
    weapon_mdl: Option<String>,
    team_skin: usize,
) -> Result<ViewmodelRigPayload, String> {
    let minmode_snapshot = state.minmode_offsets.lock().unwrap().clone();
    let flip_snapshot = state.flip_viewmodel_models.lock().unwrap().clone();
    let primary_res = {
        let guard = state.vfs.lock().unwrap();
        let vfs = guard
            .as_ref()
            .ok_or_else(|| "TF2 VPK filesystem is not mounted yet.".to_string())?;
        load_viewmodel_rig(
            vfs,
            &minmode_snapshot,
            &flip_snapshot,
            &class_id,
            &arms_mdl,
            weapon_mdl.as_deref(),
            team_skin,
        )
        .map_err(|e| e.to_string())
    };
    if primary_res.is_ok() {
        return primary_res;
    }
    let orig_err = primary_res.unwrap_err();
    if ensure_stock_vfs_ready(&state).is_ok() {
        let guard = state.stock_vfs.lock().unwrap();
        if let Some(stock_vfs) = guard.as_ref() {
            if let Ok(payload) = load_viewmodel_rig(
                stock_vfs,
                &minmode_snapshot,
                &flip_snapshot,
                &class_id,
                &arms_mdl,
                weapon_mdl.as_deref(),
                team_skin,
            ) {
                return Ok(payload);
            }
        }
    }
    Err(orig_err)
}

#[tauri::command]
pub fn load_sequence_keyframes_cmd(
    state: State<'_, AppState>,
    arms_mdl: String,
    weapon_mdl: Option<String>,
    sequence: Option<String>,
) -> Result<SequenceKeyframesPayload, String> {
    let primary_res = {
        let guard = state.vfs.lock().unwrap();
        let vfs = guard
            .as_ref()
            .ok_or_else(|| "TF2 VPK filesystem is not mounted yet.".to_string())?;
        load_sequence_keyframes(vfs, &arms_mdl, weapon_mdl.as_deref(), sequence.as_deref())
            .map_err(|e| e.to_string())
    };
    if primary_res.is_ok() {
        return primary_res;
    }
    let orig_err = primary_res.unwrap_err();
    if ensure_stock_vfs_ready(&state).is_ok() {
        let guard = state.stock_vfs.lock().unwrap();
        if let Some(stock_vfs) = guard.as_ref() {
            if let Ok(payload) = load_sequence_keyframes(
                stock_vfs,
                &arms_mdl,
                weapon_mdl.as_deref(),
                sequence.as_deref(),
            ) {
                return Ok(payload);
            }
        }
    }
    Err(orig_err)
}

#[tauri::command]
pub fn load_viewmodel_mesh(
    state: State<'_, AppState>,
    arms_mdl: String,
    weapon_mdl: Option<String>,
    sequence: Option<String>,
    frame: i32,
    team_skin: usize,
    remove_left_arm: bool,
) -> Result<ViewmodelPayload, String> {
    let primary_res = {
        let guard = state.vfs.lock().unwrap();
        let vfs = guard
            .as_ref()
            .ok_or_else(|| "TF2 VPK filesystem is not mounted yet.".to_string())?;
        load_viewmodel(
            vfs,
            &arms_mdl,
            weapon_mdl.as_deref(),
            sequence.as_deref(),
            frame,
            team_skin,
            remove_left_arm,
        )
        .map_err(|e| e.to_string())
    };
    if primary_res.is_ok() {
        return primary_res;
    }
    let orig_err = primary_res.unwrap_err();
    if ensure_stock_vfs_ready(&state).is_ok() {
        let guard = state.stock_vfs.lock().unwrap();
        if let Some(stock_vfs) = guard.as_ref() {
            if let Ok(payload) = load_viewmodel(
                stock_vfs,
                &arms_mdl,
                weapon_mdl.as_deref(),
                sequence.as_deref(),
                frame,
                team_skin,
                remove_left_arm,
            ) {
                return Ok(payload);
            }
        }
    }
    Err(orig_err)
}

#[tauri::command]
pub fn detect_tf2_graphics_cmd(
    state: State<'_, AppState>,
    rescan_custom: Option<bool>,
    include_custom: Option<bool>,
    output_vpk_name: Option<String>,
) -> Result<DetectedTf2Graphics, String> {
    let install = state
        .install_info
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "TF2 directory is not mounted yet.".to_string())?;
    let root = Path::new(&install.tf2_root);

    if rescan_custom.unwrap_or(false) {
        let with_custom = include_custom.unwrap_or(true);
        let mut exclusions = vec![DEFAULT_OUTPUT_VPK_NAME];
        if let Some(ref custom_out) = output_vpk_name {
            let trimmed = custom_out.trim();
            if !trimmed.is_empty() {
                exclusions.push(trimmed);
            }
        }
        let fresh_vfs = Tf2Filesystem::mount_with_exclusions(root, with_custom, &exclusions)
            .map_err(|e| e.to_string())?;
        return Ok(detect_tf2_graphics(&fresh_vfs, root));
    }

    let vfs_guard = state.vfs.lock().unwrap();
    let vfs = vfs_guard
        .as_ref()
        .ok_or_else(|| "TF2 VPK filesystem is not mounted yet.".to_string())?;
    Ok(detect_tf2_graphics(vfs, root))
}

#[tauri::command]
pub fn list_installed_huds_cmd(state: State<'_, AppState>) -> Result<Vec<HudSourceInfo>, String> {
    let guard = state.vfs.lock().unwrap();
    let vfs = guard
        .as_ref()
        .ok_or_else(|| "TF2 VPK filesystem is not mounted yet.".to_string())?;
    Ok(list_installed_huds(vfs.tf_dir()))
}

#[tauri::command]
pub fn load_hud_preview_cmd(
    state: State<'_, AppState>,
    hud_id: String,
    minmode: bool,
) -> Result<HudPreviewPayload, String> {
    let guard = state.vfs.lock().unwrap();
    let vfs = guard
        .as_ref()
        .ok_or_else(|| "TF2 VPK filesystem is not mounted yet.".to_string())?;
    load_hud_preview(vfs, &hud_id, minmode)
}

#[tauri::command]
pub fn load_class_emblems_cmd(
    state: State<'_, AppState>,
) -> Result<HashMap<String, HudTextureAsset>, String> {
    let guard = state.vfs.lock().unwrap();
    let vfs = guard
        .as_ref()
        .ok_or_else(|| "TF2 VPK filesystem is not mounted yet.".to_string())?;
    Ok(load_class_emblems(vfs))
}

#[tauri::command]
pub fn load_map_environment_cmd(
    state: State<'_, AppState>,
    map_id: String,
) -> Result<MapEnvironmentPayload, String> {
    let key = map_id.trim().to_ascii_lowercase();
    if let Some(cached) = state.env_cache.lock().unwrap().get(&key).cloned() {
        return Ok(cached);
    }
    let guard = state.vfs.lock().unwrap();
    let vfs = guard
        .as_ref()
        .ok_or_else(|| "TF2 VPK filesystem is not mounted yet.".to_string())?;
    let payload = load_map_environment(vfs, &key)?;
    state.env_cache.lock().unwrap().insert(key, payload.clone());
    Ok(payload)
}

#[tauri::command]
pub fn list_vpk_weapons(state: State<'_, AppState>) -> Result<Vec<VpkWeaponEntry>, String> {
    let guard = state.vfs.lock().unwrap();
    let vfs = guard
        .as_ref()
        .ok_or_else(|| "TF2 VPK filesystem is not mounted yet.".to_string())?;
    let names = state.weapon_names.lock().unwrap();
    let metas = state.weapon_meta.lock().unwrap();

    let mut list = vfs.list_files("models/weapons/c_models/", ".mdl");
    list.extend(vfs.list_files("models/workshop/weapons/c_models/", ".mdl"));
    list.extend(vfs.list_files("models/workshop_partner/weapons/c_models/", ".mdl"));

    let deduped = dedup_weapon_models(list);
    let mut entries: Vec<VpkWeaponEntry> = deduped
        .into_iter()
        .map(|path| {
            let alias = canonical_weapon_alias(&path);
            let localized = names.get(&path).or_else(|| names.get(&alias));
            let meta = metas.get(&path).or_else(|| metas.get(&alias));
            VpkWeaponEntry {
                path,
                name_en: localized.and_then(|n| n.en.clone()),
                name_ru: localized.and_then(|n| n.ru.clone()),
                used_by_classes: meta.map(|m| m.used_by_classes.clone()).unwrap_or_default(),
                item_slot: meta.and_then(|m| m.item_slot.clone()),
                item_class: meta.and_then(|m| m.item_class.clone()),
            }
        })
        .collect();

    entries.sort_by(|a, b| {
        let la = a.name_en.as_deref().unwrap_or(&a.path).to_ascii_lowercase();
        let lb = b.name_en.as_deref().unwrap_or(&b.path).to_ascii_lowercase();
        la.cmp(&lb).then_with(|| a.path.cmp(&b.path))
    });
    Ok(entries)
}

#[tauri::command]
pub fn parse_horsie_file(content: String) -> HashMap<String, GroupSettings> {
    parse_horsie_settings(&content)
}

#[tauri::command]
pub fn export_horsie_file(
    class_id: String,
    groups: HashMap<String, GroupSettings>,
    original_template: Option<String>,
) -> String {
    serialize_horsie_settings(&class_id, &groups, original_template.as_deref())
}

#[tauri::command]
pub fn read_text_file(path: String) -> Result<String, String> {
    fs::read_to_string(&path).map_err(|e| format!("Failed to read {path}: {e}"))
}

#[tauri::command]
pub fn write_text_file(path: String, content: String) -> Result<(), String> {
    fs::write(&path, content).map_err(|e| format!("Failed to write {path}: {e}"))
}

#[tauri::command]
pub fn inspect_compiler_env(
    state: State<'_, AppState>,
    output_vpk_name: Option<String>,
    output_dir: Option<String>,
    crowbar_override: Option<String>,
    use_x86_tools: bool,
) -> Result<CompilerEnvInfo, String> {
    let install = state
        .install_info
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "TF2 directory is not mounted yet.".to_string())?;

    let root = Path::new(&install.tf2_root);
    let studiomdl = resolve_bin_tool(root, "studiomdl.exe", use_x86_tools);
    let vpk_tool = resolve_bin_tool(root, "vpk.exe", use_x86_tools);
    let crowbar = find_crowbar_path(crowbar_override.as_deref());
    let (bsp, cfg) = find_preload_assets();
    let (acr, eternal) = find_spy_idle_fixes();

    let vpk_file_name = sanitize_vpk_name(
        output_vpk_name
            .as_deref()
            .unwrap_or(DEFAULT_OUTPUT_VPK_NAME),
    );

    let default_output_dir = PathBuf::from(&install.tf_dir).join("custom");
    let target_dir = output_dir
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| default_output_dir.clone());
    let target_vpk = target_dir.join(&vpk_file_name);
    let output_in_custom_dir = paths_refer_to_same_dir(&target_dir, &default_output_dir);

    let mut valve_rc_conflicts = Vec::new();
    let mut custom_anim_conflicts = Vec::new();
    let mut detected_anim_packs = Vec::new();
    let mut output_priority_conflicts = Vec::new();
    let mastercomfig_detected;
    let mut casual_preloader_detected = false;
    let mut casual_preloader_sources = Vec::new();
    let mut casual_preloader_merged_studio = false;
    let tf_dir_path = Path::new(&install.tf_dir);
    if let Ok(full_vfs) = Tf2Filesystem::mount_with_exclusions(root, true, &[&vpk_file_name]) {
        valve_rc_conflicts = full_vfs.find_custom_sources("cfg/valve.rc", Some(&vpk_file_name));
        mastercomfig_detected = detect_mastercomfig_present(&full_vfs);
        let preloader = detect_casual_preloader(&full_vfs);
        casual_preloader_detected = preloader.detected;
        casual_preloader_sources = preloader.sources;
        casual_preloader_merged_studio = preloader.merged_studio_output;
        let mut anim_set = std::collections::BTreeSet::new();
        for cls in &load_compiler_rules().classes {
            let rel = format!("models/weapons/c_models/{}.mdl", cls.mdl_stem);
            for src in full_vfs.find_custom_sources(&rel, Some(&vpk_file_name)) {
                anim_set.insert(src);
            }
        }
        custom_anim_conflicts = anim_set.into_iter().collect();
    } else {
        mastercomfig_detected = false;
    }

    let (autoexec_abs, autoexec_rel) = resolve_autoexec_target(tf_dir_path, mastercomfig_detected);
    let (autoexec_block_installed, autoexec_has_preload_exec) =
        inspect_autoexec_state(&autoexec_abs);

    // `scan_custom_anim_sources` returns highest-priority first (TF2 read order).
    // Check priority conflicts only when writing into `tf/custom`, then reverse so
    // `detected_anim_packs` is ordered lowest -> highest layer (matching `pipeline.rs`).
    let scanned = scan_custom_anim_sources(tf_dir_path, &[DEFAULT_OUTPUT_VPK_NAME, &vpk_file_name]);
    if output_in_custom_dir {
        for (_, name, _) in &scanned {
            if compare_custom_names(name, &vpk_file_name) == std::cmp::Ordering::Less {
                output_priority_conflicts.push(format!("custom/{name}"));
            }
        }
    }
    for (path, name, summary) in scanned.into_iter().rev() {
        detected_anim_packs.push(AnimVpkInfo {
            path: path.to_string_lossy().replace('\\', "/"),
            name,
            classes: summary.classes,
            incompatible_classes: summary.incompatible_classes,
            is_fixed_viewmodels: summary.is_fixed_viewmodels,
        });
    }

    let studio_exclusions: Vec<&str> = if output_in_custom_dir {
        vec![vpk_file_name.as_str()]
    } else {
        Vec::new()
    };
    let other_studio_outputs = scan_other_studio_outputs(tf_dir_path, &studio_exclusions)
        .into_iter()
        .map(|(path, name)| LegacyStudioOutput {
            name,
            path: path.to_string_lossy().replace('\\', "/"),
        })
        .collect();
    let replaceable_studio_outputs = scan_studio_vpks_in_dir(&target_dir, &[vpk_file_name.as_str()])
        .into_iter()
        .map(|(path, name)| LegacyStudioOutput {
            name,
            path: path.to_string_lossy().replace('\\', "/"),
        })
        .collect();
    let nested_custom_dirs = scan_nested_custom_dirs(tf_dir_path);
    let cache_size_bytes = decompile_cache_size_bytes();

    Ok(CompilerEnvInfo {
        studiomdl_path: studiomdl.as_ref().map(|(p, _)| p.to_string_lossy().replace('\\', "/")),
        studiomdl_arch: studiomdl.as_ref().map(|(_, a)| (*a).to_string()),
        vpk_tool_path: vpk_tool.as_ref().map(|(p, _)| p.to_string_lossy().replace('\\', "/")),
        vpk_tool_arch: vpk_tool.as_ref().map(|(_, a)| (*a).to_string()),
        crowbar_path: crowbar.map(|p| p.to_string_lossy().replace('\\', "/")),
        has_preload_assets: bsp.is_some() && cfg.is_some(),
        has_spy_idle_fixes: acr.is_some() && eternal.is_some(),
        default_output_dir: Some(default_output_dir.to_string_lossy().replace('\\', "/")),
        valve_rc_conflicts,
        existing_output_exists: target_vpk.exists(),
        existing_output_locked: is_file_locked(&target_vpk),
        custom_anim_conflicts,
        detected_anim_packs,
        output_priority_conflicts,
        mastercomfig_detected,
        casual_preloader_detected,
        casual_preloader_sources,
        casual_preloader_merged_studio,
        recommended_autoexec_path: Some(autoexec_rel),
        autoexec_block_installed,
        autoexec_has_preload_exec,
        other_studio_outputs,
        replaceable_studio_outputs,
        output_in_custom_dir,
        nested_custom_dirs,
        decompile_cache_size_bytes: cache_size_bytes,
    })
}

#[tauri::command]
pub fn export_compatibility_report_cmd(
    state: State<'_, AppState>,
    output_vpk_name: Option<String>,
) -> Result<String, String> {
    let install = state
        .install_info
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "TF2 directory is not mounted yet.".to_string())?;
    let vfs_guard = state.vfs.lock().unwrap();
    let vfs = vfs_guard
        .as_ref()
        .ok_or_else(|| "TF2 VPK filesystem is not mounted yet.".to_string())?;
    let report = crate::diagnostics::build_compatibility_report(
        vfs,
        &install,
        output_vpk_name.as_deref(),
    );
    Ok(crate::diagnostics::format_compatibility_report_text(&report))
}

#[tauri::command]
pub fn clear_decompile_cache_cmd(state: State<'_, AppState>) -> Result<u64, String> {
    if state
        .build_state
        .is_building
        .load(std::sync::atomic::Ordering::SeqCst)
    {
        return Err("Cannot clear decompile cache while a VPK build is running.".to_string());
    }
    clear_decompile_cache()
}

fn paths_refer_to_same_dir(a: &Path, b: &Path) -> bool {
    if let (Ok(ca), Ok(cb)) = (fs::canonicalize(a), fs::canonicalize(b)) {
        return ca == cb;
    }
    let norm = |p: &Path| {
        p.to_string_lossy()
            .replace('\\', "/")
            .trim_end_matches('/')
            .to_ascii_lowercase()
    };
    norm(a) == norm(b)
}

fn detect_mastercomfig_present(vfs: &Tf2Filesystem) -> bool {
    if vfs.read_custom_file("cfg/comfig/comfig.cfg").is_some() {
        return true;
    }
    !vfs.list_custom_files("cfg/presets/", ".cfg").is_empty()
}

fn resolve_autoexec_target(tf_dir: &Path, mastercomfig: bool) -> (PathBuf, String) {
    if mastercomfig {
        (
            tf_dir.join("cfg").join("overrides").join("autoexec.cfg"),
            "tf/cfg/overrides/autoexec.cfg".to_string(),
        )
    } else {
        (
            tf_dir.join("cfg").join("autoexec.cfg"),
            "tf/cfg/autoexec.cfg".to_string(),
        )
    }
}

fn read_text_utf8_if_exists(path: &Path, label: &str) -> Result<Option<String>, String> {
    match fs::read(path) {
        Ok(bytes) => String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| {
                format!(
                    "{label} is not UTF-8 encoded (e.g. Windows-1251/ANSI). Refusing to overwrite it automatically — add the command manually or re-save the file as UTF-8."
                )
            }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("Failed reading {label}: {e}")),
    }
}

fn inspect_autoexec_state(path: &Path) -> (bool, bool) {
    let Ok(bytes) = fs::read(path) else {
        return (false, false);
    };
    let raw = String::from_utf8_lossy(&bytes);
    (has_marked_cfg_block(&raw), has_preload_exec_line(&raw))
}

#[tauri::command]
pub fn update_autoexec_preload(
    state: State<'_, AppState>,
    enable_preload: bool,
    disable_tracers: bool,
    hide_errors: bool,
    output_vpk_name: Option<String>,
) -> Result<String, String> {
    let install = state
        .install_info
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "TF2 directory is not mounted yet.".to_string())?;
    let root = Path::new(&install.tf2_root);
    let tf_dir = Path::new(&install.tf_dir);
    let vpk_file_name = sanitize_vpk_name(
        output_vpk_name
            .as_deref()
            .unwrap_or(DEFAULT_OUTPUT_VPK_NAME),
    );
    let is_mc = Tf2Filesystem::mount_with_exclusions(root, true, &[&vpk_file_name])
        .map(|vfs| detect_mastercomfig_present(&vfs))
        .unwrap_or(false);
    let (target_abs, target_rel) = resolve_autoexec_target(tf_dir, is_mc);
    let existing = read_text_utf8_if_exists(&target_abs, &target_rel)?.unwrap_or_default();
    let updated =
        try_patch_marked_cfg_block(&existing, enable_preload, disable_tracers, hide_errors)?;
    if updated.is_empty() && !target_abs.exists() {
        return Ok(target_rel);
    }
    if let Some(parent) = target_abs.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating config directory: {e}"))?;
    }
    let had_managed_block = has_marked_cfg_block(&existing);
    if updated.trim().is_empty() {
        if had_managed_block && target_abs.exists() {
            fs::remove_file(&target_abs)
                .map_err(|e| format!("Failed removing empty {target_rel}: {e}"))?;
        }
    } else {
        fs::write(&target_abs, updated.as_bytes())
            .map_err(|e| format!("Failed writing {target_rel}: {e}"))?;
    }
    Ok(target_rel)
}

#[tauri::command]
pub fn remove_autoexec_preload(state: State<'_, AppState>) -> Result<Option<String>, String> {
    let install = state
        .install_info
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "TF2 directory is not mounted yet.".to_string())?;
    let tf_dir = Path::new(&install.tf_dir);
    let candidates = [
        (
            tf_dir.join("cfg").join("overrides").join("autoexec.cfg"),
            "tf/cfg/overrides/autoexec.cfg",
        ),
        (
            tf_dir.join("cfg").join("autoexec.cfg"),
            "tf/cfg/autoexec.cfg",
        ),
    ];
    let mut removed_from = Vec::new();
    for (abs, rel) in candidates {
        let Some(raw) = read_text_utf8_if_exists(&abs, rel)? else {
            continue;
        };
        if has_malformed_cfg_markers(&raw) {
            return Err(format!(
                "{rel} contains an unclosed or mismatched TF2 Viewmodel Studio marker block. Fix or remove it manually."
            ));
        }
        if !has_marked_cfg_block(&raw) {
            continue;
        }
        let cleaned = strip_marked_cfg_block(&raw);
        if cleaned.trim().is_empty() {
            fs::remove_file(&abs)
                .map_err(|e| format!("Failed removing empty {rel}: {e}"))?;
        } else {
            fs::write(&abs, cleaned.as_bytes())
                .map_err(|e| format!("Failed updating {rel}: {e}"))?;
        }
        removed_from.push(rel.to_string());
    }
    if removed_from.is_empty() {
        Ok(None)
    } else {
        Ok(Some(removed_from.join(", ")))
    }
}

#[tauri::command]
pub fn inspect_anim_vpk(path: String) -> Result<AnimVpkInfo, String> {
    let p = Path::new(&path);
    if !p.exists() {
        return Err(format!("Path does not exist: {path}"));
    }
    let summary = inspect_anim_source(p).map_err(|e| e.to_string())?;
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.clone());
    Ok(AnimVpkInfo {
        path: p.to_string_lossy().replace('\\', "/"),
        name,
        classes: summary.classes,
        incompatible_classes: summary.incompatible_classes,
        is_fixed_viewmodels: summary.is_fixed_viewmodels,
    })
}

#[tauri::command]
pub fn start_vpk_build(
    app: AppHandle,
    state: State<'_, AppState>,
    request: BuildRequest,
) -> Result<u64, String> {
    let install = state
        .install_info
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "TF2 directory is not mounted yet.".to_string())?;

    let run_id = state
        .build_state
        .begin_run()
        .ok_or_else(|| "A VPK build is already running.".to_string())?;

    let build_state = Arc::clone(&state.build_state);
    std::thread::spawn(move || {
        let _finish_guard = BuildFinishGuard::new(&build_state);
        let app_prog = app.clone();
        let app_log = app.clone();
        let prog_state = Arc::clone(&build_state);

        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_build(
                &install,
                &request,
                &build_state,
                |ev| {
                    prog_state.record_progress(run_id, &ev);
                    let _ = app_prog.emit("build:progress", ev);
                },
                |ev| {
                    let _ = app_log.emit("build:log", ev);
                },
            )
        }));

        match outcome {
            Ok(Ok(summary)) => {
                build_state.record_done(run_id, &summary);
                let _ = app.emit("build:done", summary);
            }
            Ok(Err(err)) => {
                build_state.record_error(run_id, err.clone());
                let _ = app.emit("build:error", err);
            }
            Err(payload) => {
                let detail = payload
                    .downcast_ref::<&str>()
                    .map(|s| (*s).to_string())
                    .or_else(|| payload.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "Unknown panic".to_string());
                let err = format!("Build worker crashed unexpectedly: {detail}");
                build_state.record_error(run_id, err.clone());
                let _ = app.emit("build:error", err);
            }
        }
    });

    Ok(run_id)
}

#[tauri::command]
pub fn get_vpk_build_status(state: State<'_, AppState>) -> BuildStatusSnapshot {
    state.build_state.snapshot()
}

#[tauri::command]
pub fn cancel_vpk_build(state: State<'_, AppState>) -> Result<(), String> {
    state.build_state.request_cancel();
    Ok(())
}

fn workspace_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed resolving app data dir: {e}"))?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed creating app data dir: {e}"))?;
    Ok(dir.join("workspace.json"))
}

#[tauri::command]
pub fn load_workspace_state(app: AppHandle) -> Result<Option<WorkspaceState>, String> {
    let path = workspace_file_path(&app)?;
    if !path.is_file() {
        return Ok(None);
    }
    let raw = fs::read_to_string(&path).map_err(|e| format!("Failed reading workspace: {e}"))?;
    let parsed: WorkspaceState =
        serde_json::from_str(&raw).map_err(|e| format!("Failed parsing workspace: {e}"))?;
    Ok(Some(parsed))
}

#[tauri::command]
pub fn save_workspace_state(app: AppHandle, state: WorkspaceState) -> Result<(), String> {
    let path = workspace_file_path(&app)?;
    let raw = serde_json::to_string_pretty(&state)
        .map_err(|e| format!("Failed serializing workspace: {e}"))?;
    fs::write(&path, raw).map_err(|e| format!("Failed writing workspace: {e}"))?;
    Ok(())
}

#[tauri::command]
pub fn reveal_in_explorer(path: String) -> Result<(), String> {
    let p = Path::new(&path);
    #[cfg(windows)]
    {
        if p.is_file() {
            std::process::Command::new("explorer")
                .args(["/select,", &p.to_string_lossy().replace('/', "\\")])
                .spawn()
                .map_err(|e| format!("Failed opening Explorer: {e}"))?;
        } else {
            let dir = if p.is_dir() { p } else { p.parent().unwrap_or(p) };
            std::process::Command::new("explorer")
                .arg(dir.to_string_lossy().replace('/', "\\"))
                .spawn()
                .map_err(|e| format!("Failed opening Explorer: {e}"))?;
        }
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        let _ = p;
        Err("Explorer reveal is currently Windows-only.".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_workspace_state_backward_compat_without_preview_models() {
        let raw = r#"{
            "settingsByClass": {},
            "templatesByClass": {},
            "buildOptions": null
        }"#;
        let parsed: WorkspaceState = serde_json::from_str(raw).expect("parse legacy workspace");
        assert!(parsed.preview_models_by_group.is_empty());
        assert!(parsed.spy_watch_companion_group.is_none());
    }
}
