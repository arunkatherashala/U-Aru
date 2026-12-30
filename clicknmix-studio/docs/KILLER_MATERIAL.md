# Killer materials: transmission finishes (roadmap step 2)

`part_finish` accepts three transmissive finishes. Unlike the old
alpha-blended glass, these **refract the scene behind the part**:
the renderer draws the opaque scene first, then samples it with a
normal-based offset through the gem, absorbs color through the
tint (Beer-Lambert), mixes surface reflection back in by fresnel,
and adds thin-film iridescence + chromatic dispersion.

```killer
hero.part("Hero", "Body", "box", 1.2, "#BFE0F5", 0, 1.2, 0)
hero.part_finish("Body", "crystal")                 // defaults
hero.part_finish("Body", "crystal", 1.7, 0.7)       // ior, iridescence
hero.part_finish("Body", "iridescent", 1.6, 1.0, 1.15) // + internal
hero.part_finish("Orb", "glass", 1.33, 0.05)        // water-like
hero.part_finish("Shard", "iridescent", 1.45, 1.0)  // full rainbow film
```

| Finish       | Transmission | IOR  | Iridescence | Facets (flat shading) |
|--------------|--------------|------|-------------|-----------------------|
| `glass`      | 0.92         | 1.50 | 0.15        | no (smooth)           |
| `crystal`    | 0.95         | 1.55 | 0.55        | yes                   |
| `iridescent` | 0.90         | 1.45 | 1.00        | yes                   |

Optional parameters: `part_finish(name, finish, ior, iridescence
[, internal [, layer]])` — `ior` in 1.0..=2.5 (1.0 air, 1.33
water, 1.5 glass, ~1.55 gem), `iridescence` in 0..=1, `internal`
in 0..=1.5, `layer` an integer in 0..=8. Out-of-range values are
script errors.

`layer` (equal pass 7, default 0) is multi-layer transmission:
transparent parts render in ascending layer groups and the
refraction snapshot refreshes between groups, so an inner core
on layer 1 is refracted through an outer shell on layer 2
instead of being overwritten by it:

```killer
hero.part_finish("InnerCore", "iridescent", 1.60, 0.95, 1.10, 1)
hero.part_finish("Shell", "crystal", 1.55, 0.45, 1.10, 2)
hero.part_finish("Glow", "emissive", 0.3, 1)  // inner glow core
hero.part_finish("Halo", "aura", 3)           // over the shell
```

Layered shells also throw a stronger caustic pool, and layered
emissive cores feed bloom. Scenes that never set a layer keep
the single legacy transparent pass exactly.

`internal` (equal pass 3, default glass 0.35 / crystal 0.75 /
iridescent 0.90) adds the gem interior: far-side facets render
through the front surface fresnel-weighted (rainbow interior
structure), facet edges catch an iridescent line, dispersion
fringes stronger, and large transmissive parts throw a tinted
caustic light pool on the studio floor. `internal = 0` restores
plain step-2 refraction.

The part's color is the gem tint: pale colors (`"#BFE0F5"`) stay
nearly clear with a blue cast; deeper colors absorb more through
thick parts. The same presets work through `hero.material(...)`.

Honest limits: this is screen-space refraction — it bends what is
already on screen behind the part, so it cannot show geometry
that is off-screen or hidden behind the gem itself. Internal
facets are one far-side layer plus authored transmission layers,
not multi-bounce ray tracing, and
the caustic pool is a deterministic focused-light approximation
on the studio floor only, not a caustic solve. Overlapping
transmissive parts blend back-to-front over the opaque scene.

See `examples/crystal_demo.killer` (rainbow stripes refracted
through crystal/glass/iridescent shapes) and the crystal creature
in `examples/reference_scene.killer`.

## Hard-surface armor finishes (roadmap step 3)

The `"beveled"` shape is a chamfered box — flat inset faces with
45-degree edge strips that catch a highlight line, for robot/mech
armor panels. Pair it with the `armor` / `weathered` finishes:
procedural edge wear to bare metal (landing on the chamfers),
seeded scratches, paint chips, grime, a recessed panel groove and
rivets, all deterministic per part name + face.

```killer
hero.part("Mech", "Chest", "beveled", 1.4, "#3F7D3B", 0, 2.6, 0)
hero.part_finish("Chest", "armor")          // wear 0.65 default
hero.part_finish("Chest", "armor", 0.85)    // wear 0..=1
hero.part_finish("Belly", "weathered", 0.95)
hero.part_finish("Eye", "emissive", 2.0)    // self-lit, 0..=4
```

`wear` 0 = clean paint with panel detail only; 1 = heavy chipping
and scratches. Scratches read as deep dark gouges (torn paint to
dark undercoat) with bare-metal reveal, wider at high wear. Out-of-range wear/intensity are script errors. The
same presets work through `hero.material(...)`. Weathering is
face-UV based, so it is designed for `box` / `beveled` parts;
on spheres/capsules the UV seam can show a faint wear line, so
keep wear low there (the mech dome uses 0.35).

`emissive` makes a part self-lit in its own color (mech eye,
lamps); add a small brighter core part for a hot center.

See `examples/mech_demo.killer` and the mech in
`examples/reference_scene.killer`.

## Gem shape (equal pass 4)

`hero.part("Hero", "Body", "gem", 1.55, "#E8F4FA", 0, 1.3, 0)`
builds an emerald-cut octagon: flat table, crown facets sloping
out to the widest girdle, straight side facets, pavilion facets
to a flat base, flat facet facing front. Every facet maps UV
0..1, so the facet-edge rainbow lands on each real boundary.
Scale with `part_scale` for body/arm/foot proportions; pair with
`crystal`/`iridescent` finishes. A beveled box cannot give this
silhouette (square cross-section).
