use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tf2InstallInfo {
    pub tf2_root: String,
    pub tf_dir: String,
    pub has_misc_vpk: bool,
    pub has_textures_vpk: bool,
    pub has_studiomdl: bool,
    pub has_vpk_tool: bool,
    pub studiomdl_path: Option<String>,
    pub studiomdl_arch: Option<String>,
    pub vpk_tool_path: Option<String>,
    pub vpk_tool_arch: Option<String>,
    pub custom_vpks: Vec<String>,
    pub custom_dirs: Vec<String>,
}

/// Resolves a Valve SDK binary inside `<tf2_root>/bin/x64` or `<tf2_root>/bin`.
pub fn resolve_bin_tool(root: &Path, exe_name: &str, prefer_x86: bool) -> Option<(PathBuf, &'static str)> {
    let x64 = root.join("bin").join("x64").join(exe_name);
    let x86 = root.join("bin").join(exe_name);
    let order = if prefer_x86 {
        [(x86, "x86"), (x64, "x64")]
    } else {
        [(x64, "x64"), (x86, "x86")]
    };
    for (path, arch) in order {
        if path.is_file() {
            return Some((path, arch));
        }
    }
    None
}

/// Returns true if an existing file cannot be opened for write due to a sharing/lock violation
/// (e.g. held open by TF2). Distinct from read-only attributes or ACL permission denials.
pub fn is_file_locked(path: &Path) -> bool {
    if !path.exists() {
        return false;
    }
    match fs::OpenOptions::new().write(true).append(true).open(path) {
        Ok(_) => false,
        Err(e) => {
            #[cfg(windows)]
            {
                // ERROR_SHARING_VIOLATION (32) / ERROR_LOCK_VIOLATION (33)
                matches!(e.raw_os_error(), Some(32) | Some(33))
            }
            #[cfg(not(windows))]
            {
                let _ = e;
                false
            }
        }
    }
}

/// Validates a candidate TF2 root directory (the folder containing `tf/`).
pub fn inspect_tf2_root(root: &Path) -> Option<Tf2InstallInfo> {
    let tf_dir = root.join("tf");
    let misc_vpk = tf_dir.join("tf2_misc_dir.vpk");
    let textures_vpk = tf_dir.join("tf2_textures_dir.vpk");

    if !misc_vpk.is_file() {
        return None;
    }

    let studiomdl = resolve_bin_tool(root, "studiomdl.exe", false);
    let vpk_tool = resolve_bin_tool(root, "vpk.exe", false);
    let has_studiomdl = studiomdl.is_some();
    let has_vpk_tool = vpk_tool.is_some();

    let mut custom_vpks = Vec::new();
    let mut custom_dirs = Vec::new();
    let custom_dir = tf_dir.join("custom");
    if let Ok(entries) = fs::read_dir(&custom_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                let lower = name.to_ascii_lowercase();
                if p.is_file() && lower.ends_with(".vpk") && !is_vpk_data_chunk(&lower) {
                    custom_vpks.push(name.to_string());
                } else if p.is_dir() && lower != "workshop" {
                    custom_dirs.push(name.to_string());
                }
            }
        }
    }
    custom_vpks.sort_by(|a, b| crate::vpk_fs::compare_custom_names(a, b));
    custom_dirs.sort_by(|a, b| crate::vpk_fs::compare_custom_names(a, b));

    Some(Tf2InstallInfo {
        tf2_root: root.to_string_lossy().replace('\\', "/"),
        tf_dir: tf_dir.to_string_lossy().replace('\\', "/"),
        has_misc_vpk: true,
        has_textures_vpk: textures_vpk.is_file(),
        has_studiomdl,
        has_vpk_tool,
        studiomdl_path: studiomdl.as_ref().map(|(p, _)| p.to_string_lossy().replace('\\', "/")),
        studiomdl_arch: studiomdl.as_ref().map(|(_, a)| (*a).to_string()),
        vpk_tool_path: vpk_tool.as_ref().map(|(p, _)| p.to_string_lossy().replace('\\', "/")),
        vpk_tool_arch: vpk_tool.as_ref().map(|(_, a)| (*a).to_string()),
        custom_vpks,
        custom_dirs,
    })
}

