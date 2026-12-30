use crate::source::vmt::load_vmt;
use crate::source::vtf::decode_vtf;
use crate::steam::is_vpk_data_chunk;
use crate::vpk_fs::{normalize_vpk_path, Tf2Filesystem, VpkArchive};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

// ============================================================================
// Public DTOs (serialized to frontend)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HudSourceInfo {
    /// `"stock"`, `"custom:dir:<name>"`, or `"custom:vpk:<name>"`
    pub id: String,
    pub name: String,
    /// `"stock"` | `"custom_dir"` | `"custom_vpk"`
    pub kind: String,
    pub folder_name: Option<String>,
    pub ui_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HudFontDef {
    pub key: String,
    pub family: String,
    /// Normalized height in 480p virtual pixels.
    pub tall_480: f32,
    pub weight: u16,
    pub dropshadow: bool,
    pub outline: bool,
    pub italic: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HudFontAsset {
    pub family: String,
    pub mime: String,
    pub data_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HudTextureAsset {
    pub id: String,
    pub width: u32,
    pub height: u32,
    pub rgba_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HudElement {
    pub field_name: String,
    pub control_name: String,
    pub xpos: String,
    pub ypos: String,
    pub wide: String,
    pub tall: String,
    pub zpos: i32,
    pub visible: bool,
    pub enabled: bool,
    pub pin_to_sibling: Option<String>,
    pub pin_corner_to_sibling: Option<String>,
    pub pin_to_sibling_corner: Option<String>,
    pub label_text: Option<String>,
    pub font: Option<String>,
    pub text_alignment: Option<String>,
    pub text_inset_x: i32,
    pub text_inset_y: i32,
    pub fg_color: Option<[u8; 4]>,
    pub bg_color: Option<[u8; 4]>,
    pub fill_color: Option<[u8; 4]>,
    pub draw_color: Option<[u8; 4]>,
    pub border_color: Option<[u8; 4]>,
    pub alpha: u8,
    pub paint_background: bool,
    pub paint_background_type: i32,
    pub image: Option<String>,
    pub image_red: Option<String>,
    pub image_blu: Option<String>,
    pub scale_image: bool,
    pub children: Vec<HudElement>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HudPanel {
    /// Logical panel ID: `"HudPlayerHealth"`, `"HudWeaponAmmo"`, `"HudPlayerClass"`,
    /// `"HudMedicCharge"`, `"HudDemomanPipes"`, `"HudAccount"`
    pub id: String,
    pub xpos: String,
    pub ypos: String,
    pub wide: String,
    pub tall: String,
    pub zpos: i32,
    pub visible: bool,
    pub elements: Vec<HudElement>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HudKillfeedConfig {
    pub visible: bool,
    pub xpos: String,
    pub ypos: String,
    pub wide: String,
    pub tall: String,
    pub line_height: f32,
    pub line_spacing: f32,
    pub corner_radius: f32,
    pub right_justify: bool,
    pub text_font: Option<String>,
    pub team_red: [u8; 4],
    pub team_blue: [u8; 4],
    pub base_bg: [u8; 4],
    pub local_bg: [u8; 4],
    pub local_fg: [u8; 4],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HudPreviewPayload {
    pub hud_id: String,
    pub hud_name: String,
    pub minmode: bool,
    pub panels: Vec<HudPanel>,
    pub killfeed: HudKillfeedConfig,
    pub fonts: HashMap<String, HudFontDef>,
    pub font_assets: Vec<HudFontAsset>,
    pub textures: Vec<HudTextureAsset>,
    pub class_portraits: HashMap<String, String>,
    pub killicons: HashMap<String, String>,
    pub warnings: Vec<String>,
}

// ============================================================================
// HUD Discovery
// ============================================================================

const HUD_MARKER_FILES: &[&str] = &[
    "info.vdf",
    "scripts/hudlayout.res",
    "resource/clientscheme.res",
    "resource/ui/hudplayerhealth.res",
    "resource/ui/hudammoweapons.res",
];

pub fn list_installed_huds(tf_dir: &Path) -> Vec<HudSourceInfo> {
    let mut out = vec![HudSourceInfo {
        id: "stock".to_string(),
        name: "Stock TF2 HUD".to_string(),
        kind: "stock".to_string(),
        folder_name: None,
        ui_version: None,
    }];

    let custom_root = tf_dir.join("custom");
    let Ok(entries) = fs::read_dir(&custom_root) else {
        return out;
    };

    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();

    for path in paths {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if lower == "workshop" {
            continue;
        }

        if path.is_dir() {
            let is_hud = HUD_MARKER_FILES.iter().any(|rel| path.join(rel).is_file());
            if !is_hud {
                continue;
            }
            let (parsed_name, ui_version) = path
                .join("info.vdf")
                .is_file()
                .then(|| fs::read(path.join("info.vdf")).ok())
                .flatten()
                .map(|bytes| parse_info_vdf(&bytes))
                .unwrap_or((None, None));

            let display_name = match parsed_name {
                Some(n) if !n.eq_ignore_ascii_case(name) => format!("{n} ({name})"),
                Some(n) => n,
                None => name.to_string(),
            };

            out.push(HudSourceInfo {
                id: format!("custom:dir:{name}"),
                name: display_name,
                kind: "custom_dir".to_string(),
                folder_name: Some(name.to_string()),
                ui_version,
            });
        } else if path.is_file() && lower.ends_with(".vpk") && !is_vpk_data_chunk(&lower) {
            if lower.contains("horsie") {
                continue;
            }
            let Ok(arch) = VpkArchive::open(&path, format!("custom/{name}")) else {
                continue;
            };
            let is_hud = HUD_MARKER_FILES.iter().any(|rel| arch.contains(rel));
            if !is_hud {
                continue;
            }
            let (parsed_name, ui_version) = arch
                .read_entry("info.vdf")
                .ok()
                .map(|bytes| parse_info_vdf(&bytes))
                .unwrap_or((None, None));

            let stem = name.strip_suffix(".vpk").unwrap_or(name);
            let display_name = match parsed_name {
                Some(n) if !n.eq_ignore_ascii_case(stem) => format!("{n} ({name})"),
                Some(n) => n,
                None => stem.to_string(),
            };

            out.push(HudSourceInfo {
                id: format!("custom:vpk:{name}"),
                name: display_name,
                kind: "custom_vpk".to_string(),
                folder_name: Some(name.to_string()),
                ui_version,
            });
        }
    }

    out
}

fn parse_info_vdf(bytes: &[u8]) -> (Option<String>, Option<String>) {
    let text = decode_text_bytes(bytes);
    let parsed = parse_kv_document(&text);
    let Some((root_name, root_val)) = parsed.root_entries.first() else {
        return (None, None);
    };
    let clean_name = root_name.trim().to_string();
    let ui_ver = root_val
        .as_block()
        .and_then(|b| b.get_str("ui_version"))
        .map(|s| s.to_string());
    let name_opt = if clean_name.is_empty() {
        None
    } else {
        Some(clean_name)
    };
    (name_opt, ui_ver)
}

// ============================================================================
// Isolated HUD Virtual Filesystem
// ============================================================================

struct HudVfs<'a> {
    base_vfs: &'a Tf2Filesystem,
    custom_dir: Option<PathBuf>,
    custom_vpk: Option<VpkArchive>,
}

impl<'a> HudVfs<'a> {
    fn open(base_vfs: &'a Tf2Filesystem, hud_id: &str) -> Result<(Self, String), String> {
        if hud_id == "stock" || hud_id.is_empty() {
            return Ok((
                Self {
                    base_vfs,
                    custom_dir: None,
                    custom_vpk: None,
                },
                "Stock TF2 HUD".to_string(),
            ));
        }

        if let Some(dir_name) = hud_id.strip_prefix("custom:dir:") {
            let dir = base_vfs.custom_root().join(dir_name);
            if !dir.is_dir() {
                return Err(format!("Custom HUD folder not found: {dir_name}"));
            }
            let (parsed_name, _) = dir
                .join("info.vdf")
                .is_file()
                .then(|| fs::read(dir.join("info.vdf")).ok())
                .flatten()
                .map(|b| parse_info_vdf(&b))
                .unwrap_or((None, None));
            let label = parsed_name.unwrap_or_else(|| dir_name.to_string());
            return Ok((
                Self {
                    base_vfs,
                    custom_dir: Some(dir),
                    custom_vpk: None,
                },
                label,
            ));
        }

        if let Some(vpk_name) = hud_id.strip_prefix("custom:vpk:") {
            let vpk_path = base_vfs.custom_root().join(vpk_name);
            if !vpk_path.is_file() {
                return Err(format!("Custom HUD VPK not found: {vpk_name}"));
            }
            let arch = VpkArchive::open(&vpk_path, format!("custom/{vpk_name}"))
                .map_err(|e| format!("Failed to open custom HUD VPK {vpk_name}: {e}"))?;
            let (parsed_name, _) = arch
                .read_entry("info.vdf")
                .ok()
                .map(|b| parse_info_vdf(&b))
                .unwrap_or((None, None));
            let label = parsed_name.unwrap_or_else(|| vpk_name.to_string());
            return Ok((
                Self {
                    base_vfs,
                    custom_dir: None,
                    custom_vpk: Some(arch),
                },
                label,
            ));
        }

        Err(format!("Unknown HUD id: {hud_id}"))
    }

    fn read_bytes(&self, rel_path: &str) -> Option<Vec<u8>> {
        let norm = normalize_vpk_path(rel_path);

        if let Some(dir) = &self.custom_dir {
            let candidate = dir.join(&norm);
            if candidate.is_file() {
                if let Ok(bytes) = fs::read(candidate) {
                    return Some(bytes);
                }
            }
        }

        if let Some(arch) = &self.custom_vpk {
            if arch.contains(&norm) {
                if let Ok(bytes) = arch.read_entry(&norm) {
                    return Some(bytes);
                }
            }
        }

        if let Ok((bytes, _)) = self.base_vfs.read_stock_file(&norm) {
            return Some(bytes);
        }

        let loose = self.base_vfs.tf_dir().join(&norm);
        if loose.is_file() {
            if let Ok(bytes) = fs::read(loose) {
                return Some(bytes);
            }
        }

        None
    }

    fn read_text(&self, rel_path: &str) -> Option<String> {
        self.read_bytes(rel_path).map(|b| decode_text_bytes(&b))
    }
}

fn decode_text_bytes(bytes: &[u8]) -> String {
    if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u16s);
    }
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u16s);
    }
    let slice = if bytes.len() >= 3 && bytes[0] == 0xEF && bytes[1] == 0xBB && bytes[2] == 0xBF {
        &bytes[3..]
    } else {
        bytes
    };
    String::from_utf8_lossy(slice).into_owned()
}

// ============================================================================
// Valve KeyValues (.res) Parser with #base and Conditionals
// ============================================================================

#[derive(Debug, Clone)]
enum KvValue {
    Str(String),
    Block(KvBlock),
}

impl KvValue {
    fn as_str(&self) -> Option<&str> {
        match self {
            KvValue::Str(s) => Some(s.as_str()),
            KvValue::Block(_) => None,
        }
    }

    fn as_block(&self) -> Option<&KvBlock> {
        match self {
            KvValue::Block(b) => Some(b),
            KvValue::Str(_) => None,
        }
    }
}

#[derive(Debug, Clone, Default)]
struct KvBlock {
    entries: Vec<(String, KvValue)>,
}

impl KvBlock {
    fn get(&self, key: &str) -> Option<&KvValue> {
        // Last matching entry wins (matching Valve VGUI2 override behavior)
        self.entries
            .iter()
            .rev()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v)
    }

    fn get_str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(|v| v.as_str())
    }

    fn get_str_minmode(&self, key: &str, minmode: bool) -> Option<&str> {
        if minmode {
            let mm_key = format!("{key}_minmode");
            if let Some(v) = self.get_str(&mm_key) {
                return Some(v);
            }
        }
        self.get_str(key)
    }

    fn get_block(&self, key: &str) -> Option<&KvBlock> {
        self.get(key).and_then(|v| v.as_block())
    }

    fn merge_from(&mut self, other: KvBlock) {
        for (k, v) in other.entries {
            if let Some(existing) = self
                .entries
                .iter_mut()
                .rev()
                .find(|(ek, _)| ek.eq_ignore_ascii_case(&k))
            {
                match (&mut existing.1, v) {
                    (KvValue::Block(eb), KvValue::Block(ob)) => {
                        eb.merge_from(ob);
                    }
                    (slot, new_val) => {
                        *slot = new_val;
                    }
                }
            } else {
                self.entries.push((k, v));
            }
        }
    }
}

