//! The built-in `.kore` project container, version 1.
//! The layout is described in `docs/PROJECT_FORMAT.md`; keep both in step.

use crate::{Result, StoreError};
use std::collections::BTreeMap;
use std::sync::Arc;
use studio_core::glam::{Quat, Vec3};
use studio_core::{
    AssetId, Background, CameraData, Light, LightKind, Material, MeshAsset, MeshData, MeshSource, Node, NodeId,
    NodeKind, Primitive, Project, RenderSettings, Scene, Transform,
};

pub const FORMAT_VERSION: u32 = 1;

const FIRST_LINE: &str = "# kore-studio project\n";
const LAST_LINE: &str = "# end of header\n";
const MAGIC: [u8; 8] = *b"\0KSP\r\n\x1a\n";
const FOOTER: [u8; 4] = *b"KEND";
const TAGS: [[u8; 4]; 4] = [*b"PROJ", *b"MATL", *b"MESH", *b"NODE"];
const TABLE_ENTRY: usize = 4 + 8 + 8;

pub fn encode(p: &Project) -> Vec<u8> {
    let sections = [settings_section(p), material_section(p), mesh_section(p), node_section(p)];
    let mut w = Writer::default();
    w.0.extend(header(p).as_bytes());
    w.0.extend(MAGIC);
    w.u32(FORMAT_VERSION);
    w.u32(sections.len() as u32);
    let mut offset = w.0.len() + sections.len() * TABLE_ENTRY;
    for (tag, s) in TAGS.iter().zip(&sections) {
        w.0.extend(tag);
        w.u64(offset as u64);
        w.u64(s.0.len() as u64);
        offset += s.0.len();
    }
    for s in &sections {
        w.0.extend(&s.0);
    }
    w.0.extend(FOOTER);
    let crc = crc32(&w.0);
    w.u32(crc);
    w.0
}

pub fn decode(bytes: &[u8]) -> Result<Project> {
    if !bytes.starts_with(FIRST_LINE.as_bytes()) {
        return bad("the first line is not a studio project header");
    }
    let start = header_end(bytes).ok_or_else(|| StoreError::Format("the header has no end".into()))?;
    let mut r = Reader(&bytes[start..]);
    if r.take(8)? != MAGIC {
        return bad("the binary part does not start where the header ends");
    }
    let version = r.u32()?;
    // Check the version first: a newer layout may move the checksum.
    if version > FORMAT_VERSION {
        return Err(StoreError::TooNew(version));
    }
    if version == 0 {
        return bad("format version 0");
    }
    let body = bytes.len().checked_sub(8).ok_or_else(|| StoreError::Format("file too short".into()))?;
    if bytes[body..body + 4] != FOOTER {
        return bad("the end of the file is missing");
    }
    if crc32(&bytes[..body + 4]).to_le_bytes() != bytes[body + 4..] {
        return bad("the checksum does not match");
    }
    if r.u32()? as usize != TAGS.len() {
        return bad("wrong number of sections");
    }
    let mut parts = Vec::new();
    for tag in TAGS {
        if r.take(4)? != tag {
            return bad("unknown section");
        }
        let (offset, len) = (r.u64()?, r.u64()?);
        let part = usize::try_from(offset)
            .ok()
            .zip(usize::try_from(len).ok())
            .and_then(|(o, l)| bytes[..body].get(o..o.checked_add(l)?))
            .ok_or_else(|| StoreError::Format("a section lies outside the file".into()))?;
        parts.push(Reader(part));
    }
    let (name, settings) = read_settings(&mut parts[0])?;
    let materials = read_materials(&mut parts[1])?;
    let meshes = read_meshes(&mut parts[2])?;
    let scene = read_nodes(&mut parts[3])?;
    if parts.iter().any(|p| !p.0.is_empty()) {
        return bad("a section holds extra bytes");
    }
    Project::from_parts(name, scene, meshes, materials, settings).map_err(|e| StoreError::Format(e.to_string()))
}

