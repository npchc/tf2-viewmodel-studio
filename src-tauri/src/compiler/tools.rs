use crate::compiler::BuildRuntimeState;
use crate::steam::{resolve_bin_tool, Tf2InstallInfo};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, OnceLock};

static TAURI_RESOURCE_DIR: OnceLock<PathBuf> = OnceLock::new();
static PROBE_SEQ: AtomicU64 = AtomicU64::new(0);

/// Stores Tauri's resolved `resource_dir()` once at app startup so bundled tools
/// are found reliably across NSIS/MSI/portable installs regardless of cwd.
pub fn set_resource_dir(dir: PathBuf) {
    let _ = TAURI_RESOURCE_DIR.set(dir);
}

#[derive(Debug, Clone)]
pub struct ResolvedTools {
    pub studiomdl_path: PathBuf,
    pub studiomdl_arch: String,
    pub vpk_tool_path: PathBuf,
    pub vpk_tool_arch: String,
    pub crowbar_path: PathBuf,
    pub preload_bsp: Option<PathBuf>,
    pub preload_cfg: Option<PathBuf>,
    pub spy_acr_idle_smd: Option<PathBuf>,
    pub spy_eternal_idle_smd: Option<PathBuf>,
}

fn candidate_asset_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(res_dir) = TAURI_RESOURCE_DIR.get() {
        roots.push(res_dir.clone());
        roots.push(res_dir.join("resources"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            roots.push(dir.join("resources"));
            roots.push(dir.to_path_buf());
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd.clone());
        roots.push(cwd.join("resources"));
        if let Some(parent) = cwd.parent() {
            roots.push(parent.to_path_buf());
        }
    }
    #[cfg(any(test, debug_assertions))]
    {
        // Compile-time manifest root (only in dev/test builds, never embedded into release).
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        roots.push(manifest_dir.join("resources"));
        if let Some(workspace_root) = manifest_dir.parent() {
            roots.push(workspace_root.to_path_buf());
        }
    }
    roots
}

pub fn is_ascii_path(path: &Path) -> bool {
    path.to_string_lossy().is_ascii()
}

#[cfg(windows)]
fn try_windows_short_path(path: &Path) -> Option<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};

    #[link(name = "kernel32")]
    extern "system" {
        fn GetShortPathNameW(lpsz_long_path: *const u16, lpsz_short_path: *mut u16, cch_buffer: u32) -> u32;
    }

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let needed = unsafe { GetShortPathNameW(wide.as_ptr(), std::ptr::null_mut(), 0) };
    if needed == 0 {
        return None;
    }
    let mut buf = vec![0u16; needed as usize];
    let written = unsafe { GetShortPathNameW(wide.as_ptr(), buf.as_mut_ptr(), needed) };
    if written == 0 || written >= needed {
        return None;
    }
    buf.truncate(written as usize);
    let short = PathBuf::from(OsString::from_wide(&buf));
    if is_ascii_path(&short) {
        Some(short)
    } else {
        None
    }
}

fn user_ascii_namespace() -> String {
    let raw = std::env::var("USERDOMAIN")
        .ok()
        .zip(std::env::var("USERNAME").ok())
        .map(|(d, u)| format!("{d}\\{u}"))
        .or_else(|| std::env::var("USERNAME").ok())
        .or_else(|| std::env::var("USER").ok())
        .unwrap_or_else(|| "default".to_string());
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in raw.as_bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("u_{hash:016x}")
}

