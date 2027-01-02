use crate::steam::is_vpk_data_chunk;
use byteorder::{LittleEndian, ReadBytesExt};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use thiserror::Error;

const VPK_SIGNATURE: u32 = 0x55aa1234;
const VPK_EMBEDDED_ARCHIVE_INDEX: u16 = 0x7fff;

#[derive(Debug, Error)]
pub enum VpkError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid VPK signature: 0x{0:08x}")]
    InvalidSignature(u32),
    #[error("Unsupported VPK version: {0}")]
    UnsupportedVersion(u32),
    #[error("Invalid VPK entry terminator: 0x{0:04x}")]
    InvalidTerminator(u16),
    #[error("File not found in VPK filesystem: {0}")]
    NotFound(String),
}

#[derive(Debug, Clone)]
struct VpkEntry {
    archive_index: u16,
    entry_offset: u32,
    entry_length: u32,
    preload_data: Vec<u8>,
}

#[derive(Debug)]
pub struct VpkArchive {
    pub label: String,
    dir_path: PathBuf,
    archive_prefix: Option<PathBuf>,
    embedded_data_offset: u64,
    entries: HashMap<String, VpkEntry>,
}

impl VpkArchive {
    pub fn open(dir_path: &Path, label: String) -> Result<Self, VpkError> {
        let mut file = File::open(dir_path)?;
        let sig = file.read_u32::<LittleEndian>()?;
        if sig != VPK_SIGNATURE {
            return Err(VpkError::InvalidSignature(sig));
        }

        let version = file.read_u32::<LittleEndian>()?;
        let tree_size = file.read_u32::<LittleEndian>()?;
        let header_size: u64 = match version {
            1 => 12,
            2 => {
                // Skip file_data_section_size, archive_md5, other_md5, signature_section
                let mut extra = [0u8; 16];
                file.read_exact(&mut extra)?;
                28
            }
            other => return Err(VpkError::UnsupportedVersion(other)),
        };

        let mut tree_buf = vec![0u8; tree_size as usize];
        file.read_exact(&mut tree_buf)?;

        let mut cursor = Cursor::new(tree_buf.as_slice());
        let mut entries = HashMap::new();

        loop {
            let ext = read_cstr(&mut cursor)?;
            if ext.is_empty() {
                break;
            }
            loop {
                let path = read_cstr(&mut cursor)?;
                if path.is_empty() {
                    break;
                }
                loop {
                    let name = read_cstr(&mut cursor)?;
                    if name.is_empty() {
                        break;
                    }

                    let _crc = cursor.read_u32::<LittleEndian>()?;
                    let preload_bytes = cursor.read_u16::<LittleEndian>()?;
                    let archive_index = cursor.read_u16::<LittleEndian>()?;
                    let entry_offset = cursor.read_u32::<LittleEndian>()?;
                    let entry_length = cursor.read_u32::<LittleEndian>()?;
                    let terminator = cursor.read_u16::<LittleEndian>()?;
                    if terminator != 0xffff {
                        return Err(VpkError::InvalidTerminator(terminator));
                    }

                    let mut preload_data = vec![0u8; preload_bytes as usize];
                    if preload_bytes > 0 {
                        cursor.read_exact(&mut preload_data)?;
                    }

                    let full_path = if path == " " || path.is_empty() {
                        format!("{name}.{ext}")
                    } else {
                        format!("{path}/{name}.{ext}")
                    };
                    let norm = normalize_vpk_path(&full_path);

                    entries.insert(
                        norm,
                        VpkEntry {
                            archive_index,
                            entry_offset,
                            entry_length,
                            preload_data,
                        },
                    );
                }
            }
        }

        let archive_prefix = dir_path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| {
                if n.len() > 8 && n[n.len() - 8..].eq_ignore_ascii_case("_dir.vpk") {
                    Some(&n[..n.len() - 8])
                } else {
                    None
                }
            })
            .map(|stem| dir_path.with_file_name(stem));

        Ok(Self {
            label,
            dir_path: dir_path.to_path_buf(),
            archive_prefix,
            embedded_data_offset: header_size + tree_size as u64,
            entries,
        })
    }

    pub fn contains(&self, norm_path: &str) -> bool {
        self.entries.contains_key(norm_path)
    }

    pub fn read_entry(&self, norm_path: &str) -> Result<Vec<u8>, VpkError> {
        let entry = self
            .entries
            .get(norm_path)
            .ok_or_else(|| VpkError::NotFound(norm_path.to_string()))?;

        let mut out = Vec::with_capacity(entry.preload_data.len() + entry.entry_length as usize);
        out.extend_from_slice(&entry.preload_data);

        if entry.entry_length > 0 {
            let (target_path, offset) = if entry.archive_index == VPK_EMBEDDED_ARCHIVE_INDEX {
                (
                    self.dir_path.clone(),
                    self.embedded_data_offset + entry.entry_offset as u64,
                )
            } else {
                let prefix = self.archive_prefix.as_ref().ok_or_else(|| {
                    VpkError::NotFound(format!(
                        "{norm_path} (missing multi-part archive prefix)"
                    ))
                })?;
                let chunk_path = PathBuf::from(format!(
                    "{}_{:03}.vpk",
                    prefix.to_string_lossy(),
                    entry.archive_index
                ));
                (chunk_path, entry.entry_offset as u64)
            };

            let mut f = File::open(&target_path)?;
            f.seek(SeekFrom::Start(offset))?;
            let start = out.len();
            out.resize(start + entry.entry_length as usize, 0);
            f.read_exact(&mut out[start..])?;
        }

        Ok(out)
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(|s| s.as_str())
    }

    /// Detects VPKs compiled strictly by TF2 Viewmodel Studio or original Horsie's Viewmodel Editor
    /// regardless of filename, without ever blacklisting Casual Preloader or merged multi-mod packs.
    pub fn is_studio_output(&self) -> bool {
        let file_name = self
            .dir_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if is_casual_preloader_name(file_name) {
            return false;
        }
        let (allowed_sub_stems, has_valid_manifest) = self.read_manifest_allowed_sub_mdls();
        if self
            .entries
            .keys()
            .any(|k| !is_allowed_studio_entry(k, &allowed_sub_stems))
        {
            return false;
        }
        if has_valid_manifest {
            return true;
        }
        if let Some(entry) = self.entries.get("readme.txt") {
            let total_len = entry.preload_data.len() + entry.entry_length as usize;
            if total_len <= 16384 {
                if let Ok(bytes) = self.read_entry("readme.txt") {
                    let text = String::from_utf8_lossy(&bytes);
                    if text.contains(crate::compiler::STUDIO_VPK_MARKER)
                        || is_legacy_horsie_readme(&text)
                    {
                        return true;
                    }
                }
            }
        }
        // Fallback fingerprint for renamed legacy Horsie outputs (unique pair of preload files).
        self.entries.contains_key("cfg/horsies_viewmodel_editor/preloading.cfg")
            && self.entries.contains_key("maps/preload_room.bsp")
    }

    fn read_manifest_allowed_sub_mdls(&self) -> (std::collections::HashSet<String>, bool) {
        let Some(entry) = self.entries.get(crate::compiler::STUDIO_MANIFEST_PATH) else {
            return (std::collections::HashSet::new(), false);
        };
        let total_len = entry.preload_data.len() + entry.entry_length as usize;
        if total_len > 512 * 1024 {
            return (std::collections::HashSet::new(), false);
        }
        let Ok(bytes) = self.read_entry(crate::compiler::STUDIO_MANIFEST_PATH) else {
            return (std::collections::HashSet::new(), false);
        };
        let text = String::from_utf8_lossy(&bytes);
        match parse_manifest_allowed_sub_mdls(&text) {
            Some(stems) => (stems, true),
            None => (std::collections::HashSet::new(), false),
        }
    }

    /// Returns true when the archive contains files that TF2 Viewmodel Studio / Horsie never emit
    /// (e.g. merged Casual Preloader outputs, custom weapons, materials, scripts, or particles).
    pub fn has_non_studio_content(&self) -> bool {
        let (allowed_sub_stems, _) = self.read_manifest_allowed_sub_mdls();
        self.entries
            .keys()
            .any(|k| !is_allowed_studio_entry(k, &allowed_sub_stems))
    }

    /// Returns true when this archive carries Studio/Horsie's `readme.txt` marker or preload pair
    /// (even if merged inside a Casual Preloader archive).
    pub fn contains_studio_marker_or_preload(&self) -> bool {
        if let Some(entry) = self.entries.get("readme.txt") {
            let total_len = entry.preload_data.len() + entry.entry_length as usize;
            if total_len <= 16384 {
                if let Ok(bytes) = self.read_entry("readme.txt") {
                    let text = String::from_utf8_lossy(&bytes);
                    if text.contains(crate::compiler::STUDIO_VPK_MARKER)
                        || is_legacy_horsie_readme(&text)
                    {
                        return true;
                    }
                }
            }
        }
        self.entries
            .contains_key("cfg/horsies_viewmodel_editor/preloading.cfg")
            && self.entries.contains_key("maps/preload_room.bsp")
    }
}

