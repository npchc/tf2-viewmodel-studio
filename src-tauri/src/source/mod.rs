pub mod environment;
pub mod graphics;
pub mod hud;
pub mod items_game;
pub mod mdl;
pub mod vmt;
pub mod vtf;
pub mod vtx;
pub mod vvd;

use crate::source::mdl::{MdlBone, MdlFile};
use crate::source::vmt::load_vmt;
use crate::source::vtf::decode_vtf;
use crate::source::vtx::VtxFile;
use crate::source::vvd::VvdFile;
use crate::vpk_fs::{normalize_vpk_path, Tf2Filesystem};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AssetError {
    #[error("VPK error: {0}")]
    Vpk(#[from] crate::vpk_fs::VpkError),
    #[error("MDL error: {0}")]
    Mdl(#[from] mdl::MdlError),
    #[error("VVD error: {0}")]
    Vvd(#[from] vvd::VvdError),
    #[error("VTX error: {0}")]
    Vtx(#[from] vtx::VtxError),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SequenceSummary {
    pub index: usize,
    pub name: String,
    pub activity: String,
    pub fps: f32,
    pub num_frames: i32,
    pub looping: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedMaterial {
    pub name: String,
    pub color: [f32; 3],
    pub translucent: bool,
    pub alpha_test: bool,
    pub no_cull: bool,
    pub width: u32,
    pub height: u32,
    /// Base64-encoded RGBA8 bytes (`width * height * 4`)
    pub rgba_base64: Option<String>,
    pub bump_width: u32,
    pub bump_height: u32,
    /// Base64-encoded RGBA8 tangent-space normal map with alpha forced opaque (255).
    pub bump_rgba_base64: Option<String>,
    pub phong: bool,
    pub phong_boost: f32,
    pub phong_exponent: f32,
    pub rimlight: bool,
    pub rimlight_boost: f32,
    pub has_envmap: bool,
    pub envmap_tint: [f32; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedSubMesh {
    pub material_index: usize,
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub uvs: Vec<f32>,
    pub indices: Vec<u32>,
    pub is_left_arm: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedModel {
    pub name: String,
    pub source_archive: String,
    pub materials: Vec<ExportedMaterial>,
    pub submeshes: Vec<ExportedSubMesh>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewmodelPayload {
    pub arms_model: ExportedModel,
    pub weapon_model: Option<ExportedModel>,
    pub sequences: Vec<SequenceSummary>,
    pub active_sequence: String,
    pub active_frame: i32,
    pub fps: f32,
    pub num_frames: i32,
}

// ============================================================================
// Phase 2: GPU SkinnedMesh Rig & Keyframe Streaming
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RigBone {
    pub name: String,
    /// Column-major 4x4 inverse bind matrix in Three.js space (`C * poseToBone * C^T`).
    pub pose_to_bone: [f32; 16],
    /// Matches Horsie's per-class `$weightlist "remove_left_arm"` bone list.
    pub is_left_arm: bool,
    /// Matches Horsie's Sniper `$weightlist "remove_right_arm"` bone list (Huntsman).
    pub is_right_arm: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RigSubMesh {
    pub material_index: usize,
    /// Bind-pose positions in Three.js coordinates (`C * v_src`).
    pub positions: Vec<f32>,
    /// Bind-pose normals in Three.js coordinates (`C * n_src`).
    pub normals: Vec<f32>,
    pub uvs: Vec<f32>,
    /// 4 bone indices per vertex for `THREE.SkinnedMesh` `skinIndex`.
    pub skin_indices: Vec<u16>,
    /// 4 normalized weights per vertex for `THREE.SkinnedMesh` `skinWeight`.
    pub skin_weights: Vec<f32>,
    pub indices: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RigModel {
    pub name: String,
    pub source_archive: String,
    pub materials: Vec<ExportedMaterial>,
    pub bones: Vec<RigBone>,
    pub submeshes: Vec<RigSubMesh>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewmodelRigPayload {
    pub arms_model: RigModel,
    pub weapon_model: Option<RigModel>,
    pub sequences: Vec<SequenceSummary>,
    /// Archive or folder supplying the active `c_<class>_animations.mdl` (or arms MDL fallback).
    pub anim_source_archive: Option<String>,
    /// Official Valve `min_viewmodel_offset` `[forward, right, up]` in Source units.
    pub minmode_offset: [f32; 3],
    pub minmode_source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SequenceKeyframesPayload {
    pub sequence_name: String,
    pub fps: f32,
    pub num_frames: i32,
    pub looping: bool,
    pub arms_bone_count: usize,
    pub weapon_bone_count: usize,
    /// Flat world-space `[px, py, pz, qx, qy, qz, qw]` per bone per frame in Three.js space (kept for exact parity verification).
    pub arms_frames: Vec<f32>,
    /// Flat world-space `[px, py, pz, qx, qy, qz, qw]` per bone per frame in Three.js space.
    pub weapon_frames: Vec<f32>,
    /// Source animation skeleton local-space tracks (Three.js basis) for exact FK interpolation.
    pub anim_bone_count: usize,
    pub anim_parents: Vec<i32>,
    pub anim_frames: Vec<f32>,
    pub arms_parents: Vec<i32>,
    pub arms_anim_match: Vec<i32>,
    pub arms_bind_local: Vec<f32>,
    pub weapon_parents: Vec<i32>,
    /// 0 = unmatched (bind local), 1 = anim_source bone, 2 = arms bone.
    pub weapon_match_source: Vec<i32>,
    pub weapon_match_index: Vec<i32>,
    pub weapon_bind_local: Vec<f32>,
}

/// Resolves TF2 special arm-replacement and arm-bodygroup rules:
/// - Engineer Gunslinger (`c_engineer_gunslinger.mdl`) replaces `c_engineer_arms.mdl` completely
///   instead of bonemerging on top of the gloved right arm.
/// - Pyro Hot Hand (`c_slapping_glove.mdl`) sets `c_pyro_arms.mdl` bodygroup `righthand = 1`
///   (blank) so the stock glove doesn't clip through the slapping glove.
fn resolve_arms_and_weapon_overrides<'a>(
    arms_mdl_path: &'a str,
    weapon_mdl_path: Option<&'a str>,
) -> (&'a str, Option<&'a str>, HashMap<&'static str, usize>) {
    let mut arms_bodygroups: HashMap<&'static str, usize> = HashMap::new();
    if let Some(wp) = weapon_mdl_path {
        let wp_l = wp.replace('\\', "/").to_ascii_lowercase();
        if wp_l.ends_with("/c_engineer_gunslinger.mdl") || wp_l == "c_engineer_gunslinger.mdl" {
            return (wp, None, arms_bodygroups);
        }
        if wp_l.ends_with("/c_slapping_glove.mdl") || wp_l == "c_slapping_glove.mdl" {
            arms_bodygroups.insert("righthand", 1);
        }
    }
    (arms_mdl_path, weapon_mdl_path, arms_bodygroups)
}

/// Loads static bind-pose GPU-skinned meshes, textures, inverse bind matrices,
/// sequence catalog, and official Valve `min_viewmodel_offset` once per weapon load.
pub fn load_viewmodel_rig(
    vfs: &Tf2Filesystem,
    minmode_table: &HashMap<String, [f32; 3]>,
    class_id: &str,
    arms_mdl_path: &str,
    weapon_mdl_path: Option<&str>,
    team_skin: usize,
) -> Result<ViewmodelRigPayload, AssetError> {
    let (eff_arms_path, eff_weapon_path, arms_bodygroups) =
        resolve_arms_and_weapon_overrides(arms_mdl_path, weapon_mdl_path);

    let (arms_bytes, arms_src) = vfs.read_file(eff_arms_path)?;
    let arms_mdl = MdlFile::parse(arms_bytes)?;

    let anim_mdl_opt = load_primary_anim_mdl(vfs, &arms_mdl);
    let anim_source_archive = anim_mdl_opt
        .as_ref()
        .map(|(_, src)| src.clone())
        .or_else(|| Some(arms_src.clone()));
    let anim_source = anim_mdl_opt
        .as_ref()
        .map(|(m, _)| m)
        .unwrap_or(&arms_mdl);
    let sequences = collect_sequence_summaries(anim_source);

    let arms_rig = assemble_rig_model(
        vfs,
        class_id,
        eff_arms_path,
        &arms_src,
        &arms_mdl,
        team_skin,
        &arms_bodygroups,
    )?;

    let empty_bg = HashMap::new();
    let weapon_rig = if let Some(wp_path) = eff_weapon_path {
        if !wp_path.is_empty() && vfs.exists(wp_path) {
            let (wp_bytes, wp_src) = vfs.read_file(wp_path)?;
            let wp_mdl = MdlFile::parse(wp_bytes)?;
            Some(assemble_rig_model(
                vfs,
                class_id,
                wp_path,
                &wp_src,
                &wp_mdl,
                team_skin,
                &empty_bg,
            )?)
        } else {
            None
        }
    } else {
        None
    };

    let (minmode_offset, minmode_source) = weapon_mdl_path
        .map(normalize_vpk_path)
        .and_then(|norm| minmode_table.get(&norm).copied())
        .map(|off| (off, "items_game.txt".to_string()))
        .unwrap_or(([10.0, 0.0, -10.0], "default".to_string()));

    Ok(ViewmodelRigPayload {
        arms_model: arms_rig,
        weapon_model: weapon_rig,
        sequences,
        anim_source_archive,
        minmode_offset,
        minmode_source,
    })
}

/// Evaluates all frames of a sequence into compact Three.js `(pos, quat)` world bone tracks
/// for both arms and bonemerged weapon — ready for 60+ fps GPU playback with slerp.
pub fn load_sequence_keyframes(
    vfs: &Tf2Filesystem,
    arms_mdl_path: &str,
    weapon_mdl_path: Option<&str>,
    requested_sequence: Option<&str>,
) -> Result<SequenceKeyframesPayload, AssetError> {
    let (eff_arms_path, eff_weapon_path, _) =
        resolve_arms_and_weapon_overrides(arms_mdl_path, weapon_mdl_path);

    let (arms_bytes, _) = vfs.read_file(eff_arms_path)?;
    let arms_mdl = MdlFile::parse(arms_bytes)?;

    let weapon_mdl = if let Some(wp_path) = eff_weapon_path {
        if !wp_path.is_empty() && vfs.exists(wp_path) {
            let (wp_bytes, _) = vfs.read_file(wp_path)?;
            Some(MdlFile::parse(wp_bytes)?)
        } else {
            None
        }
    } else {
        None
    };

    let anim_mdl_opt = load_primary_anim_mdl(vfs, &arms_mdl);
    let anim_source = anim_mdl_opt
        .as_ref()
        .map(|(m, _)| m)
        .unwrap_or(&arms_mdl);
    let sequences = collect_sequence_summaries(anim_source);

    let chosen_seq_idx = pick_sequence_index(&sequences, requested_sequence);
    let (seq_name, fps, num_frames, anim_idx, looping) = if let Some(seq) = anim_source.sequences.get(chosen_seq_idx) {
        let a_idx = seq.anim_index.max(0) as usize;
        let (f, nf) = anim_source
            .anims
            .get(a_idx)
            .map(|a| (a.fps, a.num_frames.max(1)))
            .unwrap_or((30.0, 1));
        (seq.label.clone(), f, nf, a_idx, (seq.flags & 0x0001) != 0)
    } else {
        ("ref".to_string(), 30.0, 1, 0, true)
    };

    let anim_bone_count = anim_source.bones.len();
    let arms_bone_count = arms_mdl.bones.len();
    let weapon_bone_count = weapon_mdl.as_ref().map(|m| m.bones.len()).unwrap_or(0);

    let mut anim_index_by_name: HashMap<String, i32> = HashMap::with_capacity(anim_bone_count);
    let anim_parents: Vec<i32> = anim_source.bones.iter().enumerate().map(|(i, b)| {
        anim_index_by_name.insert(b.name.to_ascii_lowercase(), i as i32);
        b.parent
    }).collect();

    let mut arms_index_by_name: HashMap<String, i32> = HashMap::with_capacity(arms_bone_count);
    let mut arms_parents = Vec::with_capacity(arms_bone_count);
    let mut arms_anim_match = Vec::with_capacity(arms_bone_count);
    let mut arms_bind_local = Vec::with_capacity(arms_bone_count * 7);
    for (i, b) in arms_mdl.bones.iter().enumerate() {
        let key = b.name.to_ascii_lowercase();
        arms_index_by_name.insert(key.clone(), i as i32);
        arms_parents.push(b.parent);
        arms_anim_match.push(anim_index_by_name.get(&key).copied().unwrap_or(-1));
        let local_three = source_mat3x4_to_three_mat3x4(&mat3x4_from_pos_quat(b.pos, b.quat));
        let (lp, lq) = mat3x4_to_pos_quat(&local_three);
        arms_bind_local.extend_from_slice(&lp);
        arms_bind_local.extend_from_slice(&lq);
    }

    let mut weapon_parents = Vec::with_capacity(weapon_bone_count);
    let mut weapon_match_source = Vec::with_capacity(weapon_bone_count);
    let mut weapon_match_index = Vec::with_capacity(weapon_bone_count);
    let mut weapon_bind_local = Vec::with_capacity(weapon_bone_count * 7);
    if let Some(wp) = &weapon_mdl {
        for b in &wp.bones {
            let key = b.name.to_ascii_lowercase();
            weapon_parents.push(b.parent);
            if let Some(&idx) = anim_index_by_name.get(&key) {
                weapon_match_source.push(1);
                weapon_match_index.push(idx);
            } else if let Some(&idx) = arms_index_by_name.get(&key) {
                weapon_match_source.push(2);
                weapon_match_index.push(idx);
            } else {
                weapon_match_source.push(0);
                weapon_match_index.push(-1);
            }
            let local_three = source_mat3x4_to_three_mat3x4(&mat3x4_from_pos_quat(b.pos, b.quat));
            let (lp, lq) = mat3x4_to_pos_quat(&local_three);
            weapon_bind_local.extend_from_slice(&lp);
            weapon_bind_local.extend_from_slice(&lq);
        }
    }

    let mut anim_frames = Vec::with_capacity((num_frames as usize) * anim_bone_count * 7);
    let mut arms_frames = Vec::with_capacity((num_frames as usize) * arms_bone_count * 7);
    let mut weapon_frames = Vec::with_capacity((num_frames as usize) * weapon_bone_count * 7);

    let mut bone_world_by_name: HashMap<String, [f32; 12]> =
        HashMap::with_capacity(anim_bone_count + arms_bone_count);

    for f in 0..num_frames {
        let anim_local_pose = anim_source.eval_anim_frame(anim_idx, f);
        for &(lp_src, lq_src) in &anim_local_pose {
            let local_three = source_mat3x4_to_three_mat3x4(&mat3x4_from_pos_quat(lp_src, lq_src));
            let (lp, lq) = mat3x4_to_pos_quat(&local_three);
            anim_frames.extend_from_slice(&lp);
            anim_frames.extend_from_slice(&lq);
        }

        let anim_world_mats = compute_world_matrices(&anim_source.bones, &anim_local_pose, false);

        bone_world_by_name.clear();
        for (bone, mat) in anim_source.bones.iter().zip(anim_world_mats.iter()) {
            bone_world_by_name.insert(bone.name.to_ascii_lowercase(), *mat);
        }

        let arms_world = build_bonemerged_world(&arms_mdl.bones, &bone_world_by_name, false);
        for (bone, mat) in arms_mdl.bones.iter().zip(arms_world.iter()) {
            bone_world_by_name
                .entry(bone.name.to_ascii_lowercase())
                .or_insert(*mat);
            let three_mat = source_mat3x4_to_three_mat3x4(mat);
            let (pos, quat) = mat3x4_to_pos_quat(&three_mat);
            arms_frames.extend_from_slice(&pos);
            arms_frames.extend_from_slice(&quat);
        }

        if let Some(wp) = &weapon_mdl {
            let wp_world = build_bonemerged_world(&wp.bones, &bone_world_by_name, false);
            for mat in &wp_world {
                let three_mat = source_mat3x4_to_three_mat3x4(mat);
                let (pos, quat) = mat3x4_to_pos_quat(&three_mat);
                weapon_frames.extend_from_slice(&pos);
                weapon_frames.extend_from_slice(&quat);
            }
        }
    }

    Ok(SequenceKeyframesPayload {
        sequence_name: seq_name,
        fps,
        num_frames,
        looping,
        arms_bone_count,
        weapon_bone_count,
        arms_frames,
        weapon_frames,
        anim_bone_count,
        anim_parents,
        anim_frames,
        arms_parents,
        arms_anim_match,
        arms_bind_local,
        weapon_parents,
        weapon_match_source,
        weapon_match_index,
        weapon_bind_local,
    })
}

/// Phase 1 CPU-skinned single-frame loader (kept for backwards compatibility & cross-verification).
pub fn load_viewmodel(
    vfs: &Tf2Filesystem,
    arms_mdl_path: &str,
    weapon_mdl_path: Option<&str>,
    requested_sequence: Option<&str>,
    frame: i32,
    team_skin: usize,
    remove_left_arm: bool,
) -> Result<ViewmodelPayload, AssetError> {
    let (eff_arms_path, eff_weapon_path, arms_bodygroups) =
        resolve_arms_and_weapon_overrides(arms_mdl_path, weapon_mdl_path);

    let (arms_bytes, arms_src) = vfs.read_file(eff_arms_path)?;
    let arms_mdl = MdlFile::parse(arms_bytes)?;

    let anim_mdl_opt = load_primary_anim_mdl(vfs, &arms_mdl);
    let anim_source = anim_mdl_opt
        .as_ref()
        .map(|(m, _)| m)
        .unwrap_or(&arms_mdl);
    let sequences = collect_sequence_summaries(anim_source);

    let chosen_seq_idx = pick_sequence_index(&sequences, requested_sequence);
    let (active_seq_name, fps, num_frames, anim_idx) = if let Some(seq) = anim_source.sequences.get(chosen_seq_idx) {
        let a_idx = seq.anim_index.max(0) as usize;
        let (f, nf) = anim_source
            .anims
            .get(a_idx)
            .map(|a| (a.fps, a.num_frames))
            .unwrap_or((30.0, 1));
        (seq.label.clone(), f, nf, a_idx)
    } else {
        ("ref".to_string(), 30.0, 1, 0)
    };

    let clamped_frame = frame.clamp(0, (num_frames - 1).max(0));
    let anim_local_pose = anim_source.eval_anim_frame(anim_idx, clamped_frame);
    let anim_world_mats = compute_world_matrices(&anim_source.bones, &anim_local_pose, remove_left_arm);

    let mut bone_world_by_name: HashMap<String, [f32; 12]> = HashMap::new();
    for (bone, mat) in anim_source.bones.iter().zip(anim_world_mats.iter()) {
        bone_world_by_name.insert(bone.name.to_ascii_lowercase(), *mat);
    }

    let arms_world = build_bonemerged_world(&arms_mdl.bones, &bone_world_by_name, remove_left_arm);
    for (bone, mat) in arms_mdl.bones.iter().zip(arms_world.iter()) {
        bone_world_by_name
            .entry(bone.name.to_ascii_lowercase())
            .or_insert(*mat);
    }

    let arms_exported = assemble_skinned_model(
        vfs,
        eff_arms_path,
        &arms_src,
        &arms_mdl,
        &arms_world,
        team_skin,
        &arms_bodygroups,
    )?;

    let empty_bg = HashMap::new();
    let weapon_exported = if let Some(wp_path) = eff_weapon_path {
        if !wp_path.is_empty() && vfs.exists(wp_path) {
            let (wp_bytes, wp_src) = vfs.read_file(wp_path)?;
            let wp_mdl = MdlFile::parse(wp_bytes)?;
            let wp_world = build_bonemerged_world(&wp_mdl.bones, &bone_world_by_name, false);
            Some(assemble_skinned_model(
                vfs,
                wp_path,
                &wp_src,
                &wp_mdl,
                &wp_world,
                team_skin,
                &empty_bg,
            )?)
        } else {
            None
        }
    } else {
        None
    };

    Ok(ViewmodelPayload {
        arms_model: arms_exported,
        weapon_model: weapon_exported,
        sequences,
        active_sequence: active_seq_name,
        active_frame: clamped_frame,
        fps,
        num_frames,
    })
}

fn collect_sequence_summaries(anim_source: &MdlFile) -> Vec<SequenceSummary> {
    anim_source
        .sequences
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let (fps, num_frames) = anim_source
                .anims
                .get(s.anim_index.max(0) as usize)
                .map(|a| (a.fps, a.num_frames))
                .unwrap_or((30.0, 1));
            SequenceSummary {
                index: i,
                name: s.label.clone(),
                activity: s.activity_name.clone(),
                fps,
                num_frames,
                looping: (s.flags & 0x0001) != 0,
            }
        })
        .collect()
}

fn load_primary_anim_mdl(vfs: &Tf2Filesystem, arms_mdl: &MdlFile) -> Option<(MdlFile, String)> {
    for inc in &arms_mdl.include_models {
        let norm = inc.replace('\\', "/").trim_start_matches('/').to_ascii_lowercase();
        let full = if norm.starts_with("models/") {
            norm
        } else {
            format!("models/{norm}")
        };
        if let Ok((bytes, src)) = vfs.read_file(&full) {
            if let Ok(parsed) = MdlFile::parse(bytes) {
                if !parsed.sequences.is_empty() {
                    return Some((parsed, src));
                }
            }
        }
    }
    None
}

fn pick_sequence_index(sequences: &[SequenceSummary], requested: Option<&str>) -> usize {
    if sequences.is_empty() {
        return 0;
    }
    if let Some(req) = requested {
        let req_l = req.to_ascii_lowercase();
        if let Some(i) = sequences.iter().position(|s| s.name.to_ascii_lowercase() == req_l) {
            return i;
        }
        if let Some(i) = sequences
            .iter()
            .position(|s| s.name.to_ascii_lowercase().contains(&req_l))
        {
            return i;
        }
    }
    if let Some(i) = sequences
        .iter()
        .position(|s| s.name.to_ascii_lowercase().ends_with("_idle"))
    {
        return i;
    }
    0
}

fn assemble_rig_model(
    vfs: &Tf2Filesystem,
    class_id: &str,
    mdl_path: &str,
    source_archive: &str,
    mdl: &MdlFile,
    team_skin: usize,
    bodygroup_overrides: &HashMap<&str, usize>,
) -> Result<RigModel, AssetError> {
    let stem = mdl_path.strip_suffix(".mdl").unwrap_or(mdl_path);
    let (vvd_bytes, _) = vfs.read_file(&format!("{stem}.vvd"))?;
    let vvd = VvdFile::parse(&vvd_bytes)?;

    let vtx_path = [
        format!("{stem}.dx90.vtx"),
        format!("{stem}.dx80.vtx"),
        format!("{stem}.sw.vtx"),
    ]
    .into_iter()
    .find(|p| vfs.exists(p))
    .unwrap_or_else(|| format!("{stem}.dx90.vtx"));
    let (vtx_bytes, _) = vfs.read_file(&vtx_path)?;
    let vtx = VtxFile::parse(&vtx_bytes)?;

    let bones: Vec<RigBone> = mdl
        .bones
        .iter()
        .map(|b| {
            let three_inv = source_mat3x4_to_three_mat3x4(&b.pose_to_bone);
            RigBone {
                name: b.name.clone(),
                pose_to_bone: mat3x4_to_col_major_mat4(&three_inv),
                is_left_arm: is_horsie_weightlist_bone(class_id, "remove_left_arm", &b.name),
                is_right_arm: is_horsie_weightlist_bone(class_id, "remove_right_arm", &b.name),
            }
        })
        .collect();

    let skin_row = mdl
        .skin_families
        .get(team_skin)
        .or_else(|| mdl.skin_families.first());

    let tex_len = mdl.textures.len();
    let mut used_materials = std::collections::HashSet::new();
    for bp in &mdl.body_parts {
        let model_idx = bodygroup_overrides
            .get(bp.name.to_ascii_lowercase().as_str())
            .copied()
            .unwrap_or(0);
        let Some(mdl_model) = bp.models.get(model_idx).or_else(|| bp.models.first()) else {
            continue;
        };
        for mdl_mesh in &mdl_model.meshes {
            let raw_mat_idx = mdl_mesh.material.max(0) as usize;
            let mat_idx = skin_row
                .and_then(|row| row.get(raw_mat_idx).copied())
                .map(|v| v.max(0) as usize)
                .unwrap_or(raw_mat_idx)
                .min(tex_len.saturating_sub(1));
            used_materials.insert(mat_idx);
        }
    }

    let mut materials = Vec::with_capacity(tex_len.max(1));
    for (idx, tex_name) in mdl.textures.iter().enumerate() {
        if used_materials.contains(&idx) {
            materials.push(resolve_material(vfs, &mdl.texture_dirs, tex_name));
        } else {
            // Preserve mdl material index slots without decoding/sending unused skin textures.
            materials.push(ExportedMaterial {
                name: tex_name.clone(),
                color: [1.0, 1.0, 1.0],
                translucent: false,
                alpha_test: false,
                no_cull: false,
                width: 0,
                height: 0,
                rgba_base64: None,
                bump_width: 0,
                bump_height: 0,
                bump_rgba_base64: None,
                phong: false,
                phong_boost: 0.0,
                phong_exponent: 5.0,
                rimlight: false,
                rimlight_boost: 0.0,
                has_envmap: false,
                envmap_tint: [1.0, 1.0, 1.0],
            });
        }
    }

    let num_bones = mdl.bones.len().max(1) as u16;
    let mut submeshes = Vec::new();

    for (bp_i, bp) in mdl.body_parts.iter().enumerate() {
        let model_idx = bodygroup_overrides
            .get(bp.name.to_ascii_lowercase().as_str())
            .copied()
            .unwrap_or(0);
        let Some(mdl_model) = bp.models.get(model_idx).or_else(|| bp.models.first()) else {
            continue;
        };
        let Some(vtx_model) = vtx
            .body_parts
            .get(bp_i)
            .and_then(|b| b.models.get(model_idx).or_else(|| b.models.first()))
        else {
            continue;
        };
        let model_vert_base = (mdl_model.vertex_index / 48).max(0) as usize;

        for (mesh_i, mdl_mesh) in mdl_model.meshes.iter().enumerate() {
            let Some(vtx_mesh) = vtx_model.meshes.get(mesh_i) else {
                continue;
            };
            if vtx_mesh.indices.is_empty() {
                continue;
            }

            let mesh_vert_base = model_vert_base + mdl_mesh.vertex_offset.max(0) as usize;
            let raw_mat_idx = mdl_mesh.material.max(0) as usize;
            let mat_idx = skin_row
                .and_then(|row| row.get(raw_mat_idx).copied())
                .map(|v| v.max(0) as usize)
                .unwrap_or(raw_mat_idx)
                .min(materials.len().saturating_sub(1));

            let mut remap: HashMap<u32, u32> = HashMap::new();
            let mut positions = Vec::new();
            let mut normals = Vec::new();
            let mut uvs = Vec::new();
            let mut skin_indices = Vec::new();
            let mut skin_weights = Vec::new();
            let mut indices = Vec::with_capacity(vtx_mesh.indices.len());

            for &orig_id in &vtx_mesh.indices {
                let global_v = mesh_vert_base + orig_id as usize;
                let Some(v) = vvd.vertices.get(global_v) else {
                    continue;
                };
                let new_idx = *remap.entry(orig_id).or_insert_with(|| {
                    let idx = (positions.len() / 3) as u32;
                    let tp = source_to_three_vec3(v.position);
                    let tn = normalize3(source_to_three_vec3(v.normal));
                    positions.extend_from_slice(&tp);
                    normals.extend_from_slice(&tn);
                    uvs.push(v.uv[0]);
                    uvs.push(v.uv[1]);

                    let count = (v.num_bones as usize).clamp(1, 3);
                    let mut bi = [0u16; 4];
                    let mut bw = [0.0f32; 4];
                    let mut sum = 0.0f32;
                    for k in 0..count {
                        let w = v.bone_weights[k].max(0.0);
                        bi[k] = (v.bone_indices[k] as u16).min(num_bones - 1);
                        bw[k] = w;
                        sum += w;
                    }
                    if sum > 1e-6 {
                        for w in &mut bw {
                            *w /= sum;
                        }
                    } else {
                        bi[0] = 0;
                        bw[0] = 1.0;
                    }
                    skin_indices.extend_from_slice(&bi);
                    skin_weights.extend_from_slice(&bw);
                    idx
                });
                indices.push(new_idx);
            }

            if !indices.is_empty() {
                submeshes.push(RigSubMesh {
                    material_index: mat_idx,
                    positions,
                    normals,
                    uvs,
                    skin_indices,
                    skin_weights,
                    indices,
                });
            }
        }
    }

    Ok(RigModel {
        name: mdl.name.clone(),
        source_archive: source_archive.to_string(),
        materials,
        bones,
        submeshes,
    })
}

fn assemble_skinned_model(
    vfs: &Tf2Filesystem,
    mdl_path: &str,
    source_archive: &str,
    mdl: &MdlFile,
    world_mats: &[[f32; 12]],
    team_skin: usize,
    bodygroup_overrides: &HashMap<&str, usize>,
) -> Result<ExportedModel, AssetError> {
    let stem = mdl_path.strip_suffix(".mdl").unwrap_or(mdl_path);
    let (vvd_bytes, _) = vfs.read_file(&format!("{stem}.vvd"))?;
    let vvd = VvdFile::parse(&vvd_bytes)?;

    let vtx_path = [
        format!("{stem}.dx90.vtx"),
        format!("{stem}.dx80.vtx"),
        format!("{stem}.sw.vtx"),
    ]
    .into_iter()
    .find(|p| vfs.exists(p))
    .unwrap_or_else(|| format!("{stem}.dx90.vtx"));
    let (vtx_bytes, _) = vfs.read_file(&vtx_path)?;
    let vtx = VtxFile::parse(&vtx_bytes)?;

    let skin_mats: Vec<[f32; 12]> = mdl
        .bones
        .iter()
        .enumerate()
        .map(|(i, b)| mat3x4_mul(&world_mats[i], &b.pose_to_bone))
        .collect();

    let left_arm_flags: Vec<bool> = mdl
        .bones
        .iter()
        .map(|b| is_horsie_left_arm_bone("", &b.name))
        .collect();

    let skin_row = mdl
        .skin_families
        .get(team_skin)
        .or_else(|| mdl.skin_families.first());

    let tex_len = mdl.textures.len();
    let mut used_materials = std::collections::HashSet::new();
    for bp in &mdl.body_parts {
        let model_idx = bodygroup_overrides
            .get(bp.name.to_ascii_lowercase().as_str())
            .copied()
            .unwrap_or(0);
        let Some(mdl_model) = bp.models.get(model_idx).or_else(|| bp.models.first()) else {
            continue;
        };
        for mdl_mesh in &mdl_model.meshes {
            let raw_mat_idx = mdl_mesh.material.max(0) as usize;
            let mat_idx = skin_row
                .and_then(|row| row.get(raw_mat_idx).copied())
                .map(|v| v.max(0) as usize)
                .unwrap_or(raw_mat_idx)
                .min(tex_len.saturating_sub(1));
            used_materials.insert(mat_idx);
        }
    }

    let mut materials = Vec::with_capacity(tex_len.max(1));
    for (idx, tex_name) in mdl.textures.iter().enumerate() {
        if used_materials.contains(&idx) {
            materials.push(resolve_material(vfs, &mdl.texture_dirs, tex_name));
        } else {
            // Preserve mdl material index slots without decoding/sending unused skin textures.
            materials.push(ExportedMaterial {
                name: tex_name.clone(),
                color: [1.0, 1.0, 1.0],
                translucent: false,
                alpha_test: false,
                no_cull: false,
                width: 0,
                height: 0,
                rgba_base64: None,
                bump_width: 0,
                bump_height: 0,
                bump_rgba_base64: None,
                phong: false,
                phong_boost: 0.0,
                phong_exponent: 5.0,
                rimlight: false,
                rimlight_boost: 0.0,
                has_envmap: false,
                envmap_tint: [1.0, 1.0, 1.0],
            });
        }
    }

    let mut submeshes = Vec::new();
    for (bp_i, bp) in mdl.body_parts.iter().enumerate() {
        let model_idx = bodygroup_overrides
            .get(bp.name.to_ascii_lowercase().as_str())
            .copied()
            .unwrap_or(0);
        let Some(mdl_model) = bp.models.get(model_idx).or_else(|| bp.models.first()) else {
            continue;
        };
        let Some(vtx_model) = vtx
            .body_parts
            .get(bp_i)
            .and_then(|b| b.models.get(model_idx).or_else(|| b.models.first()))
        else {
            continue;
        };
        let model_vert_base = (mdl_model.vertex_index / 48).max(0) as usize;

        for (mesh_i, mdl_mesh) in mdl_model.meshes.iter().enumerate() {
            let Some(vtx_mesh) = vtx_model.meshes.get(mesh_i) else {
                continue;
            };
            if vtx_mesh.indices.is_empty() {
                continue;
            }

            let mesh_vert_base = model_vert_base + mdl_mesh.vertex_offset.max(0) as usize;
            let raw_mat_idx = mdl_mesh.material.max(0) as usize;
            let mat_idx = skin_row
                .and_then(|row| row.get(raw_mat_idx).copied())
                .map(|v| v.max(0) as usize)
                .unwrap_or(raw_mat_idx)
                .min(materials.len().saturating_sub(1));

            let mut remap: HashMap<u32, u32> = HashMap::new();
            let mut positions = Vec::new();
            let mut normals = Vec::new();
            let mut uvs = Vec::new();
            let mut indices = Vec::with_capacity(vtx_mesh.indices.len());
            let mut left_arm_verts = 0usize;
            let mut total_verts = 0usize;

            for &orig_id in &vtx_mesh.indices {
                let global_v = mesh_vert_base + orig_id as usize;
                let Some(v) = vvd.vertices.get(global_v) else {
                    continue;
                };
                let new_idx = *remap.entry(orig_id).or_insert_with(|| {
                    let idx = (positions.len() / 3) as u32;
                    let (sp, sn, is_la) = skin_vertex(v, &skin_mats, &left_arm_flags);
                    if is_la {
                        left_arm_verts += 1;
                    }
                    total_verts += 1;

                    let tp = source_to_three_vec3(sp);
                    let tn = normalize3(source_to_three_vec3(sn));
                    positions.extend_from_slice(&tp);
                    normals.extend_from_slice(&tn);
                    uvs.push(v.uv[0]);
                    uvs.push(v.uv[1]);
                    idx
                });
                indices.push(new_idx);
            }

            if !indices.is_empty() {
                submeshes.push(ExportedSubMesh {
                    material_index: mat_idx,
                    positions,
                    normals,
                    uvs,
                    indices,
                    is_left_arm: total_verts > 0 && left_arm_verts * 2 >= total_verts,
                });
            }
        }
    }

    Ok(ExportedModel {
        name: mdl.name.clone(),
        source_archive: source_archive.to_string(),
        materials,
        submeshes,
    })
}

fn resolve_material(vfs: &Tf2Filesystem, dirs: &[String], tex_name: &str) -> ExportedMaterial {
    let mut found_vmt = None;
    for dir in dirs {
        let d = dir.replace('\\', "/").trim_matches('/').to_string();
        let candidate = if d.is_empty() {
            tex_name.to_string()
        } else {
            format!("{d}/{tex_name}")
        };
        if let Some(vmt) = load_vmt(vfs, &candidate) {
            found_vmt = Some(vmt);
            break;
        }
    }
    if found_vmt.is_none() {
        found_vmt = load_vmt(vfs, tex_name);
    }

    if let Some(vmt) = found_vmt {
        let decoded = vmt
            .base_texture
            .as_deref()
            .and_then(|p| vfs.read_file(p).ok())
            .and_then(|(bytes, _)| decode_vtf(&bytes, 1024).ok());

        let (width, height, rgba_base64) = match decoded {
            Some(tex) => (tex.width, tex.height, Some(B64.encode(&tex.rgba))),
            None => (0, 0, None),
        };

        let decoded_bump = vmt
            .bump_map
            .as_deref()
            .and_then(|p| vfs.read_file(p).ok())
            .and_then(|(bytes, _)| decode_vtf(&bytes, 512).ok())
            .map(|mut tex| {
                // TF2 packs phong/specular masks inside normal map alpha; keep normalMap opaque.
                for px in tex.rgba.chunks_exact_mut(4) {
                    px[3] = 255;
                }
                tex
            });

        let (bump_width, bump_height, bump_rgba_base64) = match decoded_bump {
            Some(tex) => (tex.width, tex.height, Some(B64.encode(&tex.rgba))),
            None => (0, 0, None),
        };

        ExportedMaterial {
            name: tex_name.to_string(),
            color: vmt.color,
            translucent: vmt.translucent,
            alpha_test: vmt.alpha_test,
            no_cull: vmt.no_cull,
            width,
            height,
            rgba_base64,
            bump_width,
            bump_height,
            bump_rgba_base64,
            phong: vmt.phong,
            phong_boost: vmt.phong_boost,
            phong_exponent: vmt.phong_exponent,
            rimlight: vmt.rimlight,
            rimlight_boost: vmt.rimlight_boost,
            has_envmap: vmt.has_envmap,
            envmap_tint: vmt.envmap_tint,
        }
    } else {
        ExportedMaterial {
            name: tex_name.to_string(),
            color: [0.72, 0.72, 0.75],
            translucent: false,
            alpha_test: false,
            no_cull: false,
            width: 0,
            height: 0,
            rgba_base64: None,
            bump_width: 0,
            bump_height: 0,
            bump_rgba_base64: None,
            phong: false,
            phong_boost: 0.0,
            phong_exponent: 5.0,
            rimlight: false,
            rimlight_boost: 0.0,
            has_envmap: false,
            envmap_tint: [1.0, 1.0, 1.0],
        }
    }
}

fn skin_vertex(
    v: &vvd::StudioVertex,
    skin_mats: &[[f32; 12]],
    left_arm_flags: &[bool],
) -> ([f32; 3], [f32; 3], bool) {
    let count = (v.num_bones as usize).clamp(1, 3);
    let mut out_p = [0.0f32; 3];
    let mut out_n = [0.0f32; 3];
    let mut weight_sum = 0.0f32;
    let mut la_weight = 0.0f32;

    for k in 0..count {
        let w = v.bone_weights[k];
        if w <= 0.0 {
            continue;
        }
        let b_idx = v.bone_indices[k] as usize;
        if let Some(m) = skin_mats.get(b_idx) {
            let tp = mat3x4_transform_point(m, v.position);
            let tn = mat3x4_transform_dir(m, v.normal);
            out_p[0] += tp[0] * w;
            out_p[1] += tp[1] * w;
            out_p[2] += tp[2] * w;
            out_n[0] += tn[0] * w;
            out_n[1] += tn[1] * w;
            out_n[2] += tn[2] * w;
            weight_sum += w;
            if left_arm_flags.get(b_idx).copied().unwrap_or(false) {
                la_weight += w;
            }
        }
    }

    if weight_sum <= 1e-6 {
        return (v.position, v.normal, false);
    }

    (out_p, out_n, la_weight >= 0.5)
}

fn compute_world_matrices(
    bones: &[MdlBone],
    local_poses: &[([f32; 3], [f32; 4])],
    collapse_left_arm: bool,
) -> Vec<[f32; 12]> {
    let mut world = vec![mat3x4_identity(); bones.len()];
    for (i, bone) in bones.iter().enumerate() {
        let (pos, quat) = local_poses.get(i).copied().unwrap_or((bone.pos, bone.quat));
        let mut local = mat3x4_from_pos_quat(pos, quat);
        if collapse_left_arm && is_horsie_left_arm_bone("", &bone.name) {
            local[3] -= 200.0;
            local[11] -= 200.0;
        }
        world[i] = if bone.parent >= 0 && (bone.parent as usize) < i {
            mat3x4_mul(&world[bone.parent as usize], &local)
        } else {
            local
        };
    }
    world
}

fn build_bonemerged_world(
    bones: &[MdlBone],
    parent_by_name: &HashMap<String, [f32; 12]>,
    collapse_left_arm: bool,
) -> Vec<[f32; 12]> {
    let mut world = vec![mat3x4_identity(); bones.len()];
    for (i, bone) in bones.iter().enumerate() {
        let key = bone.name.to_ascii_lowercase();
        if let Some(&matched) = parent_by_name.get(&key) {
            world[i] = matched;
            continue;
        }
        let mut local = mat3x4_from_pos_quat(bone.pos, bone.quat);
        if collapse_left_arm && is_horsie_left_arm_bone("", &bone.name) {
            local[3] -= 200.0;
            local[11] -= 200.0;
        }
        world[i] = if bone.parent >= 0 && (bone.parent as usize) < i {
            mat3x4_mul(&world[bone.parent as usize], &local)
        } else {
            local
        };
    }
    world
}

/// Exact weightlist lookup directly from embedded `compiler_rules.json` (single source of truth
/// shared with the VPK compiler), falling back to `is_horsie_left_arm_bone` for left arm only.
pub fn is_horsie_weightlist_bone(class_id: &str, weightlist_name: &str, bone_name: &str) -> bool {
    let lower_bone = bone_name.to_ascii_lowercase();
    if let Some(cr) = crate::horsie::compiler_rules::class_rules(&class_id.to_ascii_lowercase()) {
        if let Some(entries) = cr.weightlists.get(weightlist_name) {
            return entries
                .iter()
                .any(|(b, w)| *w > 0.0 && b.to_ascii_lowercase() == lower_bone);
        }
    }
    if weightlist_name == "remove_left_arm" {
        is_horsie_left_arm_bone(class_id, bone_name)
    } else {
        false
    }
}

/// Exact per-class bone matching based on Horsie's `_dev/batch/remove_left_arm.bat` weightlists.
pub fn is_horsie_left_arm_bone(class_id: &str, bone_name: &str) -> bool {
    let l = bone_name.to_ascii_lowercase();
    let cls = class_id.to_ascii_lowercase();

    // Class-specific exclusions verified in Horsie's weightlists:
    if (cls == "medic" || cls == "spy") && l == "bip_hand_l" {
        return false;
    }
    if cls == "engineer" && l == "vm_weapon_bone_l" {
        return false;
    }
    if (cls == "soldier" || cls == "demoman" || cls == "engineer" || cls == "spy")
        && l == "bip_collar_l"
    {
        return false;
    }

    // Class-specific inclusions verified in Horsie's weightlists:
    if cls == "heavy" && l == "vm_weapon_bone" {
        return true;
    }
    if cls == "engineer" && l == "forearm_twist_01_l" {
        return true;
    }

    // Shared left arm & finger chain across classes:
    matches!(
        l.as_str(),
        "bip_collar_l"
            | "bip_upperarm_l"
            | "bip_lowerarm_l"
            | "bip_wrist_l"
            | "bip_hand_l"
            | "effect_hand_l"
            | "weapon_bone_l"
            | "vm_weapon_bone_l"
            | "vm_weapon_bone_l_1"
            | "vm_weapon_bone_l_2"
            | "vm_weapon_bone_1_l"
            | "vm_weapon_bone_2_l"
            | "vm_weapon_bone_3_l"
            | "vm_weapon_bone_4_l"
            | "forearm_twist_01_l"
    ) || (l.starts_with("bip_")
        && l.ends_with("_l")
        && (l.contains("thumb")
            || l.contains("index")
            || l.contains("middle")
            || l.contains("ring")
            || l.contains("pinky")))
}

/// Proper right-handed rotation from Source (`+X` forward, `+Y` left, `+Z` up)
/// to Three.js (`+X` right, `+Y` up, `-Z` forward). `det(C) = +1`.
#[inline]
pub fn source_to_three_vec3(v: [f32; 3]) -> [f32; 3] {
    [-v[1], v[2], -v[0]]
}

/// Similarity transform `C * M_src * C^T` mapping a Source 3x4 rigid matrix to Three.js space.
pub fn source_mat3x4_to_three_mat3x4(m: &[f32; 12]) -> [f32; 12] {
    const MAP: [(usize, f32); 3] = [(1, -1.0), (2, 1.0), (0, -1.0)];
    let mut out = [0.0f32; 12];
    for r in 0..3 {
        let (sr, sign_r) = MAP[r];
        for c in 0..3 {
            let (sc, sign_c) = MAP[c];
            out[r * 4 + c] = sign_r * sign_c * m[sr * 4 + sc];
        }
        out[r * 4 + 3] = sign_r * m[sr * 4 + 3];
    }
    out
}

fn mat3x4_to_col_major_mat4(m: &[f32; 12]) -> [f32; 16] {
    [
        m[0], m[4], m[8], 0.0,
        m[1], m[5], m[9], 0.0,
        m[2], m[6], m[10], 0.0,
        m[3], m[7], m[11], 1.0,
    ]
}

/// Extracts `(position, unit_quaternion [x,y,z,w])` from a rigid 3x4 matrix (Shepperd's method).
fn mat3x4_to_pos_quat(m: &[f32; 12]) -> ([f32; 3], [f32; 4]) {
    let pos = [m[3], m[7], m[11]];
    let m00 = m[0];
    let m01 = m[1];
    let m02 = m[2];
    let m10 = m[4];
    let m11 = m[5];
    let m12 = m[6];
    let m20 = m[8];
    let m21 = m[9];
    let m22 = m[10];

    let trace = m00 + m11 + m22;
    let (x, y, z, w) = if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        ((m21 - m12) / s, (m02 - m20) / s, (m10 - m01) / s, 0.25 * s)
    } else if m00 > m11 && m00 > m22 {
        let s = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
        (0.25 * s, (m01 + m10) / s, (m02 + m20) / s, (m21 - m12) / s)
    } else if m11 > m22 {
        let s = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
        ((m01 + m10) / s, 0.25 * s, (m12 + m21) / s, (m02 - m20) / s)
    } else {
        let s = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
        ((m02 + m20) / s, (m12 + m21) / s, 0.25 * s, (m10 - m01) / s)
    };

    let len = (x * x + y * y + z * z + w * w).sqrt();
    let quat = if len > 1e-8 {
        [x / len, y / len, z / len, w / len]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    };
    (pos, quat)
}

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len > 1e-6 {
        [v[0] / len, v[1] / len, v[2] / len]
    } else {
        [0.0, 1.0, 0.0]
    }
}

fn mat3x4_identity() -> [f32; 12] {
    [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]
}

pub(crate) fn mat3x4_from_pos_quat(p: [f32; 3], q: [f32; 4]) -> [f32; 12] {
    let [x, y, z, w] = q;
    let xx = x * x;
    let yy = y * y;
    let zz = z * z;
    let xy = x * y;
    let xz = x * z;
    let yz = y * z;
    let wx = w * x;
    let wy = w * y;
    let wz = w * z;

    [
        1.0 - 2.0 * (yy + zz),
        2.0 * (xy - wz),
        2.0 * (xz + wy),
        p[0],
        2.0 * (xy + wz),
        1.0 - 2.0 * (xx + zz),
        2.0 * (yz - wx),
        p[1],
        2.0 * (xz - wy),
        2.0 * (yz + wx),
        1.0 - 2.0 * (xx + yy),
        p[2],
    ]
}

pub(crate) fn mat3x4_mul(a: &[f32; 12], b: &[f32; 12]) -> [f32; 12] {
    let mut out = [0.0f32; 12];
    for r in 0..3 {
        let ra = r * 4;
        for c in 0..3 {
            out[ra + c] = a[ra] * b[c] + a[ra + 1] * b[4 + c] + a[ra + 2] * b[8 + c];
        }
        out[ra + 3] = a[ra] * b[3] + a[ra + 1] * b[7] + a[ra + 2] * b[11] + a[ra + 3];
    }
    out
}

fn mat3x4_transform_point(m: &[f32; 12], p: [f32; 3]) -> [f32; 3] {
    [
        m[0] * p[0] + m[1] * p[1] + m[2] * p[2] + m[3],
        m[4] * p[0] + m[5] * p[1] + m[6] * p[2] + m[7],
        m[8] * p[0] + m[9] * p[1] + m[10] * p[2] + m[11],
    ]
}

fn mat3x4_transform_dir(m: &[f32; 12], d: [f32; 3]) -> [f32; 3] {
    [
        m[0] * d[0] + m[1] * d[1] + m[2] * d[2],
        m[4] * d[0] + m[5] * d[1] + m[6] * d[2],
        m[8] * d[0] + m[9] * d[1] + m[10] * d[2],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::items_game::load_minmode_offsets;
    use crate::source::mdl::radian_euler_to_quat;
    use crate::steam::detect_tf2_install;
    use std::path::Path;

    fn col_major_to_mat3x4(m: &[f32; 16]) -> [f32; 12] {
        [
            m[0], m[4], m[8], m[12],
            m[1], m[5], m[9], m[13],
            m[2], m[6], m[10], m[14],
        ]
    }

    #[test]
    fn test_real_tf2_scout_arms_and_scattergun_bonemerge_and_textures() {
        let Some(info) = detect_tf2_install() else {
            return;
        };
        let vfs = Tf2Filesystem::mount(Path::new(&info.tf2_root), false).expect("mount VPKs");

        let (arms_bytes, _) = vfs
            .read_file("models/weapons/c_models/c_scout_arms.mdl")
            .expect("read c_scout_arms.mdl");
        let arms_mdl = MdlFile::parse(arms_bytes).expect("parse c_scout_arms.mdl");
        assert!(arms_mdl.bones.len() > 20, "expected >20 scout arm bones");
        for bone in &arms_mdl.bones {
            let q = radian_euler_to_quat(bone.rot);
            let dot = (q[0] * bone.quat[0]
                + q[1] * bone.quat[1]
                + q[2] * bone.quat[2]
                + q[3] * bone.quat[3])
            .abs();
            assert!(dot > 0.999, "bone {} quat mismatch: dot={}", bone.name, dot);
        }

        let payload = load_viewmodel(
            &vfs,
            "models/weapons/c_models/c_scout_arms.mdl",
            Some("models/weapons/c_models/c_scattergun.mdl"),
            Some("sg_idle"),
            0,
            0,
            false,
        )
        .expect("load scout scattergun viewmodel");

        assert!(payload.sequences.len() > 30);
        assert_eq!(payload.active_sequence.to_ascii_lowercase(), "sg_idle");
        assert!(!payload.arms_model.submeshes.is_empty());
        assert!(payload.arms_model.materials.iter().any(|m| m.rgba_base64.is_some()));

        let weapon = payload.weapon_model.expect("scattergun weapon loaded");
        assert!(!weapon.submeshes.is_empty());
        assert!(weapon.materials.iter().any(|m| m.rgba_base64.is_some()));
        for m in weapon.materials.iter().chain(payload.arms_model.materials.iter()) {
            println!(
                "MAT {} | diff={}x{} | bump={}x{} | phong={} boost={} exp={} | rim={} | env={} tint={:?}",
                m.name,
                m.width,
                m.height,
                m.bump_width,
                m.bump_height,
                m.phong,
                m.phong_boost,
                m.phong_exponent,
                m.rimlight,
                m.has_envmap,
                m.envmap_tint
            );
            if let Some(ref b64) = m.bump_rgba_base64 {
                let bytes = B64.decode(b64).expect("valid bump base64");
                assert_eq!(bytes.len(), (m.bump_width * m.bump_height * 4) as usize);
                assert!(
                    bytes.chunks_exact(4).all(|px| px[3] == 255),
                    "bump alpha must be forced opaque for {}",
                    m.name
                );
            }
        }

        // Verify GPU rig omits unused skin variants (e.g. c_scattergun_gold on stock skin 0)
        let minmode = load_minmode_offsets(&vfs);
        let rig = load_viewmodel_rig(
            &vfs,
            &minmode,
            "scout",
            "models/weapons/c_models/c_scout_arms.mdl",
            Some("models/weapons/c_models/c_scattergun.mdl"),
            0,
        )
        .expect("rig load");
        let w_rig = rig.weapon_model.expect("rig weapon");
        if let Some(gold) = w_rig
            .materials
            .iter()
            .find(|m| m.name.to_ascii_lowercase().contains("gold"))
        {
            assert!(
                gold.rgba_base64.is_none(),
                "unused skin variant {} should not be sent over IPC on skin 0",
                gold.name
            );
        }
        let stock_sg = w_rig
            .materials
            .iter()
            .find(|m| m.name.to_ascii_lowercase().contains("c_scattergun") && !m.name.to_ascii_lowercase().contains("gold"))
            .expect("stock scattergun material");
        assert_eq!((stock_sg.width, stock_sg.height), (1024, 1024));
        assert!(stock_sg.envmap_tint[0] < 0.2, "expected real low envmaptint on scattergun, got {:?}", stock_sg.envmap_tint);
    }

    #[test]
    fn test_gpu_rig_skinning_matches_cpu_skinning_exactly() {
        let Some(info) = detect_tf2_install() else {
            return;
        };
        let vfs = Tf2Filesystem::mount(Path::new(&info.tf2_root), false).expect("mount VPKs");
        let minmode = load_minmode_offsets(&vfs);

        let arms_path = "models/weapons/c_models/c_scout_arms.mdl";
        let weapon_path = "models/weapons/c_models/c_scattergun.mdl";

        let cpu = load_viewmodel(&vfs, arms_path, Some(weapon_path), Some("sg_draw"), 5, 0, false)
            .expect("cpu load");
        let rig = load_viewmodel_rig(&vfs, &minmode, "scout", arms_path, Some(weapon_path), 0)
            .expect("rig load");
        let kf = load_sequence_keyframes(&vfs, arms_path, Some(weapon_path), Some("sg_draw"))
            .expect("keyframes load");

        assert!(kf.num_frames > 10, "expected multi-frame sg_draw");
        assert_eq!(kf.arms_bone_count, rig.arms_model.bones.len());
        assert!(
            rig.arms_model.bones.iter().any(|b| b.is_left_arm),
            "expected left arm bones flagged on scout"
        );

        // Verify GPU formula on frame 5 matches CPU positions across ALL vertices of arms & weapon
        let verify_model = |rig_m: &RigModel, cpu_m: &ExportedModel, frames: &[f32], f: usize| {
            let b_count = rig_m.bones.len();
            let base = f * b_count * 7;
            let skin_mats: Vec<[f32; 12]> = (0..b_count)
                .map(|b| {
                    let o = base + b * 7;
                    let w = mat3x4_from_pos_quat(
                        [frames[o], frames[o + 1], frames[o + 2]],
                        [frames[o + 3], frames[o + 4], frames[o + 5], frames[o + 6]],
                    );
                    let inv = col_major_to_mat3x4(&rig_m.bones[b].pose_to_bone);
                    mat3x4_mul(&w, &inv)
                })
                .collect();

            assert_eq!(rig_m.submeshes.len(), cpu_m.submeshes.len());
            let mut max_err = 0.0f32;
            for (rs, cs) in rig_m.submeshes.iter().zip(cpu_m.submeshes.iter()) {
                let nverts = rs.positions.len() / 3;
                assert_eq!(nverts, cs.positions.len() / 3);
                for v in 0..nverts {
                    let p = [rs.positions[v * 3], rs.positions[v * 3 + 1], rs.positions[v * 3 + 2]];
                    let mut gp = [0.0f32; 3];
                    for k in 0..4 {
                        let w = rs.skin_weights[v * 4 + k];
                        if w <= 0.0 {
                            continue;
                        }
                        let bi = rs.skin_indices[v * 4 + k] as usize;
                        let tp = mat3x4_transform_point(&skin_mats[bi], p);
                        gp[0] += tp[0] * w;
                        gp[1] += tp[1] * w;
                        gp[2] += tp[2] * w;
                    }
                    for a in 0..3 {
                        let err = (gp[a] - cs.positions[v * 3 + a]).abs();
                        if err > max_err {
                            max_err = err;
                        }
                    }
                }
            }
            assert!(
                max_err < 1e-2,
                "GPU vs CPU skinning mismatch for {}: max_err={max_err}",
                rig_m.name
            );
        };

        verify_model(&rig.arms_model, &cpu.arms_model, &kf.arms_frames, 5);
        verify_model(
            rig.weapon_model.as_ref().unwrap(),
            cpu.weapon_model.as_ref().unwrap(),
            &kf.weapon_frames,
            5,
        );
    }

    #[test]
    fn test_special_arm_replacements_bodygroups_and_workshop_minmode() {
        let Some(info) = detect_tf2_install() else {
            return;
        };
        let vfs = Tf2Filesystem::mount(Path::new(&info.tf2_root), false).expect("mount VPKs");
        let minmode = load_minmode_offsets(&vfs);

        // 1. Workshop / workshop_partner weapons resolve official items_game.txt minmode offsets
        assert_eq!(
            minmode.get("models/weapons/c_models/c_bet_rocketlauncher/c_bet_rocketlauncher.mdl").copied(),
            Some([10.0, 0.0, -5.0])
        );
        assert_eq!(
            minmode.get("models/weapons/c_models/c_shogun_warhorn/c_shogun_warhorn.mdl").copied(),
            Some([10.0, -5.0, -2.0])
        );
        assert_eq!(
            minmode.get("models/weapons/c_models/c_shogun_kunai/c_shogun_kunai.mdl").copied(),
            Some([10.0, 0.0, -6.0])
        );

        // 2. Engineer Gunslinger replaces c_engineer_arms.mdl cleanly (no double arms)
        let gs = load_viewmodel_rig(
            &vfs,
            &minmode,
            "engineer",
            "models/weapons/c_models/c_engineer_arms.mdl",
            Some("models/weapons/c_models/c_engineer_gunslinger.mdl"),
            0,
        )
        .expect("load gunslinger rig");
        assert!(gs.weapon_model.is_none(), "Gunslinger must replace arms, not stack as weapon");
        assert!(gs.arms_model.name.to_ascii_lowercase().contains("gunslinger"));

        // 3. Pyro Hot Hand suppresses c_pyro_arms.mdl righthand bodygroup
        let stock_pyro = load_viewmodel_rig(
            &vfs,
            &minmode,
            "pyro",
            "models/weapons/c_models/c_pyro_arms.mdl",
            Some("models/weapons/c_models/c_fireaxe_pyro/c_fireaxe_pyro.mdl"),
            0,
        )
        .expect("load stock pyro");
        let hot_hand = load_viewmodel_rig(
            &vfs,
            &minmode,
            "pyro",
            "models/weapons/c_models/c_pyro_arms.mdl",
            Some("models/weapons/c_models/c_slapping_glove/c_slapping_glove.mdl"),
            0,
        )
        .expect("load hot hand");
        let stock_verts: usize = stock_pyro.arms_model.submeshes.iter().map(|s| s.positions.len() / 3).sum();
        let hh_verts: usize = hot_hand.arms_model.submeshes.iter().map(|s| s.positions.len() / 3).sum();
        assert!(
            hh_verts < stock_verts,
            "Hot Hand must hide Pyro righthand bodygroup (stock={stock_verts}, hothand={hh_verts})"
        );
    }
}
