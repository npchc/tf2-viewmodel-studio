use crate::compiler::qc_patcher::{
    fix_custom_qc_and_smd, fix_custom_qc_with_target, is_standalone_vmodel_modified,
    patch_class_qc_and_smds, patch_standalone_vmodel_qc_and_smds, patch_sub_mdl_qc_and_smds,
    patch_valve_rc, read_text_lossy, write_text_crlf,
};
use crate::compiler::tools::{
    ensure_ascii_work_dir, is_ascii_path, resolve_ascii_work_dir_readonly, resolve_tools,
    run_process_streaming, CrowbarSettingsGuard,
};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_DIR_SEQ: AtomicU64 = AtomicU64::new(0);
use crate::compiler::{
    BuildLogEvent, BuildManifest, BuildProgressEvent, BuildRequest, BuildResult,
    BuildRuntimeState, ClassBuildSource, ClassSourceKind, ManifestBuildOptions, SkippedPackInfo,
    STUDIO_MANIFEST_PATH, STUDIO_MANIFEST_SCHEMA_VERSION, STUDIO_VPK_MARKER,
};
use crate::horsie::catalog::build_horsie_catalog;
use crate::horsie::compiler_rules::class_rules;
use crate::horsie::settings::is_group_modified;
use crate::source::mdl::MdlFile;
use crate::steam::{is_file_locked, is_vpk_data_chunk, Tf2InstallInfo};
use crate::vpk_fs::{
    is_casual_preloader_name, is_fixed_viewmodels_name, read_from_vpk_or_dir, Tf2Filesystem,
    VpkArchive,
};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn create_in(parent: &Path, prefix: &str) -> Result<Self, String> {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating temp parent {}: {e}", parent.display()))?;
        for _ in 0..16 {
            let seq = TEMP_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let path = parent.join(format!("{prefix}_{}_{nanos}_{seq}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self { path }),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => {
                    return Err(format!("Failed creating temp dir {}: {e}", path.display()));
                }
            }
        }
        Err(format!(
            "Failed creating unique temp dir under {}",
            parent.display()
        ))
    }
}

struct TempFileGuard {
    path: PathBuf,
    armed: bool,
}

impl TempFileGuard {
    fn new(path: PathBuf) -> Self {
        Self { path, armed: true }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

struct Fnv1a64(u64);

impl Fnv1a64 {
    const fn new() -> Self {
        Self(0xcbf29ce484222325)
    }

    fn update(&mut self, data: &[u8]) {
        for &b in data {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x100000001b3);
        }
    }

    fn finish_hex(self) -> String {
        format!("{:016x}", self.0)
    }
}

fn fnv1a_64_hex(data: &[u8]) -> String {
    let mut hasher = Fnv1a64::new();
    hasher.update(data);
    hasher.finish_hex()
}

fn hash_standalone_vmodel_key(
    rel_norm: &str,
    mdl_bytes: &[u8],
    companions: &[(&str, Vec<u8>)],
) -> String {
    let mut hasher = Fnv1a64::new();
    hasher.update(rel_norm.to_ascii_lowercase().as_bytes());
    hasher.update(b"\0");
    hasher.update(&(mdl_bytes.len() as u64).to_le_bytes());
    hasher.update(mdl_bytes);
    for (ext, bytes) in companions {
        hasher.update(ext.as_bytes());
        hasher.update(b"\0");
        hasher.update(&(bytes.len() as u64).to_le_bytes());
        hasher.update(bytes);
    }
    hasher.finish_hex()
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("mkdir {} failed: {e}", dst.display()))?;
    let entries = fs::read_dir(src).map_err(|e| format!("readdir {} failed: {e}", src.display()))?;
    for entry in entries.flatten() {
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else {
            fs::copy(&from, &to)
                .map_err(|e| format!("copy {} -> {} failed: {e}", from.display(), to.display()))?;
        }
    }
    Ok(())
}

fn dir_size_bytes(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            total += dir_size_bytes(&p);
        } else if let Ok(meta) = p.metadata() {
            total += meta.len();
        }
    }
    total
}

fn remove_dir_counting_bytes(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut freed = 0u64;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            freed += remove_dir_counting_bytes(&p);
            let _ = fs::remove_dir(&p);
        } else {
            let len = p.metadata().map(|m| m.len()).unwrap_or(0);
            if fs::remove_file(&p).is_ok() {
                freed += len;
            }
        }
    }
    freed
}

fn preferred_decompile_cache_root() -> PathBuf {
    #[cfg(windows)]
    {
        std::env::var("LOCALAPPDATA")
            .map(|p| PathBuf::from(p).join("tf2-viewmodel-studio").join("decompile_cache_v1"))
            .unwrap_or_else(|_| {
                std::env::temp_dir()
                    .join("tf2-viewmodel-studio")
                    .join("decompile_cache_v1")
            })
    }
    #[cfg(not(windows))]
    {
        std::env::temp_dir()
            .join("tf2-viewmodel-studio")
            .join("decompile_cache_v1")
    }
}

pub fn decompile_cache_size_bytes() -> u64 {
    let root = resolve_ascii_work_dir_readonly(
        &preferred_decompile_cache_root(),
        "decompile_cache_v1",
    );
    if !root.is_dir() {
        return 0;
    }
    dir_size_bytes(&root)
}

pub fn clear_decompile_cache() -> Result<u64, String> {
    let root = resolve_ascii_work_dir_readonly(
        &preferred_decompile_cache_root(),
        "decompile_cache_v1",
    );
    if !root.is_dir() {
        return Ok(0);
    }
    Ok(remove_dir_counting_bytes(&root))
}

fn is_cache_entry_valid(cache_dir: &Path, mdl_stem: &str) -> bool {
    let marker = cache_dir.join(".ok");
    if !marker.is_file() {
        return false;
    }
    let qc = cache_dir.join(format!("{mdl_stem}.qc"));
    let Ok(qc_meta) = fs::metadata(&qc) else {
        return false;
    };
    if !qc_meta.is_file() || qc_meta.len() == 0 {
        return false;
    }
    let anims_dir = cache_dir.join(format!("{mdl_stem}_anims"));
    let Ok(entries) = fs::read_dir(&anims_dir) else {
        return false;
    };
    entries.flatten().any(|e| {
        e.path()
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| x.eq_ignore_ascii_case("smd"))
    })
}

struct DecompileInputs<'a> {
    crowbar_path: &'a Path,
    raw_dir: &'a Path,
    work_dir: &'a Path,
    cache_dir: &'a Path,
    mdl_stem: &'a str,
    mdl_bytes: &'a [u8],
    companions: &'a [(&'a str, Vec<u8>)],
    source_label: &'a str,
}

fn decompile_mdl_with_companions_to_work<L>(
    inputs: &DecompileInputs<'_>,
    build_state: &BuildRuntimeState,
    emit_log: &mut L,
) -> Result<(), String>
where
    L: FnMut(BuildLogEvent),
{
    let _ = fs::remove_dir_all(inputs.raw_dir);
    let _ = fs::remove_dir_all(inputs.work_dir);
    fs::create_dir_all(inputs.raw_dir).map_err(|e| format!("Failed creating raw dir: {e}"))?;
    let raw_mdl = inputs.raw_dir.join(format!("{}.mdl", inputs.mdl_stem));
    fs::write(&raw_mdl, inputs.mdl_bytes)
        .map_err(|e| format!("Failed writing {}: {e}", raw_mdl.display()))?;
    for (ext, bytes) in inputs.companions {
        let comp_path = inputs.raw_dir.join(format!("{}{ext}", inputs.mdl_stem));
        fs::write(&comp_path, bytes)
            .map_err(|e| format!("Failed writing {}: {e}", comp_path.display()))?;
    }

    emit_log(BuildLogEvent {
        level: "info".into(),
        source: "decompile".into(),
        line: format!("Decompiling {} from {}", inputs.mdl_stem, inputs.source_label),
    });

    fs::create_dir_all(inputs.work_dir).map_err(|e| format!("Failed creating work dir: {e}"))?;
    let _settings_guard = CrowbarSettingsGuard::acquire();
    let args = vec![
        raw_mdl.to_string_lossy().into_owned(),
        inputs.work_dir.to_string_lossy().into_owned(),
    ];
    let output = run_process_streaming(
        inputs.crowbar_path,
        &args,
        Some(inputs.raw_dir),
        Some(build_state),
        |line, is_err| {
            emit_log(BuildLogEvent {
                level: if is_err { "warn".into() } else { "info".into() },
                source: "crowbar".into(),
                line: line.to_string(),
            });
        },
    )?;

    let qc_file = inputs.work_dir.join(format!("{}.qc", inputs.mdl_stem));
    if !qc_file.is_file() {
        return Err(format!(
            "Crowbar failed to produce {}.qc (exit {:?})",
            inputs.mdl_stem, output.status_code
        ));
    }

    // Persist clean decompiled output to cache only when complete
    let _ = fs::remove_dir_all(inputs.cache_dir);
    if copy_dir_recursive(inputs.work_dir, inputs.cache_dir).is_ok() {
        let _ = fs::write(inputs.cache_dir.join(".ok"), b"ok");
    }
    Ok(())
}

fn restore_or_decompile_to_work<L>(
    inputs: &DecompileInputs<'_>,
    force_redecompile: bool,
    log_label: &str,
    log_cache_hit: bool,
    build_state: &BuildRuntimeState,
    emit_log: &mut L,
) -> Result<bool, String>
where
    L: FnMut(BuildLogEvent),
{
    let cache_marker = inputs.cache_dir.join(".ok");
    if !force_redecompile && is_cache_entry_valid(inputs.cache_dir, inputs.mdl_stem) {
        if log_cache_hit {
            emit_log(BuildLogEvent {
                level: "info".into(),
                source: "cache".into(),
                line: format!("Cache hit for {log_label} ({})", inputs.source_label),
            });
        }
        if copy_dir_recursive(inputs.cache_dir, inputs.work_dir).is_ok() {
            return Ok(true);
        }
        emit_log(BuildLogEvent {
            level: "warn".into(),
            source: "cache".into(),
            line: format!(
                "Failed copying cache for {log_label}; falling back to clean decompile."
            ),
        });
        let _ = fs::remove_dir_all(inputs.cache_dir);
        let _ = fs::remove_dir_all(inputs.work_dir);
    } else if !force_redecompile && cache_marker.exists() {
        emit_log(BuildLogEvent {
            level: "warn".into(),
            source: "cache".into(),
            line: format!(
                "Detected incomplete/corrupted cache for {log_label}; re-decompiling cleanly."
            ),
        });
        let _ = fs::remove_dir_all(inputs.cache_dir);
    }

    decompile_mdl_with_companions_to_work(inputs, build_state, emit_log)?;
    Ok(false)
}

fn compile_qc_with_studiomdl<L>(
    tools: &crate::compiler::tools::ResolvedTools,
    game_stage: &Path,
    qc_path: &Path,
    compiled_mdl: &Path,
    build_state: &BuildRuntimeState,
    emit_log: &mut L,
) -> Result<(bool, Option<i32>), String>
where
    L: FnMut(BuildLogEvent),
{
    let args = vec![
        "-quiet".into(),
        "-fastbuild".into(),
        "-nop4".into(),
        "-game".into(),
        game_stage.to_string_lossy().into_owned(),
        qc_path.to_string_lossy().into_owned(),
    ];
    let out = run_process_streaming(
        &tools.studiomdl_path,
        &args,
        tools.studiomdl_path.parent(),
        Some(build_state),
        |line, is_err| {
            let lower = line.to_ascii_lowercase();
            let level = if lower.contains("error") || lower.contains("aborted") {
                "error"
            } else if is_err || lower.contains("warning") {
                "warn"
            } else {
                "info"
            };
            emit_log(BuildLogEvent {
                level: level.into(),
                source: "studiomdl".into(),
                line: line.to_string(),
            });
        },
    )?;

    let has_error_line = out.lines.iter().any(|(l, _)| {
        let lower = l.trim_start().to_ascii_lowercase();
        lower.starts_with("error:")
            || lower.starts_with("fatal error:")
            || lower.starts_with("aborted processing")
    });
    let ok = out.status_code == Some(0) && !has_error_line && compiled_mdl.is_file();
    Ok((ok, out.status_code))
}