fn known_standalone_vmodel_stems() -> &'static [String] {
    static STEMS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    STEMS.get_or_init(|| {
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for cls in crate::horsie::catalog::build_horsie_catalog() {
            for grp in cls.groups {
                for rel in grp.standalone_v_models {
                    let norm = normalize_vpk_path(&rel);
                    if let Some(stem) = norm.strip_suffix(".mdl") {
                        if seen.insert(stem.to_string()) {
                            out.push(stem.to_string());
                        }
                    }
                }
            }
        }
        out
    })
}

fn parse_manifest_allowed_sub_mdls(raw: &str) -> Option<std::collections::HashSet<String>> {
    let manifest: crate::compiler::BuildManifest = serde_json::from_str(raw).ok()?;
    if manifest.schema_version != crate::compiler::STUDIO_MANIFEST_SCHEMA_VERSION {
        return None;
    }
    let mut stems = std::collections::HashSet::new();
    for rel in manifest.hub_sub_mdls {
        let norm = normalize_vpk_path(&rel);
        if norm.is_empty()
            || norm.starts_with('/')
            || norm.contains(':')
            || norm.split('/').any(|seg| seg == "..")
        {
            continue;
        }
        if let Some(stem) = norm.strip_prefix("models/").and_then(|_| norm.strip_suffix(".mdl")) {
            stems.insert(stem.to_string());
        }
    }
    Some(stems)
}

fn is_model_asset_for_stem(norm_path: &str, stem: &str) -> bool {
    let Some(rest) = norm_path.strip_prefix(stem) else {
        return false;
    };
    matches!(rest, ".mdl" | ".ani" | ".vvd" | ".phy")
        || (rest.starts_with('.') && rest.ends_with(".vtx") && !rest.contains('/'))
}

/// Returns true for known Casual Preloader / QuickPrecache archive names (current and legacy).
pub fn is_casual_preloader_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    if lower.starts_with("_casual_preloader") || lower.starts_with("_quickprecache") {
        return true;
    }
    const LEGACY_PRELOADER_NAMES: &[&str] = &[
        "_wermware_2025.vpk",
        "_fragaholic_config.vpk",
        "_cuekicuttersolution.vpk",
        "_meow_meow_meow_sad_song_1_hour_compilation.vpk",
        "_pls_answer_my_email_eric.vpk",
        "_subject_line_very_potential_likely_bad_thing_tf2.vpk",
        "_go_spin_the_badge.vpk",
        "_4_year_ban_for_this_btw.vpk",
        "_rgl_anti_anticheat.vpk",
    ];
    LEGACY_PRELOADER_NAMES.contains(&lower.as_str())
}

fn is_allowed_studio_entry(
    norm_path: &str,
    allowed_sub_stems: &std::collections::HashSet<String>,
) -> bool {
    if norm_path == "readme.txt"
        || norm_path == crate::compiler::STUDIO_MANIFEST_PATH
        || norm_path == "cfg/valve.rc"
        || norm_path == "maps/preload_room.bsp"
        || norm_path == "sound/sound.cache"
        || norm_path.starts_with("cfg/horsies_viewmodel_editor/")
    {
        return true;
    }
    if let Some(rest) = norm_path.strip_prefix("models/weapons/c_models/") {
        if !rest.contains('/') {
            let is_class_anim = ANIM_CLASS_MAP.iter().any(|(_, rel)| {
                let stem = rel.strip_suffix(".mdl").unwrap_or("");
                !stem.is_empty() && is_model_asset_for_stem(norm_path, stem)
            });
            if is_class_anim {
                return true;
            }
        }
    }
    if known_standalone_vmodel_stems()
        .iter()
        .any(|stem| is_model_asset_for_stem(norm_path, stem))
    {
        return true;
    }
    if norm_path.starts_with("models/")
        && allowed_sub_stems
            .iter()
            .any(|stem| is_model_asset_for_stem(norm_path, stem))
    {
        return true;
    }
    false
}

fn dir_has_non_studio_content(
    root: &Path,
    dir: &Path,
    allowed_sub_stems: &std::collections::HashSet<String>,
) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if dir_has_non_studio_content(root, &p, allowed_sub_stems) {
                return true;
            }
        } else if p.is_file() {
            if let Ok(rel) = p.strip_prefix(root) {
                let norm = normalize_vpk_path(&rel.to_string_lossy());
                if !is_allowed_studio_entry(&norm, allowed_sub_stems) {
                    return true;
                }
            }
        }
    }
    false
}

fn is_legacy_horsie_readme(text: &str) -> bool {
    let lower = text.trim_start().to_ascii_lowercase();
    let marker = crate::compiler::HORSIE_LEGACY_MARKER.to_ascii_lowercase();
    if lower.starts_with(&marker) {
        return true;
    }
    // Avoid false-positives on third-party packs saying "Compatible with Horsie's Viewmodel Editor".
    lower.contains("compiled with horsie's viewmodel editor")
        || lower.contains("generated by horsie's viewmodel editor")
        || lower.contains("created with horsie's viewmodel editor")
        || lower.contains("horsie's viewmodel editor v")
}

