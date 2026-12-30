use byteorder::{LittleEndian, ReadBytesExt};
use std::io::Cursor;
use thiserror::Error;

const MDL_MAGIC: u32 = 0x54534449; // "IDST"

const STUDIO_ANIM_RAWPOS: u8 = 0x01;
const STUDIO_ANIM_RAWROT: u8 = 0x02;
const STUDIO_ANIM_ANIMPOS: u8 = 0x04;
const STUDIO_ANIM_ANIMROT: u8 = 0x08;
const STUDIO_ANIM_DELTA: u8 = 0x10;
const STUDIO_ANIM_RAWROT2: u8 = 0x20;

const STUDIO_ALLZEROS: i32 = 0x0020;
/// Source SDK `mstudioseqdesc_t::flags` bit marking `declaresequence` / virtual stubs
/// without local blend/animation payloads (e.g. `r_handposes` or `c_*_arms.mdl` stubs).
pub const STUDIO_VIRTUAL_SEQ: i32 = 0x0800;

#[derive(Debug, Error)]
pub enum MdlError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid MDL signature")]
    InvalidSignature,
    #[error("Unsupported MDL version: {0}")]
    UnsupportedVersion(i32),
    #[error("Out of bounds read in MDL at offset {0}")]
    OutOfBounds(usize),
}

#[derive(Debug, Clone)]
pub struct MdlBone {
    pub name: String,
    pub parent: i32,
    pub pos: [f32; 3],
    /// Source quaternion `[x, y, z, w]`
    pub quat: [f32; 4],
    /// Source RadianEuler `[rx, ry, rz]`
    pub rot: [f32; 3],
    pub pos_scale: [f32; 3],
    pub rot_scale: [f32; 3],
    /// Row-major 3x4 inverse bind matrix (poseToBone) in Source coordinates
    pub pose_to_bone: [f32; 12],
}

#[derive(Debug, Clone)]
pub struct MdlMesh {
    pub material: i32,
    pub num_vertices: i32,
    pub vertex_offset: i32,
}

#[derive(Debug, Clone)]
pub struct MdlModel {
    pub name: String,
    pub num_vertices: i32,
    /// Byte offset into VVD vertex array (divide by 48 for vertex index)
    pub vertex_index: i32,
    pub meshes: Vec<MdlMesh>,
}

#[derive(Debug, Clone)]
pub struct MdlBodyPart {
    pub name: String,
    pub models: Vec<MdlModel>,
}

#[derive(Debug, Clone)]
pub struct MdlAnimDesc {
    pub name: String,
    pub fps: f32,
    pub flags: i32,
    pub num_frames: i32,
    pub anim_block: i32,
    pub anim_index: i32,
    pub section_index: i32,
    pub section_frames: i32,
    pub struct_offset: usize,
}

#[derive(Debug, Clone)]
pub struct MdlSeqDesc {
    pub label: String,
    pub activity_name: String,
    pub flags: i32,
    pub num_blends: i32,
    /// True when the sequence carries a valid local animation entry in `MdlFile::anims`.
    pub has_local_anim: bool,
    /// Primary animation index into `MdlFile::anims` (`-1` for virtual / `declaresequence` stubs).
    pub anim_index: i32,
}

#[derive(Debug, Clone)]
pub struct MdlFile {
    pub version: i32,
    pub checksum: i32,
    pub name: String,
    pub bones: Vec<MdlBone>,
    pub textures: Vec<String>,
    pub texture_dirs: Vec<String>,
    /// `skin_families[skin_id][material_index] = texture_index`
    pub skin_families: Vec<Vec<i16>>,
    pub body_parts: Vec<MdlBodyPart>,
    pub include_models: Vec<String>,
    pub anims: Vec<MdlAnimDesc>,
    pub sequences: Vec<MdlSeqDesc>,
    /// Keep raw bytes so animation tracks can be decoded on demand
    pub raw: Vec<u8>,
}

