pub mod pipeline;
pub mod qc_patcher;
pub mod tools;

use crate::horsie::settings::GroupSettings;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

pub const DEFAULT_OUTPUT_VPK_NAME: &str = "__Horsie'sViewmodelEditor.vpk";
pub const STUDIO_VPK_MARKER: &str = "Compiled with TF2 Viewmodel Studio";
pub const HORSIE_LEGACY_MARKER: &str = "Horsie's Viewmodel Editor";

/// Sanitizes a user-supplied output VPK filename consistently across inspection and build.
/// Strips path separators and Windows-invalid filename characters, trims whitespace/dots,
/// and ensures a non-empty stem with a single `.vpk` suffix (case-insensitive).
pub fn sanitize_vpk_name(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|&c| {
            !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control()
        })
        .collect();
    let stem = strip_vpk_ext(cleaned.trim()).trim_matches(|c: char| c.is_whitespace() || c == '.');
    if stem.is_empty() {
        DEFAULT_OUTPUT_VPK_NAME.to_string()
    } else {
        format!("{stem}.vpk")
    }
}

/// Strips a trailing `.vpk` extension case-insensitively.
pub fn strip_vpk_ext(name: &str) -> &str {
    if name.len() >= 4 && name[name.len() - 4..].eq_ignore_ascii_case(".vpk") {
        &name[..name.len() - 4]
    } else {
        name
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomAnimPack {
    pub path: String,
    pub enabled: bool,
    /// When true (auto-detected packs), classes with `$includemodel` in this pack are skipped
    /// with a warning instead of aborting the whole build, matching preview fallback per class.
    #[serde(default)]
    pub skip_incompatible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildRequest {
    pub classes: Vec<String>,
    pub settings_by_class: HashMap<String, HashMap<String, GroupSettings>>,
    pub output_vpk_name: String,
    pub output_dir: Option<String>,
    pub fixed_vm_vpk: Option<String>,
    pub custom_anim_vpks: Vec<CustomAnimPack>,
    pub enable_preload: bool,
    pub patch_valve_rc: bool,
    pub disable_tracers: bool,
    pub hide_errors: bool,
    pub apply_spy_idle_fixes: bool,
    pub force_redecompile: bool,
    pub crowbar_path_override: Option<String>,
    pub use_x86_tools: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildProgressEvent {
    pub stage: String,
    pub step_index: u32,
    pub total_steps: u32,
    pub class_id: Option<String>,
    pub message: String,
    pub percent: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildLogEvent {
    pub level: String,
    pub line: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildResult {
    pub output_path: String,
    pub vpk_size_bytes: u64,
    pub classes_compiled: Vec<String>,
    pub warnings: Vec<String>,
    pub duration_ms: u64,
    pub replaced_existing: bool,
    pub valve_rc_patched: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompilerEnvInfo {
    pub studiomdl_path: Option<String>,
    pub studiomdl_arch: Option<String>,
    pub vpk_tool_path: Option<String>,
    pub vpk_tool_arch: Option<String>,
    pub crowbar_path: Option<String>,
    pub has_preload_assets: bool,
    pub has_spy_idle_fixes: bool,
    pub default_output_dir: Option<String>,
    pub valve_rc_conflicts: Vec<String>,
    pub existing_output_exists: bool,
    pub existing_output_locked: bool,
    pub custom_anim_conflicts: Vec<String>,
    pub detected_anim_packs: Vec<AnimVpkInfo>,
    pub output_priority_conflicts: Vec<String>,
    #[serde(default)]
    pub mastercomfig_detected: bool,
    #[serde(default)]
    pub casual_preloader_detected: bool,
    #[serde(default)]
    pub casual_preloader_sources: Vec<String>,
    #[serde(default)]
    pub casual_preloader_merged_studio: bool,
    #[serde(default)]
    pub recommended_autoexec_path: Option<String>,
    #[serde(default)]
    pub autoexec_block_installed: bool,
    #[serde(default)]
    pub autoexec_has_preload_exec: bool,
    #[serde(default)]
    pub other_studio_outputs: Vec<LegacyStudioOutput>,
    #[serde(default)]
    pub nested_custom_dirs: Vec<String>,
    #[serde(default)]
    pub decompile_cache_size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LegacyStudioOutput {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnimVpkInfo {
    pub path: String,
    pub name: String,
    pub classes: Vec<String>,
    #[serde(default)]
    pub incompatible_classes: Vec<String>,
    #[serde(default)]
    pub is_fixed_viewmodels: bool,
}

#[derive(Debug, Default)]
pub struct BuildRuntimeState {
    pub is_building: AtomicBool,
    pub cancel_flag: AtomicBool,
    pub active_pid: Mutex<Option<u32>>,
}

impl BuildRuntimeState {
    pub fn try_begin(&self) -> bool {
        if self
            .is_building
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            self.cancel_flag.store(false, Ordering::SeqCst);
            true
        } else {
            false
        }
    }

    pub fn finish(&self) {
        if let Ok(mut pid) = self.active_pid.lock() {
            *pid = None;
        }
        self.is_building.store(false, Ordering::SeqCst);
    }

    pub fn request_cancel(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
        if let Ok(pid_guard) = self.active_pid.lock() {
            if let Some(pid) = *pid_guard {
                kill_process_by_pid(pid);
            }
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel_flag.load(Ordering::SeqCst)
    }
}

#[cfg(windows)]
pub(crate) fn kill_process_by_pid(pid: u32) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let _ = std::process::Command::new("taskkill")
        .args(["/F", "/T", "/PID", &pid.to_string()])
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

#[cfg(not(windows))]
pub(crate) fn kill_process_by_pid(pid: u32) {
    let _ = std::process::Command::new("kill")
        .args(["-9", &pid.to_string()])
        .status();
}

pub struct BuildFinishGuard<'a> {
    state: &'a BuildRuntimeState,
}

impl<'a> BuildFinishGuard<'a> {
    pub fn new(state: &'a BuildRuntimeState) -> Self {
        Self { state }
    }
}

impl Drop for BuildFinishGuard<'_> {
    fn drop(&mut self) {
        self.state.finish();
    }
}