fn studiomdl_failure_err(
    tools: &crate::compiler::tools::ResolvedTools,
    label: &str,
    status_code: Option<i32>,
) -> String {
    let arch_hint = if tools.studiomdl_arch == "x64" {
        " Try enabling \"Use 32-bit (x86) compiler tools\" in Build VPK -> Advanced."
    } else {
        ""
    };
    format!(
        "studiomdl ({}) failed for {label} (exit {:?}). Check build log for details.{arch_hint}",
        tools.studiomdl_arch, status_code
    )
}

fn copy_compiled_model_outputs(
    stage_dir: &Path,
    dst_dir: &Path,
    mdl_stem: &str,
    label: &str,
) -> Result<(), String> {
    fs::create_dir_all(dst_dir)
        .map_err(|e| format!("Failed creating output dir {}: {e}", dst_dir.display()))?;
    let dot_prefix = format!("{}.", mdl_stem.to_ascii_lowercase());
    if let Ok(entries) = fs::read_dir(stage_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                let fname = entry.file_name();
                if fname.to_string_lossy().to_ascii_lowercase().starts_with(&dot_prefix) {
                    fs::copy(&p, dst_dir.join(&fname)).map_err(|e| {
                        format!("Failed copying {label} output {}: {e}", p.display())
                    })?;
                }
            }
        }
    }
    Ok(())
}

struct StandaloneVmodelJob<'a> {
    class_id: &'a str,
    group_tag: &'a str,
    rel_mdl: &'a str,
    settings: &'a crate::horsie::settings::GroupSettings,
}

fn collect_standalone_vmodel_jobs<'a>(
    request: &'a BuildRequest,
    catalog: &'a [crate::horsie::catalog::ClassCatalog],
) -> Vec<StandaloneVmodelJob<'a>> {
    let mut jobs = Vec::new();
    let mut seen_rel = HashSet::new();
    for class_id in &request.classes {
        let Some(cls_def) = catalog.iter().find(|c| c.id == *class_id) else {
            continue;
        };
        let Some(cls_settings) = request.settings_by_class.get(class_id) else {
            continue;
        };
        for grp in &cls_def.groups {
            if grp.standalone_v_models.is_empty() {
                continue;
            }
            let Some(gs) = cls_settings.get(&grp.tag) else {
                continue;
            };
            if !is_standalone_vmodel_modified(gs) {
                continue;
            }
            for rel_mdl in &grp.standalone_v_models {
                let norm = rel_mdl.replace('\\', "/").to_ascii_lowercase();
                if seen_rel.insert(norm) {
                    jobs.push(StandaloneVmodelJob {
                        class_id: class_id.as_str(),
                        group_tag: grp.tag.as_str(),
                        rel_mdl: rel_mdl.as_str(),
                        settings: gs,
                    });
                }
            }
        }
    }
    jobs
}

#[allow(clippy::too_many_arguments)]
fn compile_standalone_vmodel_job<P, L>(
    job_idx: usize,
    job: &StandaloneVmodelJob<'_>,
    stock_vfs: &Tf2Filesystem,
    tools: &crate::compiler::tools::ResolvedTools,
    temp_root: &Path,
    cache_root: &Path,
    game_stage: &Path,
    vpk_root: &Path,
    force_redecompile: bool,
    step: &mut u32,
    total_steps: u32,
    build_state: &BuildRuntimeState,
    warnings: &mut Vec<String>,
    emit_progress: &mut P,
    emit_log: &mut L,
) -> Result<(), String>
where
    P: FnMut(BuildProgressEvent),
    L: FnMut(BuildLogEvent),
{
    let rel_norm = job.rel_mdl.replace('\\', "/");
    let rel_stem = rel_norm.strip_suffix(".mdl").unwrap_or(&rel_norm);
    let (rel_parent, mdl_stem) = match rel_stem.rsplit_once('/') {
        Some((p, s)) => (p, s),
        None => ("", rel_stem),
    };

    *step += 1;
    emit_progress(BuildProgressEvent {
        stage: "extract".into(),
        step_index: *step,
        total_steps,
        class_id: Some(job.class_id.to_string()),
        message: format!("Extracting {mdl_stem}.mdl ({})", job.group_tag),
        percent: (*step as f32 / total_steps as f32) * 100.0,
    });

    let (mdl_bytes, source_label) = stock_vfs
        .read_stock_file(&rel_norm)
        .map_err(|e| format!("Failed reading stock {rel_norm}: {e}"))?;
    let mut companions: Vec<(&'static str, Vec<u8>)> = Vec::new();
    for ext in [".vvd", ".dx90.vtx", ".dx80.vtx", ".sw.vtx", ".phy", ".ani"] {
        let comp_rel = format!("{rel_stem}{ext}");
        if let Ok((bytes, _)) = stock_vfs.read_stock_file(&comp_rel) {
            companions.push((ext, bytes));
        }
    }

    let cache_key = format!(
        "{mdl_stem}_{}",
        hash_standalone_vmodel_key(&rel_norm, &mdl_bytes, &companions)
    );
    let cache_dir = cache_root.join(&cache_key);
    let work_dir = temp_root.join(format!("work_vm_{job_idx}_{mdl_stem}"));
    let raw_dir = temp_root.join(format!("raw_vm_{job_idx}_{mdl_stem}"));
    let decomp_inputs = DecompileInputs {
        crowbar_path: &tools.crowbar_path,
        raw_dir: &raw_dir,
        work_dir: &work_dir,
        cache_dir: &cache_dir,
        mdl_stem,
        mdl_bytes: &mdl_bytes,
        companions: &companions,
        source_label: &source_label,
    };

    let mut used_cache = restore_or_decompile_to_work(
        &decomp_inputs,
        force_redecompile,
        &rel_norm,
        true,
        build_state,
        emit_log,
    )?;

    let stage_dir = if rel_parent.is_empty() {
        game_stage.to_path_buf()
    } else {
        game_stage.join(rel_parent)
    };
    fs::create_dir_all(&stage_dir)
        .map_err(|e| format!("Failed creating staging dir {}: {e}", stage_dir.display()))?;
    let dst_dir = if rel_parent.is_empty() {
        vpk_root.to_path_buf()
    } else {
        vpk_root.join(rel_parent)
    };

    let warn_len_before_attempt = warnings.len();
    let mut attempt = 0u8;
    loop {
        attempt += 1;
        let qc_path = work_dir.join(format!("{mdl_stem}.qc"));
        if attempt == 1 {
            *step += 1;
        }
        emit_progress(BuildProgressEvent {
            stage: "patch".into(),
            step_index: *step,
            total_steps,
            class_id: Some(job.class_id.to_string()),
            message: format!("Patching {mdl_stem}.qc ({})", job.group_tag),
            percent: (*step as f32 / total_steps as f32) * 100.0,
        });
        let append_count = patch_standalone_vmodel_qc_and_smds(
            job.class_id,
            job.group_tag,
            mdl_stem,
            job.settings,
            &work_dir,
            warnings,
        )?;
        emit_log(BuildLogEvent {
            level: "info".into(),
            source: "patch".into(),
            line: format!(
                "Patched {rel_norm} ({}, {append_count} $append directive(s))",
                job.group_tag
            ),
        });

        if attempt == 1 {
            *step += 1;
        }
        emit_progress(BuildProgressEvent {
            stage: "compile".into(),
            step_index: *step,
            total_steps,
            class_id: Some(job.class_id.to_string()),
            message: format!("Compiling {mdl_stem}.mdl ({})", job.group_tag),
            percent: (*step as f32 / total_steps as f32) * 100.0,
        });

        let compiled_mdl = stage_dir.join(format!("{mdl_stem}.mdl"));
        let (ok, status_code) = compile_qc_with_studiomdl(
            tools,
            game_stage,
            &qc_path,
            &compiled_mdl,
            build_state,
            emit_log,
        )?;
        if !ok {
            if used_cache && attempt == 1 && !build_state.is_cancelled() {
                warnings.truncate(warn_len_before_attempt);
                emit_progress(BuildProgressEvent {
                    stage: "extract".into(),
                    step_index: *step,
                    total_steps,
                    class_id: Some(job.class_id.to_string()),
                    message: format!("Re-decompiling {mdl_stem}.mdl (cache retry)"),
                    percent: (*step as f32 / total_steps as f32) * 100.0,
                });
                emit_log(BuildLogEvent {
                    level: "warn".into(),
                    source: "cache".into(),
                    line: format!(
                        "Cached decompile for {rel_norm} failed to compile; retrying once with a clean decompile."
                    ),
                });
                let _ = fs::remove_dir_all(&cache_dir);
                used_cache = false;
                decompile_mdl_with_companions_to_work(&decomp_inputs, build_state, emit_log)?;
                continue;
            }
            return Err(studiomdl_failure_err(tools, &rel_norm, status_code));
        }
        break;
    }

    copy_compiled_model_outputs(&stage_dir, &dst_dir, mdl_stem, "compiled")
}

fn default_decompile_cache_root() -> (PathBuf, Option<String>) {
    ensure_ascii_work_dir(&preferred_decompile_cache_root(), "decompile_cache_v1")
}

fn normalize_includemodel_rel(raw: &str) -> String {
    let normalized = raw.replace('\\', "/");
    let trimmed = normalized.trim().trim_start_matches('/');
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("models/") {
        trimmed["models/".len()..].to_string()
    } else {
        trimmed.to_string()
    }
}

fn collect_single_level_sub_mdls(
    pack_path: &Path,
    hub_mdl: &MdlFile,
) -> Result<Vec<(String, String, Vec<u8>)>, String> {
    let mut subs = Vec::with_capacity(hub_mdl.include_models.len());
    let mut seen = std::collections::HashSet::new();
    for inc in &hub_mdl.include_models {
        let modelname_rel = normalize_includemodel_rel(inc);
        if modelname_rel.is_empty() {
            continue;
        }
        let lower_key = modelname_rel.to_ascii_lowercase();
        if !seen.insert(lower_key) {
            continue;
        }
        let vfs_path = format!("models/{modelname_rel}");
        let sub_bytes = read_from_vpk_or_dir(pack_path, &vfs_path)
            .map_err(|e| format!("Failed reading $includemodel '{vfs_path}': {e}"))?
            .ok_or_else(|| format!("Missing $includemodel sub-MDL '{vfs_path}'."))?;
        let parsed_sub = MdlFile::parse(sub_bytes.clone())
            .map_err(|e| format!("Invalid $includemodel sub-MDL '{vfs_path}': {e}"))?;
        if !parsed_sub.include_models.is_empty() {
            return Err(format!(
                "Nested $includemodel inside '{vfs_path}' is not supported for VPK compilation."
            ));
        }
        let stem = Path::new(&modelname_rel)
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| format!("Invalid $includemodel filename '{vfs_path}'."))?
            .to_string();
        subs.push((modelname_rel, stem, sub_bytes));
    }
    if subs.is_empty() {
        return Err("Empty $includemodel list.".to_string());
    }
    Ok(subs)
}

fn format_unix_utc_iso8601(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let sod = secs % 86_400;
    let hour = sod / 3_600;
    let minute = (sod % 3_600) / 60;
    let second = sod % 60;

    // Howard Hinnant's civil-from-days conversion (proleptic Gregorian calendar).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn now_utc_iso8601() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_unix_utc_iso8601(secs)
}

