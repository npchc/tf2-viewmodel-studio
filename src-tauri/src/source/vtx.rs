use byteorder::{LittleEndian, ReadBytesExt};
use std::io::Cursor;
use thiserror::Error;

const STRIP_IS_TRILIST: u8 = 0x01;
const STRIP_IS_TRISTRIP: u8 = 0x02;

#[derive(Debug, Error)]
pub enum VtxError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Unsupported VTX version: {0}")]
    UnsupportedVersion(i32),
    #[error("Out-of-bounds offset in VTX file")]
    OutOfBounds,
}

#[derive(Debug, Clone)]
pub struct VtxBodyPart {
    pub models: Vec<VtxModel>,
}

#[derive(Debug, Clone)]
pub struct VtxModel {
    /// LOD 0 meshes (each mesh holds triangle vertex IDs relative to the MDL mesh's vertex offset).
    pub meshes: Vec<VtxMesh>,
}

#[derive(Debug, Clone)]
pub struct VtxMesh {
    /// Triangle indices as `orig_mesh_vert_id` values (length is a multiple of 3).
    pub indices: Vec<u32>,
}

#[derive(Debug, Clone)]
pub struct VtxFile {
    pub version: i32,
    pub checksum: i32,
    pub body_parts: Vec<VtxBodyPart>,
}