fn bad<T>(m: &str) -> Result<T> {
    Err(StoreError::Format(m.into()))
}

/// Text for people. The reader only uses it to find the binary part.
fn header(p: &Project) -> String {
    let s = p.settings();
    let triangles: usize = p.meshes().values().map(|m| m.data.triangle_count()).sum();
    // Escaped, so a name cannot add header lines.
    let name = format!("{:?}", p.name());
    format!(
        "{FIRST_LINE}\
         # version: {FORMAT_VERSION}\n\
         # name: {name}\n\
         # picture: {}x{} at {} fps, {} frames\n\
         # nodes: {}\n\
         # meshes: {} ({triangles} triangles)\n\
         # materials: {}\n\
         # layout: binary sections after this header, see docs/PROJECT_FORMAT.md\n\
         {LAST_LINE}",
        s.width,
        s.height,
        s.fps,
        s.frames,
        p.scene().len(),
        p.meshes().len(),
        p.materials().len(),
    )
}

/// Offset just after the last header line.
fn header_end(bytes: &[u8]) -> Option<usize> {
    let mut at = 0;
    while bytes.get(at) == Some(&b'#') {
        let next = at + bytes[at..].iter().position(|b| *b == b'\n')? + 1;
        if &bytes[at..next] == LAST_LINE.as_bytes() {
            return Some(next);
        }
        at = next;
    }
    None
}

// ------------------------------------------------------------ sections

fn settings_section(p: &Project) -> Writer {
    let mut w = Writer::default();
    let s = p.settings();
    w.str(p.name());
    [s.width, s.height, s.fps, s.frames].iter().for_each(|v| w.u32(*v));
    let (kind, a, b) = match s.background {
        Background::Vertical { top, bottom } => (0, top, bottom),
        Background::Radial { center, edge } => (1, center, edge),
    };
    w.u8(kind);
    w.f32s(&a);
    w.f32s(&b);
    w.f32s(&[s.ambient]);
    w.f32s(&s.env_top);
    w.f32s(&s.env_horizon);
    w.f32s(&s.env_bottom);
    w.f32s(&[s.env_intensity]);
    w.id(s.active_camera);
    w
}

fn read_settings(r: &mut Reader) -> Result<(String, RenderSettings)> {
    let name = r.str()?;
    let [width, height, fps, frames] = [r.u32()?, r.u32()?, r.u32()?, r.u32()?];
    let (kind, a, b) = (r.u8()?, r.f32s()?, r.f32s()?);
    let background = match kind {
        0 => Background::Vertical { top: a, bottom: b },
        1 => Background::Radial { center: a, edge: b },
        _ => return bad("unknown background kind"),
    };
    let [ambient] = r.f32s()?;
    let (env_top, env_horizon, env_bottom) = (r.f32s()?, r.f32s()?, r.f32s()?);
    let [env_intensity] = r.f32s()?;
    let active_camera = r.id()?;
    let s = RenderSettings {
        width,
        height,
        fps,
        frames,
        background,
        ambient,
        env_top,
        env_horizon,
        env_bottom,
        env_intensity,
        active_camera,
    };
    Ok((name, s))
}

fn material_section(p: &Project) -> Writer {
    let mut w = Writer::default();
    w.u32(p.materials().len() as u32);
    for (id, m) in p.materials() {
        w.u64(id.0);
        w.str(&m.name);
        w.f32s(&m.color);
        w.f32s(&m.emissive);
        w.f32s(&m.scalars());
    }
    w
}

fn read_materials(r: &mut Reader) -> Result<BTreeMap<AssetId, Material>> {
    let mut out = BTreeMap::new();
    for _ in 0..r.u32()? {
        let id = AssetId(r.u64()?);
        let m = Material::from_parts(r.str()?, r.f32s()?, r.f32s()?, r.f32s()?);
        if out.insert(id, m).is_some() {
            return bad("a material id appears twice");
        }
    }
    Ok(out)
}