/// Checks if a loose `tf/custom/<dir>` folder was emitted strictly by TF2 Viewmodel Studio
/// or original Horsie's Viewmodel Editor.
pub fn is_studio_output_dir(dir: &Path) -> bool {
    let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if is_casual_preloader_name(name) {
        return false;
    }
    let manifest_path = dir.join(crate::compiler::STUDIO_MANIFEST_PATH);
    let (allowed_sub_stems, has_valid_manifest) = match fs::metadata(&manifest_path) {
        Ok(meta) if meta.is_file() && meta.len() <= 512 * 1024 => {
            match fs::read_to_string(&manifest_path)
                .ok()
                .and_then(|raw| parse_manifest_allowed_sub_mdls(&raw))
            {
                Some(stems) => (stems, true),
                None => (std::collections::HashSet::new(), false),
            }
        }
        _ => (std::collections::HashSet::new(), false),
    };
    if dir_has_non_studio_content(dir, dir, &allowed_sub_stems) {
        return false;
    }
    if has_valid_manifest {
        return true;
    }
    let readme = dir.join("readme.txt");
    if let Ok(meta) = fs::metadata(&readme) {
        if meta.is_file() && meta.len() <= 16384 {
            if let Ok(bytes) = fs::read(&readme) {
                let text = String::from_utf8_lossy(&bytes);
                if text.contains(crate::compiler::STUDIO_VPK_MARKER)
                    || is_legacy_horsie_readme(&text)
                {
                    return true;
                }
            }
        }
    }
    dir.join("cfg/horsies_viewmodel_editor/preloading.cfg").is_file()
        && dir.join("maps/preload_room.bsp").is_file()
}

#[derive(Debug, Clone, Default)]
pub struct CasualPreloaderStatus {
    pub detected: bool,
    pub sources: Vec<String>,
    pub merged_studio_output: bool,
    pub has_vgui_preload: bool,
    pub has_relocated_materials: bool,
}

/// Detects Modern Casual Preloader / QuickPrecache archives and artifacts inside `tf/custom/*`.
pub fn detect_casual_preloader(vfs: &Tf2Filesystem) -> CasualPreloaderStatus {
    let mut status = CasualPreloaderStatus::default();
    let mut seen = std::collections::HashSet::new();

    for layer in &vfs.custom_layers {
        match layer {
            CustomLayer::Archive(arch) => {
                let base = arch.label.trim_start_matches("custom/");
                let is_name_match = is_casual_preloader_name(base);
                let has_w_cfg = arch.contains("cfg/w/config.cfg");
                let has_vgui = arch.contains("resource/ui/vguipreload.res");
                let has_console_mats = arch
                    .entries
                    .keys()
                    .any(|k| k.starts_with("materials/console/"));
                if is_name_match || (has_w_cfg && has_vgui) {
                    status.detected = true;
                    if seen.insert(arch.label.clone()) {
                        status.sources.push(arch.label.clone());
                    }
                    if arch.contains_studio_marker_or_preload() {
                        status.merged_studio_output = true;
                    }
                    if has_vgui {
                        status.has_vgui_preload = true;
                    }
                    if has_console_mats {
                        status.has_relocated_materials = true;
                    }
                }
            }
            CustomLayer::Dir { label, path } => {
                let base = label.trim_start_matches("custom/");
                if base.to_ascii_lowercase().starts_with("zz_run_preloader_again") {
                    status.detected = true;
                    if seen.insert(label.clone()) {
                        status.sources.push(label.clone());
                    }
                } else if path.join("resource/ui/vguipreload.res").is_file()
                    && path.join("cfg/w/config.cfg").is_file()
                {
                    status.detected = true;
                    status.has_vgui_preload = true;
                    if seen.insert(label.clone()) {
                        status.sources.push(label.clone());
                    }
                }
            }
        }
    }

    status
}

