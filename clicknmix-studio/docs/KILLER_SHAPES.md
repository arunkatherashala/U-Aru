# Killer fruit shapes, cluster, eyes, vinyl (fruit pass 2)

Rich vinyl-toy character building blocks, authored in Killer.
Rust is only the generic mechanism; characters stay `.killer`.

## Curved / teardrop bodies

```killer
banana.part("BananaNinja", "Body", "curved", 2.85, "#FFB300", -0.10, 1.92, 0)
banana.part_scale("Body", 1.02, 1.0, 0.92)
strawberry.part("StrawberryHero", "Body", "teardrop", 2.45, "#E80F1E", 0, 1.95, 0)
```

- `"curved"` — tapered tube whose spine bends toward +X at the
  tip, with five soft longitudinal ridges (banana). `size` is
  body height; `part_scale` x/z sets width/depth.
- `"teardrop"` — round wide top tapering to a soft bottom
  point (strawberry). `size` is body height.

## Natural cluster

```killer
grapes.cluster("Body", "Cluster", "#7B1FE0", 40, 0.36, 0, 0.02, -0.05, 0.86, 1.0, 7)
grapes.part_finish("Cluster", "grape_skin")
grapes.part_finish("Cluster", "vinyl", 0.85)
```

`hero.cluster(parent, name, color, count, radius, cx, cy, cz,
rx, ry [, seed])` scatters `count` (1..=160) varying spheres
deterministically (seeded, golden-angle) in a bunch volume
wider at the top — no square grid — merged into one part, so
`carve` / `part_finish` apply to the whole bunch.

## Big inset eyes + brows

```killer
melon.eyes("Body", 0.34, 0.34, 0.84, 0.255, "#7A3B12", 0.46)
```

`hero.eyes(parent, spacing, y, z, size, iris_color
[, brow_angle])` creates Left/Right EyeRim/Eye/Iris/Pupil/
EyeShine/EyeShine2/Brow with the standard names blink and
facial keys use: dark inset rim, glossy white, big iris,
thick angled brows (inner end pressed low).

## Vinyl finish

```killer
hero.part_finish("Body", "melon_rind")  // pattern first
hero.part_finish("Body", "vinyl", 0.75) // gloss over it
```

`part_finish(name, "vinyl" [, gloss])`, gloss 0..=1 (default
0.85): clearcoat gloss, clean saturated surface, soft
subsurface, pattern detail tamed so stripes/seeds stay but
do not wash the color out. Out-of-range gloss is a script
error.

## D-smile carve

```killer
hero.carve("Body", "d_smile", 0, -0.34, 0.70, 0.46, 0.36, 0.38, "#5E0F1B", 0.22)
```

Flat-top D mouth: straight top edge under the teeth, round
bottom/sides (ellipsoid clipped by a plane). See
`KILLER_CARVE.md`. Teeth/tongue children inside stay solid.

## Form system: limbs, fists, hands, shoes

One reusable system for every character — smooth sculpted
limbs instead of segmented sphere arms/legs, authored in
Killer, mechanism in Rust. Applied to all four fruit heroes
and TitanX.

```killer
// Flexed bicep arm: one muscle tube + fist helper.
melon.limb("LeftArm", "LeftArmMesh", "#79D93B", 0, 0, 0,
           1.55, 0.46, 1.0, -0.85, 0.92)
melon.fist("LeftArm", "LeftFist", "#79D93B",
           -0.66, 0.08, 0.14, 0.40, 1)
// Leg + sneaker with real lace geometry.
melon.limb("LeftLeg", "LeftLegMesh", "#5FBF2A", 0, 0, 0,
           0.98, 0.44, 0.9, -0.55, 0.08)
melon.shoe("LeftLeg", "LeftShoe", "#E8112D", "#FFFFFF",
           -0.22, -1.02, 0.14, 0.58)
grapes.hand("LeftArm", "LeftHand", "#FFFFFF",
            -0.48, -0.02, 0.36, 0.32, "thumbs_up", 1)
banana.hand("LeftArm", "LeftHand", "#FFB300",
            -0.46, -0.10, 0.62, 0.30, "open", 1)
```

- `hero.limb(parent, name, color, x, y, z, length, radius
  [, bulge [, bend [, flex]]])` — single tube along a bezier
  spine from the shoulder/hip at `(x,y,z)` down `-Y`, with a
  muscle radius profile (upper bulge, joint dip, forearm/calf
  bulge, wrist/ankle taper, rounded caps). `bulge` 0..1
  scales the peaks, `bend` -1..1 bows the elbow/knee sideways
  (sign = side), `flex` 0..1 curls the end back up toward
  shoulder height (flexed bicep at ~0.9, straight leg at 0).
  UV u wraps the limb so stripe patterns follow it.
- `hero.fist(parent, name, color, x, y, z, size
  [, thumb_side])` — palm mass + four curled finger capsules
  with knuckle bumps and groove valleys + thumb wrapped
  across the front, merged into one part. `thumb_side` is
  -1 or 1 (thumb toward the body midline).
- `hero.hand(parent, name, color, x, y, z, size [, pose
  [, thumb_side]])` — `pose` `"open"` (palm + four fingers up
  + thumb out) or `"thumbs_up"` (fist + raised thumb).
- `hero.shoe(parent, name, color, accent, x, y, z, size)` —
  lofted sneaker upper (ankle collar, sloping vamp, round
  toe) as `name`, plus `nameSole`, `nameToe` and
  `nameLace0..2` in the accent color. Origin at sole-center
  ground, toe toward +Z; length ~2.6*size.

All ranges are validated; bad values are script errors.
Existing characters that do not call these helpers render
unchanged. See `examples/form_demo.killer`.
