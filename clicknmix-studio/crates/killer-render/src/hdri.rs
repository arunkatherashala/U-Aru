//! HDRI environment decode: Radiance .hdr (RGBE) + OpenEXR
//! scanline (.exr, uncompressed/RLE, half/float/uint channels).
//!
//! Why: `studio.hdri("sky.hdr", 1.2)` parsed in Killer but no
//! decoder existed and the CLI never loaded it, so env lighting
//! silently stayed the gradient probe. Blender/Unreal HDRI
//! lighting needs real HDR values (>1 sun/sky) — an 8-bit PNG
//! cannot carry them. Decoded pixels are LINEAR HDR (values may
//! exceed 1.0); `SoftwareRenderer::env_linear` tells sample_env
//! not to sRGB-decode/clamp them away.
//!
//! Honest limits: EXR ZIP/PIZ/DWA compression and tiled/deep
//! EXR are rejected with a clear error (re-export as RLE or
//! uncompressed scanline). Radiance XYZE and non-`-Y +X`
//! orientations are rejected.

use killer_core::scene::Color;
use killer_core::texture::Texture;
use std::path::Path;

fn tex(w: usize, h: usize, pixels: Vec<Color>) -> Result<Texture, String> {
    if w == 0 || h == 0 || pixels.len() != w * h {
        return Err(format!("hdri: bad dimensions {w}x{h}"));
    }
    if w > 16384 || h > 16384 {
        return Err(format!("hdri: {w}x{h} exceeds 16384px cap"));
    }
    let mut t = Texture { w, h, pixels, mips: Vec::new() };
    t.build_mips();
    Ok(t)
}

/// Load an env image by extension: .hdr/.exr decode HDR linear;
/// .png/.jpg/.jpeg decode then convert sRGB -> linear so the
/// renderer treats every env texture the same way.
pub fn load_env_texture(path: &Path) -> Result<Texture, String> {
    let ext = path.extension().and_then(|e| e.to_str())
        .unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "hdr" => decode_hdr(&std::fs::read(path)
            .map_err(|e| format!("hdri {}: {e}", path.display()))?),
        "exr" => decode_exr(&std::fs::read(path)
            .map_err(|e| format!("hdri {}: {e}", path.display()))?),
        "png" | "jpg" | "jpeg" => {
            let mut t = crate::Frame::load_texture(path)
                .map_err(|e| format!("hdri {}: {e}", path.display()))?;
            for p in t.pixels.iter_mut() { *p = crate::srgb_to_linear(*p); }
            t.build_mips();
            Ok(t)
        }
        _ => Err(format!("hdri {}: unsupported extension .{ext} \
                          (use .hdr/.exr/.png/.jpg)", path.display())),
    }
}

// ---------------- Radiance .hdr (RGBE) ----------------

fn rgbe_to_color(px: [u8; 4]) -> Color {
    if px[3] == 0 { return Color::rgb(0.0, 0.0, 0.0); }
    // (mantissa + 0.5) / 256 * 2^(e-128), values may exceed 1.
    let f = ((px[3] as i32) - 136) as f32;
    let scale = f.exp2();
    Color::rgb((px[0] as f32 + 0.5) * scale,
               (px[1] as f32 + 0.5) * scale,
               (px[2] as f32 + 0.5) * scale)
}