fn normalize_excluded_names(excluded_custom_names: &[&str]) -> Vec<String> {
    excluded_custom_names
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Matches a `tf/custom` entry name against the exclusion list.
/// Directories match strictly by exact folder name (so `animations.vpk` never hides `custom/animations/`),
/// while `.vpk` files match case-insensitively with or without the `.vpk` suffix in the exclusion entry.
fn is_entry_excluded(name: &str, is_dir: bool, excluded: &[String]) -> bool {
    let lower = name.to_ascii_lowercase();
    excluded.iter().any(|ex| {
        if is_dir {
            lower == *ex
        } else {
            let ex_vpk = if ex.ends_with(".vpk") {
                ex.as_str()
            } else {
                return lower.strip_suffix(".vpk") == Some(ex.as_str());
            };
            lower == ex_vpk
        }
    })
}

/// Windows/Source-aligned case-insensitive filename ordering for `tf/custom/*` entries.
/// In TF2, entries sorting earlier take higher override priority (`!`, `0-9` < `_` < `a-z`).
pub fn compare_custom_names(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_ascii_lowercase()
        .cmp(&b.to_ascii_lowercase())
        .then_with(|| a.cmp(b))
}

enum CustomLayer {
    Dir { label: String, path: PathBuf },
    Archive(VpkArchive),
}

impl CustomLayer {
    fn label(&self) -> &str {
        match self {
            CustomLayer::Dir { label, .. } => label,
            CustomLayer::Archive(arch) => &arch.label,
        }
    }
}

/// Layered TF2 virtual filesystem: `tf/custom/*` (unified case-insensitive order, dirs & VPKs
/// together matching TF2) -> stock VPKs -> loose `tf/` files.
pub struct Tf2Filesystem {
    tf_dir: PathBuf,
    custom_layers: Vec<CustomLayer>,
    stock_archives: Vec<VpkArchive>,
}

impl Tf2Filesystem {
    pub fn mount(tf2_root: &Path, include_custom: bool) -> Result<Self, VpkError> {
        Self::mount_with_exclusions(tf2_root, include_custom, &[])
    }

    /// Mounts TF2 VPKs, optionally loading `tf/custom/*` while skipping Studio-compiled outputs
    /// (detected via internal `readme.txt` marker) and any entries whose filename
    /// (case-insensitive, with or without `.vpk`) matches `excluded_custom_names`.
    pub fn mount_with_exclusions(
        tf2_root: &Path,
        include_custom: bool,
        excluded_custom_names: &[&str],
    ) -> Result<Self, VpkError> {
        let tf_dir = tf2_root.join("tf");
        let mut custom_layers = Vec::new();
        let mut stock_archives = Vec::new();

        let excluded = normalize_excluded_names(excluded_custom_names);

        if include_custom {
            let custom_root = tf_dir.join("custom");
            if let Ok(entries) = fs::read_dir(&custom_root) {
                let mut paths: Vec<(String, PathBuf)> = entries
                    .flatten()
                    .filter_map(|e| {
                        let p = e.path();
                        let name = p.file_name()?.to_str()?.to_string();
                        Some((name, p))
                    })
                    .collect();
                paths.sort_by(|(a, _), (b, _)| compare_custom_names(a, b));

                for (name, p) in paths {
                    let lower = name.to_ascii_lowercase();
                    let is_dir = p.is_dir();
                    if is_entry_excluded(&name, is_dir, &excluded) {
                        continue;
                    }
                    if is_dir {
                        if lower == "workshop" || is_studio_output_dir(&p) {
                            continue;
                        }
                        custom_layers.push(CustomLayer::Dir {
                            label: format!("custom/{name}"),
                            path: p,
                        });
                    } else if p.is_file() && lower.ends_with(".vpk") && !is_vpk_data_chunk(&lower) {
                        if let Ok(arch) = VpkArchive::open(&p, format!("custom/{name}")) {
                            if arch.is_studio_output() {
                                continue;
                            }
                            custom_layers.push(CustomLayer::Archive(arch));
                        }
                    }
                }
            }
        }

        for stock_name in ["tf2_misc_dir.vpk", "tf2_textures_dir.vpk"] {
            let stock_path = tf_dir.join(stock_name);
            if stock_path.is_file() {
                stock_archives.push(VpkArchive::open(&stock_path, stock_name.to_string())?);
            }
        }

        Ok(Self {
            tf_dir,
            custom_layers,
            stock_archives,
        })
    }

    pub fn read_file(&self, rel_path: &str) -> Result<(Vec<u8>, String), VpkError> {
        let norm = normalize_vpk_path(rel_path);

        for layer in &self.custom_layers {
            match layer {
                CustomLayer::Dir { label, path } => {
                    let candidate = path.join(&norm);
                    if candidate.is_file() {
                        return Ok((fs::read(candidate)?, label.clone()));
                    }
                }
                CustomLayer::Archive(arch) => {
                    if arch.contains(&norm) {
                        return Ok((arch.read_entry(&norm)?, arch.label.clone()));
                    }
                }
            }
        }

        for arch in &self.stock_archives {
            if arch.contains(&norm) {
                return Ok((arch.read_entry(&norm)?, arch.label.clone()));
            }
        }

        let loose = self.tf_dir.join(&norm);
        if loose.is_file() {
            return Ok((fs::read(loose)?, "tf/".to_string()));
        }

        Err(VpkError::NotFound(norm))
    }

    pub fn exists(&self, rel_path: &str) -> bool {
        let norm = normalize_vpk_path(rel_path);
        for layer in &self.custom_layers {
            match layer {
                CustomLayer::Dir { path, .. } => {
                    if path.join(&norm).is_file() {
                        return true;
                    }
                }
                CustomLayer::Archive(arch) => {
                    if arch.contains(&norm) {
                        return true;
                    }
                }
            }
        }
        for arch in &self.stock_archives {
            if arch.contains(&norm) {
                return true;
            }
        }
        self.tf_dir.join(&norm).is_file()
    }

    pub fn list_files(&self, prefix: &str, ext: &str) -> Vec<String> {
        let norm_prefix = normalize_vpk_path(prefix);
        let norm_ext = ext.to_ascii_lowercase();
        let mut results = Vec::new();
        let mut seen = std::collections::HashSet::new();

        for layer in &self.custom_layers {
            match layer {
                CustomLayer::Dir { path, .. } => {
                    let dir_prefix = norm_prefix.trim_end_matches('/');
                    let start_dir = if dir_prefix.is_empty() {
                        path.clone()
                    } else {
                        path.join(dir_prefix)
                    };
                    collect_dir_files_matching(
                        path,
                        &start_dir,
                        &norm_prefix,
                        &norm_ext,
                        &mut seen,
                        &mut results,
                    );
                }
                CustomLayer::Archive(arch) => {
                    for key in arch.keys() {
                        if key.starts_with(&norm_prefix)
                            && key.ends_with(&norm_ext)
                            && seen.insert(key.to_string())
                        {
                            results.push(key.to_string());
                        }
                    }
                }
            }
        }

        for arch in &self.stock_archives {
            for key in arch.keys() {
                if key.starts_with(&norm_prefix)
                    && key.ends_with(&norm_ext)
                    && seen.insert(key.to_string())
                {
                    results.push(key.to_string());
                }
            }
        }
        results.sort();
        results
    }

    pub fn archive_labels(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .custom_layers
            .iter()
            .filter_map(|l| match l {
                CustomLayer::Archive(a) => Some(a.label.clone()),
                CustomLayer::Dir { .. } => None,
            })
            .collect();
        out.extend(self.stock_archives.iter().map(|a| a.label.clone()));
        out
    }

    pub fn tf_dir(&self) -> &Path {
        &self.tf_dir
    }

    pub fn custom_root(&self) -> PathBuf {
        self.tf_dir.join("custom")
    }

    /// Reads a file strictly from `tf/custom/*` layers (never stock VPKs or loose `tf/`).
    pub fn read_custom_file(&self, rel_path: &str) -> Option<(Vec<u8>, String)> {
        let norm = normalize_vpk_path(rel_path);
        for layer in &self.custom_layers {
            match layer {
                CustomLayer::Dir { label, path } => {
                    let candidate = path.join(&norm);
                    if candidate.is_file() {
                        if let Ok(bytes) = fs::read(candidate) {
                            return Some((bytes, label.clone()));
                        }
                    }
                }
                CustomLayer::Archive(arch) => {
                    if arch.contains(&norm) {
                        if let Ok(bytes) = arch.read_entry(&norm) {
                            return Some((bytes, arch.label.clone()));
                        }
                    }
                }
            }
        }
        None
    }

    /// Lists custom archive labels (`custom/*.vpk`) and custom directory labels (`custom/*`)
    /// in TF2 priority order (highest priority first).
    pub fn custom_source_labels(&self) -> Vec<String> {
        self.custom_layers
            .iter()
            .map(|l| l.label().to_string())
            .collect()
    }

    /// Lists files matching `prefix` and `ext` inside `tf/custom/*` archives and loose directories.
    pub fn list_custom_files(&self, prefix: &str, ext: &str) -> Vec<(String, String)> {
        let norm_prefix = normalize_vpk_path(prefix);
        let norm_ext = ext.to_ascii_lowercase();
        let mut out = Vec::new();
        for layer in &self.custom_layers {
            match layer {
                CustomLayer::Archive(arch) => {
                    for key in arch.keys() {
                        if key.starts_with(&norm_prefix) && key.ends_with(&norm_ext) {
                            out.push((key.to_string(), arch.label.clone()));
                        }
                    }
                }
                CustomLayer::Dir { label, path } => {
                    let dir_prefix = norm_prefix.trim_end_matches('/');
                    let start_dir = if dir_prefix.is_empty() {
                        path.clone()
                    } else {
                        path.join(dir_prefix)
                    };
                    let mut seen = std::collections::HashSet::new();
                    let mut found = Vec::new();
                    collect_dir_files_matching(
                        path,
                        &start_dir,
                        &norm_prefix,
                        &norm_ext,
                        &mut seen,
                        &mut found,
                    );
                    for key in found {
                        out.push((key, label.clone()));
                    }
                }
            }
        }
        out.sort();
        out
    }

    /// Reads strictly from stock TF2 archives (`tf2_misc_dir.vpk` / `tf2_textures_dir.vpk`),
    /// bypassing all `tf/custom` overrides.
    pub fn read_stock_file(&self, rel_path: &str) -> Result<(Vec<u8>, String), VpkError> {
        let norm = normalize_vpk_path(rel_path);
        for arch in &self.stock_archives {
            if arch.contains(&norm) {
                return Ok((arch.read_entry(&norm)?, arch.label.clone()));
            }
        }
        Err(VpkError::NotFound(norm))
    }

    /// Lists every source (custom layers in TF2 order, stock VPKs, loose `tf/`) containing `rel_path`.
    pub fn find_file_sources(&self, rel_path: &str) -> Vec<String> {
        let norm = normalize_vpk_path(rel_path);
        let mut sources = Vec::new();
        for layer in &self.custom_layers {
            match layer {
                CustomLayer::Dir { label, path } => {
                    if path.join(&norm).is_file() {
                        sources.push(label.clone());
                    }
                }
                CustomLayer::Archive(arch) => {
                    if arch.contains(&norm) {
                        sources.push(arch.label.clone());
                    }
                }
            }
        }
        for arch in &self.stock_archives {
            if arch.contains(&norm) {
                sources.push(arch.label.clone());
            }
        }
        if self.tf_dir.join(&norm).is_file() {
            sources.push("tf/".to_string());
        }
        sources
    }

    /// Lists only custom override sources (`tf/custom/*`) containing `rel_path`, excluding `ignore_vpk_name`.
    pub fn find_custom_sources(&self, rel_path: &str, ignore_vpk_name: Option<&str>) -> Vec<String> {
        let ignore_lower = ignore_vpk_name.map(|s| s.to_ascii_lowercase());
        self.find_file_sources(rel_path)
            .into_iter()
            .filter(|src| {
                if !src.starts_with("custom/") {
                    return false;
                }
                if let Some(ref ig) = ignore_lower {
                    let base = src.trim_start_matches("custom/").to_ascii_lowercase();
                    if &base == ig {
                        return false;
                    }
                }
                true
            })
            .collect()
    }
}

fn collect_dir_files_matching(
    root: &Path,
    dir: &Path,
    norm_prefix: &str,
    norm_ext: &str,
    seen: &mut std::collections::HashSet<String>,
    out: &mut Vec<String>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_dir_files_matching(root, &p, norm_prefix, norm_ext, seen, out);
        } else if p.is_file() {
            if let Ok(rel) = p.strip_prefix(root) {
                let norm = normalize_vpk_path(&rel.to_string_lossy());
                if norm.starts_with(norm_prefix)
                    && norm.ends_with(norm_ext)
                    && seen.insert(norm.clone())
                {
                    out.push(norm);
                }
            }
        }
    }
}

