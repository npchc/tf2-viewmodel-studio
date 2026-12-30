use byteorder::{LittleEndian, ReadBytesExt};
use std::io::{Cursor, Read};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum VtfError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid VTF signature")]
    InvalidSignature,
    #[error("Unsupported VTF image format: {0}")]
    UnsupportedFormat(i32),
    #[error("Truncated VTF data")]
    Truncated,
    #[error("DXT decode error: {0}")]
    Decode(String),
}

#[derive(Debug, Clone)]
pub struct DecodedTexture {
    pub width: u32,
    pub height: u32,
    /// Straight RGBA8 pixel data (width * height * 4 bytes).
    pub rgba: Vec<u8>,
}

/// Decodes the highest-resolution mipmap (clamped optionally to `max_dim` for speed) from a VTF buffer.
pub fn decode_vtf(data: &[u8], max_dim: u32) -> Result<DecodedTexture, VtfError> {
    if data.len() < 64 || &data[0..4] != b"VTF\0" {
        return Err(VtfError::InvalidSignature);
    }

    let mut c = Cursor::new(data);
    c.set_position(4);
    let ver_major = c.read_u32::<LittleEndian>()?;
    let ver_minor = c.read_u32::<LittleEndian>()?;
    let header_size = c.read_u32::<LittleEndian>()? as usize;
    let width = c.read_u16::<LittleEndian>()? as u32;
    let height = c.read_u16::<LittleEndian>()? as u32;
    let flags = c.read_u32::<LittleEndian>()?;
    let frames = (c.read_u16::<LittleEndian>()? as usize).max(1);
    let _first_frame = c.read_u16::<LittleEndian>()?;
    c.set_position(c.position() + 4); // padding0
    c.set_position(c.position() + 12); // reflectivity
    c.set_position(c.position() + 4); // padding1
    let _bumpmap_scale = c.read_f32::<LittleEndian>()?;
    let high_res_fmt = c.read_i32::<LittleEndian>()?;
    let mipmap_count = (c.read_u8()? as usize).max(1);
    let low_res_fmt = c.read_i32::<LittleEndian>()?;
    let low_res_w = c.read_u8()? as u32;
    let low_res_h = c.read_u8()? as u32;

    let depth = if ver_major > 7 || (ver_major == 7 && ver_minor >= 2) {
        (c.read_u16::<LittleEndian>()? as u32).max(1)
    } else {
        1
    };

    // Determine start of high-res image data
    let mut high_res_offset: Option<usize> = None;
    if ver_major > 7 || (ver_major == 7 && ver_minor >= 3) {
        let mut pad = [0u8; 3];
        c.read_exact(&mut pad)?;
        let num_resources = c.read_u32::<LittleEndian>()? as usize;
        c.set_position(c.position() + 8); // padding
        for _ in 0..num_resources {
            let mut tag = [0u8; 3];
            if c.read_exact(&mut tag).is_err() {
                break;
            }
            let _rflags = c.read_u8()?;
            let offset = c.read_u32::<LittleEndian>()? as usize;
            if tag == [0x30, 0x00, 0x00] {
                high_res_offset = Some(offset);
            }
        }
    }

    let data_start = match high_res_offset {
        Some(off) => off,
        None => {
            let low_size = if low_res_w > 0 && low_res_h > 0 && low_res_fmt >= 0 {
                image_byte_size(low_res_fmt, low_res_w, low_res_h).unwrap_or(0)
            } else {
                0
            };
            header_size + low_size
        }
    };

    // Envmap flag (0x4000) has 6 faces (or 7 in v7.1-7.4 with sphere map, usually 6)
    let faces: usize = if (flags & 0x4000) != 0 { 6 } else { 1 };

    // Choose target mip level (0 = largest, mipmap_count-1 = smallest)
    let mut target_mip = 0usize;
    while target_mip + 1 < mipmap_count {
        let mw = (width >> target_mip).max(1);
        let mh = (height >> target_mip).max(1);
        if mw <= max_dim && mh <= max_dim {
            break;
        }
        target_mip += 1;
    }

    // Mipmaps are stored smallest (mipmap_count - 1) to largest (0)
    let mut cursor_off = data_start;
    for mip in (0..mipmap_count).rev() {
        let mw = (width >> mip).max(1);
        let mh = (height >> mip).max(1);
        let md = (depth >> mip).max(1) as usize;
        let slice_bytes = image_byte_size(high_res_fmt, mw, mh)?;
        let mip_total = slice_bytes * frames * faces * md;

        if mip == target_mip {
            if cursor_off + slice_bytes > data.len() {
                return Err(VtfError::Truncated);
            }
            let raw = &data[cursor_off..cursor_off + slice_bytes];
            let rgba = decode_pixels(high_res_fmt, mw, mh, raw)?;
            return Ok(DecodedTexture {
                width: mw,
                height: mh,
                rgba,
            });
        }
        cursor_off += mip_total;
    }

    Err(VtfError::Truncated)
}