struct ParsedKvDoc {
    bases: Vec<String>,
    root_entries: Vec<(String, KvValue)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum KvToken {
    Str(String),
    LBrace,
    RBrace,
    Cond(String),
}

fn tokenize_kv(input: &str) -> Vec<KvToken> {
    let mut tokens = Vec::new();
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    while i < len {
        let b = bytes[i];
        // Whitespace
        if b == b' ' || b == b'\t' || b == b'\r' || b == b'\n' {
            i += 1;
            continue;
        }
        // Line comment `//`
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Block comment `/* ... */`
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            continue;
        }
        if b == b'{' {
            tokens.push(KvToken::LBrace);
            i += 1;
            continue;
        }
        if b == b'}' {
            tokens.push(KvToken::RBrace);
            i += 1;
            continue;
        }
        // Conditional tag `[...]`
        if b == b'[' {
            let start = i + 1;
            i += 1;
            while i < len && bytes[i] != b']' && bytes[i] != b'\n' {
                i += 1;
            }
            let cond = input[start..i].trim().to_string();
            if i < len && bytes[i] == b']' {
                i += 1;
            }
            tokens.push(KvToken::Cond(cond));
            continue;
        }
        // Quoted string
        if b == b'"' {
            i += 1;
            let mut s = String::new();
            while i < len {
                let ch = input[i..].chars().next().unwrap();
                if ch == '"' {
                    i += 1;
                    break;
                }
                if ch == '\\' && i + 1 < len {
                    let next = bytes[i + 1];
                    match next {
                        b'"' => {
                            s.push('"');
                            i += 2;
                            continue;
                        }
                        b'n' => {
                            s.push('\n');
                            i += 2;
                            continue;
                        }
                        b't' => {
                            s.push('\t');
                            i += 2;
                            continue;
                        }
                        b'\\' => {
                            s.push('\\');
                            i += 2;
                            continue;
                        }
                        _ => {}
                    }
                }
                s.push(ch);
                i += ch.len_utf8();
            }
            tokens.push(KvToken::Str(s));
            continue;
        }
        // Unquoted token
        let start = i;
        while i < len {
            let c = bytes[i];
            if c == b' '
                || c == b'\t'
                || c == b'\r'
                || c == b'\n'
                || c == b'{'
                || c == b'}'
                || c == b'"'
                || c == b'['
                || c == b']'
            {
                break;
            }
            if c == b'/' && i + 1 < len && (bytes[i + 1] == b'/' || bytes[i + 1] == b'*') {
                break;
            }
            i += 1;
        }
        if i > start {
            tokens.push(KvToken::Str(input[start..i].to_string()));
        } else {
            i += 1;
        }
    }

    tokens
}

fn eval_kv_condition(expr: &str) -> bool {
    let trimmed = expr.trim();
    if trimmed.is_empty() {
        return true;
    }
    // Split on `||`
    if trimmed.contains("||") {
        return trimmed.split("||").any(eval_kv_condition);
    }
    // Split on `&&`
    if trimmed.contains("&&") {
        return trimmed.split("&&").all(eval_kv_condition);
    }
    let inner = trimmed
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .map(str::trim)
        .unwrap_or(trimmed);
    if let Some(neg) = inner.strip_prefix('!') {
        return !eval_kv_condition(neg);
    }
    match inner.to_ascii_uppercase().as_str() {
        "$WIN32" | "$WINDOWS" | "$PC" | "$ENGLISH" => true,
        "$OSX" | "$LINUX" | "$POSIX" | "$X360" | "$PS3" | "$GAMECONSOLE" | "$DECK"
        | "$STEAMDECK" => false,
        _ => false,
    }
}

fn parse_kv_document(input: &str) -> ParsedKvDoc {
    let tokens = tokenize_kv(input);
    let mut pos = 0;
    let mut bases = Vec::new();
    let mut root_entries = Vec::new();

    while pos < tokens.len() {
        match &tokens[pos] {
            KvToken::Str(s) if s.eq_ignore_ascii_case("#base") => {
                pos += 1;
                if let Some(KvToken::Str(path)) = tokens.get(pos) {
                    bases.push(path.clone());
                    pos += 1;
                }
            }
            KvToken::Str(key) => {
                let key = key.clone();
                pos += 1;
                if let Some(entry) = parse_kv_value_after_key(&tokens, &mut pos, key) {
                    root_entries.push(entry);
                }
            }
            _ => {
                pos += 1;
            }
        }
    }

    ParsedKvDoc {
        bases,
        root_entries,
    }
}