/// Reads a single file from a specific `.vpk` archive or loose directory path.
pub fn read_from_vpk_or_dir(source_path: &Path, rel_path: &str) -> Result<Option<Vec<u8>>, VpkError> {
    let norm = normalize_vpk_path(rel_path);
    if source_path.is_dir() {
        let candidate = source_path.join(&norm);
        if candidate.is_file() {
            return Ok(Some(fs::read(candidate)?));
        }
        return Ok(None);
    }
    let arch = VpkArchive::open(source_path, source_path.to_string_lossy().into_owned())?;
    if arch.contains(&norm) {
        Ok(Some(arch.read_entry(&norm)?))
    } else {
        Ok(None)
    }
}

const ANIM_CLASS_MAP: [(&str, &str); 9] = [
    ("scout", "models/weapons/c_models/c_scout_animations.mdl"),
    ("soldier", "models/weapons/c_models/c_soldier_animations.mdl"),
    ("pyro", "models/weapons/c_models/c_pyro_animations.mdl"),
    ("demoman", "models/weapons/c_models/c_demo_animations.mdl"),
    ("heavy", "models/weapons/c_models/c_heavy_animations.mdl"),
    ("engineer", "models/weapons/c_models/c_engineer_animations.mdl"),
    ("medic", "models/weapons/c_models/c_medic_animations.mdl"),
    ("sniper", "models/weapons/c_models/c_sniper_animations.mdl"),
    ("spy", "models/weapons/c_models/c_spy_animations.mdl"),
];

#[derive(Debug, Clone, Default)]
pub struct AnimSourceSummary {
    pub classes: Vec<String>,
    pub incompatible_classes: Vec<String>,
    pub is_fixed_viewmodels: bool,
}

fn has_bounded_token(lower: &str, token: &str) -> bool {
    let bytes = lower.as_bytes();
    let tlen = token.len();
    let mut start = 0;
    while let Some(pos) = lower[start..].find(token) {
        let abs = start + pos;
        let left_ok = abs == 0 || !bytes[abs - 1].is_ascii_alphanumeric();
        let right_pos = abs + tlen;
        let right_ok = right_pos == bytes.len() || !bytes[right_pos].is_ascii_alphanumeric();
        if left_ok && right_ok {
            return true;
        }
        start = abs + 1;
    }
    false
}

pub fn is_fixed_viewmodels_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let mentions_full_vm = lower.contains("viewmodel") || lower.contains("view_model");
    let mentions_short_vm = has_bounded_token(&lower, "vm");

    // Do not classify single-class custom animation packs as stock-compatible Fixed Viewmodels.
    const CLASS_TOKENS: &[&str] = &[
        "scout", "soldier", "pyro", "demo", "demoman", "heavy", "engineer", "medic", "sniper",
        "spy", "overhaul", "anims", "animations",
    ];
    let looks_like_custom_pack = CLASS_TOKENS.iter().any(|t| has_bounded_token(&lower, t));

    if (mentions_full_vm || mentions_short_vm)
        && (lower.contains("fixed") || lower.contains("consistent"))
    {
        return !looks_like_custom_pack;
    }
    false
}

fn mdl_uses_includemodel(bytes: &[u8]) -> bool {
    crate::source::mdl::MdlFile::parse(bytes.to_vec())
        .map(|m| !m.include_models.is_empty())
        .unwrap_or(false)
}

/// Inspects a `.vpk` or loose directory for TF2 class animation MDLs and checks
/// whether any of them use incompatible Separated `c_animations` (`$includemodel`).
pub fn inspect_anim_source(source_path: &Path) -> Result<AnimSourceSummary, VpkError> {
    let name = source_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut summary = AnimSourceSummary {
        classes: Vec::new(),
        incompatible_classes: Vec::new(),
        is_fixed_viewmodels: is_fixed_viewmodels_name(&name),
    };

    if source_path.is_dir() {
        for (cls, rel) in ANIM_CLASS_MAP {
            let candidate = source_path.join(rel);
            if candidate.is_file() {
                summary.classes.push(cls.to_string());
                if let Ok(bytes) = fs::read(&candidate) {
                    if mdl_uses_includemodel(&bytes) {
                        summary.incompatible_classes.push(cls.to_string());
                    }
                }
            }
        }
        return Ok(summary);
    }

    let arch = VpkArchive::open(source_path, source_path.to_string_lossy().into_owned())?;
    for (cls, rel) in ANIM_CLASS_MAP {
        if arch.contains(rel) {
            summary.classes.push(cls.to_string());
            if let Ok(bytes) = arch.read_entry(rel) {
                if mdl_uses_includemodel(&bytes) {
                    summary.incompatible_classes.push(cls.to_string());
                }
            }
        }
    }
    Ok(summary)
}

/// Scans `tf/custom/*` for non-Studio mods containing at least one `c_<class>_animations.mdl`.
/// Returns `(full_path, entry_name, summary)` in TF2 priority order (highest priority FIRST).
pub fn scan_custom_anim_sources(
    tf_dir: &Path,
    excluded_names: &[&str],
) -> Vec<(PathBuf, String, AnimSourceSummary)> {
    let excluded = normalize_excluded_names(excluded_names);

    let custom_root = tf_dir.join("custom");
    let Ok(entries) = fs::read_dir(&custom_root) else {
        return Vec::new();
    };
    let mut paths: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let name = p.file_name()?.to_str()?.to_string();
            Some((name, p))
        })
        .collect();
    paths.sort_by(|(a, _), (b, _)| compare_custom_names(a, b));

    let mut out = Vec::new();
    for (name, p) in paths {
        let lower = name.to_ascii_lowercase();
        let is_dir = p.is_dir();
        if is_entry_excluded(&name, is_dir, &excluded) {
            continue;
        }
        if is_dir {
            if lower == "workshop" || is_studio_output_dir(&p) {
                continue;
            }
        } else if p.is_file() && lower.ends_with(".vpk") && !is_vpk_data_chunk(&lower) {
            if let Ok(arch) = VpkArchive::open(&p, format!("custom/{name}")) {
                if arch.is_studio_output() {
                    continue;
                }
            } else {
                continue;
            }
        } else {
            continue;
        }

        if let Ok(summary) = inspect_anim_source(&p) {
            if !summary.classes.is_empty() {
                out.push((p, name, summary));
            }
        }
    }
    out
}

