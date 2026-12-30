use crate::vpk_fs::Tf2Filesystem;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DetectedGraphicsValue<T> {
    pub value: T,
    pub source: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DetectedViewmodelSettings {
    pub viewmodel_fov: Option<DetectedGraphicsValue<f32>>,
    pub fov_desired: Option<DetectedGraphicsValue<i32>>,
    pub min_viewmodels: Option<DetectedGraphicsValue<bool>>,
    pub flip_viewmodels: Option<DetectedGraphicsValue<bool>>,
    pub r_drawviewmodel: Option<DetectedGraphicsValue<bool>>,
}

impl DetectedViewmodelSettings {
    fn is_empty(&self) -> bool {
        self.viewmodel_fov.is_none()
            && self.fov_desired.is_none()
            && self.min_viewmodels.is_none()
            && self.flip_viewmodels.is_none()
            && self.r_drawviewmodel.is_none()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DetectedTf2Graphics {
    pub mat_phong: Option<DetectedGraphicsValue<bool>>,
    pub mat_bumpmap: Option<DetectedGraphicsValue<bool>>,
    pub mat_picmip: Option<DetectedGraphicsValue<i32>>,
    pub mat_filtertextures: Option<DetectedGraphicsValue<bool>>,
    pub mat_specular: Option<DetectedGraphicsValue<bool>>,
    pub r_rimlight: Option<DetectedGraphicsValue<bool>>,
    pub mat_dxlevel: Option<DetectedGraphicsValue<i32>>,
    pub mat_forceaniso: Option<DetectedGraphicsValue<i32>>,
    #[serde(default)]
    pub viewmodel_fov: Option<DetectedGraphicsValue<f32>>,
    #[serde(default)]
    pub fov_desired: Option<DetectedGraphicsValue<i32>>,
    #[serde(default)]
    pub min_viewmodels: Option<DetectedGraphicsValue<bool>>,
    #[serde(default)]
    pub flip_viewmodels: Option<DetectedGraphicsValue<bool>>,
    #[serde(default)]
    pub r_drawviewmodel: Option<DetectedGraphicsValue<bool>>,
    #[serde(default)]
    pub viewmodel_by_class: HashMap<String, DetectedViewmodelSettings>,
    pub mastercomfig_preset: Option<String>,
    pub sources_scanned: Vec<String>,
    pub warnings: Vec<String>,
}

/// Offline best-effort detector for TF2 viewmodel-relevant graphics CVars.
/// Precedence (lowest -> highest):
/// 1. Windows Registry `HKCU\Software\Valve\Source\tf\Settings`
/// 2. `tf/cfg/video.txt`
/// 3. Custom VPK/dir configs (`cfg/comfig/comfig.cfg`, matching mastercomfig preset)
/// 4. `tf/cfg/config.cfg`
/// 5. `tf/cfg/autoexec.cfg`
/// 6. `tf/cfg/overrides/autoexec.cfg` (and flags `modules.cfg` if present)
/// 7. Steam `userdata/<id>/config/localconfig.vdf` LaunchOptions (`-dxlevel`)
pub fn detect_tf2_graphics(vfs: &Tf2Filesystem, tf2_root: &Path) -> DetectedTf2Graphics {
    let mut out = DetectedTf2Graphics::default();
    let mut aliases: HashMap<String, String> = HashMap::new();
    let tf_dir = vfs.tf_dir();

    // 1. Windows Registry (in-game Video options)
    #[cfg(windows)]
    read_windows_registry(&mut out);

    // 2. tf/cfg/video.txt
    let video_txt = tf_dir.join("cfg").join("video.txt");
    if let Some(text) = read_text_lossy(&video_txt) {
        out.sources_scanned.push("tf/cfg/video.txt".to_string());
        parse_video_txt(&text, "tf/cfg/video.txt", &mut out);
    }

    // 3. Custom VPK/dir configs (prefer preset VPKs over mastercomfig-base.vpk; skip addons)
    let custom_labels = vfs.custom_source_labels();
    let mut mastercomfig_source: Option<String> = None;
    let mut mastercomfig_base_source: Option<String> = None;
    for label in &custom_labels {
        let lower = label.to_ascii_lowercase();
        if !lower.contains("mastercomfig") {
            continue;
        }
        let base = lower.rsplit('/').next().unwrap_or(&lower);
        if base.starts_with("mastercomfig-addon") || base.starts_with("mastercomfig_addon") {
            continue;
        }
        let preset_name = extract_mastercomfig_label(label);
        if preset_name.as_deref() == Some("base") {
            if mastercomfig_base_source.is_none() {
                mastercomfig_base_source = Some(label.clone());
            }
        } else {
            out.mastercomfig_preset = preset_name;
            mastercomfig_source = Some(label.clone());
            break;
        }
    }
    if mastercomfig_source.is_none() {
        if let Some(base_src) = mastercomfig_base_source {
            out.mastercomfig_preset = Some("base".to_string());
            mastercomfig_source = Some(base_src);
        }
    }

    for rel in [
        "cfg/app/pre_init.cfg",
        "cfg/overrides/pre_init.cfg",
        "cfg/comfig/comfig.cfg",
    ] {
        if let Some((bytes, src_label)) = vfs.read_custom_file(rel) {
            let label = format!("{src_label}:{rel}");
            out.sources_scanned.push(label.clone());
            let text = String::from_utf8_lossy(&bytes);
            let mut visited = HashSet::new();
            visited.insert(normalize_cfg_name(rel));
            parse_cfg_text(
                &text,
                &label,
                Some(vfs),
                tf_dir,
                &mut aliases,
                &mut visited,
                0,
                &mut out,
            );
        }
    }

    // Read mastercomfig setup hooks (app/setup_hook.cfg & overrides/setup_hook.cfg)
    // and collect any explicit `preset=<name>` override before loading cfg/presets/<name>.cfg.
    let mut deferred_hook_modules: Vec<(String, String)> = Vec::new();
    let mut hook_unresolved_relevant = false;
    for rel in ["cfg/app/setup_hook.cfg", "cfg/overrides/setup_hook.cfg"] {
        let mut content_opt = vfs
            .read_custom_file(rel)
            .map(|(bytes, src)| (String::from_utf8_lossy(&bytes).into_owned(), format!("{src}:{rel}")));
        if content_opt.is_none() {
            let disk = tf_dir.join(rel);
            if let Some(text) = read_text_lossy(&disk) {
                content_opt = Some((text, format!("tf/{rel}")));
            }
        }
        if let Some((text, label)) = content_opt {
            out.sources_scanned.push(label.clone());
            let mut visited = HashSet::new();
            visited.insert(normalize_cfg_name(rel));
            let res = parse_mastercomfig_file(
                &text,
                &label,
                Some(vfs),
                tf_dir,
                &mut aliases,
                &mut visited,
                &mut out,
            );
            if let Some(p) = res.preset {
                out.mastercomfig_preset = Some(p);
            }
            if res.unresolved_relevant {
                hook_unresolved_relevant = true;
            }
            deferred_hook_modules.extend(res.resolved_module_aliases);
        }
    }

    // Load matching mastercomfig preset file (cfg/presets/<preset>.cfg) via module=level expander.
    if let Some(ref preset) = out.mastercomfig_preset.clone() {
        let norm_preset = preset.replace('_', "-").to_ascii_lowercase();
        if norm_preset != "base" && norm_preset != "custom" {
            for (path, arch_label) in vfs.list_custom_files("cfg/presets/", ".cfg") {
                if let Some(ref mc_src) = mastercomfig_source {
                    if &arch_label != mc_src {
                        continue;
                    }
                }
                let stem = path
                    .rsplit('/')
                    .next()
                    .unwrap_or("")
                    .trim_end_matches(".cfg")
                    .replace('_', "-")
                    .to_ascii_lowercase();
                if stem == norm_preset {
                    if let Some((bytes, _)) = vfs.read_custom_file(&path) {
                        let label = format!("{arch_label}:{path}");
                        out.sources_scanned.push(label.clone());
                        let text = String::from_utf8_lossy(&bytes);
                        let mut visited = HashSet::new();
                        visited.insert(normalize_cfg_name(&path));
                        let _ = parse_mastercomfig_file(
                            &text,
                            &label,
                            Some(vfs),
                            tf_dir,
                            &mut aliases,
                            &mut visited,
                            &mut out,
                        );
                    }
                    break;
                }
            }
        }
    }

    // Re-apply any direct module overrides declared inside setup_hook.cfg after preset defaults.
    for (body, src) in deferred_hook_modules {
        expand_alias_body(&body, &src, &aliases, &mut out);
    }

    // 4. tf/cfg/config.cfg
    read_cfg_file(
        &tf_dir.join("cfg").join("config.cfg"),
        "tf/cfg/config.cfg",
        Some(vfs),
        tf_dir,
        &mut aliases,
        &mut out,
    );

    // 5. tf/cfg/autoexec.cfg
    read_cfg_file(
        &tf_dir.join("cfg").join("autoexec.cfg"),
        "tf/cfg/autoexec.cfg",
        Some(vfs),
        tf_dir,
        &mut aliases,
        &mut out,
    );

    // 6. tf/cfg/overrides/modules.cfg (runs before overrides/autoexec.cfg in mastercomfig)
    let mut unresolved_relevant = hook_unresolved_relevant;
    let modules_path = tf_dir.join("cfg").join("overrides").join("modules.cfg");
    if let Some(text) = read_text_lossy(&modules_path) {
        out.sources_scanned
            .push("tf/cfg/overrides/modules.cfg".to_string());
        let mut visited = HashSet::new();
        visited.insert("overrides/modules.cfg".to_string());
        let res = parse_mastercomfig_file(
            &text,
            "tf/cfg/overrides/modules.cfg",
            Some(vfs),
            tf_dir,
            &mut aliases,
            &mut visited,
            &mut out,
        );
        if res.unresolved_relevant {
            unresolved_relevant = true;
        }
    }
    if unresolved_relevant {
        out.warnings
            .push("mastercomfig_modules_detected".to_string());
    }

    // 7. mastercomfig app/addons.cfg -> overrides/autoexec.cfg -> app/autoexec.cfg
    if let Some((bytes, src_label)) = vfs.read_custom_file("cfg/app/addons.cfg") {
        let label = format!("{src_label}:cfg/app/addons.cfg");
        out.sources_scanned.push(label.clone());
        let text = String::from_utf8_lossy(&bytes);
        let mut visited = HashSet::new();
        visited.insert("app/addons.cfg".to_string());
        parse_cfg_text(
            &text,
            &label,
            Some(vfs),
            tf_dir,
            &mut aliases,
            &mut visited,
            0,
            &mut out,
        );
    }

    read_cfg_file(
        &tf_dir.join("cfg").join("overrides").join("autoexec.cfg"),
        "tf/cfg/overrides/autoexec.cfg",
        Some(vfs),
        tf_dir,
        &mut aliases,
        &mut out,
    );

    if let Some((bytes, src_label)) = vfs.read_custom_file("cfg/app/autoexec.cfg") {
        let label = format!("{src_label}:cfg/app/autoexec.cfg");
        out.sources_scanned.push(label.clone());
        let text = String::from_utf8_lossy(&bytes);
        let mut visited = HashSet::new();
        visited.insert("app/autoexec.cfg".to_string());
        parse_cfg_text(
            &text,
            &label,
            Some(vfs),
            tf_dir,
            &mut aliases,
            &mut visited,
            0,
            &mut out,
        );
    }

    // 8. Class configs (tf/cfg/<class>.cfg -> tf/cfg/overrides/<class>.cfg)
    // Parsed in isolated state so class overrides never clobber global defaults.
    scan_class_viewmodel_configs(vfs, tf_dir, &aliases, &mut out);

    // 9. Steam localconfig.vdf launch options (-dxlevel / +mat_dxlevel)
    if let Some((dx, src)) = find_steam_launch_dxlevel(tf2_root) {
        out.sources_scanned.push(src.clone());
        out.mat_dxlevel = Some(DetectedGraphicsValue {
            value: dx,
            source: src,
        });
    }

    // Inform UI when mastercomfig VPK is installed without direct CVars found inside
    if let Some(ref preset) = out.mastercomfig_preset {
        let detected_core = out.mat_phong.is_some()
            || out.mat_bumpmap.is_some()
            || out.r_rimlight.is_some();
        if !detected_core {
            out.warnings.push(format!("mastercomfig_preset:{preset}"));
        }
    }

    out
}

#[cfg(windows)]
fn read_windows_registry(out: &mut DetectedTf2Graphics) {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Source\tf\Settings")
    else {
        return;
    };

    const SRC: &str = "HKCU\\...\\tf\\Settings";
    let mut found_any = false;

    let read_i32 = |name: &str| -> Option<i32> {
        if let Ok(dw) = key.get_value::<u32, _>(name) {
            return Some(dw as i32);
        }
        if let Ok(s) = key.get_value::<String, _>(name) {
            return s.trim().parse::<i32>().ok();
        }
        None
    };

    if let Some(v) = read_i32("mat_picmip") {
        out.mat_picmip = Some(DetectedGraphicsValue {
            value: v.clamp(-10, 4),
            source: SRC.to_string(),
        });
        found_any = true;
    }
    if let Some(v) = read_i32("mat_specular") {
        out.mat_specular = Some(DetectedGraphicsValue {
            value: v != 0,
            source: SRC.to_string(),
        });
        found_any = true;
    }
    if let Some(v) = read_i32("mat_bumpmap") {
        out.mat_bumpmap = Some(DetectedGraphicsValue {
            value: v != 0,
            source: SRC.to_string(),
        });
        found_any = true;
    }
    if let Some(v) = read_i32("mat_phong") {
        out.mat_phong = Some(DetectedGraphicsValue {
            value: v != 0,
            source: SRC.to_string(),
        });
        found_any = true;
    }
    if let Some(v) = read_i32("mat_filtertextures") {
        out.mat_filtertextures = Some(DetectedGraphicsValue {
            value: v != 0,
            source: SRC.to_string(),
        });
        found_any = true;
    }
    if let Some(v) = read_i32("r_rimlight") {
        out.r_rimlight = Some(DetectedGraphicsValue {
            value: v != 0,
            source: SRC.to_string(),
        });
        found_any = true;
    }
    if let Some(v) = read_i32("mat_forceaniso") {
        out.mat_forceaniso = Some(DetectedGraphicsValue {
            value: v.clamp(0, 16),
            source: SRC.to_string(),
        });
        found_any = true;
    }
    if let Some(v) = read_i32("DXLevel_V1").or_else(|| read_i32("mat_dxlevel")) {
        if v >= 70 && v <= 120 {
            out.mat_dxlevel = Some(DetectedGraphicsValue {
                value: v,
                source: SRC.to_string(),
            });
            found_any = true;
        }
    }

    if found_any {
        out.sources_scanned.push(SRC.to_string());
    }
}

fn read_cfg_file(
    path: &Path,
    source_label: &str,
    vfs: Option<&Tf2Filesystem>,
    tf_dir: &Path,
    aliases: &mut HashMap<String, String>,
    out: &mut DetectedTf2Graphics,
) {
    let Some(text) = read_text_lossy(path) else {
        return;
    };
    out.sources_scanned.push(source_label.to_string());
    let mut visited = HashSet::new();
    visited.insert(normalize_cfg_name(source_label));
    parse_cfg_text(
        &text,
        source_label,
        vfs,
        tf_dir,
        aliases,
        &mut visited,
        0,
        out,
    );
}

fn parse_video_txt(text: &str, source_label: &str, out: &mut DetectedTf2Graphics) {
    for raw_line in text.lines() {
        let line = strip_line_comment(raw_line).trim();
        if line.is_empty() || line == "{" || line == "}" {
            continue;
        }
        let tokens = tokenize_source_line(line);
        if tokens.len() < 2 {
            continue;
        }
        let key = tokens[0]
            .to_ascii_lowercase()
            .strip_prefix("setting.")
            .unwrap_or(&tokens[0].to_ascii_lowercase())
            .to_string();
        let val = tokens[1].as_str();
        match key.as_str() {
            "dxlevel" | "mat_dxlevel" => apply_cvar("mat_dxlevel", val, source_label, out),
            other => apply_cvar(other, val, source_label, out),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn parse_cfg_text(
    text: &str,
    source_label: &str,
    vfs: Option<&Tf2Filesystem>,
    tf_dir: &Path,
    aliases: &mut HashMap<String, String>,
    visited: &mut HashSet<String>,
    depth: u8,
    out: &mut DetectedTf2Graphics,
) {
    if depth > 4 {
        return;
    }

    for raw_line in text.lines() {
        let line = strip_line_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        for stmt in split_semicolon_statements(line) {
            let trimmed = stmt.trim();
            if trimmed.is_empty() {
                continue;
            }
            let tokens = tokenize_source_line(trimmed);
            if tokens.is_empty() {
                continue;
            }
            let cmd = tokens[0].to_ascii_lowercase();

            if cmd == "alias" && tokens.len() >= 3 {
                let alias_name = tokens[1].to_ascii_lowercase();
                let alias_body = tokens[2..].join(" ");
                aliases.insert(alias_name, alias_body);
                continue;
            }

            if cmd == "exec" && tokens.len() >= 2 && depth < 4 {
                let target = tokens[1].replace('\\', "/");
                let norm = normalize_cfg_name(&target);
                if visited.insert(norm.clone()) {
                    if let Some((exec_text, exec_label)) = load_exec_cfg(&target, vfs, tf_dir) {
                        out.sources_scanned.push(exec_label.clone());
                        parse_cfg_text(
                            &exec_text,
                            &exec_label,
                            vfs,
                            tf_dir,
                            aliases,
                            visited,
                            depth + 1,
                            out,
                        );
                    }
                }
                continue;
            }

            if tokens.len() >= 2 {
                apply_cvar(&cmd, &tokens[1], source_label, out);
            } else if let Some(body) = aliases.get(&cmd).cloned() {
                expand_alias_body(&body, source_label, aliases, out);
            }
        }
    }
}

struct MastercomfigParseResult {
    preset: Option<String>,
    unresolved_relevant: bool,
    resolved_module_aliases: Vec<(String, String)>,
}

fn parse_mastercomfig_file(
    text: &str,
    source_label: &str,
    vfs: Option<&Tf2Filesystem>,
    tf_dir: &Path,
    aliases: &mut HashMap<String, String>,
    visited: &mut HashSet<String>,
    out: &mut DetectedTf2Graphics,
) -> MastercomfigParseResult {
    let mut preset = None;
    let mut unresolved_relevant = false;
    let mut resolved_module_aliases = Vec::new();

    for raw_line in text.lines() {
        let line = strip_line_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if let Some((lhs, rhs)) = line.split_once('=') {
            let key = lhs.trim().to_ascii_lowercase();
            let val = rhs.trim().trim_matches('"').to_ascii_lowercase();
            if !key.is_empty() && !val.is_empty() && !key.contains(' ') && !val.contains(' ') {
                if key == "preset" {
                    preset = Some(val);
                    continue;
                }
                let alias_key = format!("{key}_{val}");
                if let Some(body) = aliases.get(&alias_key).cloned() {
                    expand_alias_body(&body, source_label, aliases, out);
                    resolved_module_aliases.push((body, source_label.to_string()));
                    continue;
                }
                if matches!(
                    key.as_str(),
                    "phong" | "shading" | "lighting" | "texture_quality" | "texture_filter"
                ) {
                    unresolved_relevant = true;
                }
                continue;
            }
        }
        parse_cfg_text(
            line,
            source_label,
            vfs,
            tf_dir,
            aliases,
            visited,
            0,
            out,
        );
    }

    MastercomfigParseResult {
        preset,
        unresolved_relevant,
        resolved_module_aliases,
    }
}

fn expand_alias_body(
    body: &str,
    source_label: &str,
    aliases: &HashMap<String, String>,
    out: &mut DetectedTf2Graphics,
) {
    for sub in split_semicolon_statements(body) {
        let sub_tokens = tokenize_source_line(sub.trim());
        if sub_tokens.len() >= 2 {
            apply_cvar(
                &sub_tokens[0].to_ascii_lowercase(),
                &sub_tokens[1],
                source_label,
                out,
            );
        } else if sub_tokens.len() == 1 {
            let nested = sub_tokens[0].to_ascii_lowercase();
            if let Some(nested_body) = aliases.get(&nested) {
                for nsub in split_semicolon_statements(nested_body) {
                    let nt = tokenize_source_line(nsub.trim());
                    if nt.len() >= 2 {
                        apply_cvar(&nt[0].to_ascii_lowercase(), &nt[1], source_label, out);
                    }
                }
            }
        }
    }
}

fn load_exec_cfg(
    target: &str,
    vfs: Option<&Tf2Filesystem>,
    tf_dir: &Path,
) -> Option<(String, String)> {
    let clean = target.trim().replace('\\', "/");
    let clean = clean.trim_start_matches('/');
    let with_ext = if clean.to_ascii_lowercase().ends_with(".cfg") {
        clean.to_string()
    } else {
        format!("{clean}.cfg")
    };

    let has_mastercomfig = vfs
        .map(|v| {
            v.read_custom_file("cfg/comfig/comfig.cfg").is_some()
                || !v.list_custom_files("cfg/presets/", ".cfg").is_empty()
        })
        .unwrap_or(false);
    let candidates: Vec<String> = if has_mastercomfig {
        vec![format!("overrides/{with_ext}"), with_ext.clone()]
    } else {
        vec![with_ext.clone()]
    };

    for rel in &candidates {
        let disk = tf_dir.join("cfg").join(rel);
        if let Some(text) = read_text_lossy(&disk) {
            return Some((text, format!("tf/cfg/{rel}")));
        }
    }
    if let Some(vfs) = vfs {
        for rel in &candidates {
            let vfs_path = format!("cfg/{rel}");
            if let Some((bytes, label)) = vfs.read_custom_file(&vfs_path) {
                return Some((
                    String::from_utf8_lossy(&bytes).into_owned(),
                    format!("{label}:{vfs_path}"),
                ));
            }
        }
    }
    None
}

fn apply_cvar(name: &str, raw_val: &str, source: &str, out: &mut DetectedTf2Graphics) {
    let src = source.to_string();
    match name {
        "mat_phong" => {
            if let Some(b) = parse_source_bool(raw_val) {
                out.mat_phong = Some(DetectedGraphicsValue { value: b, source: src });
            }
        }
        "mat_bumpmap" => {
            if let Some(b) = parse_source_bool(raw_val) {
                out.mat_bumpmap = Some(DetectedGraphicsValue { value: b, source: src });
            }
        }
        "mat_filtertextures" => {
            if let Some(b) = parse_source_bool(raw_val) {
                out.mat_filtertextures = Some(DetectedGraphicsValue { value: b, source: src });
            }
        }
        "mat_specular" => {
            if let Some(b) = parse_source_bool(raw_val) {
                out.mat_specular = Some(DetectedGraphicsValue { value: b, source: src });
            }
        }
        "r_rimlight" => {
            if let Some(b) = parse_source_bool(raw_val) {
                out.r_rimlight = Some(DetectedGraphicsValue { value: b, source: src });
            }
        }
        "mat_picmip" => {
            if let Some(n) = parse_source_i32(raw_val) {
                out.mat_picmip = Some(DetectedGraphicsValue {
                    value: n.clamp(-10, 4),
                    source: src,
                });
            }
        }
        "mat_dxlevel" => {
            if let Some(n) = parse_source_i32(raw_val) {
                if (70..=120).contains(&n) {
                    out.mat_dxlevel = Some(DetectedGraphicsValue { value: n, source: src });
                }
            }
        }
        "mat_forceaniso" => {
            if let Some(n) = parse_source_i32(raw_val) {
                out.mat_forceaniso = Some(DetectedGraphicsValue {
                    value: n.clamp(0, 16),
                    source: src,
                });
            }
        }
        "viewmodel_fov" => {
            if let Some(f) = parse_source_f32(raw_val) {
                if f > 0.0 {
                    out.viewmodel_fov = Some(DetectedGraphicsValue {
                        value: f.clamp(54.0, 130.0),
                        source: src,
                    });
                }
            }
        }
        "fov_desired" => {
            if let Some(n) = parse_source_i32(raw_val) {
                out.fov_desired = Some(DetectedGraphicsValue {
                    value: n.clamp(75, 90),
                    source: src,
                });
            }
        }
        "tf_use_min_viewmodels" => {
            if let Some(b) = parse_source_bool(raw_val) {
                out.min_viewmodels = Some(DetectedGraphicsValue { value: b, source: src });
            }
        }
        "cl_flipviewmodels" => {
            if let Some(b) = parse_source_bool(raw_val) {
                out.flip_viewmodels = Some(DetectedGraphicsValue { value: b, source: src });
            }
        }
        "r_drawviewmodel" => {
            if let Some(b) = parse_source_bool(raw_val) {
                out.r_drawviewmodel = Some(DetectedGraphicsValue { value: b, source: src });
            }
        }
        _ => {}
    }
}

const CLASS_CFG_FILES: [(&str, &str); 9] = [
    ("scout", "scout.cfg"),
    ("soldier", "soldier.cfg"),
    ("pyro", "pyro.cfg"),
    ("demoman", "demoman.cfg"),
    ("heavy", "heavyweapons.cfg"),
    ("engineer", "engineer.cfg"),
    ("medic", "medic.cfg"),
    ("sniper", "sniper.cfg"),
    ("spy", "spy.cfg"),
];

fn scan_class_viewmodel_configs(
    vfs: &Tf2Filesystem,
    tf_dir: &Path,
    base_aliases: &HashMap<String, String>,
    out: &mut DetectedTf2Graphics,
) {
    let has_mastercomfig = vfs.read_custom_file("cfg/comfig/comfig.cfg").is_some()
        || !vfs.list_custom_files("cfg/presets/", ".cfg").is_empty();
    for (class_id, filename) in CLASS_CFG_FILES {
        let mut class_out = DetectedTf2Graphics::default();
        let mut class_aliases = base_aliases.clone();
        // Check custom VPK/dir class configs first, then disk configs.
        // Only check `overrides/` when mastercomfig is actually installed.
        let custom_rels: Vec<String> = if has_mastercomfig {
            vec![format!("cfg/{filename}"), format!("cfg/overrides/{filename}")]
        } else {
            vec![format!("cfg/{filename}")]
        };
        for rel in custom_rels {
            if let Some((bytes, label)) = vfs.read_custom_file(&rel) {
                let src = format!("{label}:{rel}");
                class_out.sources_scanned.push(src.clone());
                let text = String::from_utf8_lossy(&bytes);
                let mut visited = HashSet::new();
                visited.insert(normalize_cfg_name(&rel));
                parse_cfg_text(
                    &text,
                    &src,
                    Some(vfs),
                    tf_dir,
                    &mut class_aliases,
                    &mut visited,
                    0,
                    &mut class_out,
                );
            }
        }
        read_cfg_file(
            &tf_dir.join("cfg").join(filename),
            &format!("tf/cfg/{filename}"),
            Some(vfs),
            tf_dir,
            &mut class_aliases,
            &mut class_out,
        );
        if has_mastercomfig {
            read_cfg_file(
                &tf_dir.join("cfg").join("overrides").join(filename),
                &format!("tf/cfg/overrides/{filename}"),
                Some(vfs),
                tf_dir,
                &mut class_aliases,
                &mut class_out,
            );
        }
        for src in class_out.sources_scanned {
            if !out.sources_scanned.contains(&src) {
                out.sources_scanned.push(src);
            }
        }
        let settings = DetectedViewmodelSettings {
            viewmodel_fov: class_out.viewmodel_fov,
            fov_desired: class_out.fov_desired,
            min_viewmodels: class_out.min_viewmodels,
            flip_viewmodels: class_out.flip_viewmodels,
            r_drawviewmodel: class_out.r_drawviewmodel,
        };
        if !settings.is_empty() {
            out.viewmodel_by_class.insert(class_id.to_string(), settings);
        }
    }
}

fn read_text_lossy(path: &Path) -> Option<String> {
    fs::read(path)
        .ok()
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

fn parse_source_f32(raw: &str) -> Option<f32> {
    let trimmed = raw.trim();
    trimmed.parse::<f32>().ok().filter(|f| f.is_finite())
}

fn parse_source_bool(raw: &str) -> Option<bool> {
    let trimmed = raw.trim();
    if let Ok(n) = trimmed.parse::<f32>() {
        if n.is_finite() {
            return Some(n != 0.0);
        }
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" => Some(true),
        "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn parse_source_i32(raw: &str) -> Option<i32> {
    let trimmed = raw.trim();
    if let Ok(n) = trimmed.parse::<i32>() {
        return Some(n);
    }
    trimmed.parse::<f32>().ok().and_then(|f| {
        if f.is_finite() {
            Some(f.round() as i32)
        } else {
            None
        }
    })
}

fn strip_line_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut in_quotes = false;
    let mut escaped = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if escaped {
            escaped = false;
            i += 1;
            continue;
        }
        if in_quotes && b == b'\\' {
            escaped = true;
            i += 1;
            continue;
        }
        if b == b'"' {
            in_quotes = !in_quotes;
        } else if !in_quotes && b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            return &line[..i];
        }
        i += 1;
    }
    line
}

fn split_semicolon_statements(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let mut in_quotes = false;
    let mut escaped = false;
    let mut start = 0;
    for i in 0..bytes.len() {
        let b = bytes[i];
        if escaped {
            escaped = false;
            continue;
        }
        if in_quotes && b == b'\\' {
            escaped = true;
            continue;
        }
        if b == b'"' {
            in_quotes = !in_quotes;
        } else if !in_quotes && b == b';' {
            out.push(&line[start..i]);
            start = i + 1;
        }
    }
    if start < line.len() {
        out.push(&line[start..]);
    }
    out
}

fn tokenize_source_line(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        if chars[i] == '"' {
            i += 1;
            let mut buf = String::new();
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    let next = chars[i + 1];
                    if next == '"' || next == '\\' {
                        buf.push(next);
                        i += 2;
                        continue;
                    }
                }
                buf.push(chars[i]);
                i += 1;
            }
            if i < chars.len() {
                i += 1;
            }
            tokens.push(buf);
        } else {
            let mut buf = String::new();
            // Stop unquoted tokens before '"' so mastercomfig lines like `alias phong_off"mat_phong 0"` split cleanly.
            while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '"' {
                buf.push(chars[i]);
                i += 1;
            }
            tokens.push(buf);
        }
    }
    tokens
}

fn normalize_cfg_name(raw: &str) -> String {
    let s = raw.replace('\\', "/").to_ascii_lowercase();
    let s = s.strip_prefix("tf/cfg/").unwrap_or(&s);
    let s = s.strip_prefix("cfg/").unwrap_or(s);
    let s = s.trim_start_matches('/');
    if s.ends_with(".cfg") {
        s.to_string()
    } else {
        format!("{s}.cfg")
    }
}

fn extract_mastercomfig_label(custom_label: &str) -> Option<String> {
    let lower = custom_label.to_ascii_lowercase();
    let base = lower.rsplit('/').next().unwrap_or(&lower);
    let stem = base.strip_suffix(".vpk").unwrap_or(base);
    let rest = stem
        .strip_prefix("mastercomfig-")
        .or_else(|| stem.strip_prefix("mastercomfig_"))
        .unwrap_or(stem);
    let trimmed = rest.strip_suffix("-preset").unwrap_or(rest);
    if trimmed.is_empty() {
        Some("custom".to_string())
    } else {
        Some(trimmed.to_string())
    }
}

/// Locates `<steam_root>/userdata/<account>/config/localconfig.vdf` relative to `tf2_root`
/// (or via Windows registry `SteamPath`) and extracts `-dxlevel <N>` from TF2 (app 440) LaunchOptions.
fn find_steam_launch_dxlevel(tf2_root: &Path) -> Option<(i32, String)> {
    let mut steam_roots: Vec<PathBuf> = Vec::new();
    // Standard layout: <steam_root>/steamapps/common/Team Fortress 2
    if let Some(p) = tf2_root
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
    {
        steam_roots.push(p.to_path_buf());
    }

    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        if let Ok(hkcu) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam") {
            if let Ok(sp) = hkcu.get_value::<String, _>("SteamPath") {
                steam_roots.push(PathBuf::from(sp));
            }
        }
    }

    let mut candidates: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    let mut seen = HashSet::new();
    for root in steam_roots {
        let key = root.to_string_lossy().to_ascii_lowercase().replace('\\', "/");
        if !seen.insert(key) {
            continue;
        }
        let userdata = root.join("userdata");
        let Ok(entries) = fs::read_dir(userdata) else {
            continue;
        };
        for entry in entries.flatten() {
            let vdf = entry.path().join("config").join("localconfig.vdf");
            if vdf.is_file() {
                let mtime = vdf
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::UNIX_EPOCH);
                candidates.push((mtime, vdf));
            }
        }
    }

    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, path) in candidates {
        if let Some(text) = read_text_lossy(&path) {
            if let Some(dx) = parse_dxlevel_from_localconfig_vdf(&text) {
                return Some((dx, "localconfig.vdf".to_string()));
            }
        }
    }
    None
}