fn parse_kv_value_after_key(
    tokens: &[KvToken],
    pos: &mut usize,
    key: String,
) -> Option<(String, KvValue)> {
    // Optional conditional before `{` (e.g. `"Block" [$WIN32] { ... }`)
    let mut cond_ok = true;
    if let Some(KvToken::Cond(c)) = tokens.get(*pos) {
        cond_ok = eval_kv_condition(c);
        *pos += 1;
    }

    match tokens.get(*pos) {
        Some(KvToken::LBrace) => {
            *pos += 1;
            let block = parse_kv_block_body(tokens, pos);
            if cond_ok {
                Some((key, KvValue::Block(block)))
            } else {
                None
            }
        }
        Some(KvToken::Str(val)) => {
            let val = val.clone();
            *pos += 1;
            if let Some(KvToken::Cond(c)) = tokens.get(*pos) {
                cond_ok = cond_ok && eval_kv_condition(c);
                *pos += 1;
            }
            if cond_ok {
                Some((key, KvValue::Str(val)))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn parse_kv_block_body(tokens: &[KvToken], pos: &mut usize) -> KvBlock {
    let mut block = KvBlock::default();
    while *pos < tokens.len() {
        match &tokens[*pos] {
            KvToken::RBrace => {
                *pos += 1;
                break;
            }
            KvToken::Str(key) => {
                let key = key.clone();
                *pos += 1;
                if let Some(entry) = parse_kv_value_after_key(tokens, pos, key) {
                    block.entries.push(entry);
                }
            }
            _ => {
                *pos += 1;
            }
        }
    }
    block
}

fn resolve_relative_vfs_path(current_file: &str, base_ref: &str) -> String {
    let clean_ref = base_ref.replace('\\', "/");
    let current_dir = current_file
        .rfind('/')
        .map(|idx| &current_file[..idx])
        .unwrap_or("");

    let joined = if clean_ref.starts_with('/') {
        clean_ref.trim_start_matches('/').to_string()
    } else if current_dir.is_empty() {
        clean_ref
    } else {
        format!("{current_dir}/{clean_ref}")
    };

    let mut stack: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            p => stack.push(p),
        }
    }
    normalize_vpk_path(&stack.join("/"))
}

fn load_kv_with_bases(
    vfs: &HudVfs<'_>,
    rel_path: &str,
    visited: &mut HashSet<String>,
    depth: u8,
) -> Option<KvBlock> {
    if depth > 16 {
        return None;
    }
    let norm = normalize_vpk_path(rel_path);
    if !visited.insert(norm.clone()) {
        return None;
    }

    let text = vfs.read_text(&norm)?;
    let doc = parse_kv_document(&text);

    let mut merged = KvBlock::default();
    for base_ref in doc.bases {
        let base_path = resolve_relative_vfs_path(&norm, &base_ref);
        if let Some(base_block) = load_kv_with_bases(vfs, &base_path, visited, depth + 1) {
            merged.merge_from(base_block);
        } else {
            // Some HUDs specify `#base "resource/..."` relative to `tf/` rather than current dir
            let alt = normalize_vpk_path(&base_ref);
            if alt != base_path {
                if let Some(base_block) = load_kv_with_bases(vfs, &alt, visited, depth + 1) {
                    merged.merge_from(base_block);
                }
            }
        }
    }

    // Merge the root block(s) of this file
    for (_, val) in doc.root_entries {
        if let KvValue::Block(b) = val {
            merged.merge_from(b);
        }
    }

    visited.remove(&norm);
    Some(merged)
}

// ============================================================================
// ClientScheme Resolver (Colors, Fonts, CustomFontFiles, Borders)
// ============================================================================

struct ClientScheme {
    colors: HashMap<String, [u8; 4]>,
    fonts: HashMap<String, HudFontDef>,
    custom_font_files: HashMap<String, String>,
    border_colors: HashMap<String, [u8; 4]>,
}

impl ClientScheme {
    fn load(vfs: &HudVfs<'_>) -> Self {
        let mut colors = default_tf2_colors();
        let mut fonts = HashMap::new();
        let mut custom_font_files = default_stock_font_files();
        let mut border_colors = HashMap::new();

        // Always load stock clientscheme first as fallback, then overlay active HUD's clientscheme
        let mut merged_scheme = KvBlock::default();
        if let Ok((bytes, _)) = vfs.base_vfs.read_stock_file("resource/clientscheme.res") {
            let stock_text = decode_text_bytes(&bytes);
            let doc = parse_kv_document(&stock_text);
            for (_, v) in doc.root_entries {
                if let KvValue::Block(b) = v {
                    merged_scheme.merge_from(b);
                }
            }
        }

        let mut visited = HashSet::new();
        if let Some(hud_scheme) = load_kv_with_bases(vfs, "resource/clientscheme.res", &mut visited, 0) {
            merged_scheme.merge_from(hud_scheme);
        }

        // Parse Colors
        if let Some(colors_block) = merged_scheme.get_block("Colors") {
            for (k, v) in &colors_block.entries {
                if let Some(s) = v.as_str() {
                    if let Some(rgba) = parse_rgba_literal(s) {
                        colors.insert(k.to_ascii_lowercase(), rgba);
                    }
                }
            }
        }

        // Parse Borders (extract background/flat border color if defined)
        if let Some(borders_block) = merged_scheme.get_block("Borders") {
            for (k, v) in &borders_block.entries {
                if let Some(b) = v.as_block() {
                    let bg_col = b
                        .get_str("color")
                        .and_then(|c| resolve_color_map(&colors, c));
                    if let Some(rgba) = bg_col {
                        border_colors.insert(k.to_ascii_lowercase(), rgba);
                    }
                }
            }
        }

        // Parse CustomFontFiles
        if let Some(cff_block) = merged_scheme.get_block("CustomFontFiles") {
            for (_, v) in &cff_block.entries {
                match v {
                    KvValue::Block(b) => {
                        if let (Some(font_path), Some(font_name)) =
                            (b.get_str("font"), b.get_str("name"))
                        {
                            custom_font_files.insert(
                                font_name.to_ascii_lowercase(),
                                normalize_vpk_path(font_path),
                            );
                        }
                    }
                    KvValue::Str(path) => {
                        let norm = normalize_vpk_path(path);
                        if let Some(stem) = Path::new(&norm).file_stem().and_then(|s| s.to_str()) {
                            custom_font_files
                                .entry(stem.to_ascii_lowercase())
                                .or_insert(norm);
                        }
                    }
                }
            }
        }

        // Parse Fonts
        if let Some(fonts_block) = merged_scheme.get_block("Fonts") {
            for (font_key, v) in &fonts_block.entries {
                let Some(fblock) = v.as_block() else {
                    continue;
                };
                if let Some(def) = extract_best_font_def(font_key, fblock) {
                    fonts.insert(font_key.to_ascii_lowercase(), def);
                }
            }
        }

        Self {
            colors,
            fonts,
            custom_font_files,
            border_colors,
        }
    }

    fn resolve_color(&self, raw: &str) -> Option<[u8; 4]> {
        resolve_color_map(&self.colors, raw)
    }
}

fn default_tf2_colors() -> HashMap<String, [u8; 4]> {
    let mut m = HashMap::new();
    m.insert("blank".into(), [0, 0, 0, 0]);
    m.insert("white".into(), [255, 255, 255, 255]);
    m.insert("black".into(), [0, 0, 0, 255]);
    m.insert("transparentblack".into(), [0, 0, 0, 196]);
    m.insert("transparentlightblack".into(), [0, 0, 0, 90]);
    m.insert("tanlight".into(), [235, 226, 202, 255]);
    m.insert("tandark".into(), [117, 107, 94, 255]);
    m.insert("tandarker".into(), [46, 43, 42, 255]);
    m.insert("redsolid".into(), [192, 28, 0, 255]);
    m.insert("bluesolid".into(), [0, 115, 207, 255]);
    m.insert("orange".into(), [178, 82, 22, 255]);
    m.insert("red".into(), [192, 28, 0, 255]);
    m.insert("blue".into(), [0, 115, 207, 255]);
    m
}

fn default_stock_font_files() -> HashMap<String, String> {
    let mut m = HashMap::new();
    m.insert("tf2".into(), "resource/tf2.ttf".into());
    m.insert("tf2 build".into(), "resource/tf2build.ttf".into());
    m.insert("tf2 secondary".into(), "resource/tf2secondary.ttf".into());
    m.insert("tf2 professor".into(), "resource/tf2professor.ttf".into());
    m
}

fn parse_rgba_literal(s: &str) -> Option<[u8; 4]> {
    let nums: Vec<u8> = s
        .split_whitespace()
        .filter_map(|p| p.parse::<i32>().ok())
        .map(|n| n.clamp(0, 255) as u8)
        .collect();
    match nums.len() {
        3 => Some([nums[0], nums[1], nums[2], 255]),
        4 => Some([nums[0], nums[1], nums[2], nums[3]]),
        _ => None,
    }
}

fn resolve_color_map(colors: &HashMap<String, [u8; 4]>, raw: &str) -> Option<[u8; 4]> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rgba) = parse_rgba_literal(trimmed) {
        return Some(rgba);
    }
    colors.get(&trimmed.to_ascii_lowercase()).copied()
}