/// Scans `tf/custom/*` for other TF2 Viewmodel Studio or legacy Horsie's Viewmodel Editor
/// outputs (excluding the current target VPK name) so users notice duplicate competing mods.
pub fn scan_other_studio_outputs(
    tf_dir: &Path,
    excluded_names: &[&str],
) -> Vec<(PathBuf, String)> {
    let excluded = normalize_excluded_names(excluded_names);
    let custom_root = tf_dir.join("custom");
    let Ok(entries) = fs::read_dir(&custom_root) else {
        return Vec::new();
    };
    let mut paths: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let name = p.file_name()?.to_string_lossy().into_owned();
            Some((name, p))
        })
        .collect();
    paths.sort_by(|(a, _), (b, _)| compare_custom_names(a, b));

    let mut out = Vec::new();
    for (name, p) in paths {
        let lower = name.to_ascii_lowercase();
        let is_dir = p.is_dir();
        if is_entry_excluded(&name, is_dir, &excluded) {
            continue;
        }
        if is_dir {
            if lower != "workshop" && is_studio_output_dir(&p) {
                out.push((p, name));
            }
        } else if p.is_file() && lower.ends_with(".vpk") && !is_vpk_data_chunk(&lower) {
            if let Ok(arch) = VpkArchive::open(&p, format!("custom/{name}")) {
                if arch.is_studio_output() {
                    out.push((p, name));
                }
            }
        }
    }
    out
}

/// Scans a single output directory for Studio/Horsie `.vpk` files (never loose folders,
/// data chunks, or Casual Preloader archives) that are safe candidates for replacement.
pub fn scan_studio_vpks_in_dir(dir: &Path, excluded_names: &[&str]) -> Vec<(PathBuf, String)> {
    let excluded = normalize_excluded_names(excluded_names);
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if !p.is_file() {
                return None;
            }
            let name = p.file_name()?.to_string_lossy().into_owned();
            Some((name, p))
        })
        .collect();
    paths.sort_by(|(a, _), (b, _)| compare_custom_names(a, b));

    let mut out = Vec::new();
    for (name, p) in paths {
        let lower = name.to_ascii_lowercase();
        if !lower.ends_with(".vpk")
            || is_vpk_data_chunk(&lower)
            || is_entry_excluded(&name, false, &excluded)
        {
            continue;
        }
        if let Ok(arch) = VpkArchive::open(&p, name.clone()) {
            if arch.is_studio_output() {
                out.push((p, name));
            }
        }
    }
    out
}

fn dir_has_source_asset_root(dir: &Path) -> bool {
    const ROOT_DIRS: &[&str] = &[
        "models",
        "materials",
        "cfg",
        "sound",
        "resource",
        "scripts",
        "particles",
        "maps",
    ];
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|e| {
        let p = e.path();
        if !p.is_dir() {
            return false;
        }
        let name = e.file_name().to_string_lossy().to_ascii_lowercase();
        ROOT_DIRS.contains(&name.as_str())
    })
}

fn collect_nested_asset_dirs(
    top_name: &str,
    dir: &Path,
    rel_prefix: &str,
    depth: u8,
    out: &mut Vec<String>,
) {
    if depth >= 3 {
        return;
    }
    let Ok(children) = fs::read_dir(dir) else {
        return;
    };
    for ch in children.flatten() {
        let cp = ch.path();
        if !cp.is_dir() {
            continue;
        }
        let child_name = ch.file_name().to_string_lossy().into_owned();
        let next_rel = if rel_prefix.is_empty() {
            format!("{top_name}/{child_name}")
        } else {
            format!("{rel_prefix}/{child_name}")
        };
        if dir_has_source_asset_root(&cp) {
            out.push(next_rel);
        } else {
            collect_nested_asset_dirs(top_name, &cp, &next_rel, depth + 1, out);
        }
    }
}

/// Detects loose folders in `tf/custom/` unpacked with extra wrapper directories
/// (up to depth 3, e.g. `tf/custom/my_mod/my_mod/models/...`), which TF2 silently ignores.
pub fn scan_nested_custom_dirs(tf_dir: &Path) -> Vec<String> {
    let custom_root = tf_dir.join("custom");
    let Ok(entries) = fs::read_dir(&custom_root) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let top = entry.path();
        if !top.is_dir() {
            continue;
        }
        let top_name = entry.file_name().to_string_lossy().into_owned();
        if top_name.eq_ignore_ascii_case("workshop") {
            continue;
        }
        if dir_has_source_asset_root(&top) {
            continue;
        }
        collect_nested_asset_dirs(&top_name, &top, "", 0, &mut found);
    }
    found.sort_by(|a, b| compare_custom_names(a, b));
    found
}

/// Inspects a `.vpk` or loose directory and returns which TF2 class animation MDLs it provides.
pub fn list_anim_classes_in_source(source_path: &Path) -> Result<Vec<String>, VpkError> {
    Ok(inspect_anim_source(source_path)?.classes)
}

pub fn normalize_vpk_path(path: &str) -> String {
    let mut s = path.replace('\\', "/").to_ascii_lowercase();
    while let Some(stripped) = s.strip_prefix('/') {
        s = stripped.to_string();
    }
    while s.contains("//") {
        s = s.replace("//", "/");
    }
    s
}

