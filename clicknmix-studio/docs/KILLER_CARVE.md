# Killer carve / subtract (roadmap step 4)

`hero.carve` removes a volume from one part's surface — carved
D-smile mouths, eye sockets, vent slots and panel insets with
real depth, instead of dark fake parts stuck on the surface.

## Syntax

```killer
hero.carve(target, shape, x, y, z, rx, ry, rz [, interior_color [, softness]])
```

- `target` — part name. Only that part is carved; child parts
  (teeth, tongue, eyeballs) inside the cavity stay solid and
  win the depth test against the cavity wall.
- `shape` — `"ellipsoid"` (sockets), `"box"` (vent slots,
  rectangular insets) or `"d_smile"` (flat-top D mouth:
  straight top under the teeth, round bottom; fruit pass 2).
- `x, y, z` — carve center in the **target part's local
  space**: the same coordinate space its child parts use. The
  cavity follows the part through animation keys, part_scale
  and part_rot. Note the local space is scaled by the part's
  own `part_scale`, so radii are divided by that scale too.
- `rx, ry, rz` — half-extents (ellipsoid radii / box half
  size) in local units. Must be > 0.
- `interior_color` — cavity wall color, palette name or hex
  (`"mouth_dark"`, `"#6E1420"`). Default: part color darkened.
- `softness` — soft rim width as a fraction of the smallest
  radius, `0..=1` (default `0.3`). Higher = rounder lip.
  Invalid values are script errors, never silent fallbacks.

Example (watermelon fighter, `killer/characters/watermelon_fighter.killer`):

```killer
melon.carve("Body", "ellipsoid", 0, -0.30, 0.74, 0.50, 0.28, 0.34, "#6E1420", 0.4)
melon.carve("Body", "ellipsoid", -0.33, 0.34, 0.76, 0.28, 0.36, 0.26, "#1C4A22", 0.35)
```

Demo: `examples/carve_demo.killer` (carved mouth + sockets,
box vent slots, round socket with glowing core).

## How it renders

The CPU poster/movie rasterizer evaluates each carve
analytically per pixel. A fragment inside the carve volume is
replaced by the cavity's far wall — the camera ray intersected
with the carve shape — shaded with the inward normal, the
interior color (matte, no pattern/weathering), and a depth-AO
gradient (deeper = darker). The wall writes its true farther
depth, so parts inside the cavity occlude it correctly. Near
the rim, within the softness band, the surface normal bends
into the cavity and darkens, so lips read rounded instead of
a hard boolean edge. Multiple carves on one part: deepest wins.

## Honest limits

- This is analytic CSG interior for a convex carve shape
  intersecting the part's front surface. It does **not**
  change the part's silhouette: a carve poking outside the
  outline does not notch the outline.
- The far wall is the carve shape itself, so keep carves
  shallower than the part is thick — a carve through a thin
  part shows its far wall behind the part instead of a hole.
- Opaque parts only. Transmissive finishes (`glass`,
  `crystal`, `iridescent`) are not carved; the crystal
  creature keeps its torus smile part.
- Carved parts still cast their uncarved shadow (mouth-scale
  cavities do not read in the shadow map).
- The separate SDF renderer (`--sdf-pbr`, Rust `sdf.rs` heroes)
  already had true SDF subtract; `hero.carve` brings the same
  capability to `.killer` part characters, which are the
  source of truth under the Killer-only rule.