fn extract_best_font_def(font_key: &str, fblock: &KvBlock) -> Option<HudFontDef> {
    // Pick the sub-block matching 1080p yres if present, otherwise first sub-block.
    let mut chosen: Option<(&KvBlock, bool)> = None;
    for (_, sub_val) in &fblock.entries {
        let Some(sub) = sub_val.as_block() else {
            continue;
        };
        if let Some(yres) = sub.get_str("yres") {
            let parts: Vec<i32> = yres
                .split_whitespace()
                .filter_map(|p| p.parse::<i32>().ok())
                .collect();
            if parts.len() == 2 && 1080 >= parts[0] && 1080 <= parts[1] {
                chosen = Some((sub, true));
                break;
            }
        }
        if chosen.is_none() {
            chosen = Some((sub, false));
        }
    }

    let (sub, matched_1080_yres) = chosen?;
    let family = sub.get_str("name")?.trim().to_string();
    if family.is_empty() {
        return None;
    }
    let raw_tall = sub
        .get_str("tall")
        .and_then(|s| s.trim().parse::<f32>().ok())
        .unwrap_or(14.0);
    // If `yres` matched 1080p, `tall` is in 1080p screen pixels -> convert to 480p virtual units.
    // Otherwise `tall` is already in 480p virtual units.
    let tall_480 = if matched_1080_yres {
        raw_tall * (480.0 / 1080.0)
    } else {
        raw_tall
    };
    let weight = sub
        .get_str("weight")
        .and_then(|s| s.trim().parse::<u16>().ok())
        .unwrap_or(400);
    let dropshadow = parse_bool_flag(sub.get_str("dropshadow"), false);
    let outline = parse_bool_flag(sub.get_str("outline"), false);
    let italic = parse_bool_flag(sub.get_str("italic"), false);

    Some(HudFontDef {
        key: font_key.to_string(),
        family,
        tall_480,
        weight,
        dropshadow,
        outline,
        italic,
    })
}

// ============================================================================
// Panel & Element Extraction + Asset Loading
// ============================================================================

struct AssetCollector<'a> {
    vfs: &'a HudVfs<'a>,
    scheme: &'a ClientScheme,
    used_fonts: HashMap<String, HudFontDef>,
    textures: HashMap<String, HudTextureAsset>,
}

impl<'a> AssetCollector<'a> {
    fn register_font(&mut self, font_key: &str) -> Option<String> {
        let lower = font_key.trim().to_ascii_lowercase();
        if lower.is_empty() {
            return None;
        }
        if let Some(def) = self.scheme.fonts.get(&lower) {
            self.used_fonts.entry(lower.clone()).or_insert_with(|| def.clone());
            return Some(lower);
        }
        None
    }

    fn register_vgui_image(&mut self, raw_image: &str) -> Option<String> {
        let trimmed = raw_image.trim();
        if trimmed.is_empty() {
            return None;
        }
        let tex_id = normalize_vgui_material_path(trimmed);
        if self.textures.contains_key(&tex_id) {
            return Some(tex_id);
        }

        // Try loading VMT first to resolve `$basetexture` and Valve `$distancealpha` SDF masks
        let vmt_path = format!("{tex_id}.vmt");
        if let Some(vmt_bytes) = self.vfs.read_bytes(&vmt_path) {
            let vmt_text = decode_text_bytes(&vmt_bytes);
            if let Some(asset) = self.decode_vmt_texture(&tex_id, &vmt_text) {
                self.textures.insert(tex_id.clone(), asset);
                return Some(tex_id);
            }
        }

        let vtf_bytes = self.vfs.read_bytes(&format!("{tex_id}.vtf"))?;
        let decoded = decode_vtf(&vtf_bytes, 512).ok()?;
        let asset = HudTextureAsset {
            id: tex_id.clone(),
            width: decoded.width,
            height: decoded.height,
            rgba_base64: B64.encode(&decoded.rgba),
        };
        self.textures.insert(tex_id.clone(), asset);
        Some(tex_id)
    }

    fn decode_vmt_texture(&self, tex_id: &str, vmt_text: &str) -> Option<HudTextureAsset> {
        let doc = parse_kv_document(vmt_text);
        let block = doc.root_entries.iter().find_map(|(_, v)| v.as_block())?;

        let resolve_vtf = |raw: &str| -> Option<crate::source::vtf::DecodedTexture> {
            let clean = raw
                .replace('\\', "/")
                .trim_start_matches('/')
                .trim_end_matches(".vtf")
                .to_ascii_lowercase();
            let path = if clean.starts_with("materials/") {
                format!("{clean}.vtf")
            } else {
                format!("materials/{clean}.vtf")
            };
            let bytes = self.vfs.read_bytes(&path)?;
            decode_vtf(&bytes, 512).ok()
        };

        let base_tex = block
            .get_str("$basetexture")
            .and_then(&resolve_vtf)
            .or_else(|| {
                let bytes = self.vfs.read_bytes(&format!("{tex_id}.vtf"))?;
                decode_vtf(&bytes, 512).ok()
            })?;

        let distance_alpha = parse_bool_flag(block.get_str("$distancealpha"), false);
        let dist_from_detail = parse_bool_flag(block.get_str("$distancealphafromdetail"), false);

        if distance_alpha && dist_from_detail {
            if let Some(detail_tex) = block.get_str("$detail").and_then(&resolve_vtf) {
                let sdf = render_valve_sdf_material(&base_tex, &detail_tex, block);
                return Some(HudTextureAsset {
                    id: tex_id.to_string(),
                    width: sdf.width,
                    height: sdf.height,
                    rgba_base64: B64.encode(&sdf.rgba),
                });
            }
        }

        Some(HudTextureAsset {
            id: tex_id.to_string(),
            width: base_tex.width,
            height: base_tex.height,
            rgba_base64: B64.encode(&base_tex.rgba),
        })
    }

    fn load_font_assets(&self) -> Vec<HudFontAsset> {
        let mut seen_families = HashSet::new();
        let mut assets = Vec::new();

        for def in self.used_fonts.values() {
            let fam_lower = def.family.to_ascii_lowercase();
            if !seen_families.insert(fam_lower.clone()) {
                continue;
            }
            let Some(font_path) = self.scheme.custom_font_files.get(&fam_lower) else {
                continue;
            };
            let Some(bytes) = self.vfs.read_bytes(font_path) else {
                continue;
            };
            let mime = if font_path.ends_with(".otf") {
                "font/otf"
            } else {
                "font/ttf"
            };
            assets.push(HudFontAsset {
                family: def.family.clone(),
                mime: mime.to_string(),
                data_base64: B64.encode(&bytes),
            });
        }
        assets
    }
}

fn normalize_vgui_material_path(raw: &str) -> String {
    let clean = raw
        .replace('\\', "/")
        .trim_end_matches(".vmt")
        .trim_end_matches(".vtf")
        .to_string();
    let joined = if clean.to_ascii_lowercase().starts_with("materials/") {
        clean
    } else {
        format!("materials/vgui/{clean}")
    };
    let mut stack: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            p => stack.push(p),
        }
    }
    normalize_vpk_path(&stack.join("/"))
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if (edge1 - edge0).abs() < 1e-6 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn parse_vmt_vec3(raw: Option<&str>, default: [f32; 3]) -> [f32; 3] {
    let Some(s) = raw else {
        return default;
    };
    let clean = s.trim().trim_start_matches('[').trim_end_matches(']');
    let vals: Vec<f32> = clean
        .split_whitespace()
        .filter_map(|p| p.parse::<f32>().ok())
        .collect();
    if vals.len() >= 3 {
        [
            vals[0].clamp(0.0, 1.0),
            vals[1].clamp(0.0, 1.0),
            vals[2].clamp(0.0, 1.0),
        ]
    } else {
        default
    }
}