impl MdlFile {
    pub fn parse(data: Vec<u8>) -> Result<Self, MdlError> {
        if data.len() < 360 {
            return Err(MdlError::OutOfBounds(data.len()));
        }
        let mut c = Cursor::new(data.as_slice());
        let id = c.read_u32::<LittleEndian>()?;
        if id != MDL_MAGIC {
            return Err(MdlError::InvalidSignature);
        }
        let version = c.read_i32::<LittleEndian>()?;
        if !(44..=49).contains(&version) {
            return Err(MdlError::UnsupportedVersion(version));
        }
        let checksum = c.read_i32::<LittleEndian>()?;
        let name = read_fixed_cstr(&data[12..76]);

        // Offsets per Source SDK 2013 studiohdr_t
        let num_bones = read_i32(&data, 0x9C)? as usize;
        let bone_index = read_i32(&data, 0xA0)? as usize;

        let num_local_anim = read_i32(&data, 0xB4)? as usize;
        let local_anim_index = read_i32(&data, 0xB8)? as usize;

        let num_local_seq = read_i32(&data, 0xBC)? as usize;
        let local_seq_index = read_i32(&data, 0xC0)? as usize;

        let num_textures = read_i32(&data, 0xCC)? as usize;
        let texture_index = read_i32(&data, 0xD0)? as usize;

        let num_cd_textures = read_i32(&data, 0xD4)? as usize;
        let cd_texture_index = read_i32(&data, 0xD8)? as usize;

        let num_skin_ref = read_i32(&data, 0xDC)? as usize;
        let num_skin_families = read_i32(&data, 0xE0)? as usize;
        let skin_index = read_i32(&data, 0xE4)? as usize;

        let num_body_parts = read_i32(&data, 0xE8)? as usize;
        let body_part_index = read_i32(&data, 0xEC)? as usize;

        let num_include_models = read_i32(&data, 0x150)? as usize;
        let include_model_index = read_i32(&data, 0x154)? as usize;

        // Parse bones (mstudiobone_t = 216 bytes)
        let mut bones = Vec::with_capacity(num_bones);
        for i in 0..num_bones {
            let off = bone_index + i * 216;
            if off + 216 > data.len() {
                return Err(MdlError::OutOfBounds(off));
            }
            let name_rel = read_i32(&data, off)?;
            let bone_name = read_cstr_at(&data, (off as isize + name_rel as isize) as usize);
            let parent = read_i32(&data, off + 4)?;
            let pos = [
                read_f32(&data, off + 0x20)?,
                read_f32(&data, off + 0x24)?,
                read_f32(&data, off + 0x28)?,
            ];
            let quat = [
                read_f32(&data, off + 0x2C)?,
                read_f32(&data, off + 0x30)?,
                read_f32(&data, off + 0x34)?,
                read_f32(&data, off + 0x38)?,
            ];
            let rot = [
                read_f32(&data, off + 0x3C)?,
                read_f32(&data, off + 0x40)?,
                read_f32(&data, off + 0x44)?,
            ];
            let pos_scale = [
                read_f32(&data, off + 0x48)?,
                read_f32(&data, off + 0x4C)?,
                read_f32(&data, off + 0x50)?,
            ];
            let rot_scale = [
                read_f32(&data, off + 0x54)?,
                read_f32(&data, off + 0x58)?,
                read_f32(&data, off + 0x5C)?,
            ];
            let mut pose_to_bone = [0.0f32; 12];
            for k in 0..12 {
                pose_to_bone[k] = read_f32(&data, off + 0x60 + k * 4)?;
            }
            bones.push(MdlBone {
                name: bone_name,
                parent,
                pos,
                quat,
                rot,
                pos_scale,
                rot_scale,
                pose_to_bone,
            });
        }

        // Parse textures (mstudiotexture_t = 64 bytes)
        let mut textures = Vec::with_capacity(num_textures);
        for i in 0..num_textures {
            let off = texture_index + i * 64;
            if off + 64 > data.len() {
                break;
            }
            let name_rel = read_i32(&data, off)?;
            textures.push(read_cstr_at(&data, (off as isize + name_rel as isize) as usize));
        }

        // Parse texture search directories (offsets relative to file start!)
        let mut texture_dirs = Vec::with_capacity(num_cd_textures);
        for i in 0..num_cd_textures {
            let off = cd_texture_index + i * 4;
            if off + 4 > data.len() {
                break;
            }
            let str_off = read_i32(&data, off)? as usize;
            texture_dirs.push(read_cstr_at(&data, str_off));
        }

        // Parse skin families
        let mut skin_families = Vec::with_capacity(num_skin_families);
        for fam in 0..num_skin_families {
            let mut row = Vec::with_capacity(num_skin_ref);
            for r in 0..num_skin_ref {
                let off = skin_index + (fam * num_skin_ref + r) * 2;
                if off + 2 <= data.len() {
                    row.push(read_i16(&data, off)?);
                }
            }
            skin_families.push(row);
        }

        // Parse bodyparts (mstudiobodyparts_t = 16 bytes)
        let mut body_parts = Vec::with_capacity(num_body_parts);
        for bp_i in 0..num_body_parts {
            let bp_off = body_part_index + bp_i * 16;
            if bp_off + 16 > data.len() {
                break;
            }
            let bp_name_rel = read_i32(&data, bp_off)?;
            let bp_name = read_cstr_at(&data, (bp_off as isize + bp_name_rel as isize) as usize);
            let num_models = read_i32(&data, bp_off + 4)?.max(0) as usize;
            let model_rel = read_i32(&data, bp_off + 12)?;

            let mut models = Vec::with_capacity(num_models);
            for m_i in 0..num_models {
                // mstudiomodel_t = 148 bytes
                let m_off = (bp_off as isize + model_rel as isize) as usize + m_i * 148;
                if m_off + 148 > data.len() {
                    break;
                }
                let m_name = read_fixed_cstr(&data[m_off..m_off + 64]);
                let num_meshes = read_i32(&data, m_off + 0x48)?.max(0) as usize;
                let mesh_rel = read_i32(&data, m_off + 0x4C)?;
                let num_vertices = read_i32(&data, m_off + 0x50)?;
                let vertex_index = read_i32(&data, m_off + 0x54)?;

                let mut meshes = Vec::with_capacity(num_meshes);
                for mesh_i in 0..num_meshes {
                    // mstudiomesh_t = 116 bytes
                    let mesh_off = (m_off as isize + mesh_rel as isize) as usize + mesh_i * 116;
                    if mesh_off + 116 > data.len() {
                        break;
                    }
                    let material = read_i32(&data, mesh_off)?;
                    let mesh_num_verts = read_i32(&data, mesh_off + 8)?;
                    let mesh_vert_off = read_i32(&data, mesh_off + 12)?;
                    meshes.push(MdlMesh {
                        material,
                        num_vertices: mesh_num_verts,
                        vertex_offset: mesh_vert_off,
                    });
                }

                models.push(MdlModel {
                    name: m_name,
                    num_vertices,
                    vertex_index,
                    meshes,
                });
            }

            body_parts.push(MdlBodyPart {
                name: bp_name,
                models,
            });
        }

        // Parse $includemodel (mstudiomodelgroup_t = 8 bytes)
        let mut include_models = Vec::with_capacity(num_include_models);
        for i in 0..num_include_models {
            let off = include_model_index + i * 8;
            if off + 8 > data.len() {
                break;
            }
            let name_rel = read_i32(&data, off + 4)?;
            let inc_name = read_cstr_at(&data, (off as isize + name_rel as isize) as usize);
            if !inc_name.is_empty() {
                include_models.push(inc_name);
            }
        }

        // Parse mstudioanimdesc_t (100 bytes)
        let mut anims = Vec::with_capacity(num_local_anim);
        for i in 0..num_local_anim {
            let off = local_anim_index + i * 100;
            if off + 100 > data.len() {
                break;
            }
            let name_rel = read_i32(&data, off + 4)?;
            let anim_name = read_cstr_at(&data, (off as isize + name_rel as isize) as usize);
            let fps = read_f32(&data, off + 8)?;
            let flags = read_i32(&data, off + 12)?;
            let num_frames = read_i32(&data, off + 16)?;
            let anim_block = read_i32(&data, off + 0x34)?;
            let anim_index = read_i32(&data, off + 0x38)?;
            let section_index = read_i32(&data, off + 0x50)?;
            let section_frames = read_i32(&data, off + 0x54)?;
            anims.push(MdlAnimDesc {
                name: anim_name,
                fps,
                flags,
                num_frames,
                anim_block,
                anim_index,
                section_index,
                section_frames,
                struct_offset: off,
            });
        }

        // Parse mstudioseqdesc_t (212 bytes)
        let mut sequences = Vec::with_capacity(num_local_seq);
        for i in 0..num_local_seq {
            let off = local_seq_index + i * 212;
            if off + 212 > data.len() {
                break;
            }
            let label_rel = read_i32(&data, off + 4)?;
            let act_rel = read_i32(&data, off + 8)?;
            let flags = read_i32(&data, off + 12)?;
            let num_blends = read_i32(&data, off + 0x38)?;
            let anim_index_index = read_i32(&data, off + 0x3C)?;
            let label = read_cstr_at(&data, rel_offset(off, label_rel).unwrap_or(data.len()));
            let activity_name = read_cstr_at(&data, rel_offset(off, act_rel).unwrap_or(data.len()));

            let is_virtual = (flags & STUDIO_VIRTUAL_SEQ) != 0 || num_blends <= 0;
            let anim_index = if is_virtual {
                -1
            } else if let Some(blend_ptr) = rel_offset(off, anim_index_index) {
                if blend_ptr + 2 <= data.len() {
                    let raw_idx = read_i16(&data, blend_ptr)? as i32;
                    if raw_idx >= 0 && (raw_idx as usize) < anims.len() {
                        raw_idx
                    } else {
                        -1
                    }
                } else {
                    -1
                }
            } else {
                -1
            };
            let has_local_anim = anim_index >= 0;

            sequences.push(MdlSeqDesc {
                label,
                activity_name,
                flags,
                num_blends,
                has_local_anim,
                anim_index,
            });
        }

        Ok(Self {
            version,
            checksum,
            name,
            bones,
            textures,
            texture_dirs,
            skin_families,
            body_parts,
            include_models,
            anims,
            sequences,
            raw: data,
        })
    }