pub fn is_vpk_data_chunk(lower_filename: &str) -> bool {
    // Matches *_000.vpk .. *_999.vpk (multi-part data chunks, not directory indexes)
    if let Some(stem) = lower_filename.strip_suffix(".vpk") {
        if stem.len() >= 4 {
            let suffix = &stem[stem.len() - 4..];
            let bytes = suffix.as_bytes();
            return bytes[0] == b'_'
                && bytes[1].is_ascii_digit()
                && bytes[2].is_ascii_digit()
                && bytes[3].is_ascii_digit();
        }
    }
    false
}

/// Attempts to locate the Team Fortress 2 installation automatically.
pub fn detect_tf2_install() -> Option<Tf2InstallInfo> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;

        if let Ok(hkcu) = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam") {
            if let Ok(steam_path) = hkcu.get_value::<String, _>("SteamPath") {
                let steam_root = PathBuf::from(&steam_path);
                candidates.push(steam_root.join("steamapps/common/Team Fortress 2"));

                // Parse libraryfolders.vdf for additional Steam library drives (lossy for non-UTF-8 paths)
                let lib_vdf = steam_root.join("steamapps/libraryfolders.vdf");
                if let Ok(bytes) = fs::read(lib_vdf) {
                    let content = String::from_utf8_lossy(&bytes);
                    for lib_path in extract_vdf_paths(&content) {
                        candidates.push(lib_path.join("steamapps/common/Team Fortress 2"));
                    }
                }
            }
        }

        for drive in ['C', 'D', 'E', 'F', 'G'] {
            candidates.push(PathBuf::from(format!(
                "{drive}:/Program Files (x86)/Steam/steamapps/common/Team Fortress 2"
            )));
            candidates.push(PathBuf::from(format!(
                "{drive}:/SteamLibrary/steamapps/common/Team Fortress 2"
            )));
            candidates.push(PathBuf::from(format!(
                "{drive}:/Games/Steam/steamapps/common/Team Fortress 2"
            )));
        }
    }

    #[cfg(not(windows))]
    {
        if let Ok(home) = std::env::var("HOME") {
            let h = PathBuf::from(home);
            candidates.push(h.join(".steam/steam/steamapps/common/Team Fortress 2"));
            candidates.push(h.join(".local/share/Steam/steamapps/common/Team Fortress 2"));
        }
    }

    let mut seen = HashSet::new();
    for cand in candidates {
        let key = cand.to_string_lossy().to_ascii_lowercase().replace('\\', "/");
        if !seen.insert(key) {
            continue;
        }
        if let Some(info) = inspect_tf2_root(&cand) {
            return Some(info);
        }
    }

    None
}

fn extract_vdf_paths(vdf_content: &str) -> Vec<PathBuf> {
    let mut results = Vec::new();
    for line in vdf_content.lines() {
        let trimmed = line.trim();
        // Look for `"path"  "D:\\SteamLibrary"`
        if let Some(rest) = trimmed.strip_prefix("\"path\"") {
            let rest = rest.trim();
            if let Some(inner) = rest.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
                let unescaped = inner.replace("\\\\", "/");
                results.push(PathBuf::from(unescaped));
            }
        }
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vpk_chunk_detection() {
        assert!(is_vpk_data_chunk("tf2_misc_000.vpk"));
        assert!(is_vpk_data_chunk("tf2_textures_014.vpk"));
        assert!(!is_vpk_data_chunk("tf2_misc_dir.vpk"));
        assert!(!is_vpk_data_chunk("fixed_viewmodels.vpk"));
    }

    #[test]
    fn test_detect_local_tf2() {
        if let Some(info) = detect_tf2_install() {
            assert!(info.has_misc_vpk);
            assert!(info.has_textures_vpk);
            println!("Detected TF2 at: {}", info.tf2_root);
        }
    }
}