fn sample_rgba_bilinear(tex: &crate::source::vtf::DecodedTexture, u: f32, v: f32) -> [f32; 4] {
    let w = tex.width.max(1) as f32;
    let h = tex.height.max(1) as f32;
    let fx = (u.clamp(0.0, 1.0) * (w - 1.0)).clamp(0.0, w - 1.0);
    let fy = (v.clamp(0.0, 1.0) * (h - 1.0)).clamp(0.0, h - 1.0);
    let x0 = fx.floor() as u32;
    let y0 = fy.floor() as u32;
    let x1 = (x0 + 1).min(tex.width.saturating_sub(1));
    let y1 = (y0 + 1).min(tex.height.saturating_sub(1));
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;

    let get = |x: u32, y: u32| -> [f32; 4] {
        let i = ((y * tex.width + x) * 4) as usize;
        [
            tex.rgba[i] as f32 / 255.0,
            tex.rgba[i + 1] as f32 / 255.0,
            tex.rgba[i + 2] as f32 / 255.0,
            tex.rgba[i + 3] as f32 / 255.0,
        ]
    };

    let c00 = get(x0, y0);
    let c10 = get(x1, y0);
    let c01 = get(x0, y1);
    let c11 = get(x1, y1);

    let mut out = [0.0f32; 4];
    for ch in 0..4 {
        let top = c00[ch] * (1.0 - tx) + c10[ch] * tx;
        let bot = c01[ch] * (1.0 - tx) + c11[ch] * tx;
        out[ch] = top * (1.0 - ty) + bot * ty;
    }
    out
}