    /// Returns true if this MDL contains at least one real local sequence with valid animation data.
    pub fn has_real_sequences(&self) -> bool {
        self.sequences.iter().any(|s| s.has_local_anim)
    }

    /// Evaluates local `(pos, quat)` for every bone in this MDL at a given `anim_index` and `frame`.
    pub fn eval_anim_frame(&self, anim_index: usize, frame: i32) -> Vec<([f32; 3], [f32; 4])> {
        let mut pose: Vec<([f32; 3], [f32; 4])> = self
            .bones
            .iter()
            .map(|b| (sanitize_vec3(b.pos), normalize_quat(b.quat)))
            .collect();

        let Some(anim) = self.anims.get(anim_index) else {
            return pose;
        };
        if (anim.flags & STUDIO_ALLZEROS) != 0 || anim.num_frames <= 0 {
            return pose;
        }

        let clamped_frame = frame.clamp(0, (anim.num_frames - 1).max(0));

        // Resolve section offset if sectioned animation
        let (anim_block, data_offset, local_frame) = if anim.section_frames > 0 && anim.section_index != 0 {
            let section = clamped_frame / anim.section_frames;
            let local_f = clamped_frame % anim.section_frames;
            let sec_off = (anim.struct_offset as isize + anim.section_index as isize) as usize
                + (section as usize) * 8;
            if sec_off + 8 > self.raw.len() {
                return pose;
            }
            let sb = read_i32(&self.raw, sec_off).unwrap_or(-1);
            let si = read_i32(&self.raw, sec_off + 4).unwrap_or(0);
            (sb, (anim.struct_offset as isize + si as isize) as usize, local_f)
        } else {
            (
                anim.anim_block,
                (anim.struct_offset as isize + anim.anim_index as isize) as usize,
                clamped_frame,
            )
        };

        // External `.ani` blocks (anim_block > 0) not loaded yet; keep bind pose fallback
        if anim_block != 0 || anim.anim_index == 0 || data_offset >= self.raw.len() {
            return pose;
        }

        let mut ptr = data_offset;
        let mut guard = 0usize;
        while ptr + 4 <= self.raw.len() && guard < 512 {
            guard += 1;
            let bone_idx = self.raw[ptr];
            let flags = self.raw[ptr + 1];
            let next_offset = read_i16(&self.raw, ptr + 2).unwrap_or(0);

            if bone_idx == 255 {
                break;
            }

            if let Some(bone) = self.bones.get(bone_idx as usize) {
                let is_delta = (flags & STUDIO_ANIM_DELTA) != 0;
                let mut payload = ptr + 4;

                let mut out_rot = bone.quat;
                let mut out_pos = bone.pos;

                // Rotation block (priority: RAWROT2 -> RAWROT -> ANIMROT)
                if (flags & STUDIO_ANIM_RAWROT2) != 0 {
                    if payload + 8 <= self.raw.len() {
                        out_rot = decode_quat64(&self.raw[payload..payload + 8]);
                    }
                    payload += 8;
                } else if (flags & STUDIO_ANIM_RAWROT) != 0 {
                    if payload + 6 <= self.raw.len() {
                        out_rot = decode_quat48(&self.raw[payload..payload + 6]);
                    }
                    payload += 6;
                } else if (flags & STUDIO_ANIM_ANIMROT) != 0 {
                    if payload + 6 <= self.raw.len() {
                        let mut euler = if is_delta { [0.0; 3] } else { bone.rot };
                        for axis in 0..3 {
                            let rel = read_i16(&self.raw, payload + axis * 2).unwrap_or(0);
                            if rel > 0 {
                                let val = extract_rle_value(&self.raw, payload + rel as usize, local_frame);
                                euler[axis] += val * bone.rot_scale[axis];
                            }
                        }
                        out_rot = radian_euler_to_quat(euler);
                    }
                    payload += 6;
                }

                // Position block (priority: RAWPOS -> ANIMPOS)
                if (flags & STUDIO_ANIM_RAWPOS) != 0 {
                    if payload + 6 <= self.raw.len() {
                        out_pos = decode_vec48(&self.raw[payload..payload + 6]);
                    }
                } else if (flags & STUDIO_ANIM_ANIMPOS) != 0 && payload + 6 <= self.raw.len() {
                    let mut p = if is_delta { [0.0; 3] } else { bone.pos };
                    for axis in 0..3 {
                        let rel = read_i16(&self.raw, payload + axis * 2).unwrap_or(0);
                        if rel > 0 {
                            let val = extract_rle_value(&self.raw, payload + rel as usize, local_frame);
                            p[axis] += val * bone.pos_scale[axis];
                        }
                    }
                    out_pos = p;
                }

                if !is_delta {
                    pose[bone_idx as usize] = (sanitize_vec3(out_pos), normalize_quat(out_rot));
                }
            }

            if next_offset <= 0 {
                break;
            }
            ptr += next_offset as usize;
        }

        pose
    }
}