fn ascii_fallback_candidates(app_subdir: &str) -> Vec<PathBuf> {
    let mut fallbacks = Vec::new();
    #[cfg(windows)]
    {
        let ns = user_ascii_namespace();
        if let Ok(pd) = std::env::var("ProgramData") {
            let p = PathBuf::from(pd)
                .join("tf2-viewmodel-studio")
                .join(&ns)
                .join(app_subdir);
            if is_ascii_path(&p) {
                fallbacks.push(p);
            }
        }
        if let Ok(sd) = std::env::var("SystemDrive") {
            let root = if sd.ends_with('\\') || sd.ends_with('/') {
                PathBuf::from(sd)
            } else {
                PathBuf::from(format!("{sd}\\"))
            };
            let p = root
                .join("tf2-viewmodel-studio")
                .join(&ns)
                .join(app_subdir);
            if is_ascii_path(&p) {
                fallbacks.push(p);
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = app_subdir;
    }
    fallbacks
}

/// Read-only resolution of an existing work/cache directory without creating folders or write probes.
pub fn resolve_ascii_work_dir_readonly(preferred: &Path, app_subdir: &str) -> PathBuf {
    if is_ascii_path(preferred) {
        return preferred.to_path_buf();
    }
    #[cfg(windows)]
    {
        if let Some(short) = try_windows_short_path(preferred) {
            return short;
        }
        for cand in ascii_fallback_candidates(app_subdir) {
            if cand.is_dir() {
                return cand;
            }
        }
    }
    let _ = app_subdir;
    preferred.to_path_buf()
}

fn dir_is_writable(dir: &Path) -> bool {
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    let seq = PROBE_SEQ.fetch_add(1, Ordering::Relaxed);
    let probe = dir.join(format!(".write_probe_{}_{seq}", std::process::id()));
    if fs::write(&probe, b"ok").is_ok() {
        let _ = fs::remove_file(&probe);
        true
    } else {
        false
    }
}

/// Returns an ASCII-safe writable directory for legacy Source SDK CLI tools
/// (`studiomdl.exe`, `vpk.exe`, `CrowbarDecompiler.exe`).
pub fn ensure_ascii_work_dir(preferred: &Path, app_subdir: &str) -> (PathBuf, Option<String>) {
    if is_ascii_path(preferred) {
        return (preferred.to_path_buf(), None);
    }

    #[cfg(windows)]
    {
        let _ = fs::create_dir_all(preferred);
        if let Some(short) = try_windows_short_path(preferred) {
            return (short, None);
        }

        for cand in ascii_fallback_candidates(app_subdir) {
            if dir_is_writable(&cand) {
                let note = format!(
                    "Path '{}' contains non-ASCII characters; using ASCII fallback '{}'.",
                    preferred.display(),
                    cand.display()
                );
                return (cand, Some(note));
            }
        }
    }
    let _ = app_subdir;

    let warn = format!(
        "Path '{}' contains non-ASCII characters and no ASCII fallback directory was writable. Legacy Source tools (studiomdl/Crowbar) may fail.",
        preferred.display()
    );
    (preferred.to_path_buf(), Some(warn))
}

fn find_first_file(rel_candidates: &[&str]) -> Option<PathBuf> {
    for root in candidate_asset_roots() {
        for rel in rel_candidates {
            let p = root.join(rel);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

pub fn find_crowbar_path(override_path: Option<&str>) -> Option<PathBuf> {
    if let Some(ov) = override_path {
        let trimmed = ov.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    find_first_file(&[
        "CrowbarDecompiler.exe",
        "horsies-viewmodel-editor/_dev/CrowbarDecompiler.exe",
        "tools/horsies-viewmodel-editor/_dev/CrowbarDecompiler.exe",
    ])
}

pub fn find_preload_assets() -> (Option<PathBuf>, Option<PathBuf>) {
    let bsp = find_first_file(&[
        "preload_files/maps/preload_room.bsp",
        "tools/horsies-viewmodel-editor/_dev/preload_files/maps/preload_room.bsp",
    ]);
    let cfg = find_first_file(&[
        "preload_files/cfg/horsies_viewmodel_editor/preloading.cfg",
        "tools/horsies-viewmodel-editor/_dev/preload_files/cfg/horsies_viewmodel_editor/preloading.cfg",
    ]);
    (bsp, cfg)
}

pub fn find_spy_idle_fixes() -> (Option<PathBuf>, Option<PathBuf>) {
    let acr = find_first_file(&[
        "extra_animation_fixes/acr_idle.smd",
        "tools/horsies-viewmodel-editor/_dev/extra_animation_fixes/acr_idle.smd",
    ]);
    let eternal = find_first_file(&[
        "extra_animation_fixes/eternal_idle.smd",
        "tools/horsies-viewmodel-editor/_dev/extra_animation_fixes/eternal_idle.smd",
    ]);
    (acr, eternal)
}

pub fn resolve_tools(
    install: &Tf2InstallInfo,
    crowbar_override: Option<&str>,
    prefer_x86: bool,
) -> Result<ResolvedTools, String> {
    let root = Path::new(&install.tf2_root);
    let (studiomdl_path, studiomdl_arch) = resolve_bin_tool(root, "studiomdl.exe", prefer_x86)
        .ok_or_else(|| "studiomdl.exe not found in TF2 bin/ or bin/x64/".to_string())?;
    let (vpk_tool_path, vpk_tool_arch) = resolve_bin_tool(root, "vpk.exe", prefer_x86)
        .ok_or_else(|| "vpk.exe not found in TF2 bin/ or bin/x64/".to_string())?;
    let crowbar_path = find_crowbar_path(crowbar_override).ok_or_else(|| {
        "CrowbarDecompiler.exe is required for VPK compilation and is not bundled. Download it from https://github.com/mrglaster/CrowbarDecompilerCMD and select it in Build Mod.".to_string()
    })?;
    let (preload_bsp, preload_cfg) = find_preload_assets();
    let (spy_acr_idle_smd, spy_eternal_idle_smd) = find_spy_idle_fixes();

    Ok(ResolvedTools {
        studiomdl_path,
        studiomdl_arch: studiomdl_arch.to_string(),
        vpk_tool_path,
        vpk_tool_arch: vpk_tool_arch.to_string(),
        crowbar_path,
        preload_bsp,
        preload_cfg,
        spy_acr_idle_smd,
        spy_eternal_idle_smd,
    })
}

/// Temporarily renames `%APPDATA%\CrowbarDecompiler 0.71\Crowbar Settings.xml`
/// so user GUI settings never corrupt CLI decompilation, and always restores it on Drop.
pub struct CrowbarSettingsGuard {
    original: Option<PathBuf>,
    backup: Option<PathBuf>,
}

impl CrowbarSettingsGuard {
    pub fn acquire() -> Self {
        #[cfg(windows)]
        {
            if let Ok(appdata) = std::env::var("APPDATA") {
                let dir = PathBuf::from(appdata).join("CrowbarDecompiler 0.71");
                return Self::acquire_in_dir(&dir);
            }
        }
        Self {
            original: None,
            backup: None,
        }
    }

    fn acquire_in_dir(dir: &Path) -> Self {
        let original = dir.join("Crowbar Settings.xml");
        let default_backup = dir.join("Crowbar Settings Backup.xml");

        // Recover an orphaned backup left behind by a previous hard crash.
        if !original.exists() && default_backup.is_file() {
            let _ = fs::rename(&default_backup, &original);
        }

        if original.is_file() {
            let backup = if !default_backup.exists() {
                default_backup
            } else {
                // Both exist (user may have reconfigured Crowbar after a crash):
                // use a unique backup name so we never collide on PID reuse or overwrite user settings.
                let seq = PROBE_SEQ.fetch_add(1, Ordering::Relaxed);
                let nanos = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                dir.join(format!(
                    "Crowbar Settings Backup.{}.{nanos}_{seq}.xml",
                    std::process::id()
                ))
            };
            if !backup.exists() && fs::rename(&original, &backup).is_ok() {
                return Self {
                    original: Some(original),
                    backup: Some(backup),
                };
            }
        }
        Self {
            original: None,
            backup: None,
        }
    }
}

fn decode_process_line(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim_end().to_string()
}

fn spawn_lossy_reader<R: std::io::Read + Send + 'static>(
    stream: R,
    tx: mpsc::Sender<(String, bool)>,
    is_err: bool,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stream);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf) {
                Ok(0) => break,
                Ok(_) => {
                    let line = decode_process_line(&buf);
                    if !line.is_empty() {
                        let _ = tx.send((line, is_err));
                    }
                }
                Err(_) => break,
            }
        }
    })
}