fn format_build_readme(manifest: &BuildManifest, preload_staged: bool) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "{STUDIO_VPK_MARKER} v{} (Horsie's Viewmodel Editor compatible).",
        manifest.studio_version
    ));
    lines.push(format!("Built: {}", manifest.built_at_utc));
    lines.push(format!("Output: {}", manifest.output_vpk_name));
    lines.push(String::new());
    lines.push("Sources by class:".to_string());
    for cls in &manifest.classes {
        let mut detail = match cls.source_kind {
            ClassSourceKind::Stock => "stock".to_string(),
            ClassSourceKind::Fixed => format!("{} (Fixed VM)", cls.source_name),
            ClassSourceKind::Custom => cls.source_name.clone(),
            ClassSourceKind::CustomHub => format!(
                "{} (separated hub, {} sub-MDLs)",
                cls.source_name, cls.hub_sub_mdl_count
            ),
        };
        if !cls.standalone_models.is_empty() {
            let short: Vec<String> = cls
                .standalone_models
                .iter()
                .map(|p| {
                    p.rsplit('/')
                        .next()
                        .unwrap_or(p.as_str())
                        .to_string()
                })
                .collect();
            detail.push_str(&format!(" + standalone v_models ({})", short.join(", ")));
        }
        if !cls.skipped_packs.is_empty() {
            let skipped: Vec<String> = cls
                .skipped_packs
                .iter()
                .map(|s| format!("{} - {}", s.name, s.reason))
                .collect();
            detail.push_str(&format!(" [skipped: {}]", skipped.join("; ")));
        }
        lines.push(format!("- {}: {detail}", cls.class_id));
    }
    lines.push(String::new());
    let mut enabled_opts = Vec::new();
    if manifest.options.enable_preload {
        enabled_opts.push("preload");
    }
    if manifest.options.patch_valve_rc {
        enabled_opts.push("valve.rc");
    }
    if manifest.options.disable_tracers {
        enabled_opts.push("no-tracers");
    }
    if manifest.options.hide_errors {
        enabled_opts.push("hide-particle-errors");
    }
    if manifest.options.apply_spy_idle_fixes {
        enabled_opts.push("spy-idle-fixes");
    }
    lines.push(format!(
        "Options: {}",
        if enabled_opts.is_empty() {
            "none".to_string()
        } else {
            enabled_opts.join(", ")
        }
    ));
    lines.push(format!("Manifest: {STUDIO_MANIFEST_PATH}"));
    if preload_staged {
        lines.push(
            "Includes MIT-licensed preload_room.bsp / preloading.cfg by a-horsey.".to_string(),
        );
    }
    format!("{}\r\n", lines.join("\r\n"))
}

fn canonical_path_key(path: &Path) -> String {
    let resolved = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let s = resolved.to_string_lossy().replace('\\', "/");
    let stripped = s.strip_prefix("//?/").unwrap_or(&s);
    if cfg!(windows) {
        stripped.to_ascii_lowercase()
    } else {
        stripped.to_string()
    }
}

fn cleanup_previous_studio_vpks<L>(
    output_dir: &Path,
    final_vpk_path: &Path,
    candidates: &[String],
    warnings: &mut Vec<String>,
    emit_log: &mut L,
) -> Vec<String>
where
    L: FnMut(BuildLogEvent),
{
    let mut removed = Vec::new();
    if candidates.is_empty() {
        return removed;
    }
    let dir_key = canonical_path_key(output_dir);
    let final_key = canonical_path_key(final_vpk_path);
    let mut seen = HashSet::new();

    for raw in candidates {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let p = PathBuf::from(trimmed);
        let key = canonical_path_key(&p);
        if !seen.insert(key.clone()) || key == final_key {
            continue;
        }
        if !p.is_file() {
            continue;
        }
        let Some(file_name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let lower_name = file_name.to_ascii_lowercase();
        if !lower_name.ends_with(".vpk")
            || is_vpk_data_chunk(&lower_name)
            || is_casual_preloader_name(&lower_name)
        {
            continue;
        }
        let Some(parent) = p.parent() else {
            continue;
        };
        if canonical_path_key(parent) != dir_key {
            let msg = format!(
                "Skipped removing previous VPK outside output folder: {}",
                p.display()
            );
            warnings.push(msg.clone());
            emit_log(BuildLogEvent {
                level: "warn".into(),
                source: "cleanup".into(),
                line: msg,
            });
            continue;
        }
        let is_studio = VpkArchive::open(&p, file_name.to_string())
            .map(|arch| arch.is_studio_output())
            .unwrap_or(false);
        if !is_studio {
            let msg = format!(
                "Skipped removing '{}' because it is not a TF2 Viewmodel Studio-only VPK.",
                file_name
            );
            warnings.push(msg.clone());
            emit_log(BuildLogEvent {
                level: "warn".into(),
                source: "cleanup".into(),
                line: msg,
            });
            continue;
        }
        if is_file_locked(&p) {
            let msg = format!(
                "Could not remove previous Studio VPK '{}' (file is locked — is TF2 running?).",
                file_name
            );
            warnings.push(msg.clone());
            emit_log(BuildLogEvent {
                level: "warn".into(),
                source: "cleanup".into(),
                line: msg,
            });
            continue;
        }
        match fs::remove_file(&p) {
            Ok(()) => {
                let norm = p.to_string_lossy().replace('\\', "/");
                emit_log(BuildLogEvent {
                    level: "info".into(),
                    source: "cleanup".into(),
                    line: format!("Removed previous Studio VPK: {file_name}"),
                });
                removed.push(norm);
            }
            Err(e) => {
                let msg = format!("Could not remove previous Studio VPK '{file_name}': {e}");
                warnings.push(msg.clone());
                emit_log(BuildLogEvent {
                    level: "warn".into(),
                    source: "cleanup".into(),
                    line: msg,
                });
            }
        }
    }
    removed
}

fn compile_separated_hub_class<P, L>(
    class_id: &str,
    cr: &crate::horsie::compiler_rules::ClassCompilerRules,
    cls_settings: &std::collections::HashMap<String, crate::horsie::settings::GroupSettings>,
    hub_bytes: &[u8],
    sub_mdls: &[(String, String, Vec<u8>)],
    source_label: &str,
    tools: &crate::compiler::tools::ResolvedTools,
    temp_root: &Path,
    cache_root: &Path,
    game_stage: &Path,
    vpk_root: &Path,
    force_redecompile: bool,
    step: u32,
    total_steps: u32,
    build_state: &BuildRuntimeState,
    warnings: &mut Vec<String>,
    emit_progress: &mut P,
    emit_log: &mut L,
) -> Result<Vec<String>, String>
where
    P: FnMut(BuildProgressEvent),
    L: FnMut(BuildLogEvent),
{
    emit_log(BuildLogEvent {
        level: "info".into(),
        source: "compile".into(),
        line: format!(
            "Rebuilding separated $includemodel hub for {class_id} ({} sub-MDLs from {source_label})",
            sub_mdls.len()
        ),
    });

    // Preserve the original hub MDL verbatim inside the output VPK.
    let hub_dest = vpk_root
        .join("models/weapons/c_models")
        .join(format!("{}.mdl", cr.mdl_stem));
    if let Some(parent) = hub_dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating hub dir: {e}"))?;
    }
    fs::write(&hub_dest, hub_bytes)
        .map_err(|e| format!("Failed writing hub {}: {e}", hub_dest.display()))?;

    let mut total_appends = 0usize;
    let mut emitted_sub_mdls = Vec::with_capacity(sub_mdls.len());
    for (idx, (modelname_rel, sub_stem, sub_bytes)) in sub_mdls.iter().enumerate() {
        if build_state.is_cancelled() {
            return Err("Build cancelled by user.".to_string());
        }
        emit_progress(BuildProgressEvent {
            stage: "compile".into(),
            step_index: step,
            total_steps,
            class_id: Some(class_id.to_string()),
            message: format!(
                "Rebuilding {sub_stem}.mdl ({}/{})",
                idx + 1,
                sub_mdls.len()
            ),
            percent: (step as f32 / total_steps as f32) * 100.0,
        });

        let cache_key = format!("{sub_stem}_{}", fnv1a_64_hex(sub_bytes));
        let cache_dir = cache_root.join(&cache_key);
        let work_dir = temp_root.join(format!("work_{class_id}_sub_{idx:02}_{sub_stem}"));
        let raw_dir = temp_root.join(format!("raw_{class_id}_sub_{idx:02}_{sub_stem}"));
        let decomp_inputs = DecompileInputs {
            crowbar_path: &tools.crowbar_path,
            raw_dir: &raw_dir,
            work_dir: &work_dir,
            cache_dir: &cache_dir,
            mdl_stem: sub_stem,
            mdl_bytes: sub_bytes,
            companions: &[],
            source_label,
        };

        let mut used_cache = restore_or_decompile_to_work(
            &decomp_inputs,
            force_redecompile,
            sub_stem,
            false,
            build_state,
            emit_log,
        )?;

        let warn_len_before = warnings.len();
        let mut attempt = 0u8;
        loop {
            attempt += 1;
            let qc_path = work_dir.join(format!("{sub_stem}.qc"));
            let smd_dir = work_dir.join(format!("{sub_stem}_anims"));

            let raw_qc = read_text_lossy(&qc_path)?;
            let fixed_qc = fix_custom_qc_with_target(
                &raw_qc,
                sub_stem,
                modelname_rel,
                source_label,
                &smd_dir,
                false,
            )?;
            write_text_crlf(&qc_path, &fixed_qc)?;

            total_appends +=
                patch_sub_mdl_qc_and_smds(cr, cls_settings, &work_dir, sub_stem, warnings)?;

            let compiled_mdl = game_stage.join("models").join(modelname_rel);
            let (ok, status_code) = compile_qc_with_studiomdl(
                tools,
                game_stage,
                &qc_path,
                &compiled_mdl,
                build_state,
                emit_log,
            )?;
            if !ok {
                if used_cache && attempt == 1 && !build_state.is_cancelled() {
                    warnings.truncate(warn_len_before);
                    emit_log(BuildLogEvent {
                        level: "warn".into(),
                        source: "cache".into(),
                        line: format!(
                            "Cached decompile for {sub_stem} failed to compile; retrying once with a clean decompile."
                        ),
                    });
                    let _ = fs::remove_dir_all(&cache_dir);
                    used_cache = false;
                    decompile_mdl_with_companions_to_work(&decomp_inputs, build_state, emit_log)?;
                    continue;
                }
                return Err(studiomdl_failure_err(
                    tools,
                    &format!("{class_id} sub-MDL '{sub_stem}'"),
                    status_code,
                ));
            }
            break;
        }

        // Copy all outputs emitted by studiomdl for this sub-MDL into VPK root preserving sub-path.
        let rel_dir = Path::new(modelname_rel)
            .parent()
            .unwrap_or_else(|| Path::new(""));
        let stage_sub_dir = game_stage.join("models").join(rel_dir);
        let dst_sub_dir = vpk_root.join("models").join(rel_dir);
        copy_compiled_model_outputs(&stage_sub_dir, &dst_sub_dir, sub_stem, "sub-MDL")?;
        let norm_sub = format!("models/{}", modelname_rel.replace('\\', "/").trim_start_matches('/'))
            .to_ascii_lowercase();
        emitted_sub_mdls.push(norm_sub);
    }

    emit_log(BuildLogEvent {
        level: "info".into(),
        source: "patch".into(),
        line: format!(
            "Patched {class_id} separated hub: {} sub-MDLs, {total_appends} sequence overrides applied",
            sub_mdls.len()
        ),
    });
    Ok(emitted_sub_mdls)
}

fn create_isolated_game_dir(tf_dir: &Path, stage_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(stage_dir.join("models/weapons/c_models"))
        .map_err(|e| format!("Failed creating staging models dir: {e}"))?;
    let tf_str = tf_dir.to_string_lossy().replace('/', "\\");
    let gameinfo = format!(
        "\"GameInfo\"\r\n\
         {{\r\n\
         \tgame \"TF2 Viewmodel Studio Stage\"\r\n\
         \ttype multiplayer_only\r\n\
         \tFileSystem\r\n\
         \t{{\r\n\
         \t\tSteamAppId 440\r\n\
         \t\tSearchPaths\r\n\
         \t\t{{\r\n\
         \t\t\tgame+mod \"{stage}\"\r\n\
         \t\t\tgame \"{tf}\"\r\n\
         \t\t\tgame_write \"{stage}\"\r\n\
         \t\t}}\r\n\
         \t}}\r\n\
         }}\r\n",
        stage = stage_dir.to_string_lossy().replace('/', "\\"),
        tf = tf_str
    );
    fs::write(stage_dir.join("gameinfo.txt"), gameinfo.as_bytes())
        .map_err(|e| format!("Failed writing staging gameinfo.txt: {e}"))
}