fn image_byte_size(fmt: i32, w: u32, h: u32) -> Result<usize, VtfError> {
    let pixels = (w as usize) * (h as usize);
    let blocks = ((w as usize).div_ceil(4)) * ((h as usize).div_ceil(4));
    match fmt {
        0 | 1 | 12 | 16 => Ok(pixels * 4), // RGBA8888, ABGR8888, BGRA8888, BGRX8888
        2 | 3 => Ok(pixels * 3),           // RGB888, BGR888
        4 | 6 | 17 | 18 | 19 | 21 | 22 => Ok(pixels * 2), // RGB565, IA88, 16-bit formats
        5 | 8 | 27 => Ok(pixels),          // I8, A8
        13 | 20 => Ok(blocks * 8),         // DXT1 / DXT1_ONEBITALPHA
        14 | 15 => Ok(blocks * 16),        // DXT3 / DXT5
        24 => Ok(pixels * 2),              // UV88
        25 | 26 => Ok(pixels * 4),         // UVWQ8888 / RGBA16161616F (handled approx)
        other => Err(VtfError::UnsupportedFormat(other)),
    }
}

fn decode_pixels(fmt: i32, w: u32, h: u32, raw: &[u8]) -> Result<Vec<u8>, VtfError> {
    let pixels = (w as usize) * (h as usize);
    match fmt {
        0 => Ok(raw[..pixels * 4].to_vec()), // RGBA8888
        1 => {
            // ABGR8888 -> RGBA
            let mut out = vec![0u8; pixels * 4];
            for i in 0..pixels {
                out[i * 4] = raw[i * 4 + 3];
                out[i * 4 + 1] = raw[i * 4 + 2];
                out[i * 4 + 2] = raw[i * 4 + 1];
                out[i * 4 + 3] = raw[i * 4];
            }
            Ok(out)
        }
        2 => {
            // RGB888 -> RGBA
            let mut out = vec![255u8; pixels * 4];
            for i in 0..pixels {
                out[i * 4] = raw[i * 3];
                out[i * 4 + 1] = raw[i * 3 + 1];
                out[i * 4 + 2] = raw[i * 3 + 2];
            }
            Ok(out)
        }
        3 => {
            // BGR888 -> RGBA
            let mut out = vec![255u8; pixels * 4];
            for i in 0..pixels {
                out[i * 4] = raw[i * 3 + 2];
                out[i * 4 + 1] = raw[i * 3 + 1];
                out[i * 4 + 2] = raw[i * 3];
            }
            Ok(out)
        }
        5 => {
            // I8
            let mut out = vec![255u8; pixels * 4];
            for i in 0..pixels {
                let v = raw[i];
                out[i * 4] = v;
                out[i * 4 + 1] = v;
                out[i * 4 + 2] = v;
            }
            Ok(out)
        }
        6 => {
            // IA88
            let mut out = vec![255u8; pixels * 4];
            for i in 0..pixels {
                let v = raw[i * 2];
                let a = raw[i * 2 + 1];
                out[i * 4] = v;
                out[i * 4 + 1] = v;
                out[i * 4 + 2] = v;
                out[i * 4 + 3] = a;
            }
            Ok(out)
        }
        12 | 16 => {
            // BGRA8888 / BGRX8888 -> RGBA
            let mut out = vec![255u8; pixels * 4];
            for i in 0..pixels {
                out[i * 4] = raw[i * 4 + 2];
                out[i * 4 + 1] = raw[i * 4 + 1];
                out[i * 4 + 2] = raw[i * 4];
                out[i * 4 + 3] = if fmt == 16 { 255 } else { raw[i * 4 + 3] };
            }
            Ok(out)
        }
        13 | 20 => {
            // DXT1 / DXT1_ONEBITALPHA
            let mut buf = vec![0u32; pixels];
            texture2ddecoder::decode_bc1(raw, w as usize, h as usize, &mut buf)
                .map_err(|e| VtfError::Decode(e.to_string()))?;
            Ok(argb_u32_to_rgba(&buf, fmt == 13))
        }
        14 => {
            // DXT3
            let mut buf = vec![0u32; pixels];
            texture2ddecoder::decode_bc2(raw, w as usize, h as usize, &mut buf)
                .map_err(|e| VtfError::Decode(e.to_string()))?;
            Ok(argb_u32_to_rgba(&buf, false))
        }
        15 => {
            // DXT5
            let mut buf = vec![0u32; pixels];
            texture2ddecoder::decode_bc3(raw, w as usize, h as usize, &mut buf)
                .map_err(|e| VtfError::Decode(e.to_string()))?;
            Ok(argb_u32_to_rgba(&buf, false))
        }
        other => Err(VtfError::UnsupportedFormat(other)),
    }
}

fn argb_u32_to_rgba(buf: &[u32], force_opaque: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(buf.len() * 4);
    for &px in buf {
        // texture2ddecoder outputs 0xAARRGGBB (u32)
        let r = ((px >> 16) & 0xff) as u8;
        let g = ((px >> 8) & 0xff) as u8;
        let b = (px & 0xff) as u8;
        let a = if force_opaque {
            255
        } else {
            ((px >> 24) & 0xff) as u8
        };
        out.push(r);
        out.push(g);
        out.push(b);
        out.push(a);
    }
    out
}