/// Source Engine `ExtractAnimValue` RLE decoder for a single integer frame.
fn extract_rle_value(data: &[u8], start: usize, frame: i32) -> f32 {
    let mut ptr = start;
    let mut k = frame;
    let mut safety = 0;

    while ptr + 2 <= data.len() && safety < 4096 {
        safety += 1;
        let valid = data[ptr] as i32;
        let total = data[ptr + 1] as i32;
        if total == 0 {
            return 0.0;
        }
        if k < total {
            if valid == 0 {
                return 0.0;
            }
            let idx = if k < valid { k } else { valid - 1 };
            let val_off = ptr + ((idx + 1) as usize) * 2;
            if val_off + 2 <= data.len() {
                return read_i16(data, val_off).unwrap_or(0) as f32;
            }
            return 0.0;
        }
        k -= total;
        ptr += ((valid + 1) as usize) * 2;
    }
    0.0
}

/// Valve Source `AngleQuaternion(RadianEuler)`: `q = qz * qy * qx` where `euler = [rx, ry, rz]`.
pub fn radian_euler_to_quat(euler: [f32; 3]) -> [f32; 4] {
    let (sr, cr) = (euler[0] * 0.5).sin_cos();
    let (sp, cp) = (euler[1] * 0.5).sin_cos();
    let (sy, cy) = (euler[2] * 0.5).sin_cos();

    let x = sr * cp * cy - cr * sp * sy;
    let y = cr * sp * cy + sr * cp * sy;
    let z = cr * cp * sy - sr * sp * cy;
    let w = cr * cp * cy + sr * sp * sy;
    normalize_quat([x, y, z, w])
}