pub fn decode_hdr(bytes: &[u8]) -> Result<Texture, String> {
    let text_end = bytes.windows(2).position(|w| w == b"\n\n")
        .ok_or("hdr: header terminator not found")?;
    let header = std::str::from_utf8(&bytes[..text_end])
        .map_err(|_| "hdr: header not utf8")?;
    if !header.starts_with("#?") {
        return Err("hdr: missing #? magic".into());
    }
    if header.lines().any(|l| l.starts_with("FORMAT=")
        && !l.contains("32-bit_rle_rgbe")) {
        return Err("hdr: only FORMAT=32-bit_rle_rgbe supported".into());
    }
    let mut pos = text_end + 2;
    // Resolution line, e.g. "-Y 512 +X 1024".
    let nl = bytes[pos..].iter().position(|&b| b == b'\n')
        .ok_or("hdr: resolution line missing")?;
    let res = std::str::from_utf8(&bytes[pos..pos + nl])
        .map_err(|_| "hdr: resolution not utf8")?;
    let parts: Vec<&str> = res.split_whitespace().collect();
    if parts.len() != 4 || parts[0] != "-Y" || parts[2] != "+X" {
        return Err(format!("hdr: unsupported orientation '{res}' \
                            (need -Y H +X W)"));
    }
    let h: usize = parts[1].parse().map_err(|_| "hdr: bad height")?;
    let w: usize = parts[3].parse().map_err(|_| "hdr: bad width")?;
    pos += nl + 1;
    if w == 0 || h == 0 || w > 16384 || h > 16384 {
        return Err(format!("hdr: bad dimensions {w}x{h}"));
    }
    let mut pixels = Vec::with_capacity(w * h);
    let rle = (8..32768).contains(&w)
        && bytes.get(pos) == Some(&2) && bytes.get(pos + 1) == Some(&2)
        && bytes.get(pos + 2).is_some_and(|b| b & 0x80 == 0);
    if rle {
        for _y in 0..h {
            if bytes.len() < pos + 4 || bytes[pos] != 2 || bytes[pos + 1] != 2
                || bytes[pos + 2] & 0x80 != 0 {
                return Err("hdr: bad RLE scanline marker".into());
            }
            let scan_w = ((bytes[pos + 2] as usize) << 8) | bytes[pos + 3] as usize;
            if scan_w != w { return Err("hdr: scanline width mismatch".into()); }
            pos += 4;
            let mut channels: [Vec<u8>; 4] =
                [vec![0; w], vec![0; w], vec![0; w], vec![0; w]];
            for ch in channels.iter_mut() {
                let mut x = 0;
                while x < w {
                    let count = *bytes.get(pos)
                        .ok_or("hdr: truncated RLE")? as usize;
                    pos += 1;
                    if count > 128 {
                        let v = *bytes.get(pos).ok_or("hdr: truncated RLE")?;
                        pos += 1;
                        let n = count - 128;
                        if x + n > w { return Err("hdr: RLE overflow".into()); }
                        ch[x..x + n].fill(v);
                        x += n;
                    } else {
                        if count == 0 || x + count > w
                            || bytes.len() < pos + count {
                            return Err("hdr: RLE literal overflow".into());
                        }
                        ch[x..x + count].copy_from_slice(&bytes[pos..pos + count]);
                        pos += count;
                        x += count;
                    }
                }
            }
            for x in 0..w {
                pixels.push(rgbe_to_color(
                    [channels[0][x], channels[1][x],
                     channels[2][x], channels[3][x]]));
            }
        }
    } else {
        // Flat (uncompressed) RGBE quads.
        if bytes.len() < pos + w * h * 4 {
            return Err("hdr: truncated pixel data".into());
        }
        for i in 0..w * h {
            let o = pos + i * 4;
            pixels.push(rgbe_to_color(
                [bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]));
        }
    }
    tex(w, h, pixels)
}

// ---------------- OpenEXR scanline ----------------

fn half_to_f32(h: u16) -> f32 {
    let sign = ((h >> 15) & 1) as u32;
    let exp = ((h >> 10) & 0x1f) as i32;
    let frac = (h & 0x3ff) as u32;
    let bits = if exp == 0 {
        if frac == 0 { sign << 31 } else {
            // Subnormal half -> normalize.
            let mut e = -14i32;
            let mut f = frac;
            while f & 0x400 == 0 { f <<= 1; e -= 1; }
            (sign << 31) | (((e + 127) as u32) << 23) | ((f & 0x3ff) << 13)
        }
    } else if exp == 31 {
        (sign << 31) | (0xff << 23) | (frac << 13) // inf/nan
    } else {
        (sign << 31) | (((exp - 15 + 127) as u32) << 23) | (frac << 13)
    };
    f32::from_bits(bits)
}