/// Evaluates Valve's Source Engine `UnlitGeneric` `$distancealpha 1` + `$distancealphafromdetail 1`
/// shader used by stock TF2 HUD plates (`character_red_bg`, `ammo_red_bg`, `medic_charge_*_bg`, etc.).
fn render_valve_sdf_material(
    base: &crate::source::vtf::DecodedTexture,
    detail: &crate::source::vtf::DecodedTexture,
    vmt: &KvBlock,
) -> crate::source::vtf::DecodedTexture {
    let w = detail.width.max(1);
    let h = detail.height.max(1);

    // Check whether the detail SDF lives in alpha or red channel
    let mut alpha_varies = false;
    let first_a = detail.rgba.get(3).copied().unwrap_or(255);
    for px in detail.rgba.chunks_exact(4).step_by(7) {
        if px[3] != first_a {
            alpha_varies = true;
            break;
        }
    }
    let sdf_channel = if alpha_varies { 3 } else { 0 };

    let soft_edges = parse_bool_flag(vmt.get_str("$softedges"), true);
    let edge_start = parse_f32_or(vmt.get_str("$edgesoftnessstart"), 0.5);
    let edge_end = parse_f32_or(vmt.get_str("$edgesoftnessend"), 0.4);

    let use_outline = parse_bool_flag(vmt.get_str("$outline"), false);
    let outline_col = parse_vmt_vec3(vmt.get_str("$outlinecolor"), [0.7, 0.7, 0.5]);
    let o_s0 = parse_f32_or(vmt.get_str("$outlinestart0"), 0.3);
    let o_s1 = parse_f32_or(vmt.get_str("$outlinestart1"), 0.49);
    let o_e0 = parse_f32_or(vmt.get_str("$outlineend0"), 0.55);
    let o_e1 = parse_f32_or(vmt.get_str("$outlineend1"), 0.73);

    let use_glow = parse_bool_flag(vmt.get_str("$glow"), false);
    let glow_col = parse_vmt_vec3(vmt.get_str("$glowcolor"), [0.0, 0.0, 0.0]);
    let glow_alpha = parse_f32_or(vmt.get_str("$glowalpha"), 0.45);
    let g_start = parse_f32_or(vmt.get_str("$glowstart"), 0.03);
    let g_end = parse_f32_or(vmt.get_str("$glowend"), 0.5);
    let glow_x = parse_f32_or(vmt.get_str("$glowx"), 0.0);
    let glow_y = parse_f32_or(vmt.get_str("$glowy"), 0.0);

    let mut out = vec![0u8; (w * h * 4) as usize];

    for y in 0..h {
        let v = (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32;
            let idx = ((y * w + x) * 4) as usize;
            let d = detail.rgba[idx + sdf_channel] as f32 / 255.0;

            let base_c = sample_rgba_bilinear(base, u, v);

            // Base fill inside the SDF edge
            let fill_mask = if soft_edges {
                smoothstep(edge_end, edge_start, d)
            } else if d >= 0.5 {
                1.0
            } else {
                0.0
            };

            let mut r = base_c[0];
            let mut g = base_c[1];
            let mut b = base_c[2];
            let mut a = base_c[3] * fill_mask;

            // Blend Valve's SDF outline ring
            if use_outline {
                let outer = smoothstep(o_s0, o_s1, d);
                let inner = 1.0 - smoothstep(o_e0, o_e1, d);
                let ring = (outer * inner).clamp(0.0, 1.0);
                if ring > 0.001 {
                    let oa = ring * 0.92;
                    let out_a = oa + a * (1.0 - oa);
                    if out_a > 1e-5 {
                        r = (outline_col[0] * oa + r * a * (1.0 - oa)) / out_a;
                        g = (outline_col[1] * oa + g * a * (1.0 - oa)) / out_a;
                        b = (outline_col[2] * oa + b * a * (1.0 - oa)) / out_a;
                        a = out_a;
                    }
                }
            }

            // Composite foreground OVER drop-shadow glow
            if use_glow {
                let gu = (u - glow_x).clamp(0.0, 1.0);
                let gv = (v - glow_y).clamp(0.0, 1.0);
                let gx = (gu * (w - 1) as f32).round() as u32;
                let gy = (gv * (h - 1) as f32).round() as u32;
                let gidx = ((gy * w + gx) * 4) as usize;
                let gd = detail.rgba[gidx + sdf_channel] as f32 / 255.0;
                let ga = smoothstep(g_start, g_end, gd) * glow_alpha;
                if ga > 0.001 {
                    let final_a = a + ga * (1.0 - a);
                    if final_a > 1e-5 {
                        r = (r * a + glow_col[0] * ga * (1.0 - a)) / final_a;
                        g = (g * a + glow_col[1] * ga * (1.0 - a)) / final_a;
                        b = (b * a + glow_col[2] * ga * (1.0 - a)) / final_a;
                        a = final_a;
                    }
                }
            }

            out[idx] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
            out[idx + 1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
            out[idx + 2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
            out[idx + 3] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }

    crate::source::vtf::DecodedTexture {
        width: w,
        height: h,
        rgba: out,
    }
}

fn load_killicons(
    vfs: &HudVfs<'_>,
    collector: &mut AssetCollector<'_>,
) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Some(mod_tex_text) = vfs.read_text("scripts/mod_textures.txt") else {
        return map;
    };
    let doc = parse_kv_document(&mod_tex_text);
    let Some(root) = doc.root_entries.iter().find_map(|(_, v)| v.as_block()) else {
        return map;
    };
    let Some(tex_data) = root.get_block("TextureData") else {
        return map;
    };

    const CLASS_WEAPONS: &[(&str, &str)] = &[
        ("scout", "scattergun"),
        ("soldier", "tf_projectile_rocket"),
        ("pyro", "flamethrower"),
        ("demoman", "tf_projectile_pipe"),
        ("heavy", "minigun"),
        ("engineer", "wrench"),
        ("medic", "syringegun_medic"),
        ("sniper", "sniperrifle"),
        ("spy", "knife"),
    ];

    let mut sheet_cache: HashMap<String, crate::source::vtf::DecodedTexture> = HashMap::new();

    for (class_id, weapon_key) in CLASS_WEAPONS {
        for (variant, file_key, prefix) in [
            ("normal", "dfile", "d_"),
            ("local", "dnegfile", "dneg_"),
        ] {
            let entry = tex_data
                .get_block(weapon_key)
                .or_else(|| tex_data.get_block(&format!("{prefix}{weapon_key}")));
            let Some(entry) = entry else {
                continue;
            };
            let Some(file_raw) = entry.get_str(file_key).or_else(|| entry.get_str("file")) else {
                continue;
            };
            let x = parse_i32_or(entry.get_str("x"), 0).max(0) as u32;
            let y = parse_i32_or(entry.get_str("y"), 0).max(0) as u32;
            let cw = parse_i32_or(entry.get_str("width"), 0).max(0) as u32;
            let ch = parse_i32_or(entry.get_str("height"), 0).max(0) as u32;
            if cw == 0 || ch == 0 {
                continue;
            }

            let norm_sheet = normalize_vpk_path(&format!(
                "materials/{}.vtf",
                file_raw
                    .replace('\\', "/")
                    .trim_start_matches('/')
                    .trim_end_matches(".vtf")
            ));

            if !sheet_cache.contains_key(&norm_sheet) {
                if let Some(bytes) = vfs.read_bytes(&norm_sheet) {
                    if let Ok(decoded) = decode_vtf(&bytes, 1024) {
                        sheet_cache.insert(norm_sheet.clone(), decoded);
                    }
                }
            }
            let Some(sheet) = sheet_cache.get(&norm_sheet) else {
                continue;
            };
            if x + cw > sheet.width || y + ch > sheet.height {
                continue;
            }

            let mut cropped = vec![0u8; (cw * ch * 4) as usize];
            for row in 0..ch {
                let src_off = (((y + row) * sheet.width + x) * 4) as usize;
                let dst_off = (row * cw * 4) as usize;
                let row_bytes = (cw * 4) as usize;
                cropped[dst_off..dst_off + row_bytes]
                    .copy_from_slice(&sheet.rgba[src_off..src_off + row_bytes]);
            }

            let tex_id = format!("killicon:{class_id}_{variant}");
            collector.textures.insert(
                tex_id.clone(),
                HudTextureAsset {
                    id: tex_id.clone(),
                    width: cw,
                    height: ch,
                    rgba_base64: B64.encode(&cropped),
                },
            );
            map.insert(format!("{class_id}_{variant}"), tex_id);
        }
    }

    map
}

fn parse_bool_flag(raw: Option<&str>, default: bool) -> bool {
    let Some(s) = raw.map(str::trim) else {
        return default;
    };
    if s.is_empty() {
        return default;
    }
    match s.to_ascii_lowercase().as_str() {
        "0" | "false" | "no" => false,
        "1" | "true" | "yes" => true,
        _ => s.parse::<i32>().map(|n| n != 0).unwrap_or(default),
    }
}

fn parse_i32_or(raw: Option<&str>, default: i32) -> i32 {
    raw.and_then(|s| s.trim().parse::<i32>().ok())
        .unwrap_or(default)
}

fn parse_f32_or(raw: Option<&str>, default: f32) -> f32 {
    raw.and_then(|s| s.trim().parse::<f32>().ok())
        .unwrap_or(default)
}

fn build_hud_element(
    key: &str,
    block: &KvBlock,
    minmode: bool,
    collector: &mut AssetCollector<'_>,
    depth: u8,
) -> Option<HudElement> {
    if depth > 6 {
        return None;
    }
    let control_name = block
        .get_str("ControlName")
        .unwrap_or("")
        .trim()
        .to_string();
    let field_name = block
        .get_str("fieldName")
        .unwrap_or(key)
        .trim()
        .to_string();

    // Skip non-control metadata sub-blocks (e.g., `customclassdata`, `model`, `animation`)
    if control_name.is_empty() && block.get_str("xpos").is_none() && block.get_str("wide").is_none()
    {
        return None;
    }

    let xpos = block
        .get_str_minmode("xpos", minmode)
        .unwrap_or("0")
        .trim()
        .to_string();
    let ypos = block
        .get_str_minmode("ypos", minmode)
        .unwrap_or("0")
        .trim()
        .to_string();
    let wide = block
        .get_str_minmode("wide", minmode)
        .unwrap_or("0")
        .trim()
        .to_string();
    let tall = block
        .get_str_minmode("tall", minmode)
        .unwrap_or("0")
        .trim()
        .to_string();
    let zpos = parse_i32_or(block.get_str_minmode("zpos", minmode), 0);
    let visible = parse_bool_flag(block.get_str_minmode("visible", minmode), true);
    let enabled = parse_bool_flag(block.get_str_minmode("enabled", minmode), true);

    let pin_to_sibling = block
        .get_str_minmode("pin_to_sibling", minmode)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let pin_corner_to_sibling = block
        .get_str_minmode("pin_corner_to_sibling", minmode)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let pin_to_sibling_corner = block
        .get_str_minmode("pin_to_sibling_corner", minmode)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let label_text = block
        .get_str_minmode("labelText", minmode)
        .map(|s| s.to_string());
    let font = block
        .get_str_minmode("font", minmode)
        .and_then(|f| collector.register_font(f));
    let text_alignment = block
        .get_str_minmode("textAlignment", minmode)
        .map(|s| s.trim().to_ascii_lowercase());
    let text_inset_x = parse_i32_or(block.get_str_minmode("textinsetx", minmode), 0);
    let text_inset_y = parse_i32_or(block.get_str_minmode("textinsety", minmode), 0);

    let fg_color = block
        .get_str_minmode("fgcolor_override", minmode)
        .or_else(|| block.get_str_minmode("fgcolor", minmode))
        .or_else(|| block.get_str_minmode("defaultFgColor_override", minmode))
        .and_then(|c| collector.scheme.resolve_color(c));

    let bg_color = block
        .get_str_minmode("bgcolor_override", minmode)
        .or_else(|| block.get_str_minmode("defaultBgColor_Override", minmode))
        .or_else(|| block.get_str_minmode("bgcolor", minmode))
        .and_then(|c| collector.scheme.resolve_color(c));

    let fill_color = block
        .get_str_minmode("fillcolor", minmode)
        .and_then(|c| collector.scheme.resolve_color(c));

    let draw_color = block
        .get_str_minmode("draw_color", minmode)
        .or_else(|| block.get_str_minmode("drawColor", minmode))
        .and_then(|c| collector.scheme.resolve_color(c));

    let border_color = block
        .get_str_minmode("border", minmode)
        .or_else(|| block.get_str_minmode("border_default", minmode))
        .and_then(|b| {
            let bl = b.trim().to_ascii_lowercase();
            if bl.is_empty() || bl == "noborder" {
                None
            } else {
                collector.scheme.border_colors.get(&bl).copied()
            }
        });

    let alpha = parse_i32_or(block.get_str_minmode("alpha", minmode), 255).clamp(0, 255) as u8;
    let paint_background = parse_bool_flag(block.get_str_minmode("paintbackground", minmode), true);
    let paint_background_type =
        parse_i32_or(block.get_str_minmode("PaintBackgroundType", minmode), 0);
    let scale_image = parse_bool_flag(block.get_str_minmode("scaleImage", minmode), false);

    let mut image = block
        .get_str_minmode("image", minmode)
        .and_then(|img| collector.register_vgui_image(img));
    if image.is_none() && field_name.eq_ignore_ascii_case("PlayerStatusHealthImage") {
        image = collector.register_vgui_image("../hud/health_color");
    }
    let image_red = block
        .get_str_minmode("teambg_2", minmode)
        .and_then(|img| collector.register_vgui_image(img));
    let image_blu = block
        .get_str_minmode("teambg_3", minmode)
        .and_then(|img| collector.register_vgui_image(img));

    let mut children = Vec::new();
    for (ck, cv) in &block.entries {
        if let Some(cb) = cv.as_block() {
            if let Some(child_el) = build_hud_element(ck, cb, minmode, collector, depth + 1) {
                children.push(child_el);
            }
        }
    }

    Some(HudElement {
        field_name,
        control_name,
        xpos,
        ypos,
        wide,
        tall,
        zpos,
        visible,
        enabled,
        pin_to_sibling,
        pin_corner_to_sibling,
        pin_to_sibling_corner,
        label_text,
        font,
        text_alignment,
        text_inset_x,
        text_inset_y,
        fg_color,
        bg_color,
        fill_color,
        draw_color,
        border_color,
        alpha,
        paint_background,
        paint_background_type,
        image,
        image_red,
        image_blu,
        scale_image,
        children,
    })
}

fn load_panel(
    vfs: &HudVfs<'_>,
    hudlayout: &KvBlock,
    panel_id: &str,
    layout_key: &str,
    res_path: &str,
    minmode: bool,
    collector: &mut AssetCollector<'_>,
    warnings: &mut Vec<String>,
) -> Option<HudPanel> {
    let layout_block = hudlayout.get_block(layout_key);
    let mut visited = HashSet::new();
    let Some(res_block) = load_kv_with_bases(vfs, res_path, &mut visited, 0) else {
        warnings.push(format!("Missing HUD file: {res_path}"));
        return None;
    };

    // Start with hudlayout.res bounds, then allow self-named block inside the .res file to override
    let self_block = res_block
        .get_block(panel_id)
        .or_else(|| res_block.get_block(layout_key));

    let pick_prop = |prop: &str, fallback: &str| -> String {
        self_block
            .and_then(|b| b.get_str_minmode(prop, minmode))
            .or_else(|| layout_block.and_then(|b| b.get_str_minmode(prop, minmode)))
            .unwrap_or(fallback)
            .trim()
            .to_string()
    };

    let xpos = pick_prop("xpos", "0");
    let ypos = pick_prop("ypos", "0");
    let wide = pick_prop("wide", "f0");
    let tall = pick_prop("tall", "480");
    let zpos = parse_i32_or(
        self_block
            .and_then(|b| b.get_str_minmode("zpos", minmode))
            .or_else(|| layout_block.and_then(|b| b.get_str_minmode("zpos", minmode))),
        0,
    );
    let visible = parse_bool_flag(
        self_block
            .and_then(|b| b.get_str_minmode("visible", minmode))
            .or_else(|| layout_block.and_then(|b| b.get_str_minmode("visible", minmode))),
        true,
    );

    let mut elements = Vec::new();
    for (k, v) in &res_block.entries {
        if k.eq_ignore_ascii_case(panel_id) || k.eq_ignore_ascii_case(layout_key) {
            continue;
        }
        if let Some(cb) = v.as_block() {
            if let Some(el) = build_hud_element(k, cb, minmode, collector, 0) {
                elements.push(el);
            }
        }
    }

    Some(HudPanel {
        id: panel_id.to_string(),
        xpos,
        ypos,
        wide,
        tall,
        zpos,
        visible,
        elements,
    })
}

fn load_killfeed_config(
    hudlayout: &KvBlock,
    minmode: bool,
    collector: &mut AssetCollector<'_>,
) -> HudKillfeedConfig {
    let block = hudlayout.get_block("HudDeathNotice");
    let visible = parse_bool_flag(
        block.and_then(|b| b.get_str_minmode("visible", minmode)),
        true,
    );
    let xpos = block
        .and_then(|b| b.get_str_minmode("xpos", minmode))
        .unwrap_or("r640")
        .trim()
        .to_string();
    let ypos = block
        .and_then(|b| b.get_str_minmode("ypos", minmode))
        .unwrap_or("18")
        .trim()
        .to_string();
    let wide = block
        .and_then(|b| b.get_str_minmode("wide", minmode))
        .unwrap_or("628")
        .trim()
        .to_string();
    let tall = block
        .and_then(|b| b.get_str_minmode("tall", minmode))
        .unwrap_or("468")
        .trim()
        .to_string();
    let line_height = parse_f32_or(
        block.and_then(|b| b.get_str_minmode("LineHeight", minmode)),
        16.0,
    );
    let line_spacing = parse_f32_or(
        block.and_then(|b| b.get_str_minmode("LineSpacing", minmode)),
        4.0,
    );
    let corner_radius = parse_f32_or(
        block.and_then(|b| b.get_str_minmode("CornerRadius", minmode)),
        3.0,
    );
    let right_justify = parse_bool_flag(
        block.and_then(|b| b.get_str_minmode("RightJustify", minmode)),
        true,
    );
    let text_font = block
        .and_then(|b| b.get_str_minmode("TextFont", minmode))
        .and_then(|f| collector.register_font(f));

    let team_red = block
        .and_then(|b| b.get_str("TeamRed"))
        .and_then(|c| collector.scheme.resolve_color(c))
        .unwrap_or([189, 59, 59, 255]);
    let team_blue = block
        .and_then(|b| b.get_str("TeamBlue"))
        .and_then(|c| collector.scheme.resolve_color(c))
        .unwrap_or([91, 122, 140, 255]);
    let base_bg = block
        .and_then(|b| b.get_str("BaseBackgroundColor"))
        .and_then(|c| collector.scheme.resolve_color(c))
        .unwrap_or([46, 43, 42, 220]);
    let local_bg = block
        .and_then(|b| b.get_str("LocalBackgroundColor"))
        .and_then(|c| collector.scheme.resolve_color(c))
        .unwrap_or([245, 229, 196, 220]);
    let local_fg = block
        .and_then(|b| b.get_str("LocalPlayerColor"))
        .and_then(|c| collector.scheme.resolve_color(c))
        .unwrap_or([35, 35, 35, 255]);

    HudKillfeedConfig {
        visible,
        xpos,
        ypos,
        wide,
        tall,
        line_height,
        line_spacing,
        corner_radius,
        right_justify,
        text_font,
        team_red,
        team_blue,
        base_bg,
        local_bg,
        local_fg,
    }
}

fn load_class_portraits(collector: &mut AssetCollector<'_>) -> HashMap<String, String> {
    const CLASSES: &[(&str, &[&str])] = &[
        ("scout", &["scout"]),
        ("soldier", &["soldier"]),
        ("pyro", &["pyro"]),
        ("demoman", &["demo", "demoman"]),
        ("heavy", &["heavy"]),
        ("engineer", &["engi", "engineer"]),
        ("medic", &["medic"]),
        ("sniper", &["sniper"]),
        ("spy", &["spy"]),
    ];
    let mut map = HashMap::new();
    for (id, stems) in CLASSES {
        for stem in *stems {
            if !map.contains_key(&format!("{id}_red")) {
                if let Some(tex_id) =
                    collector.register_vgui_image(&format!("../hud/class_{stem}red"))
                {
                    map.insert(format!("{id}_red"), tex_id);
                }
            }
            if !map.contains_key(&format!("{id}_blu")) {
                if let Some(tex_id) =
                    collector.register_vgui_image(&format!("../hud/class_{stem}blue"))
                {
                    map.insert(format!("{id}_blu"), tex_id);
                }
            }
        }
    }
    map
}

// ============================================================================
// Public Entry Point
// ============================================================================

pub fn load_hud_preview(
    base_vfs: &Tf2Filesystem,
    hud_id: &str,
    minmode: bool,
) -> Result<HudPreviewPayload, String> {
    let (vfs, hud_name) = HudVfs::open(base_vfs, hud_id)?;
    let scheme = ClientScheme::load(&vfs);

    // Load hudlayout.res: stock first, then overlay active HUD's hudlayout.res
    let mut hudlayout = KvBlock::default();
    if let Ok((bytes, _)) = base_vfs.read_stock_file("scripts/hudlayout.res") {
        let doc = parse_kv_document(&decode_text_bytes(&bytes));
        for (_, v) in doc.root_entries {
            if let KvValue::Block(b) = v {
                hudlayout.merge_from(b);
            }
        }
    }
    let mut visited = HashSet::new();
    if let Some(custom_layout) = load_kv_with_bases(&vfs, "scripts/hudlayout.res", &mut visited, 0)
    {
        hudlayout.merge_from(custom_layout);
    }

    let mut collector = AssetCollector {
        vfs: &vfs,
        scheme: &scheme,
        used_fonts: HashMap::new(),
        textures: HashMap::new(),
    };
    let mut warnings = Vec::new();

    const PANEL_SPECS: &[(&str, &str, &str)] = &[
        ("HudPlayerClass", "HudPlayerClass", "resource/ui/hudplayerclass.res"),
        ("HudPlayerHealth", "HudPlayerHealth", "resource/ui/hudplayerhealth.res"),
        ("HudWeaponAmmo", "HudWeaponAmmo", "resource/ui/hudammoweapons.res"),
        ("HudMedicCharge", "HudMedicCharge", "resource/ui/hudmediccharge.res"),
        ("HudDemomanPipes", "HudDemomanPipes", "resource/ui/huddemomanpipes.res"),
        ("HudAccount", "CHudAccountPanel", "resource/ui/hudaccountpanel.res"),
    ];

    let mut panels = Vec::new();
    for (panel_id, layout_key, res_path) in PANEL_SPECS {
        if let Some(panel) = load_panel(
            &vfs,
            &hudlayout,
            panel_id,
            layout_key,
            res_path,
            minmode,
            &mut collector,
            &mut warnings,
        ) {
            panels.push(panel);
        }
    }

    let killfeed = load_killfeed_config(&hudlayout, minmode, &mut collector);
    let class_portraits = load_class_portraits(&mut collector);
    let killicons = load_killicons(&vfs, &mut collector);
    let font_assets = collector.load_font_assets();
    let textures: Vec<HudTextureAsset> = collector.textures.into_values().collect();

    Ok(HudPreviewPayload {
        hud_id: hud_id.to_string(),
        hud_name,
        minmode,
        panels,
        killfeed,
        fonts: collector.used_fonts,
        font_assets,
        textures,
        class_portraits,
        killicons,
        warnings,
    })
}

/// Extracts stock TF2 monochrome class emblems (`materials/vgui/class_icons/filter_<cls>_on.vtf`)
/// and converts their luminance into a crisp alpha mask `(255, 255, 255, alpha)` so the frontend
/// can tint them with `currentColor` via CSS `mask-image`. Zero Valve assets are bundled in the repo.
pub fn load_class_emblems(base_vfs: &Tf2Filesystem) -> HashMap<String, HudTextureAsset> {
    const CLASSES: &[(&str, &str)] = &[
        ("scout", "scout"),
        ("soldier", "soldier"),
        ("pyro", "pyro"),
        ("demoman", "demo"),
        ("heavy", "heavy"),
        ("engineer", "engineer"),
        ("medic", "medic"),
        ("sniper", "sniper"),
        ("spy", "spy"),
    ];

    let mut out = HashMap::new();
    for &(class_id, stem) in CLASSES {
        let rel_path = format!("materials/vgui/class_icons/filter_{stem}_on.vtf");
        let Ok((bytes, _)) = base_vfs.read_stock_file(&rel_path) else {
            continue;
        };
        let Ok(decoded) = decode_vtf(&bytes, 256) else {
            continue;
        };
        let w = decoded.width as usize;
        let h = decoded.height as usize;
        if w == 0 || h == 0 || decoded.rgba.len() < w * h * 4 {
            continue;
        }

        let luma_at = |x: usize, y: usize| -> f32 {
            let i = (y * w + x) * 4;
            let r = decoded.rgba[i] as f32;
            let g = decoded.rgba[i + 1] as f32;
            let b = decoded.rgba[i + 2] as f32;
            0.299 * r + 0.587 * g + 0.114 * b
        };

        let bg_luma = (luma_at(0, 0)
            + luma_at(w - 1, 0)
            + luma_at(0, h - 1)
            + luma_at(w - 1, h - 1))
            * 0.25;
        let mut fg_luma = bg_luma + 60.0;
        for y in 0..h {
            for x in 0..w {
                let l = luma_at(x, y);
                if l > fg_luma {
                    fg_luma = l;
                }
            }
        }
        let low = bg_luma + 10.0;
        let span = (fg_luma - bg_luma - 30.0).max(40.0);

        let mut mask_rgba = vec![255u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                let a = (((luma_at(x, y) - low) / span) * 255.0).clamp(0.0, 255.0) as u8;
                mask_rgba[i + 3] = a;
            }
        }

        out.insert(
            class_id.to_string(),
            HudTextureAsset {
                id: rel_path,
                width: decoded.width,
                height: decoded.height,
                rgba_base64: B64.encode(&mask_rgba),
            },
        );
    }

    out
}

// Unused import suppression check: load_vmt is not needed because we parse VMT with our KV parser directly
#[allow(dead_code)]
fn _keep_vmt_ref() {
    let _ = load_vmt;
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::steam::detect_tf2_install;

    #[test]
    fn test_kv_parser_conditionals_and_adjacent_quotes() {
        let src = r#"
        "Resource/UI/HudPlayerHealth.res"
        {
            "HealthBG"
            {
                "ControlName"   "CExImageButton"
                "xpos"          "64"    [$OSX]
                "xpos"          "54"    [!$OSX]
                "PaintBackgroundType""0"
                "visible"       "1"     // inline comment
            }
        }
        "#;
        let doc = parse_kv_document(src);
        let root = doc.root_entries[0].1.as_block().unwrap();
        let bg = root.get_block("HealthBG").unwrap();
        assert_eq!(bg.get_str("xpos"), Some("54"));
        assert_eq!(bg.get_str("PaintBackgroundType"), Some("0"));
        assert_eq!(bg.get_str("visible"), Some("1"));
    }

    #[test]
    fn test_resolve_relative_path() {
        assert_eq!(
            resolve_relative_vfs_path("resource/ui/hudplayerhealth.res", "../centered/hudplayerhealth.res"),
            "resource/centered/hudplayerhealth.res"
        );
        assert_eq!(
            normalize_vgui_material_path("../hud/health_color"),
            "materials/hud/health_color"
        );
        assert_eq!(
            normalize_vgui_material_path("replay/thumbnails/bg"),
            "materials/vgui/replay/thumbnails/bg"
        );
    }

    #[test]
    fn test_load_stock_and_custom_huds_from_real_tf2() {
        let Some(info) = detect_tf2_install() else {
            return;
        };
        let tf_dir = Path::new(&info.tf_dir);
        let huds = list_installed_huds(tf_dir);
        assert!(!huds.is_empty());
        assert_eq!(huds[0].id, "stock");

        let vfs = Tf2Filesystem::mount(Path::new(&info.tf2_root), true).expect("mount VFS");

        // Test stock HUD
        let stock = load_hud_preview(&vfs, "stock", false).expect("load stock HUD");
        assert!(stock.panels.iter().any(|p| p.id == "HudPlayerHealth"));
        assert!(stock.panels.iter().any(|p| p.id == "HudWeaponAmmo"));
        assert!(stock.panels.iter().any(|p| p.id == "HudPlayerClass"));
        assert!(!stock.fonts.is_empty(), "stock HUD should resolve fonts");
        assert!(!stock.textures.is_empty(), "stock HUD should decode VTF textures");
        assert!(!stock.font_assets.is_empty(), "stock HUD should load TF2 .ttf font assets");
        assert_eq!(stock.class_portraits.len(), 18, "all 9 classes x 2 teams portraits should load");
        let health_panel = stock.panels.iter().find(|p| p.id == "HudPlayerHealth").unwrap();
        let health_cross = health_panel
            .elements
            .iter()
            .find(|e| e.field_name.eq_ignore_ascii_case("PlayerStatusHealthImage"))
            .unwrap();
        assert!(health_cross.image.is_some(), "stock PlayerStatusHealthImage should bind health_color");

        // Test every discovered custom HUD (e.g. 7hud)
        for hud in huds.iter().skip(1) {
            let custom = load_hud_preview(&vfs, &hud.id, false)
                .unwrap_or_else(|e| panic!("failed to load custom HUD {}: {e}", hud.id));
            assert!(
                custom.panels.iter().any(|p| p.id == "HudPlayerHealth"),
                "custom HUD {} missing HudPlayerHealth",
                hud.id
            );
            assert!(
                custom.panels.iter().any(|p| p.id == "HudWeaponAmmo"),
                "custom HUD {} missing HudWeaponAmmo",
                hud.id
            );
            assert!(
                !custom.fonts.is_empty(),
                "custom HUD {} should resolve fonts",
                hud.id
            );
            // Also verify minmode doesn't error
            let _ = load_hud_preview(&vfs, &hud.id, true)
                .unwrap_or_else(|e| panic!("failed to load custom HUD {} (minmode): {e}", hud.id));
        }

        // Verify SDF mask made corners of character_red_bg & ammo_red_bg transparent!
        for id in ["materials/hud/character_red_bg", "materials/hud/ammo_red_bg"] {
            let tex = stock
                .textures
                .iter()
                .find(|t| t.id == id)
                .unwrap_or_else(|| panic!("missing stock texture {id}"));
            let raw = B64.decode(&tex.rgba_base64).unwrap();
            assert_eq!(raw[3], 0, "{id} top-left corner must be transparent after SDF mask");
            let mid = ((tex.height as usize / 2) * tex.width as usize + tex.width as usize / 2) * 4;
            assert!(raw[mid + 3] > 100, "{id} center must be opaque/translucent, got alpha={}", raw[mid + 3]);
        }

        // Verify real TF2 weapon killicons were cropped from d_images / dneg_images
        assert!(
            stock.killicons.contains_key("scout_local"),
            "missing scout_local killicon, got keys: {:?}",
            stock.killicons.keys().collect::<Vec<_>>()
        );
        assert!(stock.killicons.contains_key("soldier_normal"));
    }

    #[test]
    fn test_load_class_emblems_from_real_tf2() {
        let Some(info) = detect_tf2_install() else {
            return;
        };
        let vfs = Tf2Filesystem::mount(Path::new(&info.tf2_root), false).expect("mount stock VFS");
        let emblems = load_class_emblems(&vfs);
        assert_eq!(emblems.len(), 9, "all 9 class emblems should load from stock VPK");
        for cid in [
            "scout", "soldier", "pyro", "demoman", "heavy", "engineer", "medic", "sniper", "spy",
        ] {
            let asset = emblems.get(cid).unwrap_or_else(|| panic!("missing emblem for {cid}"));
            let raw = B64.decode(&asset.rgba_base64).unwrap();
            assert_eq!(raw[3], 0, "{cid} top-left corner must be transparent");
            let max_alpha = raw.iter().skip(3).step_by(4).copied().max().unwrap_or(0);
            assert!(max_alpha > 200, "{cid} emblem must have opaque foreground pixels");
        }
    }
}
