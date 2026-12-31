//! Gap #5 — glTF 2.0 export/import (embedded buffer).
//!
//! Export: one `Mesh` -> glTF JSON with a base64 data-URI
//! buffer (POSITION/NORMAL/TEXCOORD_0 + indices, PBR base
//! color), openable in Blender/Unity/Unreal. Import: reads
//! that subset back (embedded buffer only, first mesh,
//! first primitive) so round-trips are testable. Honest
//! limits: no skins/animations/textures/scenes yet, no
//! external .bin, no Draco — ecosystem bridge, not full glTF.

use crate::math::Vec3;
use crate::scene::{Color, Mesh};

const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        out.push(B64[(b[0] >> 2) as usize] as char);
        out.push(B64[(((b[0] & 3) << 4) | (b[1] >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 { B64[(((b[1] & 15) << 2) | (b[2] >> 6)) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { B64[(b[2] & 63) as usize] as char } else { '=' });
    }
    out
}

pub fn base64_decode(s: &str) -> Result<Vec<u8>, String> {
    let mut vals = Vec::new();
    for c in s.bytes() {
        if c == b'=' { break; }
        let v = B64.iter().position(|&x| x == c)
            .ok_or_else(|| "invalid base64".to_string())? as u8;
        vals.push(v);
    }
    let mut out = Vec::new();
    for chunk in vals.chunks(4) {
        if chunk.len() < 2 { return Err("invalid base64 length".into()); }
        out.push((chunk[0] << 2) | (chunk[1] >> 4));
        if chunk.len() > 2 { out.push(((chunk[1] & 15) << 4) | (chunk[2] >> 2)); }
        if chunk.len() > 3 { out.push(((chunk[2] & 3) << 6) | chunk[3]); }
    }
    Ok(out)
}

/// Export a mesh as glTF 2.0 JSON (embedded buffer).
pub fn export_gltf(mesh: &Mesh, name: &str, base_color: Color) -> String {
    let mut buf: Vec<u8> = Vec::new();
    let push_f32 = |buf: &mut Vec<u8>, v: f32| buf.extend_from_slice(&v.to_le_bytes());
    let pos_off = buf.len();
    for p in &mesh.positions { push_f32(&mut buf, p.x); push_f32(&mut buf, p.y); push_f32(&mut buf, p.z); }
    let pos_len = buf.len() - pos_off;
    let nrm_off = buf.len();
    for i in 0..mesh.positions.len() {
        let n = mesh.normals.get(i).copied().unwrap_or(Vec3::Y);
        push_f32(&mut buf, n.x); push_f32(&mut buf, n.y); push_f32(&mut buf, n.z);
    }
    let nrm_len = buf.len() - nrm_off;
    let uv_off = buf.len();
    for i in 0..mesh.positions.len() {
        let uv = mesh.uv(i);
        push_f32(&mut buf, uv[0]); push_f32(&mut buf, uv[1]);
    }
    let uv_len = buf.len() - uv_off;
    let idx_off = buf.len();
    for t in &mesh.indices { for i in t { buf.extend_from_slice(&i.to_le_bytes()); } }
    let idx_len = buf.len() - idx_off;
    let (lo, hi) = mesh.bounds();
    let esc = name.replace('\\', "\\\\").replace('"', "\\\"");
    format!(r#"{{
  "asset": {{"version": "2.0", "generator": "K-Studio Killer"}},
  "scene": 0,
  "scenes": [{{"nodes": [0]}}],
  "nodes": [{{"mesh": 0, "name": "{esc}"}}],
  "meshes": [{{"name": "{esc}", "primitives": [{{
    "attributes": {{"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}},
    "indices": 3, "material": 0, "mode": 4
  }}]}}],
  "materials": [{{"name": "{esc}", "pbrMetallicRoughness": {{
    "baseColorFactor": [{:.4}, {:.4}, {:.4}, 1.0],
    "metallicFactor": 0.0, "roughnessFactor": 0.45
  }}}}] ,
  "accessors": [
    {{"bufferView": 0, "componentType": 5126, "count": {}, "type": "VEC3",
      "min": [{:.6}, {:.6}, {:.6}], "max": [{:.6}, {:.6}, {:.6}]}},
    {{"bufferView": 1, "componentType": 5126, "count": {}, "type": "VEC3"}},
    {{"bufferView": 2, "componentType": 5126, "count": {}, "type": "VEC2"}},
    {{"bufferView": 3, "componentType": 5125, "count": {}, "type": "SCALAR"}}
  ],
  "bufferViews": [
    {{"buffer": 0, "byteOffset": {pos_off}, "byteLength": {pos_len}, "target": 34962}},
    {{"buffer": 0, "byteOffset": {nrm_off}, "byteLength": {nrm_len}, "target": 34962}},
    {{"buffer": 0, "byteOffset": {uv_off}, "byteLength": {uv_len}, "target": 34962}},
    {{"buffer": 0, "byteOffset": {idx_off}, "byteLength": {idx_len}, "target": 34963}}
  ],
  "buffers": [{{"byteLength": {}, "uri": "data:application/octet-stream;base64,{}"}}]
}}"#,
        base_color.r, base_color.g, base_color.b,
        mesh.positions.len(), lo.x, lo.y, lo.z, hi.x, hi.y, hi.z,
        mesh.positions.len(), mesh.positions.len(),
        mesh.indices.len() * 3,
        buf.len(), base64_encode(&buf))
}

// Minimal JSON value parser (objects/arrays/strings/numbers/
// bool/null) — enough for glTF import without dependencies.
#[derive(Debug, Clone, PartialEq)]
enum Json { Null, Bool(bool), Num(f64), Str(String), Arr(Vec<Json>), Obj(Vec<(String, Json)>) }

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        if let Json::Obj(pairs) = self {
            pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v)
        } else { None }
    }
    fn as_arr(&self) -> Option<&[Json]> {
        if let Json::Arr(a) = self { Some(a) } else { None }
    }
    fn as_num(&self) -> Option<f64> {
        if let Json::Num(n) = self { Some(*n) } else { None }
    }
    fn as_str(&self) -> Option<&str> {
        if let Json::Str(s) = self { Some(s) } else { None }
    }
}