fn mesh_section(p: &Project) -> Writer {
    let mut w = Writer::default();
    w.u32(p.meshes().len() as u32);
    for (id, m) in p.meshes() {
        w.u64(id.0);
        w.str(&m.name);
        match m.source {
            MeshSource::Primitive(Primitive::Cube { size }) => {
                w.u8(1);
                w.f32s(&[size]);
            }
            MeshSource::Primitive(Primitive::Sphere { radius, segments, rings }) => {
                w.u8(2);
                w.f32s(&[radius]);
                w.u32(segments);
                w.u32(rings);
            }
            MeshSource::Primitive(Primitive::Plane { size, subdivisions }) => {
                w.u8(3);
                w.f32s(&[size]);
                w.u32(subdivisions);
            }
            MeshSource::Imported => {
                w.u8(0);
                w.u32(m.data.positions.len() as u32);
                w.u32(m.data.indices.len() as u32);
                w.0.reserve(m.data.positions.len() * 32 + m.data.indices.len() * 4);
                m.data.positions.iter().for_each(|v| w.f32s(v));
                m.data.normals.iter().for_each(|v| w.f32s(v));
                m.data.uvs.iter().for_each(|v| w.f32s(v));
                m.data.indices.iter().for_each(|v| w.u32(*v));
            }
        }
    }
    w
}

fn read_meshes(r: &mut Reader) -> Result<BTreeMap<AssetId, Arc<MeshAsset>>> {
    let mut out = BTreeMap::new();
    for _ in 0..r.u32()? {
        let id = AssetId(r.u64()?);
        let name = r.str()?;
        let format = |e: studio_core::CoreError| StoreError::Format(e.to_string());
        let mesh = match r.u8()? {
            0 => {
                let (vertices, indices) = (r.u32()? as usize, r.u32()? as usize);
                let data = MeshData {
                    positions: r.vectors(vertices)?,
                    normals: r.vectors(vertices)?,
                    uvs: r.vectors(vertices)?,
                    indices: r.words(indices)?.map(u32::from_le_bytes).collect(),
                };
                MeshAsset::imported(name, data).map_err(format)?
            }
            kind @ 1..=3 => {
                let [size] = r.f32s()?;
                let p = match kind {
                    1 => Primitive::Cube { size },
                    2 => Primitive::Sphere { radius: size, segments: r.u32()?, rings: r.u32()? },
                    _ => Primitive::Plane { size, subdivisions: r.u32()? },
                };
                p.validate().map_err(format)?;
                MeshAsset { name, ..MeshAsset::primitive(p) }
            }
            _ => return bad("unknown mesh kind"),
        };
        if out.insert(id, Arc::new(mesh)).is_some() {
            return bad("a mesh id appears twice");
        }
    }
    Ok(out)
}

fn node_section(p: &Project) -> Writer {
    let mut w = Writer::default();
    let ids = |w: &mut Writer, ids: &[NodeId]| {
        w.u32(ids.len() as u32);
        ids.iter().for_each(|i| w.u64(i.0));
    };
    ids(&mut w, p.scene().roots());
    w.u32(p.scene().len() as u32);
    for (id, n) in p.scene().iter() {
        w.u64(id.0);
        w.str(&n.name);
        w.id(n.parent);
        ids(&mut w, &n.children);
        w.f32s(&n.transform.translation.to_array());
        w.f32s(&n.transform.rotation.to_array());
        w.f32s(&n.transform.scale.to_array());
        w.u8(n.visible as u8);
        match n.kind {
            NodeKind::Group => w.u8(0),
            NodeKind::Mesh { mesh, material } => {
                w.u8(1);
                w.u64(mesh.0);
                w.u64(material.0);
            }
            NodeKind::Light(l) => {
                w.u8(2);
                w.u8((l.kind == LightKind::Point) as u8);
                w.f32s(&l.color);
                w.f32s(&[l.intensity, l.radius]);
                w.u8(l.specular as u8);
                w.u8(l.casts_shadow as u8);
            }
            NodeKind::Camera(c) => {
                w.u8(3);
                w.f32s(&[c.fov_y_degrees, c.near]);
            }
        }
    }
    w
}