fn parse_dxlevel_from_localconfig_vdf(text: &str) -> Option<i32> {
    let mut depth = 0usize;
    let mut apps_depth: Option<usize> = None;
    let mut tf2_depth: Option<usize> = None;
    let mut pending_key: Option<String> = None;

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if line == "{" {
            depth += 1;
            if let Some(k) = pending_key.take() {
                if k == "apps" && apps_depth.is_none() {
                    apps_depth = Some(depth);
                } else if k == "440" && apps_depth.is_some() && tf2_depth.is_none() {
                    tf2_depth = Some(depth);
                }
            }
            continue;
        }
        if line == "}" {
            if Some(depth) == tf2_depth {
                tf2_depth = None;
            }
            if Some(depth) == apps_depth {
                apps_depth = None;
            }
            depth = depth.saturating_sub(1);
            pending_key = None;
            continue;
        }

        let tokens = tokenize_source_line(line);
        if tokens.len() == 1 {
            pending_key = Some(tokens[0].to_ascii_lowercase());
        } else if tokens.len() >= 2 {
            pending_key = None;
            if tf2_depth.is_some() && tokens[0].eq_ignore_ascii_case("LaunchOptions") {
                if let Some(dx) = extract_dxlevel_flag(&tokens[1]) {
                    return Some(dx);
                }
            }
        }
    }
    None
}

