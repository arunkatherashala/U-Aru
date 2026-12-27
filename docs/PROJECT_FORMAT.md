# Project container, format version 1

File: `<project>/project.kore` (and `<project>/autosave/autosave.kore`, same layout).

This is a small built-in container, **not** the KORE columnar format. It sits behind the
`ProjectStore` trait (`crates/studio-project`); the real KORE engine replaces it there later.

All numbers are little-endian. `str` = `u32` byte length + UTF-8. `id?` = flag `u8` (0/1) + `u64`.
`colour` = 3 x `f32`, sRGB.

| Part | Content |
|---|---|
| Header | text lines that start with `# `, from `# kore-studio project` to `# end of header`; for people only |
| Magic | 8 bytes `00 4B 53 50 0D 0A 1A 0A` |
| Version | `u32` = 1 |
| Table | `u32` count = 4, then per section: tag (4 bytes), `u64` offset from file start, `u64` length |
| Sections | `PROJ`, `MATL`, `MESH`, `NODE`, in this order |
| Footer | `KEND`, then `u32` CRC-32 (IEEE) of every byte before it |

**PROJ**: name `str`; width, height, fps, frames `u32`; background kind `u8` (0 vertical, 1 radial) + 2 colours;
ambient `f32`; environment top, horizon, bottom colours; environment intensity `f32`; active camera `id?`.

**MATL**: `u32` count; each: id `u64`, name `str`, colour, emissive colour, then 11 x `f32`: roughness, metallic,
specular, clearcoat, subsurface, ao, normal strength, height, variation, noise scale, seed.

**MESH**: `u32` count; each: id `u64`, name `str`, kind `u8`:
0 imported (`u32` vertices, `u32` indices, positions 3 x `f32`, normals 3 x `f32`, uvs 2 x `f32`, indices `u32`);
1 cube (size `f32`); 2 sphere (radius `f32`, segments `u32`, rings `u32`); 3 plane (size `f32`, subdivisions `u32`).

**NODE**: root ids (`u32` count + `u64` each); `u32` node count; each: id `u64`, name `str`, parent `id?`,
child ids (`u32` count + `u64` each), translation 3 x `f32`, rotation quaternion xyzw 4 x `f32`, scale 3 x `f32`,
visible `u8`, kind `u8`: 0 group; 1 mesh (mesh id `u64`, material id `u64`);
2 light (`u8` 0 directional / 1 point, colour, intensity `f32`, radius `f32`, specular `u8`, casts shadow `u8`);
3 camera (vertical field of view in degrees `f32`, near plane `f32`).

Rules: ids ascend inside a section; the same project always gives the same bytes (no dates, no host data).
A reader refuses a wrong checksum, unknown tags or kinds, extra bytes, broken links, non-finite numbers and newer
versions. Any layout change raises the version.

Writes go to `*.kore.tmp`, are flushed to disk and then renamed over the target.
