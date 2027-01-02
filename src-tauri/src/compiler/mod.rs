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
pub const STUDIO_MANIFEST_PATH: &str = "tf2vm_manifest.json";
pub const STUDIO_MANIFEST_SCHEMA_VERSION: u32 = 1;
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
    #[serde(default)]
    pub replace_previous_paths: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ClassSourceKind {
    Stock,
    Fixed,
    Custom,
    CustomHub,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SkippedPackInfo {
    pub name: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ClassBuildSource {
    pub class_id: String,
    pub source_kind: ClassSourceKind,
    pub source_name: String,
    pub source_path: Option<String>,
    #[serde(default)]
    pub skipped_packs: Vec<SkippedPackInfo>,
    #[serde(default)]
    pub modified_groups: usize,
    #[serde(default)]
    pub standalone_models: Vec<String>,
    #[serde(default)]
    pub hub_sub_mdl_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ManifestBuildOptions {
    pub enable_preload: bool,
    pub patch_valve_rc: bool,
    pub disable_tracers: bool,
    pub hide_errors: bool,
    pub apply_spy_idle_fixes: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BuildManifest {
    pub schema_version: u32,
    pub studio_version: String,
    pub built_at_utc: String,
    pub output_vpk_name: String,
    pub classes: Vec<ClassBuildSource>,
    #[serde(default)]
    pub standalone_models: Vec<String>,
    #[serde(default)]
    pub hub_sub_mdls: Vec<String>,
    pub options: ManifestBuildOptions,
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
    #[serde(default)]
    pub class_sources: Vec<ClassBuildSource>,
    #[serde(default)]
    pub removed_previous_paths: Vec<String>,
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
    pub replaceable_studio_outputs: Vec<LegacyStudioOutput>,
    #[serde(default)]
    pub output_in_custom_dir: bool,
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

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildStatusSnapshot {
    pub run_id: u64,
    pub is_building: bool,
    pub last_progress: Option<BuildProgressEvent>,
    pub last_result: Option<BuildResult>,
    pub last_error: Option<String>,
}

#[derive(Debug, Default)]
struct BuildStatusInner {
    run_id: u64,
    last_progress: Option<BuildProgressEvent>,
    last_result: Option<BuildResult>,
    last_error: Option<String>,
}

#[derive(Debug, Default)]
pub struct BuildRuntimeState {
    pub is_building: AtomicBool,
    pub cancel_flag: AtomicBool,
    pub active_pid: Mutex<Option<u32>>,
    status: Mutex<BuildStatusInner>,
}

impl BuildRuntimeState {
    pub fn try_begin(&self) -> bool {
        self.begin_run().is_some()
    }

    pub fn begin_run(&self) -> Option<u64> {
        if self
            .is_building
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            self.cancel_flag.store(false, Ordering::SeqCst);
            let mut inner = self.status.lock().unwrap_or_else(|e| e.into_inner());
            inner.run_id = inner.run_id.wrapping_add(1).max(1);
            inner.last_progress = None;
            inner.last_result = None;
            inner.last_error = None;
            Some(inner.run_id)
        } else {
            None
        }
    }

    pub fn record_progress(&self, run_id: u64, ev: &BuildProgressEvent) {
        let mut inner = self.status.lock().unwrap_or_else(|e| e.into_inner());
        if inner.run_id == run_id {
            inner.last_progress = Some(ev.clone());
        }
    }

    pub fn record_done(&self, run_id: u64, result: &BuildResult) {
        {
            let mut inner = self.status.lock().unwrap_or_else(|e| e.into_inner());
            if inner.run_id == run_id {
                inner.last_result = Some(result.clone());
                inner.last_error = None;
            }
        }
        self.finish();
    }

    pub fn record_error(&self, run_id: u64, err: String) {
        {
            let mut inner = self.status.lock().unwrap_or_else(|e| e.into_inner());
            if inner.run_id == run_id {
                inner.last_result = None;
                inner.last_error = Some(err);
            }
        }
        self.finish();
    }

    pub fn ensure_settled(&self, run_id: u64, fallback_error: &str) {
        let needs_error = {
            let mut inner = self.status.lock().unwrap_or_else(|e| e.into_inner());
            if inner.run_id == run_id && inner.last_result.is_none() && inner.last_error.is_none() {
                inner.last_error = Some(fallback_error.to_string());
                true
            } else {
                false
            }
        };
        if needs_error {
            self.finish();
        }
    }

    pub fn snapshot(&self) -> BuildStatusSnapshot {
        let inner = self.status.lock().unwrap_or_else(|e| e.into_inner());
        BuildStatusSnapshot {
            run_id: inner.run_id,
            is_building: self.is_building.load(Ordering::SeqCst),
            last_progress: inner.last_progress.clone(),
            last_result: inner.last_result.clone(),
            last_error: inner.last_error.clone(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_runtime_state_tracks_run_id_and_settlement() {
        let state = BuildRuntimeState::default();
        let initial = state.snapshot();
        assert_eq!(initial.run_id, 0);
        assert!(!initial.is_building);

        let run1 = state.begin_run().expect("start run 1");
        assert_eq!(run1, 1);
        assert!(state.begin_run().is_none(), "second concurrent run must fail");

        let prog = BuildProgressEvent {
            stage: "install".into(),
            step_index: 5,
            total_steps: 6,
            class_id: None,
            message: "Installing".into(),
            percent: 98.0,
        };
        state.record_progress(run1, &prog);
        let mid = state.snapshot();
        assert!(mid.is_building);
        assert_eq!(mid.last_progress.as_ref().map(|p| p.percent), Some(98.0));

        let res = BuildResult {
            output_path: "test.vpk".into(),
            vpk_size_bytes: 1234,
            classes_compiled: vec!["scout".into()],
            warnings: vec![],
            duration_ms: 42,
            replaced_existing: false,
            valve_rc_patched: false,
            class_sources: vec![],
            removed_previous_paths: vec![],
        };
        state.record_done(run1, &res);
        let done = state.snapshot();
        assert!(!done.is_building);
        assert_eq!(done.run_id, run1);
        assert!(done.last_result.is_some());
        assert!(done.last_error.is_none());

        let run2 = state.begin_run().expect("start run 2");
        assert_eq!(run2, 2);
        assert!(state.snapshot().last_result.is_none());
        state.ensure_settled(run2, "unexpected panic");
        let panicked = state.snapshot();
        assert!(!panicked.is_building);
        assert_eq!(panicked.last_error.as_deref(), Some("unexpected panic"));
    }
}
