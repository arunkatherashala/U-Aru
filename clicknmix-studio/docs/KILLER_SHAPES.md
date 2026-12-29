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