impl VtxFile {
    pub fn parse(data: &[u8]) -> Result<Self, VtxError> {
        let mut c = Cursor::new(data);
        let version = c.read_i32::<LittleEndian>()?;
        if version != 7 {
            return Err(VtxError::UnsupportedVersion(version));
        }
        let _vert_cache_size = c.read_i32::<LittleEndian>()?;
        let _max_bones_per_strip = c.read_u16::<LittleEndian>()?;
        let _max_bones_per_tri = c.read_u16::<LittleEndian>()?;
        let _max_bones_per_vert = c.read_i32::<LittleEndian>()?;
        let checksum = c.read_i32::<LittleEndian>()?;
        let _num_lods = c.read_i32::<LittleEndian>()?;
        let _mat_repl_offset = c.read_i32::<LittleEndian>()?;
        let num_body_parts = c.read_i32::<LittleEndian>()?.max(0) as usize;
        let body_part_offset = c.read_i32::<LittleEndian>()? as usize;

        let mut body_parts = Vec::with_capacity(num_body_parts);
        for bp_i in 0..num_body_parts {
            let bp_pos = body_part_offset + bp_i * 8;
            let (num_models, model_rel) = read_i32_pair(data, bp_pos)?;
            let mut models = Vec::with_capacity(num_models.max(0) as usize);

            for m_i in 0..num_models.max(0) as usize {
                let m_pos = (bp_pos as isize + model_rel as isize) as usize + m_i * 8;
                let (num_lods, lod_rel) = read_i32_pair(data, m_pos)?;
                let mut meshes = Vec::new();

                if num_lods > 0 {
                    // Only extract LOD 0
                    let lod_pos = (m_pos as isize + lod_rel as isize) as usize;
                    let (num_meshes, mesh_rel) = read_i32_pair(data, lod_pos)?;

                    for mesh_i in 0..num_meshes.max(0) as usize {
                        // MeshHeader_t is 9 bytes packed!
                        let mesh_pos = (lod_pos as isize + mesh_rel as isize) as usize + mesh_i * 9;
                        let (num_sg, sg_rel) = read_i32_pair(data, mesh_pos)?;
                        let mut mesh_indices = Vec::new();

                        for sg_i in 0..num_sg.max(0) as usize {
                            // StripGroupHeader_t is 25 bytes packed in MDL v48!
                            let sg_pos = (mesh_pos as isize + sg_rel as isize) as usize + sg_i * 25;
                            if sg_pos + 25 > data.len() {
                                return Err(VtxError::OutOfBounds);
                            }
                            let mut sgc = Cursor::new(&data[sg_pos..sg_pos + 25]);
                            let num_verts = sgc.read_i32::<LittleEndian>()?.max(0) as usize;
                            let vert_rel = sgc.read_i32::<LittleEndian>()?;
                            let num_indices = sgc.read_i32::<LittleEndian>()?.max(0) as usize;
                            let index_rel = sgc.read_i32::<LittleEndian>()?;
                            let num_strips = sgc.read_i32::<LittleEndian>()?.max(0) as usize;
                            let strip_rel = sgc.read_i32::<LittleEndian>()?;
                            let _sg_flags = sgc.read_u8()?;

                            let verts_base = checked_rel(sg_pos, vert_rel)?;
                            let indices_base = checked_rel(sg_pos, index_rel)?;
                            let strips_base = checked_rel(sg_pos, strip_rel)?;

                            // Read Vertex_t (9 bytes packed) -> orig_mesh_vert_id at offset +4
                            let mut orig_vert_ids = Vec::with_capacity(num_verts);
                            for v_i in 0..num_verts {
                                let v_pos = verts_base + v_i * 9;
                                if v_pos + 9 > data.len() {
                                    return Err(VtxError::OutOfBounds);
                                }
                                let orig_id = u16::from_le_bytes([data[v_pos + 4], data[v_pos + 5]]);
                                orig_vert_ids.push(orig_id as u32);
                            }

                            // Read u16 strip-group indices
                            let mut sg_indices = Vec::with_capacity(num_indices);
                            if indices_base + num_indices * 2 > data.len() {
                                return Err(VtxError::OutOfBounds);
                            }
                            let mut ic = Cursor::new(&data[indices_base..indices_base + num_indices * 2]);
                            for _ in 0..num_indices {
                                sg_indices.push(ic.read_u16::<LittleEndian>()? as usize);
                            }

                            // Read StripHeader_t (27 bytes packed in MDL v48!)
                            for st_i in 0..num_strips {
                                let st_pos = strips_base + st_i * 27;
                                if st_pos + 27 > data.len() {
                                    return Err(VtxError::OutOfBounds);
                                }
                                let mut stc = Cursor::new(&data[st_pos..st_pos + 27]);
                                let st_num_indices = stc.read_i32::<LittleEndian>()?.max(0) as usize;
                                let st_index_offset = stc.read_i32::<LittleEndian>()?.max(0) as usize;
                                let _st_num_verts = stc.read_i32::<LittleEndian>()?;
                                let _st_vert_offset = stc.read_i32::<LittleEndian>()?;
                                let _st_num_bones = stc.read_i16::<LittleEndian>()?;
                                let st_flags = stc.read_u8()?;

                                if (st_flags & STRIP_IS_TRILIST) != 0 {
                                    let mut k = 0;
                                    while k + 2 < st_num_indices {
                                        let i0 = sg_indices.get(st_index_offset + k).copied();
                                        let i1 = sg_indices.get(st_index_offset + k + 1).copied();
                                        let i2 = sg_indices.get(st_index_offset + k + 2).copied();
                                        if let (Some(a), Some(b), Some(c)) = (i0, i1, i2) {
                                            if let (Some(&va), Some(&vb), Some(&vc)) = (
                                                orig_vert_ids.get(a),
                                                orig_vert_ids.get(b),
                                                orig_vert_ids.get(c),
                                            ) {
                                                // Flip winding from Source CW to Three.js CCW
                                                mesh_indices.push(va);
                                                mesh_indices.push(vc);
                                                mesh_indices.push(vb);
                                            }
                                        }
                                        k += 3;
                                    }
                                } else if (st_flags & STRIP_IS_TRISTRIP) != 0 && st_num_indices >= 3 {
                                    for k in 0..(st_num_indices - 2) {
                                        let (o0, o1, o2) = if k % 2 == 0 {
                                            (k, k + 2, k + 1)
                                        } else {
                                            (k, k + 1, k + 2)
                                        };
                                        if let (Some(&a), Some(&b), Some(&c)) = (
                                            sg_indices.get(st_index_offset + o0),
                                            sg_indices.get(st_index_offset + o1),
                                            sg_indices.get(st_index_offset + o2),
                                        ) {
                                            if let (Some(&va), Some(&vb), Some(&vc)) = (
                                                orig_vert_ids.get(a),
                                                orig_vert_ids.get(b),
                                                orig_vert_ids.get(c),
                                            ) {
                                                if va != vb && vb != vc && va != vc {
                                                    mesh_indices.push(va);
                                                    mesh_indices.push(vb);
                                                    mesh_indices.push(vc);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        meshes.push(VtxMesh {
                            indices: mesh_indices,
                        });
                    }
                }

                models.push(VtxModel { meshes });
            }

            body_parts.push(VtxBodyPart { models });
        }

        Ok(Self {
            version,
            checksum,
            body_parts,
        })
    }
}

fn checked_rel(base: usize, rel: i32) -> Result<usize, VtxError> {
    let v = (base as i64).checked_add(rel as i64).ok_or(VtxError::OutOfBounds)?;
    if v < 0 {
        Err(VtxError::OutOfBounds)
    } else {
        Ok(v as usize)
    }
}

fn read_i32_pair(data: &[u8], offset: usize) -> Result<(i32, i32), VtxError> {
    if offset + 8 > data.len() {
        return Err(VtxError::OutOfBounds);
    }
    let a = i32::from_le_bytes(data[offset..offset + 4].try_into().unwrap());
    let b = i32::from_le_bytes(data[offset + 4..offset + 8].try_into().unwrap());
    Ok((a, b))
}