/// OpenEXR RLE uncompress (internal_rle): signed-count runs,
/// then undo the delta + even/odd byte reorder.
fn exr_rle_uncompress(src: &[u8], expected: usize) -> Result<Vec<u8>, String> {
    let mut tmp = Vec::with_capacity(expected);
    let mut i = 0;
    while i < src.len() {
        let count = src[i] as i8 as i32;
        i += 1;
        if count < 0 {
            let n = (-count) as usize;
            if src.len() < i + n { return Err("exr: RLE literal truncated".into()); }
            tmp.extend_from_slice(&src[i..i + n]);
            i += n;
        } else {
            let n = count as usize + 1;
            let v = *src.get(i).ok_or("exr: RLE run truncated")?;
            i += 1;
            tmp.resize(tmp.len() + n, v);
        }
    }
    if tmp.len() != expected {
        return Err(format!("exr: RLE decoded {} bytes, expected {expected}",
                           tmp.len()));
    }
    for j in 1..tmp.len() {
        tmp[j] = tmp[j].wrapping_add(tmp[j - 1]).wrapping_sub(128);
    }
    // De-interleave: first half = even bytes, second = odd bytes.
    let half = tmp.len().div_ceil(2);
    let mut out = vec![0u8; tmp.len()];
    for (idx, slot) in out.iter_mut().enumerate() {
        *slot = if idx % 2 == 0 { tmp[idx / 2] }
                else { tmp[half + idx / 2] };
    }
    Ok(out)
}

struct ExrChannel { name: String, pixel_type: i32, x_samp: i32, y_samp: i32 }

