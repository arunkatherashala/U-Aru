//! The built-in `.kore` project container, versions 1 and 2: the project as Killer
//! text, then the triangles of imported meshes, then a checksum.
//! The layout is described in `docs/PROJECT_FORMAT.md`; keep both in step.

use crate::{Result, StoreError};
use std::collections::BTreeMap;
use studio_core::{MeshData, MeshSource, Project};

pub const FORMAT_VERSION: u32 = 2;

const FIRST_LINE: &str = "# kore-studio project\n";
const MAGIC: [u8; 8] = *b"\0KSP\r\n\x1a\n";
const END: [u8; 4] = *b"KEND";
/// Text length, `END`, checksum. The same in every version.
const FOOTER: usize = 8 + 4 + 4;

/// Projects without painted meshes stay readable for programs that know only 1.
fn version(p: &Project) -> u32 {
    if p.meshes().values().any(|m| m.source == MeshSource::Imported && !m.data.paint.is_empty()) {
        2
    } else {
        1
    }
}

pub fn encode(p: &Project) -> Vec<u8> {
    let version = version(p);
    let mut w = Writer(header(p).into_bytes());
    w.0.extend(studio_killer::to_killer(p).as_bytes());
    let text = w.0.len() as u64;
    w.0.extend(MAGIC);
    w.u32(version);
    let stored = || p.meshes().iter().filter(|(_, m)| m.source == MeshSource::Imported);
    w.u32(stored().count() as u32);
    for (id, m) in stored() {
        let d = &m.data;
        w.u64(id.0);
        w.u32(d.positions.len() as u32);
        w.u32(d.indices.len() as u32);
        w.0.reserve(d.positions.len() * 32 + d.indices.len() * 4);
        d.positions.iter().for_each(|v| w.f32s(v));
        d.normals.iter().for_each(|v| w.f32s(v));
        d.uvs.iter().for_each(|v| w.f32s(v));
        d.indices.iter().for_each(|v| w.u32(*v));
        if version >= 2 {
            w.u32(d.paint.len() as u32);
            d.paint.iter().for_each(|v| w.f32s(v));
        }
    }
    w.u64(text);
    w.0.extend(END);
    let crc = crc32(&w.0);
    w.u32(crc);
    w.0
}

pub fn decode(bytes: &[u8]) -> Result<Project> {
    if !bytes.starts_with(FIRST_LINE.as_bytes()) {
        return bad("the first line is not a studio project header");
    }
    let body = bytes.len().checked_sub(FOOTER).ok_or_else(|| StoreError::Format("file too short".into()))?;
    let mut footer = Reader(&bytes[body..]);
    let text = footer.u64()?;
    if footer.take(4)? != END {
        return bad("the end of the file is missing");
    }
    if footer.u32()? != crc32(&bytes[..bytes.len() - 4]) {
        return bad("the checksum does not match");
    }
    let text = usize::try_from(text).ok().filter(|t| *t <= body);
    let (text, binary) = bytes[..body].split_at(text.ok_or_else(|| StoreError::Format("bad text length".into()))?);
    let mut r = Reader(binary);
    if r.take(8)? != MAGIC {
        return bad("the binary part does not start where the text ends");
    }
    let version = r.u32()?;
    match version {
        1..=FORMAT_VERSION => {}
        0 => return bad("format version 0"),
        newer => return Err(StoreError::TooNew(newer)),
    }
    let mut stored = BTreeMap::new();
    for _ in 0..r.u32()? {
        let id = r.u64()?;
        let (vertices, indices) = (r.u32()? as usize, r.u32()? as usize);
        let mut data = MeshData {
            positions: r.vectors(vertices)?,
            normals: r.vectors(vertices)?,
            uvs: r.vectors(vertices)?,
            indices: r.words(indices)?.map(u32::from_le_bytes).collect(),
            paint: Vec::new(),
        };
        if version >= 2 {
            let painted = r.u32()? as usize;
            data.paint = r.vectors(painted)?;
        }
        if stored.insert(id, data).is_some() {
            return bad("a mesh id appears twice");
        }
    }
    if !r.0.is_empty() {
        return bad("the binary part holds extra bytes");
    }
    let text = std::str::from_utf8(text).map_err(|_| StoreError::Format("the text is not UTF-8".into()))?;
    let stage = killer_vm::run_killer_stage(text).map_err(|e| StoreError::Format(e.0))?;
    studio_killer::build(&stage, stored).map_err(|e| StoreError::Format(e.to_string()))
}

