//! Gap #5 — glTF 2.0 export/import (embedded buffer).
//!
//! Export: one `Mesh` -> glTF JSON with a base64 data-URI
//! buffer (POSITION/NORMAL/TEXCOORD_0 + indices, PBR base
//! color), openable in Blender/Unity/Unreal. Import: reads
//! that subset back (embedded buffer only, first mesh,
//! first primitive) so round-trips are testable. Honest
//! Full export adds parented skin hierarchy, u16 joints,
//! normalised weights, PNG texture, translation+rotation
//! animation and PBR factors; `validate_gltf` checks the
//! document. Honest limits: embedded buffer only, no
//! external .bin, no Draco, first mesh/primitive on import.

use crate::math::{Quat, Vec3};
use crate::scene::{Color, Mesh};

const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// JSON string escaping incl. control characters (names with
/// quotes/newlines must not corrupt the document).
pub fn escape_json(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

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
    let esc = escape_json(name);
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
        let stride = view.get("byteStride").and_then(Json::as_num)
            .map(|v| v as usize).filter(|&v| v >= comps * 4)
            .unwrap_or(comps * 4);
        let mut out = Vec::with_capacity(count * comps);
        for k in 0..count * comps {
            let o = off + (k / comps) * stride + (k % comps) * 4;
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
    let off = view.get("byteOffset").and_then(Json::as_num).unwrap_or(0.0) as usize
        + acc.get("byteOffset").and_then(Json::as_num).unwrap_or(0.0) as usize;
    let stride = view.get("byteStride").and_then(Json::as_num)
        .map(|v| v as usize);
    let count = acc.get("count").and_then(Json::as_num).ok_or("indices count")? as usize;
    let comp = acc.get("componentType").and_then(Json::as_num).unwrap_or(5125.0) as u32;
    let mut flat = Vec::with_capacity(count);
    for k in 0..count {
        flat.push(match comp {
            5125 => { let o = off + k * stride.unwrap_or(4);
                u32::from_le_bytes(buf.get(o..o + 4).ok_or("buffer truncated")?
                    .try_into().unwrap()) }
            5123 => { let o = off + k * stride.unwrap_or(2);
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

/// Skinned/animated/textured glTF export (gap: skins,
/// animations, textures). Joints become nodes, skin carries
/// inverse bind matrices, JOINTS_0/WEIGHTS_0 attributes,
/// optional PNG base-color texture (data URI), optional
/// translation animation over joint nodes.
pub struct GltfFull {
    pub mesh: Mesh,
    pub joint_count: usize,
    pub weights: Vec<[(usize, f32); 4]>,
    pub has_texture: bool,
    pub anim_times: Vec<f32>,
    pub has_rotation_anim: bool,
}

/// Options for `export_gltf_full_with_options`.
#[derive(Clone, Default)]
pub struct GltfExportOptions<'a> {
    pub texture_png: Option<&'a [u8]>,
    /// (times, per-joint world translations) — exported as
    /// local translations under the joint hierarchy.
    pub translation_anim: Option<(&'a [f32], &'a [Vec<Vec3>])>,
    /// (times, per-joint rotations) — glTF rotation channels.
    pub rotation_anim: Option<(&'a [f32], &'a [Vec<Quat>])>,
    pub metallic: f32,
    pub roughness: f32,
}

pub fn export_gltf_full(mesh: &Mesh, name: &str, base_color: Color,
    joints: &[Vec3], weights: &[[(usize, f32); 4]],
    texture_png: Option<&[u8]>,
    anim: Option<(&[f32], &[Vec<Vec3>])>) -> String {
    export_gltf_full_with_options(mesh, name, base_color, joints, weights,
        &GltfExportOptions { texture_png, translation_anim: anim,
            rotation_anim: None, metallic: 0.0, roughness: 0.45 })
}

/// Full export: parented joint hierarchy (joint i+1 is a child
/// of joint i, local translations, skeleton root), u16
/// JOINTS_0 (no 255-joint truncation), weights normalised on
/// export, optional PNG texture, translation + rotation
/// animation channels, PBR metallic/roughness.
pub fn export_gltf_full_with_options(mesh: &Mesh, name: &str,
    base_color: Color, joints: &[Vec3],
    weights: &[[(usize, f32); 4]], opts: &GltfExportOptions) -> String {
    let mut buf: Vec<u8> = Vec::new();
    let mut views: Vec<(usize, usize, Option<u32>)> = Vec::new();
    let mut accs: Vec<String> = Vec::new();
    let add = |buf: &mut Vec<u8>, views: &mut Vec<(usize,usize,Option<u32>)>,
                   accs: &mut Vec<String>, bytes: &[u8], comp: u32,
                   count: usize, ty: &str, target: Option<u32>,
                   minmax: Option<String>| -> usize {
        while buf.len() % 4 != 0 { buf.push(0); }
        let off = buf.len(); buf.extend_from_slice(bytes);
        views.push((off, bytes.len(), target));
        let vi = views.len() - 1;
        accs.push(format!("{{\"bufferView\":{vi},\"componentType\":{comp},\"count\":{count},\"type\":\"{ty}\"{}}}",
            minmax.map(|m| format!(",{m}")).unwrap_or_default()));
        accs.len() - 1
    };
    let f32s = |vals: &[f32]| vals.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
    let pos: Vec<f32> = mesh.positions.iter().flat_map(|p| [p.x,p.y,p.z]).collect();
    let (lo, hi) = mesh.bounds();
    let a_pos = add(&mut buf,&mut views,&mut accs,&f32s(&pos),5126,mesh.positions.len(),"VEC3",Some(34962),
        Some(format!("\"min\":[{:.6},{:.6},{:.6}],\"max\":[{:.6},{:.6},{:.6}]",lo.x,lo.y,lo.z,hi.x,hi.y,hi.z)));
    let nrm: Vec<f32> = (0..mesh.positions.len()).flat_map(|i|{let n=mesh.normals.get(i).copied().unwrap_or(Vec3::Y);[n.x,n.y,n.z]}).collect();
    let a_nrm = add(&mut buf,&mut views,&mut accs,&f32s(&nrm),5126,mesh.positions.len(),"VEC3",Some(34962),None);
    let uv: Vec<f32> = (0..mesh.positions.len()).flat_map(|i| mesh.uv(i)).collect();
    let a_uv = add(&mut buf,&mut views,&mut accs,&f32s(&uv),5126,mesh.positions.len(),"VEC2",Some(34962),None);
    let idx: Vec<u8> = mesh.indices.iter().flatten().flat_map(|i| i.to_le_bytes()).collect();
    let a_idx = add(&mut buf,&mut views,&mut accs,&idx,5125,mesh.indices.len()*3,"SCALAR",Some(34963),None);
    // Normalised copy: painted/auto weights may not sum to 1.
    let mut norm_w: Vec<[(usize, f32); 4]> = (0..mesh.positions.len())
        .map(|i| weights.get(i).copied()
            .unwrap_or([(0,1.0),(0,0.0),(0,0.0),(0,0.0)])).collect();
    crate::ik::normalize_weights(&mut norm_w, 0.0);
    let (mut a_joints, mut a_weights, mut a_ibm) = (None, None, None);
    if !joints.is_empty() {
        let jb: Vec<u8> = norm_w.iter().flat_map(|w|
            w.iter().flat_map(|e| (e.0.min(u16::MAX as usize) as u16)
                .to_le_bytes())).collect();
        a_joints = Some(add(&mut buf,&mut views,&mut accs,&jb,5123,mesh.positions.len(),"VEC4",Some(34962),None));
        let wb: Vec<f32> = norm_w.iter().flat_map(|w|
            w.iter().map(|e| e.1)).collect();
        a_weights = Some(add(&mut buf,&mut views,&mut accs,&f32s(&wb),5126,mesh.positions.len(),"VEC4",Some(34962),None));
        // Inverse bind matrices: joints are world translations
        // at bind, so IBM = translation by -joint (column-major).
        let ibm: Vec<f32> = joints.iter().flat_map(|j|
            [1.0,0.0,0.0,0.0, 0.0,1.0,0.0,0.0, 0.0,0.0,1.0,0.0, -j.x,-j.y,-j.z,1.0]).collect();
        a_ibm = Some(add(&mut buf,&mut views,&mut accs,&f32s(&ibm),5126,joints.len(),"MAT4",None,None));
    }
    // Animation samplers: (input accessor, output accessor,
    // joint index, path).
    let mut samplers: Vec<(usize, usize, usize, &str)> = Vec::new();
    if let Some((times, per_joint)) = opts.translation_anim {
        if !times.is_empty() && !per_joint.is_empty() {
            let tmin = times.iter().cloned().fold(f32::INFINITY, f32::min);
            let tmax = times.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
            let a_time = add(&mut buf,&mut views,&mut accs,&f32s(times),5126,times.len(),"SCALAR",None,
                Some(format!("\"min\":[{tmin:.6}],\"max\":[{tmax:.6}]")));
            for (ji, vals) in per_joint.iter().enumerate() {
                // World -> local under the parented hierarchy.
                let flat: Vec<f32> = vals.iter().enumerate().flat_map(|(k, p)| {
                    let parent = if ji == 0 { Vec3::ZERO } else {
                        per_joint[ji - 1].get(k).copied()
                            .unwrap_or(joints.get(ji - 1).copied().unwrap_or(Vec3::ZERO))
                    };
                    let l = *p - parent; [l.x, l.y, l.z]
                }).collect();
                let out = add(&mut buf,&mut views,&mut accs,&f32s(&flat),5126,vals.len(),"VEC3",None,None);
                samplers.push((a_time, out, ji, "translation"));
            }
        }
    }
    if let Some((times, per_joint)) = opts.rotation_anim {
        if !times.is_empty() && !per_joint.is_empty() {
            let tmin = times.iter().cloned().fold(f32::INFINITY, f32::min);
            let tmax = times.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
            let a_time = add(&mut buf,&mut views,&mut accs,&f32s(times),5126,times.len(),"SCALAR",None,
                Some(format!("\"min\":[{tmin:.6}],\"max\":[{tmax:.6}]")));
            for (ji, vals) in per_joint.iter().enumerate() {
                let flat: Vec<f32> = vals.iter().flat_map(|q| {
                    let len = (q.x*q.x + q.y*q.y + q.z*q.z + q.w*q.w).sqrt();
                    if len > 1e-9 { [q.x/len, q.y/len, q.z/len, q.w/len] }
                    else { [0.0, 0.0, 0.0, 1.0] }
                }).collect();
                let out = add(&mut buf,&mut views,&mut accs,&f32s(&flat),5126,vals.len(),"VEC4",None,None);
                samplers.push((a_time, out, ji, "rotation"));
            }
        }
    }
    let esc = escape_json(name);
    // Parented hierarchy: node 1 = root joint, each joint's
    // child is the next joint; translations are local.
    let joint_nodes: Vec<String> = joints.iter().enumerate().map(|(i, j)| {
        let local = if i == 0 { *j } else { *j - joints[i - 1] };
        let children = if i + 1 < joints.len() {
            format!(",\"children\":[{}]", i + 2)
        } else { String::new() };
        format!("{{\"name\":\"joint{i}\",\"translation\":[{:.6},{:.6},{:.6}]{children}}}",
            local.x, local.y, local.z)
    }).collect();
    let mut nodes = vec![format!("{{\"mesh\":0,\"name\":\"{esc}\"{}}}",
        if joints.is_empty() { String::new() } else { ",\"skin\":0".into() })];
    nodes.extend(joint_nodes);
    let scene_nodes = if joints.is_empty() { "0".to_string() }
        else { "0,1".to_string() };
    let attrs_extra = match (a_joints, a_weights) {
        (Some(j), Some(w)) => format!(",\"JOINTS_0\":{j},\"WEIGHTS_0\":{w}"),
        _ => String::new(),
    };
    let skin = if joints.is_empty() { String::new() } else {
        format!(",\"skins\":[{{\"joints\":[{}],\"inverseBindMatrices\":{},\"skeleton\":1}}]",
            (1..=joints.len()).map(|i| i.to_string()).collect::<Vec<_>>().join(","),
            a_ibm.unwrap())
    };
    let (tex_json, mat_tex) = match opts.texture_png {
        Some(png) => (format!(",\"images\":[{{\"uri\":\"data:image/png;base64,{}\",\"mimeType\":\"image/png\"}}],\"samplers\":[{{\"magFilter\":9729,\"minFilter\":9987,\"wrapS\":10497,\"wrapT\":10497}}],\"textures\":[{{\"sampler\":0,\"source\":0}}]",
            base64_encode(png)), ",\"baseColorTexture\":{\"index\":0,\"texCoord\":0}".to_string()),
        None => (String::new(), String::new()),
    };
    let anim_json = if samplers.is_empty() { String::new() } else {
        let s_json: Vec<String> = samplers.iter().map(|(t, o, _, _)| format!(
            "{{\"input\":{t},\"output\":{o},\"interpolation\":\"LINEAR\"}}")).collect();
        let c_json: Vec<String> = samplers.iter().enumerate()
            .map(|(i, (_, _, ji, path))| format!(
                "{{\"sampler\":{i},\"target\":{{\"node\":{},\"path\":\"{path}\"}}}}",
                ji + 1)).collect();
        format!(",\"animations\":[{{\"name\":\"{esc}Anim\",\"samplers\":[{}],\"channels\":[{}]}}]",
            s_json.join(","), c_json.join(","))
    };
    let views_json: Vec<String> = views.iter().map(|(o,l,t)| format!(
        "{{\"buffer\":0,\"byteOffset\":{o},\"byteLength\":{l}{}}}", t.map(|t| format!(",\"target\":{t}")).unwrap_or_default())).collect();
    format!("{{\"asset\":{{\"version\":\"2.0\",\"generator\":\"K-Studio Killer\"}},\"scene\":0,\"scenes\":[{{\"nodes\":[{scene_nodes}]}}],\"nodes\":[{}],\"meshes\":[{{\"name\":\"{esc}\",\"primitives\":[{{\"attributes\":{{\"POSITION\":{a_pos},\"NORMAL\":{a_nrm},\"TEXCOORD_0\":{a_uv}{attrs_extra}}},\"indices\":{a_idx},\"material\":0,\"mode\":4}}]}}],\"materials\":[{{\"name\":\"{esc}\",\"pbrMetallicRoughness\":{{\"baseColorFactor\":[{:.4},{:.4},{:.4},1.0]{mat_tex},\"metallicFactor\":{:.4},\"roughnessFactor\":{:.4}}}}}]{skin}{tex_json}{anim_json},\"accessors\":[{}],\"bufferViews\":[{}],\"buffers\":[{{\"byteLength\":{},\"uri\":\"data:application/octet-stream;base64,{}\"}}]}}",
        nodes.join(","), base_color.r, base_color.g, base_color.b,
        opts.metallic.clamp(0.0, 1.0), opts.roughness.clamp(0.0, 1.0),
        accs.join(","), views_json.join(","), buf.len(), base64_encode(&buf))
}

/// Import full glTF: mesh + skin weights/joint count +
/// texture presence + animation times.
pub fn import_gltf_full(json: &str) -> Result<GltfFull, String> {
    let mesh = import_gltf(json)?;
    let root = parse_json(json)?;
    let joint_count = root.get("skins").and_then(Json::as_arr)
        .and_then(|s| s.first()).and_then(|s| s.get("joints"))
        .and_then(Json::as_arr).map(|j| j.len()).unwrap_or(0);
    let has_texture = root.get("textures").and_then(Json::as_arr)
        .is_some_and(|t| !t.is_empty());
    // Weights via JOINTS_0/WEIGHTS_0 accessors.
    let mut weights = vec![[(0usize, 1.0f32), (0,0.0),(0,0.0),(0,0.0)]; mesh.positions.len()];
    let uri = root.get("buffers").and_then(Json::as_arr).and_then(|b| b.first())
        .and_then(|b| b.get("uri")).and_then(Json::as_str).unwrap_or("");
    if let Some(b64) = uri.split("base64,").nth(1) {
        if let Ok(buf) = base64_decode(b64) {
            let views = root.get("bufferViews").and_then(Json::as_arr).unwrap_or(&[]);
            let accs = root.get("accessors").and_then(Json::as_arr).unwrap_or(&[]);
            let prim_attrs = root.get("meshes").and_then(Json::as_arr)
                .and_then(|m| m.first()).and_then(|m| m.get("primitives"))
                .and_then(Json::as_arr).and_then(|p| p.first())
                .and_then(|p| p.get("attributes"));
            let off_of = |acc_idx: usize| -> Option<usize> {
                let acc = accs.get(acc_idx)?;
                let vi = acc.get("bufferView").and_then(Json::as_num)? as usize;
                Some(views.get(vi)?.get("byteOffset").and_then(Json::as_num).unwrap_or(0.0) as usize
                    + acc.get("byteOffset").and_then(Json::as_num).unwrap_or(0.0) as usize)
            };
            let comp_of = |acc_idx: usize| -> u32 {
                accs.get(acc_idx)
                    .and_then(|a| a.get("componentType"))
                    .and_then(Json::as_num).unwrap_or(5121.0) as u32
            };
            if let Some(attrs) = prim_attrs {
                if let (Some(ji), Some(wi)) = (
                    attrs.get("JOINTS_0").and_then(Json::as_num),
                    attrs.get("WEIGHTS_0").and_then(Json::as_num)) {
                    if let (Some(jo), Some(wo)) = (off_of(ji as usize), off_of(wi as usize)) {
                        let jcomp = comp_of(ji as usize);
                        let jsize = match jcomp { 5123 => 2, 5125 => 4, _ => 1 };
                        for i in 0..mesh.positions.len() {
                            for k in 0..4 {
                                let jo_k = jo + (i*4 + k) * jsize;
                                let j = match jsize {
                                    2 => buf.get(jo_k..jo_k+2).map(|b|
                                        u16::from_le_bytes(b.try_into().unwrap()) as usize).unwrap_or(0),
                                    4 => buf.get(jo_k..jo_k+4).map(|b|
                                        u32::from_le_bytes(b.try_into().unwrap()) as usize).unwrap_or(0),
                                    _ => buf.get(jo_k).copied().unwrap_or(0) as usize,
                                };
                                let o = wo + (i*4 + k)*4;
                                let w = buf.get(o..o+4).map(|b|
                                    f32::from_le_bytes(b.try_into().unwrap())).unwrap_or(0.0);
                                weights[i][k] = (j, w);
                            }
                        }
                    }
                }
            }
            // Animation times from first sampler input.
            let mut anim_times = Vec::new();
            if let Some(input) = root.get("animations").and_then(Json::as_arr)
                .and_then(|a| a.first()).and_then(|a| a.get("samplers"))
                .and_then(Json::as_arr).and_then(|s| s.first())
                .and_then(|s| s.get("input")).and_then(Json::as_num) {
                if let Some(acc) = accs.get(input as usize) {
                    let count = acc.get("count").and_then(Json::as_num).unwrap_or(0.0) as usize;
                    if let Some(off) = off_of(input as usize) {
                        for k in 0..count {
                            let o = off + k*4;
                            if let Some(b) = buf.get(o..o+4) {
                                anim_times.push(f32::from_le_bytes(b.try_into().unwrap()));
                            }
                        }
                    }
                }
            }
            let has_rotation_anim = root.get("animations").and_then(Json::as_arr)
                .is_some_and(|anims| anims.iter().any(|a|
                    a.get("channels").and_then(Json::as_arr).is_some_and(|chs|
                        chs.iter().any(|c| c.get("target")
                            .and_then(|t| t.get("path")).and_then(Json::as_str)
                            == Some("rotation")))));
            return Ok(GltfFull { mesh, joint_count, weights, has_texture,
                                 anim_times, has_rotation_anim });
        }
    }
    Ok(GltfFull { mesh, joint_count, weights, has_texture,
                  anim_times: Vec::new(), has_rotation_anim: false })
}

#[cfg(test)]
mod full_tests {
    use super::*;
    #[test]
    fn gltf_full_roundtrip_skin_anim_texture() {
        let mesh = Mesh::sphere(1.0, 16, 12);
        let joints = vec![Vec3::new(0.0,-1.0,0.0), Vec3::ZERO, Vec3::new(0.0,1.0,0.0)];
        let weights = crate::ik::skin_weights_distance(&mesh, &joints, 2.0);
        let times = vec![0.0f32, 0.5, 1.0];
        let per_joint = vec![
            vec![joints[0], joints[0], joints[0]],
            vec![joints[1], Vec3::new(0.2,0.0,0.0), joints[1]],
            vec![joints[2], Vec3::new(0.4,1.0,0.0), joints[2]],
        ];
        let png: &[u8] = b"\x89PNG\r\n\x1a\nfake";
        let json = export_gltf_full(&mesh, "Hero", Color::rgb(1.0,0.5,0.2),
            &joints, &weights, Some(png), Some((&times, &per_joint)));
        for key in ["\"skins\"", "\"JOINTS_0\"", "\"WEIGHTS_0\"",
                    "\"animations\"", "\"baseColorTexture\"",
                    "\"inverseBindMatrices\""] {
            assert!(json.contains(key), "missing {key}");
        }
        let back = import_gltf_full(&json).unwrap();
        assert_eq!(back.joint_count, 3);
        assert!(back.has_texture);
        assert_eq!(back.anim_times, times);
        assert_eq!(back.mesh.positions.len(), mesh.positions.len());
        for (a, b) in back.weights.iter().zip(&weights) {
            for k in 0..4 {
                assert_eq!(a[k].0, b[k].0);
                assert!((a[k].1 - b[k].1).abs() < 1e-6);
            }
        }
    }
}

/// Validate a glTF document (embedded-buffer subset): returns
/// human-readable errors, empty = valid. Checks accessor /
/// bufferView bounds against the decoded buffer, POSITION
/// min/max, skin joint nodes, weight normalisation and joint
/// range, animation sampler/channel references. A reviewer
/// gate before handing the file to Blender/Unity/Unreal.
pub fn validate_gltf(json: &str) -> Vec<String> {
    let mut errs: Vec<String> = Vec::new();
    let root = match parse_json(json) {
        Ok(r) => r,
        Err(e) => return vec![format!("invalid JSON: {e}")],
    };
    if root.get("asset").and_then(|a| a.get("version"))
        .and_then(Json::as_str) != Some("2.0") {
        errs.push("asset.version must be 2.0".into());
    }
    let buf = root.get("buffers").and_then(Json::as_arr)
        .and_then(|b| b.first())
        .and_then(|b| b.get("uri")).and_then(Json::as_str)
        .and_then(|u| u.split("base64,").nth(1))
        .and_then(|b| base64_decode(b).ok());
    let declared = root.get("buffers").and_then(Json::as_arr)
        .and_then(|b| b.first()).and_then(|b| b.get("byteLength"))
        .and_then(Json::as_num).unwrap_or(0.0) as usize;
    match &buf {
        None => errs.push("missing/invalid embedded buffer".into()),
        Some(b) if b.len() < declared =>
            errs.push(format!("buffer truncated: {} < {declared}", b.len())),
        _ => {}
    }
    let views = root.get("bufferViews").and_then(Json::as_arr).unwrap_or(&[]);
    let accs = root.get("accessors").and_then(Json::as_arr).unwrap_or(&[]);
    let comp_size = |c: u32| match c {
        5120 | 5121 => 1, 5122 | 5123 => 2, 5125 | 5126 => 4, _ => 0 };
    let type_comps = |t: &str| match t {
        "SCALAR" => 1, "VEC2" => 2, "VEC3" => 3, "VEC4" => 4,
        "MAT4" => 16, _ => 0 };
    for (i, acc) in accs.iter().enumerate() {
        let comp = acc.get("componentType").and_then(Json::as_num)
            .unwrap_or(0.0) as u32;
        let comps = type_comps(acc.get("type").and_then(Json::as_str).unwrap_or(""));
        let count = acc.get("count").and_then(Json::as_num).unwrap_or(0.0) as usize;
        if comp_size(comp) == 0 || comps == 0 {
            errs.push(format!("accessor {i}: bad componentType/type"));
            continue;
        }
        if let Some(vi) = acc.get("bufferView").and_then(Json::as_num) {
            match views.get(vi as usize) {
                None => errs.push(format!("accessor {i}: bufferView out of range")),
                Some(view) => {
                    let vlen = view.get("byteLength").and_then(Json::as_num)
                        .unwrap_or(0.0) as usize;
                    let need = acc.get("byteOffset").and_then(Json::as_num)
                        .unwrap_or(0.0) as usize
                        + count * comps * comp_size(comp);
                    if need > vlen {
                        errs.push(format!(
                            "accessor {i}: needs {need} bytes, view has {vlen}"));
                    }
                    let voff = view.get("byteOffset").and_then(Json::as_num)
                        .unwrap_or(0.0) as usize;
                    if voff + vlen > declared {
                        errs.push(format!("bufferView {vi}: past buffer end"));
                    }
                }
            }
        }
    }
    // POSITION must carry min/max (glTF requirement).
    if let Some(attrs) = root.get("meshes").and_then(Json::as_arr)
        .and_then(|m| m.first()).and_then(|m| m.get("primitives"))
        .and_then(Json::as_arr).and_then(|p| p.first())
        .and_then(|p| p.get("attributes")) {
        if let Some(pi) = attrs.get("POSITION").and_then(Json::as_num) {
            if let Some(acc) = accs.get(pi as usize) {
                if acc.get("min").is_none() || acc.get("max").is_none() {
                    errs.push("POSITION accessor missing min/max".into());
                }
            }
        }
    }
    let node_count = root.get("nodes").and_then(Json::as_arr)
        .map(|n| n.len()).unwrap_or(0);
    if let Some(skins) = root.get("skins").and_then(Json::as_arr) {
        for skin in skins {
            if let Some(js) = skin.get("joints").and_then(Json::as_arr) {
                for j in js {
                    if j.as_num().is_none_or(|n| n as usize >= node_count) {
                        errs.push("skin joint node out of range".into());
                    }
                }
            }
        }
    }
    if let Some(anims) = root.get("animations").and_then(Json::as_arr) {
        for anim in anims {
            let samplers = anim.get("samplers").and_then(Json::as_arr)
                .unwrap_or(&[]);
            for (i, s) in samplers.iter().enumerate() {
                let (inp, out) = (s.get("input").and_then(Json::as_num),
                                  s.get("output").and_then(Json::as_num));
                let count_of = |a: Option<f64>| a
                    .and_then(|x| accs.get(x as usize))
                    .and_then(|a| a.get("count")).and_then(Json::as_num);
                match (count_of(inp), count_of(out)) {
                    (Some(a), Some(b)) if a == b => {}
                    _ => errs.push(format!(
                        "animation sampler {i}: input/output count mismatch")),
                }
            }
            if let Some(chs) = anim.get("channels").and_then(Json::as_arr) {
                for c in chs {
                    let node = c.get("target").and_then(|t| t.get("node"))
                        .and_then(Json::as_num);
                    if node.is_none_or(|n| n as usize >= node_count) {
                        errs.push("animation channel node out of range".into());
                    }
                    let path = c.get("target").and_then(|t| t.get("path"))
                        .and_then(Json::as_str).unwrap_or("");
                    if !matches!(path, "translation" | "rotation" | "scale" | "weights") {
                        errs.push(format!("animation channel bad path {path}"));
                    }
                }
            }
        }
    }
    // Skin weights via full import.
    if root.get("skins").is_some() {
        match import_gltf_full(json) {
            Ok(full) => {
                let r = crate::ik::weight_report(&full.weights, full.joint_count);
                if r.unweighted > 0 {
                    errs.push(format!("{} unweighted vertices", r.unweighted));
                }
                if r.bad_sum > 0 {
                    errs.push(format!("{} vertices weights do not sum to 1", r.bad_sum));
                }
                if r.out_of_range_joint > 0 {
                    errs.push(format!("{} vertices reference missing joint",
                                      r.out_of_range_joint));
                }
            }
            Err(e) => errs.push(format!("skin import failed: {e}")),
        }
    }
    errs
}

#[cfg(test)]
mod polish_tests {
    use super::*;

    #[test]
    fn hierarchy_rotation_u16_and_validation() {
        let mesh = Mesh::sphere(1.0, 16, 12);
        // 300 joints: u8 JOINTS_0 would truncate joint 299.
        let joints: Vec<Vec3> = (0..300)
            .map(|i| Vec3::new(0.0, i as f32 * 0.01, 0.0)).collect();
        let mut weights: Vec<[(usize, f32); 4]> = mesh.positions.iter()
            .map(|_| [(299, 2.0), (0, 2.0), (0, 0.0), (0, 0.0)]).collect();
        // Unnormalised on purpose: export must normalise.
        let times = vec![0.0f32, 1.0];
        let trans: Vec<Vec<Vec3>> = joints.iter()
            .map(|j| vec![*j, *j + Vec3::new(0.1, 0.0, 0.0)]).collect();
        let rots: Vec<Vec<Quat>> = joints.iter()
            .map(|_| vec![Quat::IDENTITY,
                          Quat::from_axis_angle(Vec3::Y, 0.5)]).collect();
        let json = export_gltf_full_with_options(&mesh, "Hero \"Q\"\n",
            Color::rgb(1.0, 0.5, 0.2), &joints, &weights,
            &GltfExportOptions { texture_png: None,
                translation_anim: Some((&times, &trans)),
                rotation_anim: Some((&times, &rots)),
                metallic: 0.2, roughness: 0.3 });
        assert!(json.contains("\"children\":[2]"), "joint hierarchy");
        assert!(json.contains("\"path\":\"rotation\""));
        assert!(json.contains("\\\"Q\\\""), "name escaped");
        assert_eq!(validate_gltf(&json), Vec::<String>::new());
        let back = import_gltf_full(&json).unwrap();
        assert_eq!(back.joint_count, 300);
        assert!(back.has_rotation_anim);
        assert!(back.weights.iter().all(|w|
            w.iter().any(|e| e.0 == 299 && (e.1 - 0.5).abs() < 1e-5)),
            "u16 joint + normalised weights");
        // Validator catches garbage and truncation.
        assert!(!validate_gltf("{}").is_empty());
        let tampered = json.replacen("\"byteLength\":",
            "\"byteLength\":99999999,\"x\":", 1);
        assert!(!validate_gltf(&tampered).is_empty());
        weights.clear();
    }
}