fn extract_dxlevel_flag(launch_opts: &str) -> Option<i32> {
    let parts: Vec<&str> = launch_opts.split_whitespace().collect();
    for i in 0..parts.len() {
        if parts[i].eq_ignore_ascii_case("-dxlevel")
            || parts[i].eq_ignore_ascii_case("+mat_dxlevel")
        {
            if let Some(next) = parts.get(i + 1) {
                if let Ok(n) = next.parse::<i32>() {
                    if (70..=120).contains(&n) {
                        return Some(n);
                    }
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::steam::detect_tf2_install;

    #[test]
    fn parses_cfg_comments_semicolons_quotes_and_aliases() {
        let mut out = DetectedTf2Graphics::default();
        let mut aliases = HashMap::new();
        let mut visited = HashSet::new();
        let text = r#"
            // mat_phong 1
            mat_phong "0"; mat_bumpmap 0 // inline comment
            mat_picmip -1
            alias my_spec "mat_specular 0; r_rimlight 0"
            my_spec
            mat_filtertextures "0"
            mat_dxlevel 81
        "#;
        parse_cfg_text(
            text,
            "test.cfg",
            None,
            Path::new("."),
            &mut aliases,
            &mut visited,
            0,
            &mut out,
        );
        assert_eq!(out.mat_phong.as_ref().map(|v| v.value), Some(false));
        assert_eq!(out.mat_bumpmap.as_ref().map(|v| v.value), Some(false));
        assert_eq!(out.mat_picmip.as_ref().map(|v| v.value), Some(-1));
        assert_eq!(out.mat_specular.as_ref().map(|v| v.value), Some(false));
        assert_eq!(out.r_rimlight.as_ref().map(|v| v.value), Some(false));
        assert_eq!(out.mat_filtertextures.as_ref().map(|v| v.value), Some(false));
        assert_eq!(out.mat_dxlevel.as_ref().map(|v| v.value), Some(81));
    }

    #[test]
    fn parses_mastercomfig_adjacent_quote_aliases_and_ignores_addons() {
        let mut out = DetectedTf2Graphics::default();
        let mut aliases = HashMap::new();
        let mut visited = HashSet::new();
        let comfig = r#"
            alias phong_off"mat_phong 0;r_rimlight 0;alias phong_level echo phong=off"
            alias shading_medium"mat_bumpmap 0;mat_specular 0;mat_reducefillrate 1"
            alias texture_quality_high"mat_picmip 0;alias texture_quality_level echo texture_quality=high"
            alias texture_filter_aniso4x"mat_filtertextures 1;mat_forceaniso 4"
        "#;
        parse_cfg_text(
            comfig,
            "comfig.cfg",
            None,
            Path::new("."),
            &mut aliases,
            &mut visited,
            0,
            &mut out,
        );
        expand_alias_body(
            aliases.get("phong_off").unwrap(),
            "modules.cfg",
            &aliases,
            &mut out,
        );
        expand_alias_body(
            aliases.get("shading_medium").unwrap(),
            "modules.cfg",
            &aliases,
            &mut out,
        );
        expand_alias_body(
            aliases.get("texture_quality_high").unwrap(),
            "modules.cfg",
            &aliases,
            &mut out,
        );
        expand_alias_body(
            aliases.get("texture_filter_aniso4x").unwrap(),
            "modules.cfg",
            &aliases,
            &mut out,
        );
        assert_eq!(out.mat_phong.as_ref().map(|v| v.value), Some(false));
        assert_eq!(out.r_rimlight.as_ref().map(|v| v.value), Some(false));
        assert_eq!(out.mat_bumpmap.as_ref().map(|v| v.value), Some(false));
        assert_eq!(out.mat_specular.as_ref().map(|v| v.value), Some(false));
        assert_eq!(out.mat_picmip.as_ref().map(|v| v.value), Some(0));
        assert_eq!(out.mat_filtertextures.as_ref().map(|v| v.value), Some(true));
        assert_eq!(out.mat_forceaniso.as_ref().map(|v| v.value), Some(4));
        assert_eq!(
            extract_mastercomfig_label("custom/mastercomfig-low-preset.vpk"),
            Some("low".to_string())
        );

        // Escaped quotes inside localconfig.vdf LaunchOptions must not truncate subsequent flags
        let vdf_escaped = r#"
        "UserLocalConfigStore"
        {
            "Software"
            {
                "Valve"
                {
                    "Steam"
                    {
                        "apps"
                        {
                            "440"
                            {
                                "LaunchOptions" "+rcon_password \"tf2renderer\" -dxlevel 81"
                            }
                        }
                    }
                }
            }
        }
        "#;
        assert_eq!(parse_dxlevel_from_localconfig_vdf(vdf_escaped), Some(81));
        assert_eq!(extract_dxlevel_flag("+mat_dxlevel 95 -novid"), Some(95));

        // mastercomfig preset file parsing (module=level syntax)
        let mut preset_out = DetectedTf2Graphics::default();
        let mut visited2 = HashSet::new();
        let res = parse_mastercomfig_file(
            "preset=medium\nphong=off\nshading=medium\n",
            "presets/medium.cfg",
            None,
            Path::new("."),
            &mut aliases,
            &mut visited2,
            &mut preset_out,
        );
        assert_eq!(res.preset.as_deref(), Some("medium"));
        assert!(!res.unresolved_relevant);
        assert_eq!(preset_out.mat_phong.as_ref().map(|v| v.value), Some(false));
        assert_eq!(preset_out.mat_bumpmap.as_ref().map(|v| v.value), Some(false));
    }

    #[test]
    fn parses_video_txt_and_localconfig_vdf() {
        let mut out = DetectedTf2Graphics::default();
        parse_video_txt(
            r#"
            "VideoConfig"
            {
                "setting.mat_picmip" "2"
                "setting.mat_specular" "0"
                "setting.mat_forceaniso" "4"
                "setting.dxlevel" "95"
            }
            "#,
            "tf/cfg/video.txt",
            &mut out,
        );
        assert_eq!(out.mat_picmip.as_ref().map(|v| v.value), Some(2));
        assert_eq!(out.mat_specular.as_ref().map(|v| v.value), Some(false));
        assert_eq!(out.mat_forceaniso.as_ref().map(|v| v.value), Some(4));
        assert_eq!(out.mat_dxlevel.as_ref().map(|v| v.value), Some(95));

        let vdf = r#"
        "UserLocalConfigStore"
        {
            "Software"
            {
                "Valve"
                {
                    "Steam"
                    {
                        "apps"
                        {
                            "730"
                            {
                                "LaunchOptions" "-dxlevel 80"
                            }
                            "440"
                            {
                                "LaunchOptions" "-novid -dxlevel 81 -console"
                            }
                        }
                    }
                }
            }
        }
        "#;
        assert_eq!(parse_dxlevel_from_localconfig_vdf(vdf), Some(81));
    }

    #[test]
    fn detects_local_tf2_graphics_without_panic() {
        let Some(info) = detect_tf2_install() else {
            return;
        };
        let vfs = Tf2Filesystem::mount(Path::new(&info.tf2_root), true).expect("mount");
        let g = detect_tf2_graphics(&vfs, Path::new(&info.tf2_root));
        println!("Detected TF2 graphics: {g:#?}");
    }

    #[test]
    fn parses_viewmodel_cvars_global_and_per_class_ignoring_binds() {
        let mut out = DetectedTf2Graphics::default();
        let mut aliases = HashMap::new();
        let mut visited = HashSet::new();
        let cfg = r#"
            // comment
            viewmodel_fov 90
            fov_desired 85
            tf_use_min_viewmodels 1
            cl_flipviewmodels 1
            bind "1" "slot1; r_drawviewmodel 0"
            alias hide_vm "r_drawviewmodel 0"
        "#;
        parse_cfg_text(
            cfg,
            "tf/cfg/autoexec.cfg",
            None,
            Path::new("."),
            &mut aliases,
            &mut visited,
            0,
            &mut out,
        );
        assert_eq!(out.viewmodel_fov.as_ref().map(|v| v.value), Some(90.0));
        assert_eq!(out.fov_desired.as_ref().map(|v| v.value), Some(85));
        assert_eq!(out.min_viewmodels.as_ref().map(|v| v.value), Some(true));
        assert_eq!(out.flip_viewmodels.as_ref().map(|v| v.value), Some(true));
        assert!(out.r_drawviewmodel.is_none());

        let mut class_out = DetectedTf2Graphics::default();
        let mut class_visited = HashSet::new();
        parse_cfg_text(
            "viewmodel_fov 100\nr_drawviewmodel 0\n",
            "tf/cfg/scout.cfg",
            None,
            Path::new("."),
            &mut aliases,
            &mut class_visited,
            0,
            &mut class_out,
        );
        assert_eq!(class_out.viewmodel_fov.as_ref().map(|v| v.value), Some(100.0));
        assert_eq!(class_out.r_drawviewmodel.as_ref().map(|v| v.value), Some(false));
        assert_eq!(out.viewmodel_fov.as_ref().map(|v| v.value), Some(90.0));

        // Invalid <= 0 FOV is ignored; valid out-of-range clamps to 54..=130
        let mut clamped = DetectedTf2Graphics::default();
        let mut c_aliases = HashMap::new();
        let mut c_visited = HashSet::new();
        parse_cfg_text(
            "viewmodel_fov 0\nviewmodel_fov -10\n",
            "tf/cfg/bad.cfg",
            None,
            Path::new("."),
            &mut c_aliases,
            &mut c_visited,
            0,
            &mut clamped,
        );
        assert!(clamped.viewmodel_fov.is_none());

        parse_cfg_text(
            "viewmodel_fov 150\n",
            "tf/cfg/high.cfg",
            None,
            Path::new("."),
            &mut c_aliases,
            &mut c_visited,
            0,
            &mut clamped,
        );
        assert_eq!(clamped.viewmodel_fov.as_ref().map(|v| v.value), Some(130.0));

        // Escaped quotes must not break comment/semicolon splitting
        assert_eq!(
            strip_line_comment(r#"echo "a \" // b" // real comment"#).trim(),
            r#"echo "a \" // b""#
        );
        assert_eq!(normalize_cfg_name("overrides/scout"), "overrides/scout.cfg");
        assert_eq!(normalize_cfg_name("tf/cfg/overrides/scout.cfg"), "overrides/scout.cfg");
    }

    #[test]
    fn reads_non_utf8_config_lossy() {
        let dir = std::env::temp_dir().join(format!(
            "tf2vm_cp1251_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("autoexec.cfg");
        // CP1251 comment bytes followed by ASCII CVar
        let mut raw = b"// \xCF\xF0\xE8\xE2\xE5\xF2\r\nviewmodel_fov 95\r\n".to_vec();
        raw.push(b'\n');
        fs::write(&file, raw).unwrap();

        let text = read_text_lossy(&file).expect("must read non-utf8 lossy");
        let mut out = DetectedTf2Graphics::default();
        let mut aliases = HashMap::new();
        let mut visited = HashSet::new();
        parse_cfg_text(
            &text,
            "tf/cfg/autoexec.cfg",
            None,
            &dir,
            &mut aliases,
            &mut visited,
            0,
            &mut out,
        );
        assert_eq!(out.viewmodel_fov.as_ref().map(|v| v.value), Some(95.0));
        let _ = fs::remove_dir_all(&dir);
    }
}
