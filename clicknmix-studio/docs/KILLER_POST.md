# Killer Post Quality — Shadow / AO / Bloom (Roadmap Step 7)

Final engine step of the reference-quality roadmap. Defaults are
ON with tasteful values; author them per scene from Killer:

```killer
// studio.post(shadow_softness, ao_strength, bloom_strength
//             [, bloom_radius [, ao_radius]])
studio.post(0.7, 0.6, 0.5, 16, 28)
```

- Strengths are `0..1` (`0` = off; all-zero restores the
  pre-step-7 look as closely as possible).
- Radii are pixels at 1080p frame height and scale with
  resolution (`0..=96`). Defaults: shadow `0.65`, AO `0.55`
  radius `26`, bloom `0.55` radius `18`.
- Out-of-range values are script errors, never silent clamps.
- Applies to posters and movie frames. The legacy
  `studio.composite(bloom, ...)` amount still scales bloom
  relative to the old poster default, and composite bloom `0`
  (or the FAST profile) disables bloom entirely.

## What each control does

**Soft shadows** — the key-light PCF kernel spreads over a
wider penumbra as softness rises, and the studio floor takes
the real shadow-map term, so every character grounds with its
own soft pool offset along the key light (previously only a
radial blob under the origin; side characters floated). The
blob remains as a weaker, wider contact core.

**AO** — screen-space ambient occlusion from the depth +
normal buffers at half resolution. A neighbour occludes only
when it sits in front of the pixel's tangent plane, so flat
panels and the floor do not self-darken, while contact zones
(feet on floor, arm against body, beard over chest, mech
joints) do. Emissive surfaces are mostly protected. Honest
limit: screen-space only — off-screen occluders contribute
nothing, and very thin crevices below the sampling radius
are approximated, not traced.

**Bloom** — bright-pass from the emission buffer (mech eye,
TitanX energy core, magic) plus a very high luminance
threshold on opaque surfaces only (specular sparkle), blurred
at two scales for a tight core with a wide halo. The old
luminance-only bloom also bloomed the white cyclorama and
cream cloth, washing silhouettes out; backdrop pixels have
no emission and infinite depth, so they contribute nothing
and display-exact backdrop corners keep their authored color.
Glare streaks use the same emission/opaque mask.

## Examples

- `examples/post_demo.killer` — pool + AO + core bloom on white.
- `examples/reference_scene.killer` — `studio.post(0.7, 0.6, 0.5, 16, 28)`.
- `examples/titanx.killer` — stronger bloom for the energy core.
- `examples/fruit_heroes.killer` — `studio.rich("vinyl")` (below).
- `examples/rich_demo.killer` — rich preset on a violet cyclorama.

## Material + light rich preset

One call tunes the whole first-impression look instead of
fixing every character separately:

```killer
studio.rich("vinyl")        // fruit heroes / vinyl toys
studio.rich("studio")       // clean reference studio
studio.rich("hero", 1.1)    // TitanX: rim + bloom punch
```

Each preset sets the key/fill/rim light rig, ambient and
environment intensity, cyclorama centre glow with deeper
edges, a soft floor light pool, material gloss (tighter
specular + clearcoat + env reflection on glossy parts),
albedo saturation, SSS rim strength, and shadow/AO/bloom
post. Strength is `0..=1.5` (`1` = preset, `0` = legacy
values); unknown presets and out-of-range strengths are
script errors. No `studio.rich` call = legacy look exactly.
An authored `studio.post(...)` after `studio.rich` still
overrides the preset's post values.

## Cute switch + carousel posts

```killer
melon.mode("cute")     // same fighter character, cute proportions
melon.mode("fighter")  // back to authored proportions

studio.rich("vinyl")
studio.carousel([melon, banana, strawberry, grapes],
    ["#6FE01F", "#FFE45C", "#FF3B30", "#9B30FF"], "poster")
```

`hero.mode("cute"|"fighter")` is a render-time presentation
switch — the character file never changes. Cute re-proportions
the posed hero: scale_y 0.86, width 1.10, eyes 1.22x, brows
thinner and levelled, lids lifted, costume pieces 0.9x. It
applies to posters authored after the call (each poster
snapshots the mode) and to movie frames; fighter is an exact
no-op, so existing renders stay byte-identical.

`studio.carousel([heroes], [backgrounds]|"bg" [, clip
[, "fighter,cute"]])` plans one post-ready 1080x1350 portrait
per hero per mode (both modes by default) with portrait
framing, written to `carousel/post_{hero}_{mode}.png` under
the output dir. Backgrounds are one per hero or one for all;
clip defaults to `"poster"` and falls back to `"idle"`.
List literals (`[melon, banana]`) are Killer syntax.
Unknown modes/heroes/backgrounds and mismatched background
counts are script errors. See `examples/carousel_demo.killer`
(8 posts: 4 fighter + 4 cute).