impl Drop for CrowbarSettingsGuard {
    fn drop(&mut self) {
        if let (Some(orig), Some(bak)) = (self.original.take(), self.backup.take()) {
            if bak.exists() {
                if orig.exists() {
                    let _ = fs::remove_file(&orig);
                }
                let _ = fs::rename(&bak, &orig);
            }
        }
    }
}

#[derive(Debug)]
pub struct ProcessOutput {
    pub status_code: Option<i32>,
    pub lines: Vec<(String, bool)>, // (line, is_stderr)
}

/// Spawns an external tool with no visible console window on Windows,
/// streams stdout/stderr lines via `on_line`, and respects `build_state.cancel_flag`.
pub fn run_process_streaming<F>(
    exe: &Path,
    args: &[String],
    cwd: Option<&Path>,
    build_state: Option<&BuildRuntimeState>,
    mut on_line: F,
) -> Result<ProcessOutput, String>
where
    F: FnMut(&str, bool),
{
    if let Some(st) = build_state {
        if st.is_cancelled() {
            return Err("Build cancelled by user.".to_string());
        }
    }

    let mut cmd = Command::new(exe);
    cmd.args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start {}: {e}", exe.display()))?;

    if let Some(st) = build_state {
        let pid = child.id();
        if let Ok(mut slot) = st.active_pid.lock() {
            *slot = Some(pid);
        }
        if st.is_cancelled() {
            crate::compiler::kill_process_by_pid(pid);
        }
    }

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let (tx, rx) = mpsc::channel::<(String, bool)>();
    let mut readers = Vec::new();

    if let Some(out) = stdout {
        readers.push(spawn_lossy_reader(out, tx.clone(), false));
    }
    if let Some(err) = stderr {
        readers.push(spawn_lossy_reader(err, tx.clone(), true));
    }
    drop(tx);

    let mut lines = Vec::new();
    while let Ok((line, is_err)) = rx.recv() {
        on_line(&line, is_err);
        lines.push((line, is_err));
    }

    let status = child
        .wait()
        .map_err(|e| format!("Failed waiting for {}: {e}", exe.display()))?;

    for r in readers {
        let _ = r.join();
    }

    if let Some(st) = build_state {
        if let Ok(mut slot) = st.active_pid.lock() {
            *slot = None;
        }
        if st.is_cancelled() {
            return Err("Build cancelled by user.".to_string());
        }
    }

    Ok(ProcessOutput {
        status_code: status.code(),
        lines,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_process_line_keeps_non_utf8_bytes() {
        // Windows-1251 bytes for "Ошибка" + CRLF
        let raw = [0xCE, 0xF8, 0xE8, 0xE1, 0xEA, 0xE0, b':', b' ', b'1', b'\r', b'\n'];
        let decoded = decode_process_line(&raw);
        assert!(decoded.ends_with(": 1"));
        assert!(!decoded.is_empty());
    }

    #[test]
    fn crowbar_settings_guard_recovers_orphan_backup_and_preserves_new_settings() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("tf2vm_crowbar_guard_{}_{nanos}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let orig = dir.join("Crowbar Settings.xml");
        let bak = dir.join("Crowbar Settings Backup.xml");

        // Case 1: orphan backup without original should be restored before acquiring.
        fs::write(&bak, b"recovered").unwrap();
        {
            let _g = CrowbarSettingsGuard::acquire_in_dir(&dir);
            assert!(!orig.exists());
            fs::write(&orig, b"cli_temp").unwrap();
        }
        assert_eq!(fs::read(&orig).unwrap(), b"recovered");
        assert!(!bak.exists());

        // Case 2: both original and stale backup exist; keep user's current original on drop.
        fs::write(&bak, b"stale_crash_backup").unwrap();
        fs::write(&orig, b"fresh_user_settings").unwrap();
        {
            let _g = CrowbarSettingsGuard::acquire_in_dir(&dir);
            assert!(!orig.exists());
            fs::write(&orig, b"cli_temp_2").unwrap();
        }
        assert_eq!(fs::read(&orig).unwrap(), b"fresh_user_settings");
        assert_eq!(fs::read(&bak).unwrap(), b"stale_crash_backup");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bundled_release_assets_are_discoverable() {
        let (bsp, cfg) = find_preload_assets();
        assert!(bsp.is_some());
        assert!(cfg.is_some());
        // External tools live under gitignored `tools/` in local dev environments only.
        let has_local_tools = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .map(|root| root.join("tools/horsies-viewmodel-editor/_dev/CrowbarDecompiler.exe").is_file())
            .unwrap_or(false);
        if has_local_tools {
            assert!(find_crowbar_path(None).is_some());
            let (acr, eternal) = find_spy_idle_fixes();
            assert!(acr.is_some());
            assert!(eternal.is_some());
        }
    }
}