pub fn decode_exr(bytes: &[u8]) -> Result<Texture, String> {
    let u32at = |o: usize| -> Result<u32, String> {
        bytes.get(o..o + 4)
            .map(|s| u32::from_le_bytes(s.try_into().unwrap()))
            .ok_or_else(|| "exr: truncated".to_string())
    };
    if u32at(0)? != 20000630 {
        return Err("exr: bad magic".into());
    }
    let version = u32at(4)?;
    if version & 0xff != 2 {
        return Err(format!("exr: unsupported version {}", version & 0xff));
    }
    if version & 0x200 != 0 {
        return Err("exr: tiled EXR unsupported (export scanline)".into());
    }
    let mut pos = 8usize;
    let mut channels: Vec<ExrChannel> = Vec::new();
    let mut compression = 0u8;
    let mut data_window: Option<[i32; 4]> = None;
    loop {
        let name_end = bytes[pos..].iter().position(|&b| b == 0)
            .ok_or("exr: header truncated")? + pos;
        let name = std::str::from_utf8(&bytes[pos..name_end])
            .map_err(|_| "exr: attr name not utf8")?.to_string();
        pos = name_end + 1;
        if name.is_empty() { break; }
        let type_end = bytes[pos..].iter().position(|&b| b == 0)
            .ok_or("exr: header truncated")? + pos;
        let _ty = &bytes[pos..type_end];
        pos = type_end + 1;
        let size = u32at(pos)? as usize;
        pos += 4;
        let val = bytes.get(pos..pos + size).ok_or("exr: attr truncated")?;
        match name.as_str() {
            "channels" => {
                let mut p = 0;
                loop {
                    let e = val[p..].iter().position(|&b| b == 0)
                        .ok_or("exr: chlist truncated")? + p;
                    if e == p { break; }
                    let cname = std::str::from_utf8(&val[p..e])
                        .map_err(|_| "exr: channel name not utf8")?.to_string();
                    p = e + 1;
                    if val.len() < p + 16 { return Err("exr: chlist truncated".into()); }
                    let i32at = |o: usize| i32::from_le_bytes(
                        val[o..o + 4].try_into().unwrap());
                    // layout: type(4) pLinear(1) reserved(3) xSamp(4) ySamp(4)
                    channels.push(ExrChannel {
                        name: cname, pixel_type: i32at(p),
                        x_samp: i32at(p + 8), y_samp: i32at(p + 12),
                    });
                    p += 16;
                }
            }
            "compression" => compression = *val.first()
                .ok_or("exr: compression attr empty")?,
            "dataWindow" => {
                if val.len() < 16 { return Err("exr: dataWindow truncated".into()); }
                let i32at = |o: usize| i32::from_le_bytes(
                    val[o..o + 4].try_into().unwrap());
                data_window = Some([i32at(0), i32at(4), i32at(8), i32at(12)]);
            }
            _ => {}
        }
        pos += size;
    }
    if compression > 1 {
        return Err(format!("exr: compression {compression} unsupported \
                            (export uncompressed or RLE scanline)"));
    }
    let [xmin, ymin, xmax, ymax] = data_window
        .ok_or("exr: dataWindow missing")?;
    let w = (xmax - xmin + 1) as usize;
    let h = (ymax - ymin + 1) as usize;
    if w == 0 || h == 0 || w > 16384 || h > 16384 {
        return Err(format!("exr: bad dimensions {w}x{h}"));
    }
    if channels.iter().any(|c| c.x_samp != 1 || c.y_samp != 1) {
        return Err("exr: subsampled channels unsupported".into());
    }
    let chan_idx = |n: &str| channels.iter().position(|c| c.name == n);
    let (ri, gi, bi) = match (chan_idx("R"), chan_idx("G"), chan_idx("B")) {
        (Some(r), Some(g), Some(b)) => (r, g, b),
        _ => match (chan_idx("Y"),) {
            (Some(y),) => (y, y, y),
            _ => return Err("exr: need R/G/B (or Y) channels".into()),
        },
    };
    let chan_bytes = |c: &ExrChannel| match c.pixel_type {
        0 => 2usize, // half
        1 | 2 => 4,  // float / uint
        _ => 0,
    };
    if channels.iter().any(|c| chan_bytes(c) == 0) {
        return Err("exr: unknown channel pixel type".into());
    }
    let row_bytes: usize = channels.iter().map(|c| chan_bytes(c) * w).sum();
    // Chunk offset table: one chunk per scanline (none/RLE).
    pos += h * 8;
    let mut pixels = vec![Color::rgb(0.0, 0.0, 0.0); w * h];
    for _chunk in 0..h {
        let y = u32at(pos)? as i32;
        let data_size = u32at(pos + 4)? as usize;
        pos += 8;
        let raw = bytes.get(pos..pos + data_size)
            .ok_or("exr: chunk truncated")?;
        pos += data_size;
        let row = if compression == 1 && data_size < row_bytes {
            exr_rle_uncompress(raw, row_bytes)?
        } else { raw.to_vec() };
        if row.len() < row_bytes { return Err("exr: scanline too short".into()); }
        let yy = (y - ymin) as usize;
        if yy >= h { return Err("exr: scanline y out of range".into()); }
        // Channels stored alphabetically, each a full row.
        let mut offsets = Vec::with_capacity(channels.len());
        let mut off = 0;
        for c in &channels { offsets.push(off); off += chan_bytes(c) * w; }
        let read = |ci: usize, x: usize| -> f32 {
            let c = &channels[ci];
            let o = offsets[ci] + x * chan_bytes(c);
            match c.pixel_type {
                0 => half_to_f32(u16::from_le_bytes(
                    row[o..o + 2].try_into().unwrap())),
                1 => f32::from_le_bytes(row[o..o + 4].try_into().unwrap()),
                _ => u32::from_le_bytes(row[o..o + 4].try_into().unwrap())
                    as f32,
            }
        };
        for x in 0..w {
            let c = Color::rgb(read(ri, x), read(gi, x), read(bi, x));
            pixels[yy * w + x] = Color::rgb(
                if c.r.is_finite() { c.r.max(0.0) } else { 0.0 },
                if c.g.is_finite() { c.g.max(0.0) } else { 0.0 },
                if c.b.is_finite() { c.b.max(0.0) } else { 0.0 });
        }
    }
    tex(w, h, pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hdr_rle(w: usize, h: usize, px: [u8; 4]) -> Vec<u8> {
        let mut b = format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {h} +X {w}\n")
            .into_bytes();
        for _ in 0..h {
            b.extend_from_slice(&[2, 2, (w >> 8) as u8, w as u8]);
            for ch in 0..4 {
                let mut left = w;
                while left > 0 {
                    let n = left.min(127);
                    b.push(128 + n as u8);
                    b.push(px[ch]);
                    left -= n;
                }
            }
        }
        b
    }

    #[test]
    fn hdr_rle_decodes_hdr_values_above_one() {
        // e=132, mantissa 255 -> ~16.0 sun texel, must survive >1.
        let t = decode_hdr(&hdr_rle(16, 2, [255, 128, 0, 132])).unwrap();
        assert_eq!((t.w, t.h), (16, 2));
        assert!(t.pixels[0].r > 8.0, "sun r={}", t.pixels[0].r);
        assert!(t.pixels[0].g > 4.0 && t.pixels[0].b < 0.1);
        assert!(!t.mips.is_empty());
    }

    #[test]
    fn hdr_flat_and_rejections() {
        let mut b = b"#?HDR\nFORMAT=32-bit_rle_rgbe\n\n-Y 1 +X 2\n".to_vec();
        b.extend_from_slice(&[128, 128, 128, 127, 0, 0, 0, 0]);
        let t = decode_hdr(&b).unwrap();
        assert!((t.pixels[0].r - 0.25).abs() < 0.01);
        assert_eq!(t.pixels[1].r, 0.0);
        assert!(decode_hdr(b"not hdr").is_err());
        assert!(decode_hdr(&hdr_rle(16, 1, [1, 2, 3, 4])[..20]).is_err());
    }

    fn exr_bytes(compression: u8, rows: &[[u16; 3]]) -> Vec<u8> {
        // 2xN half RGB, channels alphabetical B,G,R.
        let (w, h) = (2usize, rows.len());
        let mut b = Vec::new();
        b.extend_from_slice(&20000630u32.to_le_bytes());
        b.extend_from_slice(&2u32.to_le_bytes());
        let attr = |b: &mut Vec<u8>, name: &str, ty: &str, val: &[u8]| {
            b.extend_from_slice(name.as_bytes()); b.push(0);
            b.extend_from_slice(ty.as_bytes()); b.push(0);
            b.extend_from_slice(&(val.len() as u32).to_le_bytes());
            b.extend_from_slice(val);
        };
        let mut chlist = Vec::new();
        for name in ["B", "G", "R"] {
            chlist.extend_from_slice(name.as_bytes()); chlist.push(0);
            chlist.extend_from_slice(&0i32.to_le_bytes()); // half
            chlist.extend_from_slice(&[0, 0, 0, 0]);
            chlist.extend_from_slice(&1i32.to_le_bytes());
            chlist.extend_from_slice(&1i32.to_le_bytes());
        }
        chlist.push(0);
        attr(&mut b, "channels", "chlist", &chlist);
        attr(&mut b, "compression", "compression", &[compression]);
        let mut dw = Vec::new();
        for v in [0i32, 0, w as i32 - 1, h as i32 - 1] {
            dw.extend_from_slice(&v.to_le_bytes());
        }
        attr(&mut b, "dataWindow", "box2i", &dw);
        attr(&mut b, "displayWindow", "box2i", &dw);
        attr(&mut b, "lineOrder", "lineOrder", &[0]);
        attr(&mut b, "pixelAspectRatio", "float", &1.0f32.to_le_bytes());
        attr(&mut b, "screenWindowCenter", "v2f", &[0; 8]);
        attr(&mut b, "screenWindowWidth", "float", &1.0f32.to_le_bytes());
        b.push(0);
        // Build chunks first for offset table.
        let mut chunks = Vec::new();
        for (y, rgb) in rows.iter().enumerate() {
            let mut row = Vec::new();
            for ci in [2usize, 1, 0] { // B,G,R rows
                for _x in 0..w {
                    row.extend_from_slice(&rgb[ci].to_le_bytes());
                }
            }
            let data = if compression == 1 {
                exr_rle_compress_for_test(&row)
            } else { row };
            let mut chunk = Vec::new();
            chunk.extend_from_slice(&(y as i32).to_le_bytes());
            chunk.extend_from_slice(&(data.len() as u32).to_le_bytes());
            chunk.extend_from_slice(&data);
            chunks.push(chunk);
        }
        let mut off = (b.len() + h * 8) as u64;
        for c in &chunks {
            b.extend_from_slice(&off.to_le_bytes());
            off += c.len() as u64;
        }
        for c in chunks { b.extend_from_slice(&c); }
        b
    }

    fn exr_rle_compress_for_test(raw: &[u8]) -> Vec<u8> {
        // Inverse of decoder: interleave reorder, delta, runs.
        let half = raw.len().div_ceil(2);
        let mut tmp = vec![0u8; raw.len()];
        for i in 0..raw.len() {
            if i % 2 == 0 { tmp[i / 2] = raw[i]; }
            else { tmp[half + i / 2] = raw[i]; }
        }
        for j in (1..tmp.len()).rev() {
            tmp[j] = tmp[j].wrapping_sub(tmp[j - 1]).wrapping_add(128);
        }
        // Greedy runs; must shrink below raw size or EXR
        // stores the scanline uncompressed instead.
        let mut out = Vec::new();
        let mut i = 0;
        while i < tmp.len() {
            let mut run = 1;
            while i + run < tmp.len() && tmp[i + run] == tmp[i]
                && run < 128 { run += 1; }
            if run >= 3 {
                out.push((run - 1) as u8);
                out.push(tmp[i]);
                i += run;
            } else {
                let start = i;
                i += run;
                while i < tmp.len() && i - start < 127 {
                    let mut r = 1;
                    while i + r < tmp.len() && tmp[i + r] == tmp[i]
                        && r < 3 { r += 1; }
                    if r >= 3 { break; }
                    i += r;
                }
                out.push((-(i as i32 - start as i32)) as i8 as u8);
                out.extend_from_slice(&tmp[start..i]);
            }
        }
        out
    }

    #[test]
    fn exr_half_uncompressed_and_rle() {
        // half: 1.0=0x3c00, 0.5=0x3800, 4.0=0x4400
        let rows = [[0x4400u16, 0x3c00, 0x3800]];
        for compression in [0u8, 1] {
            let t = decode_exr(&exr_bytes(compression, &rows)).unwrap();
            assert_eq!((t.w, t.h), (2, 1));
            assert!((t.pixels[0].r - 4.0).abs() < 0.01, "r={}", t.pixels[0].r);
            assert!((t.pixels[0].g - 1.0).abs() < 0.01);
            assert!((t.pixels[0].b - 0.5).abs() < 0.01);
        }
        // ZIP compression rejected honestly, not mis-decoded.
        assert!(decode_exr(&exr_bytes(3, &rows)).is_err());
        assert!(decode_exr(b"junk").is_err());
    }

    #[test]
    fn half_conversion_edges() {
        assert_eq!(half_to_f32(0), 0.0);
        assert_eq!(half_to_f32(0x3c00), 1.0);
        assert_eq!(half_to_f32(0xbc00), -1.0);
        assert!(half_to_f32(0x7c00).is_infinite());
        assert!(half_to_f32(0x0001) > 0.0); // subnormal
    }
}
