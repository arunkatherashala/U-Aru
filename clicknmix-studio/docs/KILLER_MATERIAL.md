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
hero.part_finish("Orb", "glass", 1.33, 0.05)        // water-like
hero.part_finish("Shard", "iridescent", 1.45, 1.0)  // full rainbow film
```

| Finish       | Transmission | IOR  | Iridescence | Facets (flat shading) |
|--------------|--------------|------|-------------|-----------------------|
| `glass`      | 0.92         | 1.50 | 0.15        | no (smooth)           |
| `crystal`    | 0.95         | 1.55 | 0.55        | yes                   |
| `iridescent` | 0.90         | 1.45 | 1.00        | yes                   |

Optional parameters: `part_finish(name, finish, ior, iridescence)`
— `ior` in 1.0..=2.5 (1.0 air, 1.33 water, 1.5 glass, ~1.55 gem),
`iridescence` in 0..=1. Out-of-range values are script errors.

The part's color is the gem tint: pale colors (`"#BFE0F5"`) stay
nearly clear with a blue cast; deeper colors absorb more through
thick parts. The same presets work through `hero.material(...)`.

Honest limits: this is screen-space refraction — it bends what is
already on screen behind the part, so it cannot show geometry
that is off-screen or hidden behind the gem itself, and there are
no caustics or internal multi-bounce reflections yet. Overlapping
transmissive parts blend back-to-front over the opaque scene.

See `examples/crystal_demo.killer` (rainbow stripes refracted
through crystal/glass/iridescent shapes) and the crystal creature
in `examples/reference_scene.killer`.