fn sanitize_vec3(v: [f32; 3]) -> [f32; 3] {
    [
        if v[0].is_finite() { v[0] } else { 0.0 },
        if v[1].is_finite() { v[1] } else { 0.0 },
        if v[2].is_finite() { v[2] } else { 0.0 },
    ]
}

fn rel_offset(base: usize, rel: i32) -> Option<usize> {
    let val = (base as i64).checked_add(rel as i64)?;
    if val >= 0 {
        Some(val as usize)
    } else {
        None
    }
}

fn normalize_quat(q: [f32; 4]) -> [f32; 4] {
    if !q[0].is_finite() || !q[1].is_finite() || !q[2].is_finite() || !q[3].is_finite() {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if len.is_finite() && len > 1e-8 {
        [q[0] / len, q[1] / len, q[2] / len, q[3] / len]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

fn decode_quat64(bytes: &[u8]) -> [f32; 4] {
    let bits = u64::from_le_bytes(bytes[0..8].try_into().unwrap());
    let x = ((bits & 0x1F_FFFF) as i32 - 1_048_576) as f32 / 1_048_576.5;
    let y = (((bits >> 21) & 0x1F_FFFF) as i32 - 1_048_576) as f32 / 1_048_576.5;
    let z = (((bits >> 42) & 0x1F_FFFF) as i32 - 1_048_576) as f32 / 1_048_576.5;
    let w_neg = ((bits >> 63) & 1) != 0;
    let mut w = (1.0 - x * x - y * y - z * z).max(0.0).sqrt();
    if w_neg {
        w = -w;
    }
    normalize_quat([x, y, z, w])
}

fn decode_quat48(bytes: &[u8]) -> [f32; 4] {
    let u0 = u16::from_le_bytes([bytes[0], bytes[1]]);
    let u1 = u16::from_le_bytes([bytes[2], bytes[3]]);
    let u2 = u16::from_le_bytes([bytes[4], bytes[5]]);
    let x = (u0 as i32 - 32768) as f32 / 32768.0;
    let y = (u1 as i32 - 32768) as f32 / 32768.0;
    let z = ((u2 & 0x7FFF) as i32 - 16384) as f32 / 16384.0;
    let mut w = (1.0 - x * x - y * y - z * z).max(0.0).sqrt();
    if (u2 & 0x8000) != 0 {
        w = -w;
    }
    normalize_quat([x, y, z, w])
}

fn decode_vec48(bytes: &[u8]) -> [f32; 3] {
    let f0 = decode_valve_f16(u16::from_le_bytes([bytes[0], bytes[1]]));
    let f1 = decode_valve_f16(u16::from_le_bytes([bytes[2], bytes[3]]));
    let f2 = decode_valve_f16(u16::from_le_bytes([bytes[4], bytes[5]]));
    [f0, f1, f2]
}

fn decode_valve_f16(bits: u16) -> f32 {
    let sign = if (bits & 0x8000) != 0 { -1.0f32 } else { 1.0f32 };
    let exp = ((bits >> 10) & 0x1F) as i32;
    let mant = (bits & 0x03FF) as u32;
    if exp == 0 {
        if mant == 0 {
            0.0
        } else {
            sign * (mant as f32) * (2.0f32).powi(-24)
        }
    } else if exp == 31 {
        0.0
    } else {
        sign * (1.0 + (mant as f32) / 1024.0) * (2.0f32).powi(exp - 15)
    }
}

fn read_i32(data: &[u8], offset: usize) -> Result<i32, MdlError> {
    if offset + 4 > data.len() {
        return Err(MdlError::OutOfBounds(offset));
    }
    Ok(i32::from_le_bytes(data[offset..offset + 4].try_into().unwrap()))
}

fn read_i16(data: &[u8], offset: usize) -> Result<i16, MdlError> {
    if offset + 2 > data.len() {
        return Err(MdlError::OutOfBounds(offset));
    }
    Ok(i16::from_le_bytes(data[offset..offset + 2].try_into().unwrap()))
}

fn read_f32(data: &[u8], offset: usize) -> Result<f32, MdlError> {
    if offset + 4 > data.len() {
        return Err(MdlError::OutOfBounds(offset));
    }
    Ok(f32::from_le_bytes(data[offset..offset + 4].try_into().unwrap()))
}

fn read_fixed_cstr(slice: &[u8]) -> String {
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).into_owned()
}

fn read_cstr_at(data: &[u8], offset: usize) -> String {
    if offset >= data.len() {
        return String::new();
    }
    let slice = &data[offset..];
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).into_owned()
}
