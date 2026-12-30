use byteorder::{LittleEndian, ReadBytesExt};
use std::io::{Cursor, Read};
use thiserror::Error;

const VVD_MAGIC: u32 = 0x56534449; // "IDSV"

#[derive(Debug, Error)]
pub enum VvdError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid VVD signature")]
    InvalidSignature,
    #[error("Unsupported VVD version: {0}")]
    UnsupportedVersion(i32),
    #[error("Out-of-bounds offset in VVD file")]
    OutOfBounds,
}

#[derive(Debug, Clone, Copy)]
pub struct StudioVertex {
    pub bone_weights: [f32; 3],
    pub bone_indices: [u8; 3],
    pub num_bones: u8,
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

#[derive(Debug, Clone)]
pub struct VvdFile {
    pub version: i32,
    pub checksum: i32,
    pub vertices: Vec<StudioVertex>,
}

impl VvdFile {
    /// Parses a `.vvd` file and resolves the LOD 0 fixup table into a flat vertex list.
    pub fn parse(data: &[u8]) -> Result<Self, VvdError> {
        let mut c = Cursor::new(data);
        let id = c.read_u32::<LittleEndian>()?;
        if id != VVD_MAGIC {
            return Err(VvdError::InvalidSignature);
        }
        let version = c.read_i32::<LittleEndian>()?;
        if version != 4 {
            return Err(VvdError::UnsupportedVersion(version));
        }
        let checksum = c.read_i32::<LittleEndian>()?;
        let _num_lods = c.read_i32::<LittleEndian>()?;
        let mut num_lod_vertexes = [0i32; 8];
        for slot in &mut num_lod_vertexes {
            *slot = c.read_i32::<LittleEndian>()?;
        }
        let num_fixups = c.read_i32::<LittleEndian>()?;
        let fixup_table_start = c.read_i32::<LittleEndian>()? as usize;
        let vertex_data_start = c.read_i32::<LittleEndian>()? as usize;
        let _tangent_data_start = c.read_i32::<LittleEndian>()?;

        let total_raw = num_lod_vertexes[0].max(0) as usize;
        let vert_bytes = total_raw.checked_mul(48).ok_or(VvdError::OutOfBounds)?;
        if vertex_data_start
            .checked_add(vert_bytes)
            .is_none_or(|end| end > data.len())
        {
            return Err(VvdError::OutOfBounds);
        }
        let raw_vertices = read_vertices(data, vertex_data_start, total_raw)?;

        let vertices = if num_fixups > 0 {
            let fixup_count = num_fixups as usize;
            let fixup_bytes = fixup_count.checked_mul(12).ok_or(VvdError::OutOfBounds)?;
            if fixup_table_start
                .checked_add(fixup_bytes)
                .is_none_or(|end| end > data.len())
            {
                return Err(VvdError::OutOfBounds);
            }
            let mut fixed = Vec::with_capacity(total_raw);
            let mut fc = Cursor::new(&data[fixup_table_start..]);
            for _ in 0..fixup_count {
                let lod = fc.read_i32::<LittleEndian>()?;
                let src_id = fc.read_i32::<LittleEndian>()?.max(0) as usize;
                let count = fc.read_i32::<LittleEndian>()?.max(0) as usize;
                if lod >= 0 {
                    let end = src_id.saturating_add(count).min(raw_vertices.len());
                    if src_id < end {
                        fixed.extend_from_slice(&raw_vertices[src_id..end]);
                    }
                }
            }
            fixed
        } else {
            raw_vertices
        };

        Ok(Self {
            version,
            checksum,
            vertices,
        })
    }
}

fn read_vertices(data: &[u8], start: usize, count: usize) -> Result<Vec<StudioVertex>, VvdError> {
    let mut c = Cursor::new(&data[start..]);
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let bw0 = c.read_f32::<LittleEndian>()?;
        let bw1 = c.read_f32::<LittleEndian>()?;
        let bw2 = c.read_f32::<LittleEndian>()?;
        let mut bi = [0u8; 3];
        c.read_exact(&mut bi)?;
        let num_bones = c.read_u8()?;
        let px = c.read_f32::<LittleEndian>()?;
        let py = c.read_f32::<LittleEndian>()?;
        let pz = c.read_f32::<LittleEndian>()?;
        let nx = c.read_f32::<LittleEndian>()?;
        let ny = c.read_f32::<LittleEndian>()?;
        let nz = c.read_f32::<LittleEndian>()?;
        let u = c.read_f32::<LittleEndian>()?;
        let v = c.read_f32::<LittleEndian>()?;

        out.push(StudioVertex {
            bone_weights: [bw0, bw1, bw2],
            bone_indices: bi,
            num_bones,
            position: [px, py, pz],
            normal: [nx, ny, nz],
            uv: [u, v],
        });
    }
    Ok(out)
}