fn read_nodes(r: &mut Reader) -> Result<Scene> {
    let ids = |r: &mut Reader| -> Result<Vec<NodeId>> {
        let n = r.u32()? as usize;
        let raw = r.take(n.checked_mul(8).ok_or_else(|| StoreError::Format("list too long".into()))?)?;
        Ok(raw.chunks_exact(8).map(|c| NodeId(u64::from_le_bytes(c.try_into().expect("8 bytes")))).collect())
    };
    let roots = ids(r)?;
    let mut nodes = BTreeMap::new();
    for _ in 0..r.u32()? {
        let id = NodeId(r.u64()?);
        let name = r.str()?;
        let parent = r.id()?;
        let children = ids(r)?;
        let transform = Transform {
            translation: Vec3::from_array(r.f32s()?),
            rotation: Quat::from_array(r.f32s()?),
            scale: Vec3::from_array(r.f32s()?),
        };
        let visible = r.bool()?;
        let kind = match r.u8()? {
            0 => NodeKind::Group,
            1 => NodeKind::Mesh { mesh: AssetId(r.u64()?), material: AssetId(r.u64()?) },
            2 => {
                let kind = if r.bool()? { LightKind::Point } else { LightKind::Directional };
                let color = r.f32s()?;
                let [intensity, radius] = r.f32s()?;
                NodeKind::Light(Light { kind, color, intensity, radius, specular: r.bool()?, casts_shadow: r.bool()? })
            }
            3 => {
                let [fov_y_degrees, near] = r.f32s()?;
                NodeKind::Camera(CameraData { fov_y_degrees, near })
            }
            _ => return bad("unknown node kind"),
        };
        if nodes.insert(id, Node { name, parent, children, transform, visible, kind }).is_some() {
            return bad("a node id appears twice");
        }
    }
    Scene::from_parts(nodes, roots).map_err(|e| StoreError::Format(e.to_string()))
}

// ------------------------------------------------------------ bytes

/// Little-endian writer.
#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.0.extend(v.to_le_bytes());
    }
    fn f32s(&mut self, v: &[f32]) {
        v.iter().for_each(|x| self.0.extend(x.to_le_bytes()));
    }
    fn str(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.0.extend(s.as_bytes());
    }
    fn id(&mut self, id: Option<NodeId>) {
        self.u8(id.is_some() as u8);
        self.u64(id.map_or(0, |i| i.0));
    }
}

/// Bounds-checked little-endian reader. Lengths are checked before allocating.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if n > self.0.len() {
            return bad("a section ends too early");
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        Ok(self.take(N)?.try_into().expect("take gives N bytes"))
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.array::<1>()?[0])
    }
    fn bool(&mut self) -> Result<bool> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => bad("a flag is neither 0 nor 1"),
        }
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.array()?))
    }
    fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.array()?))
    }
    fn words(&mut self, n: usize) -> Result<impl Iterator<Item = [u8; 4]> + 'a> {
        let raw = self.take(n.checked_mul(4).ok_or_else(|| StoreError::Format("list too long".into()))?)?;
        Ok(raw.chunks_exact(4).map(|c| c.try_into().expect("4 bytes")))
    }
    fn f32s<const N: usize>(&mut self) -> Result<[f32; N]> {
        let mut out = [0.0; N];
        for (o, w) in out.iter_mut().zip(self.words(N)?) {
            *o = f32::from_le_bytes(w);
        }
        Ok(out)
    }
    fn vectors<const N: usize>(&mut self, n: usize) -> Result<Vec<[f32; N]>> {
        let bytes = n.checked_mul(N * 4).ok_or_else(|| StoreError::Format("list too long".into()))?;
        let mut raw = Reader(self.take(bytes)?);
        (0..n).map(|_| raw.f32s()).collect()
    }
    fn str(&mut self) -> Result<String> {
        let n = self.u32()? as usize;
        match std::str::from_utf8(self.take(n)?) {
            Ok(s) => Ok(s.into()),
            Err(_) => bad("a name is not UTF-8"),
        }
    }
    fn id(&mut self) -> Result<Option<NodeId>> {
        let some = self.bool()?;
        let id = self.u64()?;
        Ok(some.then_some(NodeId(id)))
    }
}