fn parse_json(s: &str) -> Result<Json, String> {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    fn ws(b: &[u8], i: &mut usize) {
        while *i < b.len() && b[*i].is_ascii_whitespace() { *i += 1; }
    }
    fn value(b: &[u8], i: &mut usize) -> Result<Json, String> {
        ws(b, i);
        match b.get(*i) {
            Some(b'{') => {
                *i += 1; let mut pairs = Vec::new();
                loop {
                    ws(b, i);
                    if b.get(*i) == Some(&b'}') { *i += 1; break; }
                    let key = match value(b, i)? {
                        Json::Str(s) => s, _ => return Err("object key".into()) };
                    ws(b, i);
                    if b.get(*i) != Some(&b':') { return Err("expected :".into()); }
                    *i += 1;
                    let v = value(b, i)?;
                    pairs.push((key, v));
                    ws(b, i);
                    if b.get(*i) == Some(&b',') { *i += 1; }
                }
                Ok(Json::Obj(pairs))
            }
            Some(b'[') => {
                *i += 1; let mut items = Vec::new();
                loop {
                    ws(b, i);
                    if b.get(*i) == Some(&b']') { *i += 1; break; }
                    items.push(value(b, i)?);
                    ws(b, i);
                    if b.get(*i) == Some(&b',') { *i += 1; }
                }
                Ok(Json::Arr(items))
            }
            Some(b'"') => {
                *i += 1; let mut out = String::new();
                while let Some(&c) = b.get(*i) {
                    *i += 1;
                    match c {
                        b'"' => return Ok(Json::Str(out)),
                        b'\\' => {
                            let e = b.get(*i).copied().unwrap_or(b'"');
                            *i += 1;
                            out.push(match e {
                                b'n' => '\n', b't' => '\t', b'r' => '\r',
                                b'u' => {
                                    let hex = std::str::from_utf8(
                                        b.get(*i..*i + 4).ok_or("bad \\u")?)
                                        .map_err(|_| "bad \\u")?;
                                    *i += 4;
                                    char::from_u32(u32::from_str_radix(hex, 16)
                                        .map_err(|_| "bad \\u")?).unwrap_or('?')
                                }
                                other => other as char,
                            });
                        }
                        _ => {
                            // UTF-8 passthrough: collect full char.
                            let start = *i - 1;
                            let mut end = *i;
                            while end < b.len() && (b[end] & 0xC0) == 0x80 { end += 1; }
                            out.push_str(std::str::from_utf8(&b[start..end])
                                .map_err(|_| "bad utf8")?);
                            *i = end;
                        }
                    }
                }
                Err("unterminated string".into())
            }
            Some(_) => {
                let start = *i;
                while *i < b.len() && !matches!(b[*i], b',' | b'}' | b']')
                    && !b[*i].is_ascii_whitespace() { *i += 1; }
                let tok = std::str::from_utf8(&b[start..*i]).map_err(|_| "bad token")?;
                match tok {
                    "null" => Ok(Json::Null),
                    "true" => Ok(Json::Bool(true)),
                    "false" => Ok(Json::Bool(false)),
                    _ => tok.parse::<f64>().map(Json::Num)
                        .map_err(|_| format!("bad token {tok}")),
                }
            }
            None => Err("unexpected end".into()),
        }
    }
    let v = value(bytes, &mut i)?;
    Ok(v)
}