pub fn run_build<P, L>(
    install: &Tf2InstallInfo,
    request: &BuildRequest,
    build_state: &BuildRuntimeState,
    mut emit_progress: P,
    mut emit_log: L,
) -> Result<BuildResult, String>
where
    P: FnMut(BuildProgressEvent),
    L: FnMut(BuildLogEvent),
{
    let started = Instant::now();
    let mut warnings = Vec::new();

    if request.classes.is_empty() {
        return Err("Select at least one class to compile.".to_string());
    }

    let tools = resolve_tools(
        install,
        request.crowbar_path_override.as_deref(),
        request.use_x86_tools,
    )?;

    emit_log(BuildLogEvent {
        level: "info".into(),
        source: "toolchain".into(),
        line: format!(
            "Using studiomdl ({})={}, vpk ({})={}, crowbar={}",
            tools.studiomdl_arch,
            tools.studiomdl_path.display(),
            tools.vpk_tool_arch,
            tools.vpk_tool_path.display(),
            tools.crowbar_path.display()
        ),
    });

    let vpk_filename = crate::compiler::sanitize_vpk_name(&request.output_vpk_name);
    let output_dir = request
        .output_dir
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(&install.tf_dir).join("custom"));
    fs::create_dir_all(&output_dir)
        .map_err(|e| format!("Failed creating output dir {}: {e}", output_dir.display()))?;
    let final_vpk_path = output_dir.join(&vpk_filename);

    if is_file_locked(&final_vpk_path) {
        return Err(format!(
            "Target VPK is locked (is Team Fortress 2 currently running?): {}",
            final_vpk_path.display()
        ));
    }

    let replaced_existing = final_vpk_path.exists();
    let tf2_root = Path::new(&install.tf2_root);
    let tf_dir = Path::new(&install.tf_dir);
    let stock_vfs = Tf2Filesystem::mount(tf2_root, false)
        .map_err(|e| format!("Failed opening stock TF2 VPKs: {e}"))?;

    let (temp_parent, temp_note) = ensure_ascii_work_dir(&std::env::temp_dir(), "tmp");
    if let Some(note) = temp_note {
        emit_log(BuildLogEvent {
            level: "warn".into(),
            source: "paths".into(),
            line: note,
        });
    }
    let (cache_root, cache_note) = default_decompile_cache_root();
    if let Some(note) = cache_note {
        emit_log(BuildLogEvent {
            level: "warn".into(),
            source: "paths".into(),
            line: note,
        });
    }
    if !is_ascii_path(tf_dir) {
        let msg = format!(
            "TF2 path '{}' contains non-ASCII characters; legacy Source tools (studiomdl/vpk) may fail.",
            tf_dir.display()
        );
        warnings.push(msg.clone());
        emit_log(BuildLogEvent {
            level: "warn".into(),
            source: "paths".into(),
            line: msg,
        });
    }

    let temp_root = TempDirGuard::create_in(&temp_parent, "tf2vm_build")?;
    let _ = fs::create_dir_all(&cache_root);

    let game_stage = temp_root.path.join("game_stage");
    create_isolated_game_dir(tf_dir, &game_stage)?;

    let vpk_stem = crate::compiler::strip_vpk_ext(&vpk_filename);
    let vpk_root = temp_root.path.join(vpk_stem);
    fs::create_dir_all(vpk_root.join("models/weapons/c_models"))
        .map_err(|e| format!("Failed creating VPK root: {e}"))?;

    let enabled_custom_packs: Vec<(&str, bool)> = request
        .custom_anim_vpks
        .iter()
        .filter(|p| p.enabled && !p.path.trim().is_empty())
        .map(|p| (p.path.trim(), p.skip_incompatible))
        .collect();

    let catalog = build_horsie_catalog();
    let standalone_jobs = collect_standalone_vmodel_jobs(request, &catalog);
    let mut standalone_by_class: HashMap<String, Vec<String>> = HashMap::new();
    let mut all_standalone_models_set: BTreeSet<String> = BTreeSet::new();
    for job in &standalone_jobs {
        let norm = job.rel_mdl.replace('\\', "/").to_ascii_lowercase();
        all_standalone_models_set.insert(norm.clone());
        standalone_by_class
            .entry(job.class_id.to_string())
            .or_default()
            .push(norm);
    }
    let mut all_hub_sub_mdls_set: BTreeSet<String> = BTreeSet::new();
    let mut class_sources: Vec<ClassBuildSource> = Vec::with_capacity(request.classes.len());

    let total_classes = request.classes.len() as u32;
    let total_steps = total_classes * 3 + (standalone_jobs.len() as u32) * 3 + 3; // extract/decomp, patch, compile + stage + pack + install
    let mut step = 0u32;
    let mut classes_compiled = Vec::new();

    for class_id in &request.classes {
        if build_state.is_cancelled() {
            return Err("Build cancelled by user.".to_string());
        }
        let cr = class_rules(class_id)
            .ok_or_else(|| format!("Unknown TF2 class: {class_id}"))?;
        let rel_mdl = format!("models/weapons/c_models/{}.mdl", cr.mdl_stem);

        // Step A: Resolve MDL bytes (Stock -> Fixed Viewmodels -> Custom Animations)
        step += 1;
        emit_progress(BuildProgressEvent {
            stage: "extract".into(),
            step_index: step,
            total_steps,
            class_id: Some(class_id.clone()),
            message: format!("Extracting {}.mdl", cr.mdl_stem),
            percent: (step as f32 / total_steps as f32) * 100.0,
        });

        let (mut mdl_bytes, mut source_label) = stock_vfs
            .read_stock_file(&rel_mdl)
            .map_err(|e| format!("Failed reading stock {rel_mdl}: {e}"))?;
        let mut is_custom_anim = false;
        let mut needs_custom_qc_fix = false;
        let mut custom_hub_sub_mdls: Vec<(String, String, Vec<u8>)> = Vec::new();
        let mut source_kind = ClassSourceKind::Stock;
        let mut source_name = "stock".to_string();
        let mut source_path: Option<String> = None;
        let mut skipped_packs: Vec<SkippedPackInfo> = Vec::new();

        if let Some(ref fixed_path) = request.fixed_vm_vpk {
            if !fixed_path.trim().is_empty() {
                let fp = Path::new(fixed_path.trim());
                if let Some(bytes) = read_from_vpk_or_dir(fp, &rel_mdl)
                    .map_err(|e| format!("Fixed Viewmodels VPK error ({}): {e}", fp.display()))?
                {
                    let pack_name = fp
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    mdl_bytes = bytes;
                    source_label = format!("fixed:{pack_name}");
                    source_kind = ClassSourceKind::Fixed;
                    source_name = pack_name;
                    source_path = Some(fp.to_string_lossy().replace('\\', "/"));
                    // Always run custom QC safety checks ($includemodel/$modelname/weightlist),
                    // while keeping Spy idle and stock shell-fix branches enabled for Fixed VM.
                    needs_custom_qc_fix = true;
                } else {
                    warnings.push(format!(
                        "Fixed Viewmodels pack missing {}.mdl; falling back to stock for {class_id}",
                        cr.mdl_stem
                    ));
                }
            }
        }

        for (custom_path_str, skip_incompatible) in &enabled_custom_packs {
            let cp = Path::new(custom_path_str);
            if let Some(bytes) = read_from_vpk_or_dir(cp, &rel_mdl)
                .map_err(|e| format!("Custom animation VPK error ({}): {e}", cp.display()))?
            {
                let pack_name = cp
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                let norm_cp = cp.to_string_lossy().replace('\\', "/");
                if let Ok(parsed) = MdlFile::parse(bytes.clone()) {
                    if !parsed.include_models.is_empty() {
                        match collect_single_level_sub_mdls(cp, &parsed) {
                            Ok(subs) => {
                                custom_hub_sub_mdls = subs;
                                mdl_bytes = bytes;
                                source_label = pack_name.clone();
                                source_kind = ClassSourceKind::CustomHub;
                                source_name = pack_name;
                                source_path = Some(norm_cp);
                                needs_custom_qc_fix = true;
                                is_custom_anim = !is_fixed_viewmodels_name(&source_label);
                                continue;
                            }
                            Err(reason) => {
                                if *skip_incompatible {
                                    warnings.push(format!(
                                        "Skipped {class_id} from {pack_name}: {reason}"
                                    ));
                                    skipped_packs.push(SkippedPackInfo {
                                        name: pack_name,
                                        reason,
                                    });
                                    continue;
                                }
                                return Err(format!(
                                    "Custom animation pack '{pack_name}' cannot be compiled for {class_id}: {reason}"
                                ));
                            }
                        }
                    }
                }
                let is_fixed_pack = is_fixed_viewmodels_name(&pack_name);
                custom_hub_sub_mdls.clear();
                mdl_bytes = bytes;
                source_label = pack_name.clone();
                source_kind = if is_fixed_pack {
                    ClassSourceKind::Fixed
                } else {
                    ClassSourceKind::Custom
                };
                source_name = pack_name;
                source_path = Some(norm_cp);
                needs_custom_qc_fix = true;
                is_custom_anim = !is_fixed_pack;
            }
        }

        let cls_settings = request
            .settings_by_class
            .get(class_id)
            .cloned()
            .unwrap_or_default();
        let modified_groups = catalog
            .iter()
            .find(|c| c.id == *class_id)
            .map(|cls_def| {
                cls_def
                    .groups
                    .iter()
                    .filter(|g| cls_settings.get(&g.tag).is_some_and(is_group_modified))
                    .count()
            })
            .unwrap_or(0);
        let cls_standalone = standalone_by_class.remove(class_id).unwrap_or_default();

        if !custom_hub_sub_mdls.is_empty() {
            step += 2; // cover patch & compile stages for this class
            let emitted_subs = compile_separated_hub_class(
                class_id,
                cr,
                &cls_settings,
                &mdl_bytes,
                &custom_hub_sub_mdls,
                &source_label,
                &tools,
                &temp_root.path,
                &cache_root,
                &game_stage,
                &vpk_root,
                request.force_redecompile,
                step,
                total_steps,
                build_state,
                &mut warnings,
                &mut emit_progress,
                &mut emit_log,
            )?;
            let hub_sub_mdl_count = emitted_subs.len();
            for sub in emitted_subs {
                all_hub_sub_mdls_set.insert(sub);
            }
            class_sources.push(ClassBuildSource {
                class_id: class_id.clone(),
                source_kind,
                source_name,
                source_path,
                skipped_packs,
                modified_groups,
                standalone_models: cls_standalone,
                hub_sub_mdl_count,
            });
            classes_compiled.push(class_id.clone());
            continue;
        }

        let cache_key = format!("{}_{}", cr.mdl_stem, fnv1a_64_hex(&mdl_bytes));
        let cache_dir = cache_root.join(&cache_key);
        let work_dir = temp_root.path.join(format!("work_{class_id}"));
        let raw_dir = temp_root.path.join(format!("raw_{class_id}"));
        let decomp_inputs = DecompileInputs {
            crowbar_path: &tools.crowbar_path,
            raw_dir: &raw_dir,
            work_dir: &work_dir,
            cache_dir: &cache_dir,
            mdl_stem: &cr.mdl_stem,
            mdl_bytes: &mdl_bytes,
            companions: &[],
            source_label: &source_label,
        };

        let mut used_cache = restore_or_decompile_to_work(
            &decomp_inputs,
            request.force_redecompile,
            &cr.mdl_stem,
            true,
            build_state,
            &mut emit_log,
        )?;

        let warn_len_before_attempt = warnings.len();
        let mut attempt = 0u8;
        loop {
            attempt += 1;
            let qc_path = work_dir.join(format!("{}.qc", cr.mdl_stem));
            let smd_dir = work_dir.join(format!("{}_anims", cr.mdl_stem));

            // Step B: Custom fixes + Spy idle fixes + QC/SMD patch
            if attempt == 1 {
                step += 1;
            }
            emit_progress(BuildProgressEvent {
                stage: "patch".into(),
                step_index: step,
                total_steps,
                class_id: Some(class_id.clone()),
                message: format!("Patching {}.qc & SMDs", cr.mdl_stem),
                percent: (step as f32 / total_steps as f32) * 100.0,
            });

            if needs_custom_qc_fix {
                let raw_qc = read_text_lossy(&qc_path)?;
                let fixed_qc = fix_custom_qc_and_smd(&raw_qc, &cr.mdl_stem, &source_label, &smd_dir)?;
                write_text_crlf(&qc_path, &fixed_qc)?;
            }

            if class_id == "spy" && request.apply_spy_idle_fixes && !is_custom_anim {
                if let Some(ref acr) = tools.spy_acr_idle_smd {
                    let dst = smd_dir.join("acr_idle.smd");
                    if dst.is_file() {
                        let _ = fs::copy(acr, &dst);
                    }
                }
                if let Some(ref eternal) = tools.spy_eternal_idle_smd {
                    let dst = smd_dir.join("eternal_idle.smd");
                    if dst.is_file() {
                        let _ = fs::copy(eternal, &dst);
                    }
                }
            }

            let patched_count =
                patch_class_qc_and_smds(cr, &cls_settings, &work_dir, is_custom_anim, &mut warnings)?;
            emit_log(BuildLogEvent {
                level: "info".into(),
                source: "patch".into(),
                line: format!("Patched {class_id}: {patched_count} weapon groups configured"),
            });

            // Step C: Compile with studiomdl.exe into isolated staging game dir
            if attempt == 1 {
                step += 1;
            }
            emit_progress(BuildProgressEvent {
                stage: "compile".into(),
                step_index: step,
                total_steps,
                class_id: Some(class_id.clone()),
                message: format!("Compiling {}.mdl", cr.mdl_stem),
                percent: (step as f32 / total_steps as f32) * 100.0,
            });

            let compiled_mdl = game_stage
                .join("models/weapons/c_models")
                .join(format!("{}.mdl", cr.mdl_stem));
            let (ok, status_code) = compile_qc_with_studiomdl(
                &tools,
                &game_stage,
                &qc_path,
                &compiled_mdl,
                build_state,
                &mut emit_log,
            )?;

            if !ok {
                if used_cache && attempt == 1 && !build_state.is_cancelled() {
                    warnings.truncate(warn_len_before_attempt);
                    emit_progress(BuildProgressEvent {
                        stage: "extract".into(),
                        step_index: step,
                        total_steps,
                        class_id: Some(class_id.clone()),
                        message: format!("Re-decompiling {}.mdl (cache retry)", cr.mdl_stem),
                        percent: (step as f32 / total_steps as f32) * 100.0,
                    });
                    emit_log(BuildLogEvent {
                        level: "warn".into(),
                        source: "cache".into(),
                        line: format!(
                            "Cached decompile for {} failed to compile; retrying once with a clean decompile.",
                            cr.mdl_stem
                        ),
                    });
                    let _ = fs::remove_dir_all(&cache_dir);
                    used_cache = false;
                    decompile_mdl_with_companions_to_work(&decomp_inputs, build_state, &mut emit_log)?;
                    continue;
                }
                return Err(studiomdl_failure_err(&tools, class_id, status_code));
            }
            break;
        }

        // Copy all outputs emitted by studiomdl for this model into VPK root
        let stage_models = game_stage.join("models/weapons/c_models");
        let dst_models = vpk_root.join("models/weapons/c_models");
        copy_compiled_model_outputs(&stage_models, &dst_models, &cr.mdl_stem, "compiled")?;
        class_sources.push(ClassBuildSource {
            class_id: class_id.clone(),
            source_kind,
            source_name,
            source_path,
            skipped_packs,
            modified_groups,
            standalone_models: cls_standalone,
            hub_sub_mdl_count: 0,
        });
        classes_compiled.push(class_id.clone());
    }

    // Step C2: Compile modified standalone legacy v_models (Spy watches & Disguise Kit)
    for (job_idx, job) in standalone_jobs.iter().enumerate() {
        if build_state.is_cancelled() {
            return Err("Build cancelled by user.".to_string());
        }
        compile_standalone_vmodel_job(
            job_idx,
            job,
            &stock_vfs,
            &tools,
            &temp_root.path,
            &cache_root,
            &game_stage,
            &vpk_root,
            request.force_redecompile,
            &mut step,
            total_steps,
            build_state,
            &mut warnings,
            &mut emit_progress,
            &mut emit_log,
        )?;
    }

    // Step D: Stage preload files & optional valve.rc patch
    step += 1;
    emit_progress(BuildProgressEvent {
        stage: "stage".into(),
        step_index: step,
        total_steps,
        class_id: None,
        message: "Staging preload & config files".into(),
        percent: (step as f32 / total_steps as f32) * 100.0,
    });

    if request.enable_preload {
        if let (Some(ref bsp), Some(ref cfg)) = (&tools.preload_bsp, &tools.preload_cfg) {
            fs::create_dir_all(vpk_root.join("maps"))
                .map_err(|e| format!("Failed creating maps dir: {e}"))?;
            fs::create_dir_all(vpk_root.join("cfg/horsies_viewmodel_editor"))
                .map_err(|e| format!("Failed creating preload cfg dir: {e}"))?;
            fs::copy(bsp, vpk_root.join("maps/preload_room.bsp"))
                .map_err(|e| format!("Failed copying preload_room.bsp: {e}"))?;
            fs::copy(cfg, vpk_root.join("cfg/horsies_viewmodel_editor/preloading.cfg"))
                .map_err(|e| format!("Failed copying preloading.cfg: {e}"))?;
        } else {
            warnings.push("Preload assets (preload_room.bsp / preloading.cfg) were not found; skipped preloading.".into());
        }
    }

    let effective_preload =
        request.enable_preload && tools.preload_bsp.is_some() && tools.preload_cfg.is_some();
    let mut valve_rc_patched = false;
    if request.patch_valve_rc && (effective_preload || request.disable_tracers || request.hide_errors) {
        let base_rc = stock_vfs
            .read_stock_file("cfg/valve.rc")
            .ok()
            .map(|(b, _)| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();
        let patched_rc = patch_valve_rc(
            &base_rc,
            effective_preload,
            request.disable_tracers,
            request.hide_errors,
        );
        fs::create_dir_all(vpk_root.join("cfg"))
            .map_err(|e| format!("Failed creating cfg dir: {e}"))?;
        fs::write(vpk_root.join("cfg/valve.rc"), patched_rc.as_bytes())
            .map_err(|e| format!("Failed writing cfg/valve.rc: {e}"))?;
        valve_rc_patched = true;
        emit_log(BuildLogEvent {
            level: "info".into(),
            source: "preload".into(),
            line: "Patched cfg/valve.rc inside output VPK.".into(),
        });
    }

    let manifest = BuildManifest {
        schema_version: STUDIO_MANIFEST_SCHEMA_VERSION,
        studio_version: env!("CARGO_PKG_VERSION").to_string(),
        built_at_utc: now_utc_iso8601(),
        output_vpk_name: vpk_filename.clone(),
        classes: class_sources.clone(),
        standalone_models: all_standalone_models_set.into_iter().collect(),
        hub_sub_mdls: all_hub_sub_mdls_set.into_iter().collect(),
        options: ManifestBuildOptions {
            enable_preload: effective_preload,
            patch_valve_rc: valve_rc_patched,
            disable_tracers: request.disable_tracers,
            hide_errors: request.hide_errors,
            apply_spy_idle_fixes: request.apply_spy_idle_fixes
                && tools.spy_acr_idle_smd.is_some()
                && tools.spy_eternal_idle_smd.is_some(),
        },
    };
    let manifest_json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("Failed serializing build manifest: {e}"))?;
    fs::write(vpk_root.join(STUDIO_MANIFEST_PATH), manifest_json.as_bytes())
        .map_err(|e| format!("Failed writing {STUDIO_MANIFEST_PATH}: {e}"))?;

    let readme_text = format_build_readme(&manifest, effective_preload);
    fs::write(vpk_root.join("readme.txt"), readme_text.as_bytes())
        .map_err(|e| format!("Failed writing readme.txt: {e}"))?;

    // Step E: Pack with vpk.exe
    step += 1;
    emit_progress(BuildProgressEvent {
        stage: "pack".into(),
        step_index: step,
        total_steps,
        class_id: None,
        message: format!("Packing {vpk_filename}"),
        percent: (step as f32 / total_steps as f32) * 100.0,
    });

    let vpk_args = vec![vpk_root.to_string_lossy().into_owned()];
    let vpk_out = run_process_streaming(
        &tools.vpk_tool_path,
        &vpk_args,
        tools.vpk_tool_path.parent(),
        Some(build_state),
        |line, is_err| {
            emit_log(BuildLogEvent {
                level: if is_err { "warn".into() } else { "info".into() },
                source: "vpk".into(),
                line: line.to_string(),
            });
        },
    )?;

    let produced_vpk = temp_root.path.join(format!("{vpk_stem}.vpk"));
    if vpk_out.status_code != Some(0) || !produced_vpk.is_file() {
        return Err(format!(
            "vpk.exe failed to produce {} (exit {:?})",
            produced_vpk.display(),
            vpk_out.status_code
        ));
    }

    // Step F: Atomic install
    step += 1;
    emit_progress(BuildProgressEvent {
        stage: "install".into(),
        step_index: step,
        total_steps,
        class_id: None,
        message: format!("Installing to {}", final_vpk_path.display()),
        percent: 98.0,
    });
    emit_log(BuildLogEvent {
        level: "info".into(),
        source: "install".into(),
        line: format!("Installing VPK to {}", final_vpk_path.display()),
    });

    let vpk_size_bytes = fs::metadata(&produced_vpk)
        .map(|m| m.len())
        .unwrap_or(0);
    let staging_dest = output_dir.join(format!(".{vpk_filename}.tmp"));
    let backup_dest = output_dir.join(format!(".{vpk_filename}.bak"));
    let _ = fs::remove_file(&staging_dest);
    let mut staging_guard = TempFileGuard::new(staging_dest.clone());
    if fs::rename(&produced_vpk, &staging_dest).is_err() {
        fs::copy(&produced_vpk, &staging_dest)
            .map_err(|e| format!("Failed copying VPK to output dir: {e}"))?;
    }
    let mut moved_old_to_backup = false;
    if final_vpk_path.exists() {
        let _ = fs::remove_file(&backup_dest);
        fs::rename(&final_vpk_path, &backup_dest)
            .map_err(|e| format!("Failed replacing existing VPK (is TF2 running?): {e}"))?;
        moved_old_to_backup = true;
    }
    if let Err(e) = fs::rename(&staging_dest, &final_vpk_path) {
        if moved_old_to_backup {
            let _ = fs::rename(&backup_dest, &final_vpk_path);
        }
        return Err(format!("Failed finalizing VPK install: {e}"));
    }
    staging_guard.disarm();
    if moved_old_to_backup {
        if let Err(e) = fs::remove_file(&backup_dest) {
            emit_log(BuildLogEvent {
                level: "warn".into(),
                source: "install".into(),
                line: format!("Could not remove temporary backup {}: {e}", backup_dest.display()),
            });
        }
    }

    let removed_previous_paths = cleanup_previous_studio_vpks(
        &output_dir,
        &final_vpk_path,
        &request.replace_previous_paths,
        &mut warnings,
        &mut emit_log,
    );

    let size_mb = vpk_size_bytes as f64 / 1_048_576.0;
    emit_log(BuildLogEvent {
        level: "info".into(),
        source: "install".into(),
        line: format!("Installed {vpk_filename} ({size_mb:.2} MB)"),
    });
    emit_progress(BuildProgressEvent {
        stage: "done".into(),
        step_index: total_steps,
        total_steps,
        class_id: None,
        message: format!("Compiled {vpk_filename} ({size_mb:.2} MB)"),
        percent: 100.0,
    });

    Ok(BuildResult {
        output_path: final_vpk_path.to_string_lossy().replace('\\', "/"),
        vpk_size_bytes,
        classes_compiled,
        warnings,
        duration_ms: started.elapsed().as_millis() as u64,
        replaced_existing,
        valve_rc_patched,
        class_sources,
        removed_previous_paths,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::horsie::settings::GroupSettings;
    use crate::steam::detect_tf2_install;
    use crate::vpk_fs::VpkArchive;
    use std::collections::{BTreeMap, HashMap};

    #[test]
    fn cache_entry_validation_rejects_missing_qc_or_smds() {
        let dir = TempDirGuard::create_in(&std::env::temp_dir(), "tf2vm_cache_val").unwrap();
        let entry = dir.path.join("c_scout_animations_deadbeef");
        fs::create_dir_all(&entry).unwrap();

        // Only .ok marker -> invalid
        fs::write(entry.join(".ok"), b"ok").unwrap();
        assert!(!is_cache_entry_valid(&entry, "c_scout_animations"));

        // .ok + qc without anims dir -> invalid
        fs::write(entry.join("c_scout_animations.qc"), b"$modelname test.mdl\n").unwrap();
        assert!(!is_cache_entry_valid(&entry, "c_scout_animations"));

        // .ok + qc + empty anims dir -> invalid
        let anims = entry.join("c_scout_animations_anims");
        fs::create_dir_all(&anims).unwrap();
        assert!(!is_cache_entry_valid(&entry, "c_scout_animations"));

        // Add at least one SMD -> valid
        fs::write(anims.join("sg_idle.smd"), b"version 1\n").unwrap();
        assert!(is_cache_entry_valid(&entry, "c_scout_animations"));
    }

    #[test]
    fn temp_file_guard_cleans_up_unless_disarmed() {
        let dir = TempDirGuard::create_in(&std::env::temp_dir(), "tf2vm_tfg").unwrap();
        let orphan = dir.path.join("orphan.tmp");
        fs::write(&orphan, b"tmp").unwrap();
        {
            let _guard = TempFileGuard::new(orphan.clone());
        }
        assert!(!orphan.exists());

        let kept = dir.path.join("kept.tmp");
        fs::write(&kept, b"ok").unwrap();
        {
            let mut guard = TempFileGuard::new(kept.clone());
            guard.disarm();
        }
        assert!(kept.exists());
    }

    #[test]
    #[ignore = "Runs real CrowbarDecompiler.exe, studiomdl.exe, and vpk.exe against local TF2 into a temp folder"]
    fn test_real_end_to_end_vpk_build_scout_and_sniper_huntsman() {
        let Some(install) = detect_tf2_install() else {
            panic!("TF2 not found locally");
        };

        let temp_out = TempDirGuard::create_in(&std::env::temp_dir(), "tf2vm_e2e_out")
            .expect("create temp out dir");
        let mut scout_groups = HashMap::new();
        let mut scout_extra = BTreeMap::new();
        scout_extra.insert("•Remove_left_arm(y/n)".to_string(), "y".to_string());
        scout_extra.insert("•Static_reload(y/n)".to_string(), "y".to_string());
        scout_extra.insert("•Remove_shells(y/n)".to_string(), "y".to_string());
        scout_groups.insert(
            "scatterguns".to_string(),
            GroupSettings {
                x_position: 2.0,
                y_position: -1.0,
                z_position: 3.0,
                x_rotation: 0.0,
                y_rotation: 0.0,
                z_rotation: 5.0,
                hidden: false,
                extra: scout_extra,
            },
        );

        let mut sniper_groups = HashMap::new();
        let mut huntsman_extra = BTreeMap::new();
        huntsman_extra.insert("•Remove_right_arm(y/n)".to_string(), "y".to_string());
        sniper_groups.insert(
            "huntsman".to_string(),
            GroupSettings {
                x_position: 0.0,
                y_position: 0.0,
                z_position: 2.0,
                x_rotation: 0.0,
                y_rotation: 0.0,
                z_rotation: 0.0,
                hidden: false,
                extra: huntsman_extra,
            },
        );

        let mut settings_by_class = HashMap::new();
        settings_by_class.insert("scout".to_string(), scout_groups);
        settings_by_class.insert("sniper".to_string(), sniper_groups);

        let req = BuildRequest {
            classes: vec!["scout".to_string(), "sniper".to_string()],
            settings_by_class,
            output_vpk_name: "__Horsie'sViewmodelEditor.vpk".to_string(),
            output_dir: Some(temp_out.path.to_string_lossy().into_owned()),
            fixed_vm_vpk: None,
            custom_anim_vpks: vec![],
            enable_preload: true,
            patch_valve_rc: true,
            disable_tracers: true,
            hide_errors: true,
            apply_spy_idle_fixes: true,
            force_redecompile: false,
            crowbar_path_override: None,
            use_x86_tools: false,
            replace_previous_paths: vec![],
        };

        let runtime = BuildRuntimeState::default();
        let res = run_build(
            &install,
            &req,
            &runtime,
            |p| println!("[PROGRESS {:>3.0}%] {} - {}", p.percent, p.stage, p.message),
            |l| println!("[{}] [{}] {}", l.level, l.source, l.line),
        )
        .expect("end-to-end build should succeed");

        assert_eq!(res.classes_compiled.len(), 2);
        assert!(res.vpk_size_bytes > 10_000);
        assert!(res.valve_rc_patched);

        let arch = VpkArchive::open(Path::new(&res.output_path), "test_out".to_string())
            .expect("open compiled VPK");
        let scout_mdl = arch
            .read_entry("models/weapons/c_models/c_scout_animations.mdl")
            .expect("read compiled scout anim mdl");
        assert_eq!(&scout_mdl[0..4], b"IDST");
        let sniper_mdl = arch
            .read_entry("models/weapons/c_models/c_sniper_animations.mdl")
            .expect("read compiled sniper anim mdl");
        assert_eq!(&sniper_mdl[0..4], b"IDST");
        assert!(arch.contains("maps/preload_room.bsp"));
        assert!(arch.contains("cfg/horsies_viewmodel_editor/preloading.cfg"));
        let rc = String::from_utf8(arch.read_entry("cfg/valve.rc").expect("read valve.rc"))
            .expect("utf8 valve.rc");
        assert!(rc.contains("exec horsies_viewmodel_editor/preloading.cfg"));
        assert!(rc.contains("r_drawtracers_firstperson 0"));
        assert!(rc.contains("con_filter_text_out \"particle\""));
        assert_eq!(res.class_sources.len(), 2);
        assert!(arch.contains(STUDIO_MANIFEST_PATH));
        assert!(
            arch.is_studio_output(),
            "compiled Scout+Sniper VPK with manifest must pass is_studio_output()"
        );
        println!("E2E SUCCESS: {} ({} bytes, {} ms, {} warnings)", res.output_path, res.vpk_size_bytes, res.duration_ms, res.warnings.len());
    }

    #[test]
    #[ignore = "Empirical parity test against real local studiomdl.exe"]
    fn test_studiomdl_origin_angles_parity_and_floats() {
        use crate::source::mdl::MdlFile;
        use crate::source::{mat3x4_from_pos_quat, mat3x4_mul, source_mat3x4_to_three_mat3x4};
        use crate::vpk_fs::Tf2Filesystem;

        let Some(install) = detect_tf2_install() else {
            panic!("TF2 not found locally");
        };
        let vfs = Tf2Filesystem::mount(Path::new(&install.tf2_root), false).expect("mount");

        // Quick asset existence checks for catalog gaps
        for p in [
            "models/weapons/c_models/c_sd_sapper/c_sd_sapper.mdl",
            "models/weapons/c_models/c_sapper/c_sapper.mdl",
            "models/weapons/c_models/c_engineer_gunslinger.mdl",
            "models/weapons/c_models/c_robotarm/c_robotarm.mdl",
            "models/weapons/c_models/c_gunslinger/c_gunslinger.mdl",
            "models/weapons/v_models/v_engineer_gunslinger.mdl",
        ] {
            println!("ASSET EXISTS [{}]: {}", vfs.exists(p), p);
        }

        let tools = resolve_tools(&install, None, false).expect("resolve tools");
        let (raw_bytes, _) = vfs
            .read_file("models/weapons/c_models/c_scout_animations.mdl")
            .expect("read scout anim mdl");

        let temp_root =
            TempDirGuard::create_in(&std::env::temp_dir(), "tf2vm_parity").expect("temp");
        let raw_dir = temp_root.path.join("raw");
        let base_work = temp_root.path.join("base_work");
        fs::create_dir_all(&raw_dir).unwrap();
        fs::create_dir_all(&base_work).unwrap();
        let raw_mdl = raw_dir.join("c_scout_animations.mdl");
        fs::write(&raw_mdl, &raw_bytes).unwrap();

        let _guard = CrowbarSettingsGuard::acquire();
        run_process_streaming(
            &tools.crowbar_path,
            &[
                raw_mdl.to_string_lossy().into_owned(),
                base_work.to_string_lossy().into_owned(),
            ],
            Some(&raw_dir),
            None,
            |_, _| {},
        )
        .expect("crowbar decompile");

        let base_qc = read_text_lossy(&base_work.join("c_scout_animations.qc")).unwrap();

        let cases = [
            ("base", "origin 0 0 0 angles 0 0 0"),
            ("pos_x", "origin 10 0 0 angles 0 0 0"),
            ("pos_y", "origin 0 10 0 angles 0 0 0"),
            ("pos_z", "origin 0 0 10 angles 0 0 0"),
            ("rot_x", "origin 0 0 0 angles 15 0 0"),
            ("rot_y", "origin 0 0 0 angles 0 15 0"),
            ("rot_z", "origin 0 0 0 angles 0 0 15"),
            ("multi", "origin 7 -5 4 angles 15 20 -25"),
            ("float", "origin 2.5 -1.5 0.5 angles 1.5 -2.5 3.5"),
        ];

        let mut base_root_world: Option<[f32; 12]> = None;

        for (label, clause) in cases {
            let work = temp_root.path.join(format!("work_{label}"));
            let game = temp_root.path.join(format!("game_{label}"));
            copy_dir_recursive(&base_work, &work).unwrap();
            fs::create_dir_all(game.join("models/weapons/c_models")).unwrap();
            let gi = game.join("gameinfo.txt");
            fs::write(
                &gi,
                "\"GameInfo\" { game \"tf\" FileSystem { SteamAppId 440 SearchPaths { Game |gameinfo_path|. } } }\n",
            )
            .unwrap();

            let mut qc = base_qc.clone();
            qc.push_str(&format!("\n$append sg_idle {clause}\n"));
            let qc_path = work.join("c_scout_animations.qc");
            write_text_crlf(&qc_path, &qc).unwrap();

            let out = run_process_streaming(
                &tools.studiomdl_path,
                &[
                    "-quiet".into(),
                    "-fastbuild".into(),
                    "-nop4".into(),
                    "-game".into(),
                    game.to_string_lossy().into_owned(),
                    qc_path.to_string_lossy().into_owned(),
                ],
                tools.studiomdl_path.parent(),
                None,
                |line, _| {
                    let l = line.to_ascii_lowercase();
                    if l.contains("error") || l.contains("aborted") {
                        println!("[{label} studiomdl] {line}");
                    }
                },
            )
            .unwrap();
            assert_eq!(out.status_code, Some(0), "studiomdl failed for {label}");

            let mdl_bytes = fs::read(game.join("models/weapons/c_models/c_scout_animations.mdl")).unwrap();
            let mdl = MdlFile::parse(mdl_bytes).unwrap();
            let seq = mdl.sequences.iter().find(|s| s.label.eq_ignore_ascii_case("sg_idle")).unwrap();
            let pose = mdl.eval_anim_frame(seq.anim_index as usize, 0);

            // Compute world matrix for bone 0 ("root")
            let mut world = vec![[1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]; mdl.bones.len()];
            for (i, b) in mdl.bones.iter().enumerate() {
                let (p, q) = pose[i];
                let local = mat3x4_from_pos_quat(p, q);
                world[i] = if b.parent >= 0 && (b.parent as usize) < i {
                    mat3x4_mul(&world[b.parent as usize], &local)
                } else {
                    local
                };
            }
            let root_three = source_mat3x4_to_three_mat3x4(&world[0]);
            if label == "base" {
                base_root_world = Some(root_three);
                println!("BASE root bone[0] name='{}' three=[{:.4},{:.4},{:.4}]", mdl.bones[0].name, root_three[3], root_three[7], root_three[11]);
            } else {
                let bw = base_root_world.unwrap();
                // Compute rigid inverse of bw
                let r_inv_t = [
                    -(bw[0] * bw[3] + bw[4] * bw[7] + bw[8] * bw[11]),
                    -(bw[1] * bw[3] + bw[5] * bw[7] + bw[9] * bw[11]),
                    -(bw[2] * bw[3] + bw[6] * bw[7] + bw[10] * bw[11]),
                ];
                let bw_inv = [
                    bw[0], bw[4], bw[8], r_inv_t[0],
                    bw[1], bw[5], bw[9], r_inv_t[1],
                    bw[2], bw[6], bw[10], r_inv_t[2],
                ];
                // Left-multiply delta: root_three = D * bw  =>  D = root_three * bw_inv
                let d = mat3x4_mul(&root_three, &bw_inv);
                let dt = [
                    root_three[3] - bw[3],
                    root_three[7] - bw[7],
                    root_three[11] - bw[11],
                ];
                println!(
                    "CASE {label:<6} | dPos=({:>7.3}, {:>7.3}, {:>7.3}) | D_t=({:>7.3}, {:>7.3}, {:>7.3}) | D_R=[({:>6.3},{:>6.3},{:>6.3}), ({:>6.3},{:>6.3},{:>6.3}), ({:>6.3},{:>6.3},{:>6.3})]",
                    dt[0], dt[1], dt[2],
                    d[3], d[7], d[11],
                    d[0], d[1], d[2],
                    d[4], d[5], d[6],
                    d[8], d[9], d[10]
                );
            }
        }
    }

    #[test]
    #[ignore = "Runs real CrowbarDecompiler.exe, studiomdl.exe, and vpk.exe on KylulAnimsAIO Scout hub into a temp folder"]
    fn test_real_end_to_end_vpk_build_kylul_aio_scout_includemodel() {
        use crate::compiler::CustomAnimPack;

        let aio_path = std::env::temp_dir()
            .join("tf2vm_compat_lab")
            .join("kylul_aio")
            .join("KylulAnimsAIO.vpk");
        if !aio_path.is_file() {
            println!("SKIP: KylulAnimsAIO.vpk not found at {}", aio_path.display());
            return;
        }
        let Some(install) = detect_tf2_install() else {
            panic!("TF2 not found locally");
        };

        let temp_out = TempDirGuard::create_in(&std::env::temp_dir(), "tf2vm_kylul_scout_out")
            .expect("create temp out dir");
        let mut scout_groups = HashMap::new();
        let mut scout_extra = BTreeMap::new();
        scout_extra.insert("•Remove_left_arm(y/n)".to_string(), "y".to_string());
        scout_extra.insert("•Static_reload(y/n)".to_string(), "y".to_string());
        scout_extra.insert("•Remove_shells(y/n)".to_string(), "y".to_string());
        scout_groups.insert(
            "scatterguns".to_string(),
            GroupSettings {
                x_position: 2.0,
                y_position: -1.0,
                z_position: 3.0,
                x_rotation: 0.0,
                y_rotation: 0.0,
                z_rotation: 5.0,
                hidden: false,
                extra: scout_extra,
            },
        );
        let mut settings_by_class = HashMap::new();
        settings_by_class.insert("scout".to_string(), scout_groups);

        let req = BuildRequest {
            classes: vec!["scout".to_string()],
            settings_by_class,
            output_vpk_name: "__Horsie'sViewmodelEditor.vpk".to_string(),
            output_dir: Some(temp_out.path.to_string_lossy().into_owned()),
            fixed_vm_vpk: None,
            custom_anim_vpks: vec![CustomAnimPack {
                path: aio_path.to_string_lossy().into_owned(),
                enabled: true,
                skip_incompatible: true,
            }],
            enable_preload: true,
            patch_valve_rc: true,
            disable_tracers: true,
            hide_errors: true,
            apply_spy_idle_fixes: true,
            force_redecompile: false,
            crowbar_path_override: None,
            use_x86_tools: false,
            replace_previous_paths: vec![],
        };

        let runtime = BuildRuntimeState::default();
        let res = run_build(
            &install,
            &req,
            &runtime,
            |p| println!("[PROGRESS {:>3.0}%] {} - {}", p.percent, p.stage, p.message),
            |l| {
                if l.level != "info" || l.source == "patch" || l.source == "compile" {
                    println!("[{}] [{}] {}", l.level, l.source, l.line);
                }
            },
        )
        .expect("Kylul Scout separated hub build should succeed");

        assert_eq!(res.classes_compiled, vec!["scout".to_string()]);
        assert!(
            !res.warnings.iter().any(|w| w.contains("Skipped scout")),
            "Scout should be compiled, not skipped: {:?}",
            res.warnings
        );

        let arch = VpkArchive::open(Path::new(&res.output_path), "kylul_scout_out".to_string())
            .expect("open compiled VPK");
        let hub_bytes = arch
            .read_entry("models/weapons/c_models/c_scout_animations.mdl")
            .expect("hub mdl present");
        let hub = MdlFile::parse(hub_bytes).expect("parse hub");
        assert_eq!(hub.include_models.len(), 24);

        let mut sg_bytes = Vec::new();
        for inc in &hub.include_models {
            let vfs_path = format!("models/{}", normalize_includemodel_rel(inc))
                .to_ascii_lowercase();
            let b = arch
                .read_entry(&vfs_path)
                .unwrap_or_else(|e| panic!("missing compiled sub-MDL {vfs_path}: {e}"));
            assert_eq!(&b[0..4], b"IDST", "invalid MDL header in {vfs_path}");
            if vfs_path.ends_with("scatter_gun.mdl") {
                sg_bytes = b;
            }
        }
        assert!(!sg_bytes.is_empty(), "scatter_gun.mdl must be present");
        assert_eq!(res.class_sources.len(), 1);
        assert_eq!(res.class_sources[0].source_kind, ClassSourceKind::CustomHub);
        assert_eq!(res.class_sources[0].hub_sub_mdl_count, 24);
        assert!(arch.contains(STUDIO_MANIFEST_PATH));
        assert!(
            arch.is_studio_output(),
            "compiled Kylul hub VPK with manifest must pass is_studio_output()"
        );
        let orig_sg = read_from_vpk_or_dir(
            &aio_path,
            "models/weapons/c_models/Animations/Scout/scatter_gun.mdl",
        )
        .unwrap()
        .unwrap();
        assert_ne!(sg_bytes, orig_sg, "scatter_gun.mdl must reflect patched offsets");
        println!(
            "KYLUL SCOUT E2E SUCCESS: {} ({} bytes, 24 sub-MDLs, {} ms, {} warnings)",
            res.output_path,
            res.vpk_size_bytes,
            res.duration_ms,
            res.warnings.len()
        );
    }

    #[test]
    #[ignore = "Runs real CrowbarDecompiler.exe, studiomdl.exe, and vpk.exe for Spy watches and Disguise Kit"]
    fn test_real_end_to_end_vpk_build_spy_watches_and_disguise_kit() {
        let Some(install) = detect_tf2_install() else {
            panic!("TF2 not found locally");
        };

        let temp_out = TempDirGuard::create_in(&std::env::temp_dir(), "tf2vm_e2e_spy_watch")
            .expect("create temp out dir");
        let mut spy_groups = HashMap::new();
        spy_groups.insert(
            "inviswatch".to_string(),
            GroupSettings {
                x_position: 4.0,
                y_position: 4.0,
                z_position: -2.0,
                x_rotation: 0.0,
                y_rotation: 12.0,
                z_rotation: -10.0,
                hidden: false,
                extra: BTreeMap::new(),
            },
        );
        let mut cloak_extra = BTreeMap::new();
        cloak_extra.insert("Keep_draw_visible(y/n)".to_string(), "y".to_string());
        spy_groups.insert(
            "cloakanddagger".to_string(),
            GroupSettings {
                hidden: false,
                extra: cloak_extra,
                ..Default::default()
            },
        );
        let mut dr_extra = BTreeMap::new();
        dr_extra.insert("Static_idle(y/n)".to_string(), "y".to_string());
        spy_groups.insert(
            "deadringer".to_string(),
            GroupSettings {
                x_position: -4.0,
                extra: dr_extra,
                ..Default::default()
            },
        );
        let mut pda_extra = BTreeMap::new();
        pda_extra.insert("Keep_draw_visible(y/n)".to_string(), "y".to_string());
        pda_extra.insert("Static_draw(y/n)".to_string(), "y".to_string());
        pda_extra.insert("Static_idle(y/n)".to_string(), "y".to_string());
        spy_groups.insert(
            "disguisekit".to_string(),
            GroupSettings {
                x_position: -3.0,
                hidden: true,
                extra: pda_extra,
                ..Default::default()
            },
        );

        let mut settings_by_class = HashMap::new();
        settings_by_class.insert("spy".to_string(), spy_groups);

        let req = BuildRequest {
            classes: vec!["spy".to_string()],
            settings_by_class,
            output_vpk_name: "test_spy_watches.vpk".to_string(),
            output_dir: Some(temp_out.path.to_string_lossy().into_owned()),
            fixed_vm_vpk: None,
            custom_anim_vpks: vec![],
            enable_preload: false,
            patch_valve_rc: false,
            disable_tracers: false,
            hide_errors: false,
            apply_spy_idle_fixes: false,
            force_redecompile: false,
            crowbar_path_override: None,
            use_x86_tools: true,
            replace_previous_paths: vec![],
        };

        let runtime = BuildRuntimeState::default();
        let mut error_logs = Vec::new();
        let res = run_build(
            &install,
            &req,
            &runtime,
            |_| {},
            |l| {
                if l.level == "error" || l.level == "warn" {
                    println!("[{}] [{}] {}", l.level, l.source, l.line);
                }
                if l.level == "error" {
                    error_logs.push(l.line);
                }
            },
        )
        .expect("spy standalone v_models build should succeed");

        assert!(res.warnings.is_empty(), "unexpected build warnings: {:?}", res.warnings);
        assert!(error_logs.is_empty(), "unexpected error logs: {error_logs:?}");

        let arch = VpkArchive::open(Path::new(&res.output_path), "spy_watch_out".to_string())
            .expect("open compiled VPK");
        for stem in [
            "models/weapons/v_models/v_watch_spy",
            "models/weapons/v_models/v_ttg_watch_spy",
            "models/workshop_partner/weapons/v_models/v_hm_watch/v_hm_watch",
            "models/weapons/v_models/v_watch_pocket_spy",
            "models/weapons/v_models/v_pda_spy",
        ] {
            for ext in [".mdl", ".vvd", ".dx90.vtx"] {
                let p = format!("{stem}{ext}");
                let bytes = arch
                    .read_entry(&p)
                    .unwrap_or_else(|e| panic!("missing compiled {p}: {e}"));
                if ext == ".mdl" {
                    assert_eq!(&bytes[0..4], b"IDST");
                }
            }
        }
        assert!(
            arch.read_entry("models/weapons/v_models/v_watch_leather_spy.mdl")
                .is_err(),
            "untouched cloakanddagger (no-op Keep_draw_visible) must not be packed into VPK"
        );
        assert_eq!(res.class_sources.len(), 1);
        assert_eq!(res.class_sources[0].standalone_models.len(), 5);
        assert!(arch.contains(STUDIO_MANIFEST_PATH));
        assert!(
            arch.is_studio_output(),
            "compiled Spy watches VPK with standalone v_models and manifest must pass is_studio_output()"
        );
    }

    #[test]
    fn test_fnv1a_and_standalone_cache_key_framing() {
        assert_eq!(fnv1a_64_hex(b""), "cbf29ce484222325");
        assert_eq!(fnv1a_64_hex(b"foobar"), "85944171f73967e8");

        let k_lower = hash_standalone_vmodel_key(
            "models/weapons/v_models/v_watch_spy.mdl",
            b"mdl",
            &[(".vvd", b"abc".to_vec())],
        );
        let k_upper = hash_standalone_vmodel_key(
            "Models/Weapons/V_Models/V_Watch_Spy.MDL",
            b"mdl",
            &[(".vvd", b"abc".to_vec())],
        );
        assert_eq!(k_lower, k_upper);

        let k_diff_ext = hash_standalone_vmodel_key(
            "models/weapons/v_models/v_watch_spy.mdl",
            b"mdl",
            &[(".phy", b"abc".to_vec())],
        );
        let k_split = hash_standalone_vmodel_key(
            "models/weapons/v_models/v_watch_spy.mdl",
            b"md",
            &[("l.vvd", b"abc".to_vec())],
        );
        assert_ne!(k_lower, k_diff_ext);
        assert_ne!(k_lower, k_split);
    }

    #[test]
    fn test_collect_standalone_vmodel_jobs_filters_and_deduplicates() {
        let catalog = build_horsie_catalog();
        let mut spy_groups = HashMap::new();
        spy_groups.insert(
            "inviswatch".to_string(),
            GroupSettings {
                x_position: 1.0,
                ..Default::default()
            },
        );
        let mut noop_extra = BTreeMap::new();
        noop_extra.insert("Keep_draw_visible(y/n)".to_string(), "y".to_string());
        spy_groups.insert(
            "cloakanddagger".to_string(),
            GroupSettings {
                hidden: false,
                extra: noop_extra,
                ..Default::default()
            },
        );
        let mut settings_by_class = HashMap::new();
        settings_by_class.insert("spy".to_string(), spy_groups);

        let req = BuildRequest {
            classes: vec!["spy".to_string(), "spy".to_string()],
            settings_by_class,
            output_vpk_name: "test.vpk".to_string(),
            output_dir: None,
            fixed_vm_vpk: None,
            custom_anim_vpks: vec![],
            enable_preload: false,
            patch_valve_rc: false,
            disable_tracers: false,
            hide_errors: false,
            apply_spy_idle_fixes: false,
            force_redecompile: false,
            crowbar_path_override: None,
            use_x86_tools: true,
            replace_previous_paths: vec![],
        };
        let jobs = collect_standalone_vmodel_jobs(&req, &catalog);
        assert_eq!(jobs.len(), 3);
        assert!(jobs.iter().all(|j| j.group_tag == "inviswatch"));
    }

    #[test]
    fn test_copy_compiled_model_outputs_uses_strict_dot_prefix() {
        let tmp = TempDirGuard::create_in(&std::env::temp_dir(), "tf2vm_copy_prefix")
            .expect("create temp dir");
        let stage = tmp.path.join("stage");
        let dst = tmp.path.join("dst");
        fs::create_dir_all(&stage).unwrap();
        fs::write(stage.join("v_watch_spy.mdl"), b"mdl").unwrap();
        fs::write(stage.join("v_watch_spy.dx90.vtx"), b"vtx").unwrap();
        fs::write(stage.join("v_watch_spy_extra.mdl"), b"wrong").unwrap();

        copy_compiled_model_outputs(&stage, &dst, "v_watch_spy", "test").unwrap();
        assert!(dst.join("v_watch_spy.mdl").is_file());
        assert!(dst.join("v_watch_spy.dx90.vtx").is_file());
        assert!(!dst.join("v_watch_spy_extra.mdl").exists());
    }

    #[test]
    fn test_sanitize_vpk_name_and_strip_ext() {
        assert_eq!(crate::compiler::sanitize_vpk_name("  sub/mod\\1  "), "submod1.vpk");
        assert_eq!(crate::compiler::sanitize_vpk_name("MyMod.Vpk"), "MyMod.vpk");
        assert_eq!(crate::compiler::sanitize_vpk_name(".vpk"), crate::compiler::DEFAULT_OUTPUT_VPK_NAME);
        assert_eq!(crate::compiler::sanitize_vpk_name("... .VPK"), crate::compiler::DEFAULT_OUTPUT_VPK_NAME);
        assert_eq!(crate::compiler::sanitize_vpk_name("my:bad*mod?.vpk"), "mybadmod.vpk");
        assert_eq!(crate::compiler::strip_vpk_ext("MyMod.Vpk"), "MyMod");
        assert_eq!(crate::compiler::strip_vpk_ext("plain"), "plain");
    }

    fn write_test_vpk_v1(path: &Path, files: &[(&str, &[u8])]) {
        use byteorder::{LittleEndian, WriteBytesExt};
        use std::collections::BTreeMap;

        let mut grouped: BTreeMap<String, BTreeMap<String, Vec<(String, &[u8])>>> = BTreeMap::new();
        for (rel, data) in files {
            let norm = rel.replace('\\', "/");
            let (dir, fname) = match norm.rsplit_once('/') {
                Some((d, f)) => (d.to_string(), f),
                None => (" ".to_string(), norm.as_str()),
            };
            let (stem, ext) = fname.rsplit_once('.').expect("extension required");
            grouped
                .entry(ext.to_ascii_lowercase())
                .or_default()
                .entry(dir.to_ascii_lowercase())
                .or_default()
                .push((stem.to_ascii_lowercase(), *data));
        }

        let mut tree = Vec::new();
        let mut body = Vec::new();
        for (ext, dirs) in grouped {
            tree.extend_from_slice(ext.as_bytes());
            tree.push(0);
            for (dir, entries) in dirs {
                tree.extend_from_slice(dir.as_bytes());
                tree.push(0);
                for (stem, data) in entries {
                    tree.extend_from_slice(stem.as_bytes());
                    tree.push(0);
                    tree.write_u32::<LittleEndian>(0).unwrap(); // crc
                    tree.write_u16::<LittleEndian>(0).unwrap(); // preload bytes
                    tree.write_u16::<LittleEndian>(0x7fff).unwrap(); // embedded
                    tree.write_u32::<LittleEndian>(body.len() as u32).unwrap(); // offset
                    tree.write_u32::<LittleEndian>(data.len() as u32).unwrap(); // length
                    tree.write_u16::<LittleEndian>(0xffff).unwrap(); // terminator
                    body.extend_from_slice(data);
                }
                tree.push(0);
            }
            tree.push(0);
        }
        tree.push(0);

        let mut out = Vec::new();
        out.write_u32::<LittleEndian>(0x55aa1234).unwrap();
        out.write_u32::<LittleEndian>(1).unwrap();
        out.write_u32::<LittleEndian>(tree.len() as u32).unwrap();
        out.extend_from_slice(&tree);
        out.extend_from_slice(&body);
        fs::write(path, out).unwrap();
    }

    #[test]
    fn test_format_unix_utc_iso8601() {
        assert_eq!(format_unix_utc_iso8601(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_unix_utc_iso8601(1_709_210_096), "2024-02-29T12:34:56Z");
        assert_eq!(format_unix_utc_iso8601(1_798_916_400), "2027-01-02T19:00:00Z");
    }

    #[test]
    fn test_format_build_readme_keeps_marker_and_sources() {
        let manifest = BuildManifest {
            schema_version: STUDIO_MANIFEST_SCHEMA_VERSION,
            studio_version: "0.3.0".into(),
            built_at_utc: "2027-01-02T12:00:00Z".into(),
            output_vpk_name: "__TF2VM_kylul.vpk".into(),
            classes: vec![
                ClassBuildSource {
                    class_id: "scout".into(),
                    source_kind: ClassSourceKind::CustomHub,
                    source_name: "KylulAnimsAIO.vpk".into(),
                    source_path: None,
                    skipped_packs: vec![],
                    modified_groups: 2,
                    standalone_models: vec![],
                    hub_sub_mdl_count: 24,
                },
                ClassBuildSource {
                    class_id: "spy".into(),
                    source_kind: ClassSourceKind::Stock,
                    source_name: "stock".into(),
                    source_path: None,
                    skipped_packs: vec![SkippedPackInfo {
                        name: "paysus.vpk".into(),
                        reason: "$includemodel".into(),
                    }],
                    modified_groups: 1,
                    standalone_models: vec!["models/weapons/v_models/v_watch_spy.mdl".into()],
                    hub_sub_mdl_count: 0,
                },
            ],
            standalone_models: vec!["models/weapons/v_models/v_watch_spy.mdl".into()],
            hub_sub_mdls: vec!["models/weapons/c_models/animations/scout/scatter_gun.mdl".into()],
            options: ManifestBuildOptions {
                enable_preload: true,
                patch_valve_rc: true,
                disable_tracers: false,
                hide_errors: false,
                apply_spy_idle_fixes: true,
            },
        };
        let readme = format_build_readme(&manifest, true);
        assert!(readme.starts_with(STUDIO_VPK_MARKER));
        assert!(readme.contains("KylulAnimsAIO.vpk (separated hub, 24 sub-MDLs)"));
        assert!(readme.contains("v_watch_spy.mdl"));
        assert!(readme.contains("[skipped: paysus.vpk - $includemodel]"));
        assert!(readme.contains(STUDIO_MANIFEST_PATH));
    }

    #[test]
    fn test_cleanup_previous_studio_vpks_only_removes_valid_studio_vpks_in_same_dir() {
        let tmp = TempDirGuard::create_in(&std::env::temp_dir(), "tf2vm_cleanup_test")
            .expect("create temp dir");
        let other_dir = TempDirGuard::create_in(&std::env::temp_dir(), "tf2vm_cleanup_other")
            .expect("create other dir");

        let new_out = tmp.path.join("__TF2VM_fixed.vpk");
        let old_studio = tmp.path.join("__Horsie'sViewmodelEditor.vpk");
        let third_party = tmp.path.join("my_custom_skin.vpk");
        let preloader = tmp.path.join("_casual_preloader_dir.vpk");
        let outside_studio = other_dir.path.join("old_outside.vpk");
        let loose_studio_dir = tmp.path.join("old_loose_studio");

        let marker = format!("{STUDIO_VPK_MARKER}\r\n");
        write_test_vpk_v1(&new_out, &[("readme.txt", marker.as_bytes())]);
        write_test_vpk_v1(&old_studio, &[("readme.txt", marker.as_bytes())]);
        write_test_vpk_v1(
            &third_party,
            &[
                ("readme.txt", marker.as_bytes()),
                ("materials/models/skin.vtf", b"VTF"),
            ],
        );
        write_test_vpk_v1(&preloader, &[("readme.txt", marker.as_bytes())]);
        write_test_vpk_v1(&outside_studio, &[("readme.txt", marker.as_bytes())]);
        fs::create_dir_all(&loose_studio_dir).unwrap();
        fs::write(loose_studio_dir.join("readme.txt"), marker.as_bytes()).unwrap();

        let candidates = vec![
            new_out.to_string_lossy().into_owned(),
            old_studio.to_string_lossy().into_owned(),
            third_party.to_string_lossy().into_owned(),
            preloader.to_string_lossy().into_owned(),
            outside_studio.to_string_lossy().into_owned(),
            loose_studio_dir.to_string_lossy().into_owned(),
        ];
        let mut warnings = Vec::new();
        let removed = cleanup_previous_studio_vpks(
            &tmp.path,
            &new_out,
            &candidates,
            &mut warnings,
            &mut |_| {},
        );

        assert_eq!(removed.len(), 1);
        assert!(!old_studio.exists());
        assert!(new_out.exists(), "must never remove active target output");
        assert!(third_party.exists(), "must never remove non-Studio VPK");
        assert!(preloader.exists(), "must never remove Casual Preloader");
        assert!(outside_studio.exists(), "must never remove file outside output dir");
        assert!(loose_studio_dir.exists(), "must never remove loose directory");
        assert!(warnings.len() >= 2);
    }
}