fn read_cstr(cursor: &mut Cursor<&[u8]>) -> Result<String, VpkError> {
    let mut bytes = Vec::new();
    loop {
        let mut b = [0u8; 1];
        cursor.read_exact(&mut b)?;
        if b[0] == 0 {
            break;
        }
        bytes.push(b[0]);
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::steam::detect_tf2_install;

    #[test]
    fn test_mount_and_read_scout_viewmodel_from_real_tf2() {
        let Some(info) = detect_tf2_install() else {
            return;
        };
        let vfs = Tf2Filesystem::mount(Path::new(&info.tf2_root), false)
            .expect("mount stock TF2 VPKs");
        let (mdl, src) = vfs
            .read_file("models/weapons/c_models/c_scout_arms.mdl")
            .expect("read c_scout_arms.mdl");
        assert_eq!(&mdl[0..4], b"IDST");
        assert!(mdl.len() > 1000);
        assert_eq!(src, "tf2_misc_dir.vpk");

        let (vvd, _) = vfs
            .read_file("models/weapons/c_models/c_scout_arms.vvd")
            .expect("read c_scout_arms.vvd");
        assert_eq!(&vvd[0..4], b"IDSV");

        let (scatter, _) = vfs
            .read_file("models/weapons/c_models/c_scattergun.mdl")
            .expect("read c_scattergun.mdl");
        assert_eq!(&scatter[0..4], b"IDST");

        let (anim, _) = vfs
            .read_file("models/weapons/c_models/c_scout_animations.mdl")
            .expect("read c_scout_animations.mdl");
        assert_eq!(&anim[0..4], b"IDST");
    }

    #[test]
    fn test_mount_with_exclusions_skips_compiled_horsie_vpk() {
        let Some(info) = detect_tf2_install() else {
            return;
        };
        let vfs = Tf2Filesystem::mount_with_exclusions(
            Path::new(&info.tf2_root),
            true,
            &[crate::compiler::DEFAULT_OUTPUT_VPK_NAME],
        )
        .expect("mount TF2 VPKs excluding Horsie output");

        let sources = vfs.find_custom_sources("models/weapons/c_models/c_scout_animations.mdl", None);
        assert!(
            !sources.iter().any(|s| s
                .to_ascii_lowercase()
                .contains(&crate::compiler::DEFAULT_OUTPUT_VPK_NAME.to_ascii_lowercase())),
            "compiled Horsie VPK must be excluded from preview VFS, found: {sources:?}"
        );
    }

    fn make_temp_tf2_root(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("tf2vm_vfs_test_{tag}_{}_{nanos}", std::process::id()));
        let _ = fs::create_dir_all(dir.join("tf/custom"));
        dir
    }

    #[test]
    fn test_compare_custom_names_windows_priority() {
        assert_eq!(compare_custom_names("!first.vpk", "00_num.vpk"), std::cmp::Ordering::Less);
        assert_eq!(compare_custom_names("00_num.vpk", "__studio.vpk"), std::cmp::Ordering::Less);
        assert_eq!(compare_custom_names("__studio.vpk", "AAA_mod.vpk"), std::cmp::Ordering::Less);
        assert_eq!(compare_custom_names("__studio.vpk", "aaa_mod.vpk"), std::cmp::Ordering::Less);
        assert_eq!(compare_custom_names("a_mod.vpk", "z_mod"), std::cmp::Ordering::Less);
    }

    #[test]
    fn test_unified_custom_order_and_studio_marker_exclusion() {
        let root = make_temp_tf2_root("unified");
        let custom = root.join("tf/custom");

        // Loose folder named `z_loose_mod` (lower priority than `a_override`)
        let z_dir = custom.join("z_loose_mod/models/weapons/c_models");
        fs::create_dir_all(&z_dir).unwrap();
        fs::write(z_dir.join("c_scout_animations.mdl"), b"FROM_Z").unwrap();
        fs::write(z_dir.join("c_custom_weapon.mdl"), b"CUSTOM_WPN").unwrap();

        // Loose folder named `a_override` (higher priority than `z_loose_mod`)
        let a_dir = custom.join("a_override/models/weapons/c_models");
        fs::create_dir_all(&a_dir).unwrap();
        fs::write(a_dir.join("c_scout_animations.mdl"), b"FROM_A").unwrap();

        // Studio-compiled loose folder with a custom renamed name must be ignored
        let renamed_studio = custom.join("!renamed_studio/models/weapons/c_models");
        fs::create_dir_all(&renamed_studio).unwrap();
        fs::write(renamed_studio.join("c_scout_animations.mdl"), b"BAKED_STUDIO").unwrap();
        fs::write(
            custom.join("!renamed_studio/readme.txt"),
            format!("{}\r\n", crate::compiler::STUDIO_VPK_MARKER),
        )
        .unwrap();

        // `workshop` folder must be ignored
        let ws = custom.join("workshop/models/weapons/c_models");
        fs::create_dir_all(&ws).unwrap();
        fs::write(ws.join("c_scout_animations.mdl"), b"FROM_WS").unwrap();

        let vfs = Tf2Filesystem::mount_with_exclusions(&root, true, &[]).unwrap();
        assert_eq!(
            vfs.custom_source_labels(),
            vec!["custom/a_override", "custom/z_loose_mod"]
        );
        let (bytes, src) = vfs
            .read_file("models/weapons/c_models/c_scout_animations.mdl")
            .unwrap();
        assert_eq!(src, "custom/a_override");
        assert_eq!(bytes, b"FROM_A");

        // `list_files` must include loose files inside `custom_layers`
        let listed = vfs.list_files("models/weapons/c_models/", ".mdl");
        assert!(listed.contains(&"models/weapons/c_models/c_custom_weapon.mdl".to_string()));

        // `scan_custom_anim_sources` must skip renamed Studio output and workshop, highest-priority first
        let scanned = scan_custom_anim_sources(&root.join("tf"), &[]);
        let names: Vec<&str> = scanned.iter().map(|(_, n, _)| n.as_str()).collect();
        assert_eq!(names, vec!["a_override", "z_loose_mod"]);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_inspect_anim_source_detects_fixed_viewmodels_name() {
        let root = make_temp_tf2_root("fixed");
        let pack = root.join("tf/custom/Fixed_Viewmodels_v3/models/weapons/c_models");
        fs::create_dir_all(&pack).unwrap();
        fs::write(pack.join("c_scout_animations.mdl"), b"STUB").unwrap();

        let summary = inspect_anim_source(&root.join("tf/custom/Fixed_Viewmodels_v3")).unwrap();
        assert_eq!(summary.classes, vec!["scout"]);
        assert!(summary.is_fixed_viewmodels);
        assert!(summary.incompatible_classes.is_empty());
        assert!(is_fixed_viewmodels_name("consistent_viewmodels.vpk"));
        assert!(is_fixed_viewmodels_name("fixed_vm_pack.vpk"));
        assert!(!is_fixed_viewmodels_name("nvme_fixed.vpk"));
        assert!(!is_fixed_viewmodels_name("my_vm_fix_scout.vpk"));
        assert!(!is_fixed_viewmodels_name("scout_fixed_vm_anims.vpk"));
        assert!(!is_fixed_viewmodels_name("paysus_scout_overhaul.vpk"));
        assert!(!is_legacy_horsie_readme("Compatible with Horsie's Viewmodel Editor."));
        assert!(is_legacy_horsie_readme("Horsie's Viewmodel Editor output"));
        assert!(is_legacy_horsie_readme("Generated by Horsie's Viewmodel Editor"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_scan_other_studio_outputs_and_nested_custom_dirs() {
        let root = make_temp_tf2_root("block5_scanners");
        let custom = root.join("tf/custom");
        fs::create_dir_all(&custom).unwrap();

        // Renamed legacy Horsie directory
        let old_horsie = custom.join("my_old_horsie");
        fs::create_dir_all(old_horsie.join("cfg/horsies_viewmodel_editor")).unwrap();
        fs::create_dir_all(old_horsie.join("maps")).unwrap();
        fs::write(old_horsie.join("cfg/horsies_viewmodel_editor/preloading.cfg"), b"exec").unwrap();
        fs::write(old_horsie.join("maps/preload_room.bsp"), b"bsp").unwrap();

        // Excluded active output dir
        let active = custom.join("active_out");
        fs::create_dir_all(&active).unwrap();
        fs::write(active.join("readme.txt"), crate::compiler::STUDIO_VPK_MARKER).unwrap();

        let others = scan_other_studio_outputs(&root.join("tf"), &["active_out"]);
        assert_eq!(others.len(), 1);
        assert_eq!(others[0].1, "my_old_horsie");

        // Valid custom dir vs double-nested custom dir
        fs::create_dir_all(custom.join("good_skin/materials")).unwrap();
        fs::create_dir_all(custom.join("bad_zip/bad_zip/models")).unwrap();
        let nested = scan_nested_custom_dirs(&root.join("tf"));
        assert_eq!(nested, vec!["bad_zip/bad_zip".to_string()]);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_is_entry_excluded_does_not_hide_unrelated_dir() {
        let excluded = normalize_excluded_names(&["animations.vpk"]);
        assert!(is_entry_excluded("animations.vpk", false, &excluded));
        assert!(is_entry_excluded("ANIMATIONS.VPK", false, &excluded));
        assert!(!is_entry_excluded("animations", true, &excluded));
    }

    #[test]
    fn test_legacy_horsie_dir_fingerprint_and_list_custom_files_dir() {
        let root = make_temp_tf2_root("legacy_horsie");
        let custom = root.join("tf/custom");

        // Renamed legacy Horsie output without STUDIO_VPK_MARKER
        let legacy = custom.join("my_old_vm_mod");
        fs::create_dir_all(legacy.join("cfg/horsies_viewmodel_editor")).unwrap();
        fs::create_dir_all(legacy.join("maps")).unwrap();
        fs::write(legacy.join("cfg/horsies_viewmodel_editor/preloading.cfg"), b"exec").unwrap();
        fs::write(legacy.join("maps/preload_room.bsp"), b"bsp").unwrap();
        assert!(is_studio_output_dir(&legacy));

        // Loose directory mastercomfig preset must appear in list_custom_files
        let mc = custom.join("mastercomfig_dir/cfg/presets");
        fs::create_dir_all(&mc).unwrap();
        fs::write(mc.join("low.cfg"), b"lod=1").unwrap();

        let vfs = Tf2Filesystem::mount_with_exclusions(&root, true, &[]).unwrap();
        assert_eq!(vfs.custom_source_labels(), vec!["custom/mastercomfig_dir"]);
        let presets = vfs.list_custom_files("cfg/presets/", ".cfg");
        assert_eq!(
            presets,
            vec![("cfg/presets/low.cfg".to_string(), "custom/mastercomfig_dir".to_string())]
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_casual_preloader_not_excluded_even_with_studio_marker() {
        let root = make_temp_tf2_root("preloader_marker");
        let custom = root.join("tf/custom");

        let pl = custom.join("_casual_preloader_dir");
        fs::create_dir_all(pl.join("cfg/horsies_viewmodel_editor")).unwrap();
        fs::create_dir_all(pl.join("cfg/w")).unwrap();
        fs::create_dir_all(pl.join("maps")).unwrap();
        fs::create_dir_all(pl.join("resource/ui")).unwrap();
        fs::write(pl.join("readme.txt"), crate::compiler::STUDIO_VPK_MARKER).unwrap();
        fs::write(pl.join("cfg/horsies_viewmodel_editor/preloading.cfg"), b"exec").unwrap();
        fs::write(pl.join("maps/preload_room.bsp"), b"bsp").unwrap();
        fs::write(pl.join("cfg/w/config.cfg"), b"sv_pure -1").unwrap();
        fs::write(pl.join("resource/ui/vguipreload.res"), b"res").unwrap();

        assert!(is_casual_preloader_name("_casual_preloader_dir.vpk"));
        assert!(is_casual_preloader_name("_wermware_2025.vpk"));
        assert!(!is_casual_preloader_name("__Horsie'sViewmodelEditor.vpk"));
        assert!(!is_studio_output_dir(&pl));

        // Mixed loose folder with non-studio content must never be excluded
        let mixed = custom.join("mixed_pack");
        fs::create_dir_all(mixed.join("materials/models")).unwrap();
        fs::write(mixed.join("readme.txt"), crate::compiler::STUDIO_VPK_MARKER).unwrap();
        fs::write(mixed.join("materials/models/foo.vmt"), b"VertexLitGeneric {}").unwrap();
        assert!(!is_studio_output_dir(&mixed));

        let vfs = Tf2Filesystem::mount_with_exclusions(&root, true, &[]).unwrap();
        assert!(vfs.custom_source_labels().contains(&"custom/_casual_preloader_dir".to_string()));
        let status = detect_casual_preloader(&vfs);
        assert!(status.detected);
        assert!(status.has_vgui_preload);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_real_local_casual_preloader_stays_mounted() {
        let Some(info) = detect_tf2_install() else {
            return;
        };
        let preloader_dir_vpk = Path::new(&info.tf_dir).join("custom/_casual_preloader_dir.vpk");
        if !preloader_dir_vpk.is_file() {
            return;
        }
        let vfs = Tf2Filesystem::mount(Path::new(&info.tf2_root), true).expect("mount with custom");
        assert!(
            vfs.custom_source_labels()
                .iter()
                .any(|l| l.eq_ignore_ascii_case("custom/_casual_preloader_dir.vpk")),
            "Casual Preloader VPK must remain mounted in VFS! labels={:?}",
            vfs.custom_source_labels()
        );
        let status = detect_casual_preloader(&vfs);
        assert!(status.detected);
    }

    #[test]
    fn test_is_studio_output_dir_allows_manifest_standalone_and_hub_sub_mdls_only() {
        let root = make_temp_tf2_root("studio_manifest_allow");
        let dir = root.join("tf/custom/studio_hub_out");
        fs::create_dir_all(dir.join("models/weapons/v_models")).unwrap();
        fs::create_dir_all(dir.join("models/workshop_partner/weapons/v_models/v_hm_watch")).unwrap();
        fs::create_dir_all(dir.join("models/weapons/c_models/animations/scout")).unwrap();

        fs::write(dir.join("models/weapons/v_models/v_watch_spy.mdl"), b"IDST").unwrap();
        fs::write(
            dir.join("models/workshop_partner/weapons/v_models/v_hm_watch/v_hm_watch.dx90.vtx"),
            b"VTX",
        )
        .unwrap();
        fs::write(
            dir.join("models/weapons/c_models/animations/scout/scatter_gun.mdl"),
            b"IDST",
        )
        .unwrap();
        let manifest = crate::compiler::BuildManifest {
            schema_version: crate::compiler::STUDIO_MANIFEST_SCHEMA_VERSION,
            studio_version: "0.3.0".into(),
            built_at_utc: "2027-01-02T12:00:00Z".into(),
            output_vpk_name: "__TF2VM_kylul.vpk".into(),
            classes: vec![],
            standalone_models: vec!["models/weapons/v_models/v_watch_spy.mdl".into()],
            hub_sub_mdls: vec![
                "models/weapons/c_models/animations/scout/scatter_gun.mdl".into(),
                "../evil_escape.mdl".into(),
            ],
            options: crate::compiler::ManifestBuildOptions {
                enable_preload: false,
                patch_valve_rc: false,
                disable_tracers: false,
                hide_errors: false,
                apply_spy_idle_fixes: false,
            },
        };
        fs::write(
            dir.join(crate::compiler::STUDIO_MANIFEST_PATH),
            serde_json::to_string_pretty(&manifest).unwrap(),
        )
        .unwrap();

        assert!(is_studio_output_dir(&dir));

        // Any undeclared model path or non-model asset invalidates Studio-only status.
        fs::create_dir_all(dir.join("materials")).unwrap();
        fs::write(dir.join("materials/custom.vtf"), b"VTF").unwrap();
        assert!(!is_studio_output_dir(&dir));
        fs::remove_file(dir.join("materials/custom.vtf")).unwrap();
        assert!(is_studio_output_dir(&dir));

        fs::write(
            dir.join("models/weapons/c_models/animations/scout/undeclared.mdl"),
            b"IDST",
        )
        .unwrap();
        assert!(!is_studio_output_dir(&dir));

        let _ = fs::remove_dir_all(&root);
    }
}