/// CRC-32 (IEEE), the same as in PNG and ZIP.
fn crc32(bytes: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut t = [0u32; 256];
        let mut i = 0;
        while i < 256 {
            let mut c = i as u32;
            let mut k = 0;
            while k < 8 {
                c = if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
                k += 1;
            }
            t[i] = c;
            i += 1;
        }
        t
    };
    !bytes.iter().fold(!0u32, |c, b| TABLE[((c ^ *b as u32) & 0xff) as usize] ^ (c >> 8))
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::testkit::{random_command, random_project, Rng};
    use studio_core::{Command, History};

    fn assert_round_trip(p: &Project) {
        let first = encode(p);
        let loaded = decode(&first).unwrap();
        assert_eq!(&loaded, p);
        assert!(encode(&loaded) == first, "save -> load -> save changed the bytes");
    }

    #[test]
    fn crc_matches_the_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn a2_round_trip_is_byte_identical() {
        assert_round_trip(&Project::new(""));
        assert_round_trip(&Project::starter("demo"));
        for seed in 0..200 {
            assert_round_trip(&random_project(seed));
        }
    }

    #[test]
    fn a3_every_byte_change_and_truncation_is_an_error() {
        let good = encode(&random_project(3));
        for i in 0..good.len() {
            assert!(decode(&good[..i]).is_err(), "cut at {i}");
            for flip in [0x01, 0x80, 0xff] {
                let mut b = good.clone();
                b[i] ^= flip;
                assert!(decode(&b).is_err(), "byte {i} ^ {flip:#x}");
            }
        }
        let mut longer = good.clone();
        longer.push(0);
        assert!(decode(&longer).is_err());
    }

    #[test]
    fn damage_with_a_valid_checksum_never_panics() {
        // The checksum is repaired, so the parser itself meets the bad data.
        let good = encode(&random_project(8));
        let mut rng = Rng::new(1);
        for _ in 0..20_000 {
            let mut b = good.clone();
            for _ in 0..1 + rng.below(4) {
                let i = rng.below(b.len());
                b[i] = rng.next_u64() as u8;
            }
            let n = b.len();
            let crc = crc32(&b[..n - 4]).to_le_bytes();
            b[n - 4..].copy_from_slice(&crc);
            let _ = decode(&b);
        }
    }

    #[test]
    fn a4_undo_all_and_redo_all_restore_the_bytes() {
        for seed in 0..300 {
            let mut rng = Rng::new(seed);
            let (mut p, mut h) = (Project::starter("undo"), History::default());
            let start = encode(&p);
            for _ in 0..60 {
                let c: Command = random_command(&p, &mut rng);
                let _ = h.run(&mut p, "edit", c);
            }
            let end = encode(&p);
            while h.undo(&mut p).is_some() {}
            assert!(encode(&p) == start, "undo, seed {seed}");
            while h.redo(&mut p).is_some() {}
            assert!(encode(&p) == end, "redo, seed {seed}");
        }
    }

    #[test]
    fn header_is_readable_and_a_name_cannot_break_it() {
        let p = Project::new("a\n# end of header\n\"b\"");
        let bytes = encode(&p);
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.starts_with("# kore-studio project\n# version: 1\n# name: \"a\\n# end of header"));
        assert_round_trip(&p);
    }

    #[test]
    fn newer_versions_are_named_as_such() {
        let mut b = encode(&Project::new("x"));
        let at = header_end(&b).unwrap() + 8;
        b[at] = 9;
        assert!(matches!(decode(&b), Err(StoreError::TooNew(9))));
    }
}
