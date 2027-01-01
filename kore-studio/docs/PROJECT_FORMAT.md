# Project container, format versions 1 and 2

File: `<project>/project.kore` (and `<project>/autosave/autosave.kore`, same layout).

The scene is Killer text; only the triangles of imported models are binary. This is a small built-in
container, **not** the KORE columnar format. It sits behind the `ProjectStore` trait
(`crates/studio-project`); the real KORE engine replaces it there later.

Numbers in the binary part are little-endian.

| Part | Content |
|---|---|
| Text | UTF-8. First line `# kore-studio project`, some `#` comment lines, then the project as a Killer stage (`studio.title`, `picture`, `backdrop`, `world_light`, `material`, `mesh`, `group`, `object`, `light`, `stage_camera`, `render_camera`, `effect`; see `killer-vm/src/stage.rs`) with its `clip`, `shot` and `movie` blocks (`killer-vm/src/timeline.rs`). It may not `include` files |
| Magic | 8 bytes `00 4B 53 50 0D 0A 1A 0A` |
| Version | `u32` = 1, or 2 when a mesh is painted |
| Meshes | `u32` count; each: id `u64`, `u32` vertices, `u32` indices, positions 3 x `f32`, normals 3 x `f32`, uvs 2 x `f32`, indices `u32`; in version 2 then `u32` number of painted vertices (0 or all) and for each colour and cover 4 x `f32`, 0 to 1. Exactly the meshes with `shape = "stored"` in the text, ids ascending |
| Footer | `u64` length of the text in bytes, `KEND`, `u32` CRC-32 (IEEE) of every byte before it. Same in every version |

Rules: the same project always gives the same bytes (no dates, no host data); numbers in the text read back
to the same bits. A reader refuses a wrong checksum, script errors, extra bytes, missing or unused mesh data,
broken links, non-finite numbers and newer versions. Any layout change raises the version.

Effects of shots, captions and empty shots came with P4b, again without a change of the layout.

Writes go to `*.kore.tmp`, are flushed to disk and then renamed over the target.

The timeline came with work package P3. It did not change the layout, so the version is still 1; a program from
before P3 refuses a file with a timeline with a script error.
