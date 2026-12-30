use crate::vpk_fs::Tf2Filesystem;
use std::collections::HashMap;

#[derive(Debug, Clone, Default)]
pub struct VmtMaterial {
    pub shader: String,
    pub base_texture: Option<String>,
    pub bump_map: Option<String>,
    pub translucent: bool,
    pub alpha_test: bool,
    pub no_cull: bool,
    pub color: [f32; 3],
    pub phong: bool,
    pub phong_boost: f32,
    pub phong_exponent: f32,
    pub rimlight: bool,
    pub rimlight_boost: f32,
    pub has_envmap: bool,
    pub envmap_tint: [f32; 3],
    pub params: HashMap<String, String>,
}

/// Parses a Valve Material Type (`.vmt`) file, resolving `Patch` -> `include` recursively.
pub fn load_vmt(vfs: &Tf2Filesystem, material_path: &str) -> Option<VmtMaterial> {
    load_vmt_inner(vfs, material_path, 0)
}

fn load_vmt_inner(vfs: &Tf2Filesystem, material_path: &str, depth: u8) -> Option<VmtMaterial> {
    if depth > 4 {
        return None;
    }
    let clean = material_path
        .replace('\\', "/")
        .trim_start_matches('/')
        .to_ascii_lowercase();
    let vmt_path = if clean.starts_with("materials/") {
        if clean.ends_with(".vmt") {
            clean
        } else {
            format!("{clean}.vmt")
        }
    } else if clean.ends_with(".vmt") {
        format!("materials/{clean}")
    } else {
        format!("materials/{clean}.vmt")
    };

    let (bytes, _) = vfs.read_file(&vmt_path).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let (shader, props, nested) = parse_vmt_text(&text);

    if shader.eq_ignore_ascii_case("patch") {
        let mut base = if let Some(inc) = props.get("include") {
            load_vmt_inner(vfs, inc, depth + 1).unwrap_or_else(|| VmtMaterial {
                color: [1.0, 1.0, 1.0],
                envmap_tint: [1.0, 1.0, 1.0],
                ..Default::default()
            })
        } else {
            VmtMaterial {
                color: [1.0, 1.0, 1.0],
                envmap_tint: [1.0, 1.0, 1.0],
                ..Default::default()
            }
        };

        for section in ["insert", "replace"] {
            if let Some(map) = nested.get(section) {
                for (k, v) in map {
                    base.params.insert(k.clone(), v.clone());
                }
            }
        }
        apply_params(&mut base);
        return Some(base);
    }

    let mut mat = VmtMaterial {
        shader,
        color: [1.0, 1.0, 1.0],
        envmap_tint: [1.0, 1.0, 1.0],
        params: props,
        ..Default::default()
    };
    apply_params(&mut mat);
    Some(mat)
}

fn apply_params(mat: &mut VmtMaterial) {
    if let Some(bt) = mat.params.get("$basetexture") {
        mat.base_texture = Some(normalize_texture_path(bt));
    }
    if let Some(bm) = mat.params.get("$bumpmap") {
        mat.bump_map = Some(normalize_texture_path(bm));
    }
    mat.translucent = is_truthy(mat.params.get("$translucent"));
    mat.alpha_test = is_truthy(mat.params.get("$alphatest"));
    mat.no_cull = is_truthy(mat.params.get("$nocull"));
    if let Some(c) = mat.params.get("$color2").or_else(|| mat.params.get("$color")) {
        if let Some(rgb) = parse_color(c) {
            mat.color = rgb;
        }
    }
    mat.phong = is_truthy(mat.params.get("$phong"));
    mat.phong_boost = mat
        .params
        .get("$phongboost")
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(1.0)
        .clamp(0.0, 20.0);
    mat.phong_exponent = mat
        .params
        .get("$phongexponent")
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(5.0)
        .clamp(0.5, 150.0);
    mat.rimlight = is_truthy(mat.params.get("$rimlight"));
    mat.rimlight_boost = mat
        .params
        .get("$rimlightboost")
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(1.0)
        .clamp(0.0, 10.0);
    mat.has_envmap = mat
        .params
        .get("$envmap")
        .map(|s| {
            let t = s.trim();
            !t.is_empty() && t != "0" && !t.eq_ignore_ascii_case("none")
        })
        .unwrap_or(false);
    mat.envmap_tint = mat
        .params
        .get("$envmaptint")
        .and_then(|s| parse_hdr_color(s))
        .unwrap_or([1.0, 1.0, 1.0]);
}

fn is_truthy(val: Option<&String>) -> bool {
    val.map(|s| {
        let t = s.trim();
        t == "1" || t.eq_ignore_ascii_case("true") || t.eq_ignore_ascii_case("yes")
    })
    .unwrap_or(false)
}

fn normalize_texture_path(raw: &str) -> String {
    let s = raw
        .trim()
        .replace('\\', "/")
        .trim_start_matches('/')
        .to_ascii_lowercase();
    let s = s.strip_suffix(".vtf").unwrap_or(&s);
    if s.starts_with("materials/") {
        format!("{s}.vtf")
    } else {
        format!("materials/{s}.vtf")
    }
}