/// Import the embedded-buffer glTF subset `export_gltf` writes
/// (also accepts equivalent files from other tools when the
/// buffer is a data URI and accessors are unstrided).
pub fn import_gltf(json: &str) -> Result<Mesh, String> {
    let root = parse_json(json)?;
    let version = root.get("asset").and_then(|a| a.get("version"))
        .and_then(Json::as_str).ok_or("missing asset.version")?;
    if version != "2.0" { return Err(format!("glTF version {version} unsupported")); }
    let uri = root.get("buffers").and_then(Json::as_arr)
        .and_then(|b| b.first()).and_then(|b| b.get("uri"))
        .and_then(Json::as_str).ok_or("missing embedded buffer uri")?;
    let b64 = uri.split("base64,").nth(1)
        .ok_or("only embedded base64 buffers supported")?;
    let buf = base64_decode(b64)?;
    let views = root.get("bufferViews").and_then(Json::as_arr)
        .ok_or("missing bufferViews")?;
    let accessors = root.get("accessors").and_then(Json::as_arr)
        .ok_or("missing accessors")?;
    let prim = root.get("meshes").and_then(Json::as_arr)
        .and_then(|m| m.first()).and_then(|m| m.get("primitives"))
        .and_then(Json::as_arr).and_then(|p| p.first())
        .ok_or("missing mesh primitive")?;
    let attrs = prim.get("attributes").ok_or("missing attributes")?;

    let read_f32s = |acc_idx: usize, comps: usize| -> Result<Vec<f32>, String> {
        let acc = accessors.get(acc_idx).ok_or("accessor out of range")?;
        let view_idx = acc.get("bufferView").and_then(Json::as_num)
            .ok_or("accessor bufferView")? as usize;
        let view = views.get(view_idx).ok_or("bufferView out of range")?;
        let off = view.get("byteOffset").and_then(Json::as_num).unwrap_or(0.0) as usize
            + acc.get("byteOffset").and_then(Json::as_num).unwrap_or(0.0) as usize;
        let count = acc.get("count").and_then(Json::as_num)
            .ok_or("accessor count")? as usize;
        let mut out = Vec::with_capacity(count * comps);
        for k in 0..count * comps {
            let o = off + k * 4;
            let bytes: [u8; 4] = buf.get(o..o + 4)
                .ok_or("buffer truncated")?.try_into().unwrap();
            out.push(f32::from_le_bytes(bytes));
        }
        Ok(out)
    };

    let pos_idx = attrs.get("POSITION").and_then(Json::as_num)
        .ok_or("missing POSITION")? as usize;
    let pos = read_f32s(pos_idx, 3)?;
    let positions: Vec<Vec3> = pos.chunks_exact(3)
        .map(|c| Vec3::new(c[0], c[1], c[2])).collect();
    let normals: Vec<Vec3> = match attrs.get("NORMAL").and_then(Json::as_num) {
        Some(i) => read_f32s(i as usize, 3)?.chunks_exact(3)
            .map(|c| Vec3::new(c[0], c[1], c[2])).collect(),
        None => vec![Vec3::Y; positions.len()],
    };
    let uvs: Vec<[f32; 2]> = match attrs.get("TEXCOORD_0").and_then(Json::as_num) {
        Some(i) => read_f32s(i as usize, 2)?.chunks_exact(2)
            .map(|c| [c[0], c[1]]).collect(),
        None => vec![[0.5, 0.5]; positions.len()],
    };
    let idx_acc = prim.get("indices").and_then(Json::as_num)
        .ok_or("missing indices")? as usize;
    let acc = accessors.get(idx_acc).ok_or("indices accessor")?;
    let view_idx = acc.get("bufferView").and_then(Json::as_num)
        .ok_or("indices bufferView")? as usize;
    let view = views.get(view_idx).ok_or("indices view")?;
    let off = view.get("byteOffset").and_then(Json::as_num).unwrap_or(0.0) as usize;
    let count = acc.get("count").and_then(Json::as_num).ok_or("indices count")? as usize;
    let comp = acc.get("componentType").and_then(Json::as_num).unwrap_or(5125.0) as u32;
    let mut flat = Vec::with_capacity(count);
    for k in 0..count {
        flat.push(match comp {
            5125 => { let o = off + k * 4;
                u32::from_le_bytes(buf.get(o..o + 4).ok_or("buffer truncated")?
                    .try_into().unwrap()) }
            5123 => { let o = off + k * 2;
                u16::from_le_bytes(buf.get(o..o + 2).ok_or("buffer truncated")?
                    .try_into().unwrap()) as u32 }
            _ => return Err(format!("index componentType {comp} unsupported")),
        });
    }
    let indices: Vec<[u32; 3]> = flat.chunks_exact(3)
        .map(|c| [c[0], c[1], c[2]]).collect();
    if indices.iter().flatten().any(|&i| i as usize >= positions.len()) {
        return Err("index out of range".into());
    }
    Ok(Mesh { positions, normals, uvs, indices })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gltf_roundtrip_preserves_mesh() {
        let mesh = Mesh::sphere(1.25, 24, 16);
        let json = export_gltf(&mesh, "WatermelonHero", Color::rgb(0.2, 0.8, 0.3));
        assert!(json.contains("\"version\": \"2.0\""));
        let back = import_gltf(&json).unwrap();
        assert_eq!(back.positions.len(), mesh.positions.len());
        assert_eq!(back.indices, mesh.indices);
        for (a, b) in back.positions.iter().zip(&mesh.positions) {
            assert!((*a - *b).length() < 1e-6);
        }
        assert_eq!(back.uvs.len(), mesh.positions.len());
    }

    #[test]
    fn gltf_import_rejects_garbage() {
        assert!(import_gltf("{}").is_err());
        assert!(import_gltf("not json").is_err());
        assert_eq!(base64_decode(&base64_encode(b"hello killer")).unwrap(),
                   b"hello killer");
    }
}
