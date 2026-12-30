use crate::source::vmt::load_vmt;
use crate::source::vtf::decode_vtf;
use crate::vpk_fs::Tf2Filesystem;
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const SKYBOX_FACE_SIZE: u32 = 512;
const FACE_SUFFIXES: [&str; 6] = ["ft", "bk", "lf", "rt", "up", "dn"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkyboxFaceTexture {
    pub width: u32,
    pub height: u32,
    /// Base64-encoded opaque RGBA8 bytes (`width * height * 4`).
    pub rgba_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapEnvironmentPayload {
    pub map_id: String,
    pub sky_name: String,
    pub face_size: u32,
    /// Deduplicated skybox face textures (shared `side` VTFs sent once).
    pub textures: Vec<SkyboxFaceTexture>,
    /// Index into `textures` for each Source face in order `[ft, bk, lf, rt, up, dn]`.
    pub face_indices: [usize; 6],
}

#[derive(Debug, Clone, Copy)]
struct CuratedSkyboxDef {
    id: &'static str,
    sky_name: &'static str,
}

// Two contrasting TF2 skyboxes for checking weapon/crosshair/HUD readability.
const CURATED_SKYBOXES: &[CuratedSkyboxDef] = &[
    CuratedSkyboxDef {
        id: "badwater",
        sky_name: "sky_hydro_01",
    },
    CuratedSkyboxDef {
        id: "process",
        sky_name: "sky_trainyard_01",
    },
];

pub fn load_map_environment(
    vfs: &Tf2Filesystem,
    map_id: &str,
) -> Result<MapEnvironmentPayload, String> {
    let key = map_id.trim().to_ascii_lowercase();
    let def = CURATED_SKYBOXES
        .iter()
        .find(|m| m.id == key)
        .ok_or_else(|| format!("Unknown TF2 skybox id: {map_id}"))?;

    let (textures, face_indices) = try_load_skybox_named(vfs, def.sky_name)
        .map_err(|e| format!("Failed to load skybox '{}': {e}", def.sky_name))?;

    Ok(MapEnvironmentPayload {
        map_id: def.id.to_string(),
        sky_name: def.sky_name.to_string(),
        face_size: SKYBOX_FACE_SIZE,
        textures,
        face_indices,
    })
}

fn try_load_skybox_named(
    vfs: &Tf2Filesystem,
    sky_name: &str,
) -> Result<(Vec<SkyboxFaceTexture>, [usize; 6]), String> {
    let mut cache: HashMap<(String, bool), usize> = HashMap::new();
    let mut textures: Vec<SkyboxFaceTexture> = Vec::new();
    let mut face_indices = [0usize; 6];

    for (i, suf) in FACE_SUFFIXES.iter().enumerate() {
        let is_down = *suf == "dn";
        let is_side = i < 4;
        let vmt_path = format!("materials/skybox/{sky_name}{suf}.vmt");

        let tex_stem = if let Some(vmt) = load_vmt(vfs, &vmt_path) {
            vmt.base_texture
                .unwrap_or_else(|| format!("skybox/{sky_name}{suf}"))
        } else {
            format!("skybox/{sky_name}{suf}")
        };

        let vtf_path = if tex_stem.starts_with("materials/") {
            if tex_stem.ends_with(".vtf") {
                tex_stem
            } else {
                format!("{tex_stem}.vtf")
            }
        } else if tex_stem.ends_with(".vtf") {
            format!("materials/{tex_stem}")
        } else {
            format!("materials/{tex_stem}.vtf")
        };

        // Some TF2 skyboxes (e.g. sky_hydro_01dn) redirect `dn` to a half-height side VTF.
        let cache_key = (vtf_path.clone(), is_down && !is_side);
        if let Some(&idx) = cache.get(&cache_key) {
            face_indices[i] = idx;
            continue;
        }

        let (bytes, _) = vfs
            .read_file(&vtf_path)
            .map_err(|e| format!("missing skybox VTF {vtf_path}: {e}"))?;
        let decoded = decode_vtf(&bytes, 1024)
            .map_err(|e| format!("decode skybox VTF {vtf_path} failed: {e}"))?;

        let square = normalize_skybox_face(
            &decoded.rgba,
            decoded.width,
            decoded.height,
            SKYBOX_FACE_SIZE,
            is_side,
            is_down,
        );

        let idx = textures.len();
        textures.push(SkyboxFaceTexture {
            width: SKYBOX_FACE_SIZE,
            height: SKYBOX_FACE_SIZE,
            rgba_base64: B64.encode(&square),
        });
        cache.insert(cache_key, idx);
        face_indices[i] = idx;
    }

    Ok((textures, face_indices))
}

/// Normalizes a decoded Source skybox face to a square opaque RGBA8 image of `target_size`.
/// - Half-height side strips (`width == 2 * height`) are placed in the top half and their
///   bottom horizon row is clamped downward to match Source's `scale 1 2` + `CLAMP_T`.
/// - `dn` faces that redirect to a half-height side strip are filled with the horizon row color
///   so the nadir never shows an upside-down side texture.
fn normalize_skybox_face(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    target_size: u32,
    is_side: bool,
    is_down: bool,
) -> Vec<u8> {
    if src_w == 0 || src_h == 0 {
        return vec![0u8; (target_size * target_size * 4) as usize];
    }

    // Special case: `dn` pointing at a half-height side texture (e.g. sky_hydro_01dn -> bk).
    if is_down && src_w >= src_h * 2 {
        let row_off = ((src_h - 1) * src_w * 4) as usize;
        let mut r_sum = 0u64;
        let mut g_sum = 0u64;
        let mut b_sum = 0u64;
        for x in 0..src_w as usize {
            let p = row_off + x * 4;
            r_sum += src[p] as u64;
            g_sum += src[p + 1] as u64;
            b_sum += src[p + 2] as u64;
        }
        let n = src_w as u64;
        let r = (r_sum / n) as u8;
        let g = (g_sum / n) as u8;
        let b = (b_sum / n) as u8;
        let mut out = vec![255u8; (target_size * target_size * 4) as usize];
        for px in out.chunks_exact_mut(4) {
            px[0] = r;
            px[1] = g;
            px[2] = b;
            px[3] = 255;
        }
        return out;
    }

    let (sq_rgba, sq_w, sq_h) = if is_side && src_w >= src_h * 2 {
        let expanded = expand_half_height_clamp(src, src_w, src_h);
        (expanded, src_w, src_w)
    } else {
        let mut copy = src.to_vec();
        for px in copy.chunks_exact_mut(4) {
            px[3] = 255;
        }
        (copy, src_w, src_h)
    };

    if sq_w == target_size && sq_h == target_size {
        return sq_rgba;
    }
    resample_rgba_bilinear(&sq_rgba, sq_w, sq_h, target_size, target_size)
}

fn expand_half_height_clamp(src: &[u8], w: u32, h: u32) -> Vec<u8> {
    let target_h = w;
    let row_bytes = (w * 4) as usize;
    let mut out = vec![255u8; (w * target_h * 4) as usize];
    let copy_rows = h.min(target_h) as usize;

    for y in 0..copy_rows {
        let s_off = y * row_bytes;
        let d_off = y * row_bytes;
        out[d_off..d_off + row_bytes].copy_from_slice(&src[s_off..s_off + row_bytes]);
        for px in out[d_off..d_off + row_bytes].chunks_exact_mut(4) {
            px[3] = 255;
        }
    }

    let last_row_off = (copy_rows.saturating_sub(1)) * row_bytes;
    let last_row = out[last_row_off..last_row_off + row_bytes].to_vec();
    for y in copy_rows..target_h as usize {
        let d_off = y * row_bytes;
        out[d_off..d_off + row_bytes].copy_from_slice(&last_row);
    }
    out
}

fn resample_rgba_bilinear(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    dst_w: u32,
    dst_h: u32,
) -> Vec<u8> {
    let mut out = vec![255u8; (dst_w * dst_h * 4) as usize];
    let sw = src_w as usize;
    let sh = src_h as usize;

    for dy in 0..dst_h {
        let gy = if dst_h > 1 {
            (dy as f32) * ((sh - 1) as f32) / ((dst_h - 1) as f32)
        } else {
            0.0
        };
        let y0 = gy.floor() as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let ty = gy - y0 as f32;

        for dx in 0..dst_w {
            let gx = if dst_w > 1 {
                (dx as f32) * ((sw - 1) as f32) / ((dst_w - 1) as f32)
            } else {
                0.0
            };
            let x0 = gx.floor() as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let tx = gx - x0 as f32;

            let i00 = (y0 * sw + x0) * 4;
            let i10 = (y0 * sw + x1) * 4;
            let i01 = (y1 * sw + x0) * 4;
            let i11 = (y1 * sw + x1) * 4;
            let o = ((dy * dst_w + dx) * 4) as usize;

            for c in 0..3 {
                let top = src[i00 + c] as f32 * (1.0 - tx) + src[i10 + c] as f32 * tx;
                let bot = src[i01 + c] as f32 * (1.0 - tx) + src[i11 + c] as f32 * tx;
                out[o + c] = (top * (1.0 - ty) + bot * ty).round().clamp(0.0, 255.0) as u8;
            }
            out[o + 3] = 255;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::steam::detect_tf2_install;
    use std::path::Path;

    #[test]
    fn test_expand_half_height_clamps_horizon_row() {
        let mut src = vec![0u8; 4 * 2 * 4];
        for x in 0..4 {
            let p0 = x * 4;
            src[p0..p0 + 4].copy_from_slice(&[255, 0, 0, 255]);
            let p1 = (4 + x) * 4;
            src[p1..p1 + 4].copy_from_slice(&[10, 200, 30, 128]);
        }
        let expanded = expand_half_height_clamp(&src, 4, 2);
        assert_eq!(expanded.len(), 4 * 4 * 4);
        assert_eq!(&expanded[0..4], &[255, 0, 0, 255]);
        assert_eq!(&expanded[4 * 4..4 * 4 + 4], &[10, 200, 30, 255]);
        assert_eq!(&expanded[3 * 4 * 4..3 * 4 * 4 + 4], &[10, 200, 30, 255]);
    }

    #[test]
    fn test_local_tf2_skyboxes_load_from_vpk() {
        let Some(install) = detect_tf2_install() else {
            return;
        };
        let vfs = Tf2Filesystem::mount(Path::new(&install.tf2_root), false).unwrap();

        for map in CURATED_SKYBOXES {
            let env = load_map_environment(&vfs, map.id)
                .unwrap_or_else(|e| panic!("{} failed: {e}", map.id));
            assert_eq!(env.sky_name, map.sky_name);
            assert_eq!(env.face_size, SKYBOX_FACE_SIZE);
            assert!(!env.textures.is_empty());
            assert!(env.face_indices.iter().all(|&idx| idx < env.textures.len()));
        }
    }
}