fn parse_hdr_color(raw: &str) -> Option<[f32; 3]> {
    let trimmed = raw.trim();
    let is_byte = trimmed.starts_with('{');
    let inner = trimmed.trim_matches(|c| c == '{' || c == '}' || c == '[' || c == ']');
    let nums: Vec<f32> = inner
        .split_whitespace()
        .filter_map(|p| p.parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .collect();
    if nums.len() >= 3 {
        if is_byte {
            Some([
                (nums[0] / 255.0).clamp(0.0, 4.0),
                (nums[1] / 255.0).clamp(0.0, 4.0),
                (nums[2] / 255.0).clamp(0.0, 4.0),
            ])
        } else {
            Some([
                nums[0].clamp(0.0, 4.0),
                nums[1].clamp(0.0, 4.0),
                nums[2].clamp(0.0, 4.0),
            ])
        }
    } else {
        None
    }
}

fn parse_color(raw: &str) -> Option<[f32; 3]> {
    let trimmed = raw.trim();
    let is_byte = trimmed.starts_with('{');
    let inner = trimmed.trim_matches(|c| c == '{' || c == '}' || c == '[' || c == ']');
    let nums: Vec<f32> = inner
        .split_whitespace()
        .filter_map(|p| p.parse::<f32>().ok())
        .collect();
    if nums.len() >= 3 {
        if is_byte || nums.iter().any(|&v| v > 1.5) {
            Some([
                (nums[0] / 255.0).clamp(0.0, 1.0),
                (nums[1] / 255.0).clamp(0.0, 1.0),
                (nums[2] / 255.0).clamp(0.0, 1.0),
            ])
        } else {
            Some([
                nums[0].clamp(0.0, 1.0),
                nums[1].clamp(0.0, 1.0),
                nums[2].clamp(0.0, 1.0),
            ])
        }
    } else {
        None
    }
}

fn tokenize_vmt(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        // Line comment //
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '{' || c == '}' {
            tokens.push(c.to_string());
            i += 1;
            continue;
        }
        if c == '"' {
            i += 1;
            let mut buf = String::new();
            while i < chars.len() && chars[i] != '"' {
                buf.push(chars[i]);
                i += 1;
            }
            if i < chars.len() {
                i += 1;
            }
            tokens.push(buf);
            continue;
        }
        let mut buf = String::new();
        while i < chars.len()
            && !chars[i].is_whitespace()
            && chars[i] != '{'
            && chars[i] != '}'
            && chars[i] != '"'
        {
            if chars[i] == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
                break;
            }
            buf.push(chars[i]);
            i += 1;
        }
        if !buf.is_empty() {
            tokens.push(buf);
        }
    }
    tokens
}

fn parse_vmt_text(input: &str) -> (String, HashMap<String, String>, HashMap<String, HashMap<String, String>>) {
    let tokens = tokenize_vmt(input);
    let mut props = HashMap::new();
    let mut nested = HashMap::new();
    if tokens.is_empty() {
        return (String::new(), props, nested);
    }

    let shader = tokens[0].clone();
    let mut i = 1;
    if i < tokens.len() && tokens[i] == "{" {
        i += 1;
    }

    while i < tokens.len() {
        let key = tokens[i].to_ascii_lowercase();
        i += 1;
        if key == "}" {
            break;
        }
        if i >= tokens.len() {
            break;
        }
        if tokens[i] == "{" {
            // Nested block (e.g. "insert", "replace", "proxies")
            i += 1;
            let mut sub = HashMap::new();
            let mut depth = 1usize;
            while i < tokens.len() && depth > 0 {
                if tokens[i] == "{" {
                    depth += 1;
                    i += 1;
                } else if tokens[i] == "}" {
                    depth -= 1;
                    i += 1;
                } else if depth == 1 && i + 1 < tokens.len() && tokens[i + 1] != "{" && tokens[i + 1] != "}" {
                    let sk = tokens[i].to_ascii_lowercase();
                    let sv = tokens[i + 1].clone();
                    sub.insert(sk, sv);
                    i += 2;
                } else {
                    i += 1;
                }
            }
            nested.insert(key, sub);
        } else {
            let val = tokens[i].clone();
            i += 1;
            // Skip DX8/console conditional overrides so DX9 values aren't clobbered.
            let mut skip_prop = false;
            if i < tokens.len() && tokens[i].starts_with('[') && tokens[i].ends_with(']') {
                let cond = tokens[i].to_ascii_lowercase();
                if !cond.starts_with("[!")
                    && (cond.contains("$dx8") || cond.contains("$sw") || cond.contains("$x360"))
                {
                    skip_prop = true;
                }
                i += 1;
            }
            if !skip_prop {
                props.insert(key, val);
            }
        }
    }

    (shader, props, nested)
}