fn bad<T>(m: &str) -> Result<T> {
    Err(StoreError::Format(m.into()))
}

/// `#` starts a comment in Killer, so the header belongs to the script.
fn header(p: &Project) -> String {
    let triangles: usize = p.meshes().values().map(|m| m.data.triangle_count()).sum();
    format!(
        "{FIRST_LINE}\
         # version: {}\n\
         # contents: {} nodes, {} meshes ({triangles} triangles), {} materials\n\
         # The text below is a Killer script. Mesh data and a checksum follow it, so edit\n\
         # it in the studio, or export it, change the .killer file and import that.\n\n",
        version(p),
        p.scene().len(),
        p.meshes().len(),
        p.materials().len(),
    )
}

// ------------------------------------------------------------ bytes

/// Little-endian writer.
struct Writer(Vec<u8>);

impl Writer {
    fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.0.extend(v.to_le_bytes());
    }
    fn f32s(&mut self, v: &[f32]) {
        v.iter().for_each(|x| self.0.extend(x.to_le_bytes()));
    }
}

/// Bounds-checked little-endian reader. Lengths are checked before allocating.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if n > self.0.len() {
            return bad("the binary part ends too early");
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        Ok(self.take(N)?.try_into().expect("take gives N bytes"))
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
    fn vectors<const N: usize>(&mut self, n: usize) -> Result<Vec<[f32; N]>> {
        let count = n.checked_mul(N).ok_or_else(|| StoreError::Format("list too long".into()))?;
        let mut words = self.words(count)?;
        Ok((0..n).map(|_| std::array::from_fn(|_| words.next().map_or(0.0, f32::from_le_bytes))).collect())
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
    use studio_core::testkit::{random_command, random_project, sample_project, Rng};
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
        assert_round_trip(&sample_project("demo"));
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
            let (mut p, mut h) = (sample_project("undo"), History::default());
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
    fn the_file_starts_as_a_killer_script() {
        let p = Project::new("a\n# end\n\"b\"");
        let bytes = encode(&p);
        let end = bytes.windows(MAGIC.len()).position(|w| w == MAGIC).unwrap();
        let text = std::str::from_utf8(&bytes[..end]).unwrap();
        assert!(text.starts_with("# kore-studio project\n# version: 1\n"));
        assert!(text.contains("studio.title(\"a\\n# end\\n\\\"b\\\"\")\n"), "{text}");
        assert_eq!(killer_vm::run_killer_stage(text).unwrap().title.as_deref(), Some(p.name()));
        assert_round_trip(&p);
    }

    #[test]
    fn only_painted_meshes_need_version_2() {
        let (mut plain, mut painted) = (0, 0);
        for seed in 0..100 {
            let p = random_project(seed);
            let paint = p.meshes().values().any(|m| m.source == MeshSource::Imported && !m.data.paint.is_empty());
            let b = encode(&p);
            let at = b.windows(MAGIC.len()).position(|w| w == MAGIC).unwrap() + MAGIC.len();
            assert_eq!(b[at], if paint { 2 } else { 1 }, "seed {seed}");
            *(if paint { &mut painted } else { &mut plain }) += 1;
        }
        assert!(plain > 10 && painted > 10, "{plain} {painted}");
    }

    #[test]
    fn newer_versions_are_named_as_such() {
        let mut b = encode(&Project::new("x"));
        let at = b.windows(MAGIC.len()).position(|w| w == MAGIC).unwrap() + MAGIC.len();
        b[at] = 9;
        let n = b.len();
        let crc = crc32(&b[..n - 4]).to_le_bytes();
        b[n - 4..].copy_from_slice(&crc);
        assert!(matches!(decode(&b), Err(StoreError::TooNew(9))));
    }
}
