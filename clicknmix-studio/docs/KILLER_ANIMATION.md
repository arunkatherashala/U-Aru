# Killer Animation

Animation is authored in `.killer`; Rust is only the engine mechanism
that samples it. This document grows with the animation roadmap
(A1 easing/crossfade, A2 layers, A3 facial, …).

## Clips and keys

```killer
titan.clip("power_punch", 1.2)
titan.key("power_punch", "RightArm", 0.3, 0, 0, 0, 0.85, 0, -0.45)
titan.key_scale("power_punch", "Aura", 0.6, 1.28, 1.28, 1.28)
studio.play(titan, "power_punch", 1.2, "Power punch!")
```

`hero.key(clip, node, time, x, y, z, rx, ry, rz)` poses a named part
relative to its rest pose. `hero.key_scale` keys scale multipliers
(energy growth). Segments play in order with `studio.play(...)`;
`studio.also(hero, clip)` adds simultaneous performers.

## Easing (A1)

Every key carries an easing curve for the segment **arriving at that
key**. Author it inline as an optional last argument, or set it on an
existing key with `hero.key_ease`:

```killer
titan.key("power_punch", "RightArm", 0.3, 0, 0, 0, 0.85, 0, -0.45, "back_in")
titan.key_ease("power_punch", "RightArm", 0.6, "ease_in")
titan.key_scale("power_punch", "Aura", 0.6, 1.28, 1.28, 1.28, "back_out")
```

| Curve | Feel | Use |
|---|---|---|
| `smooth` | original smoothstep (default) | everything, unchanged |
| `linear` | constant speed | mechanical motion, spins |
| `ease_in` | accelerates into the key | strikes, falls |
| `ease_out` | fast start, soft arrival | entrances, settles |
| `ease_in_out` | cubic both ends | recoveries |
| `back_in` (`anticipation`) | pulls back first | punch windup |
| `back_out` (`overshoot`) | passes target, settles | aura burst, recoil |
| `bounce` | touchdown rebounds | landings, drops |

Unknown curve names, missing clips/tracks/keys are script errors.
With no ease authored, sampling is exactly the original smoothstep.

## Segment crossfade (A1)

`studio.play(hero, clip, seconds, caption, fade)` blends the first
`fade` seconds of the segment from the previous segment's end pose
(frozen) into this clip, smoothstep-weighted. Nodes the new clip does
not pose blend back to rest, so nothing pops when the fade ends.

```killer
studio.play(titan, "transformation", 3.0, "TitanX awakens!")
studio.play(titan, "hero_entrance", 5.0, "TitanX!", 0.4)
studio.play(titan, "power_punch", 1.2, "Power punch!", 0.25)
```

`fade` must be within `0..=min(2, seconds)` and needs a previous
segment; absent/`0` is the original hard cut, frame for frame.
Frame sampling stays deterministic: same script, same frames.

Demo: `examples/easing_demo.killer` (bounce drop → crossfade → roll).

## Additive layers + breathing (A2)

A layer clip's delta from rest is **added** over whatever base clip
is playing, so life runs under every segment instead of replacing
it. Layers loop on global movie time, so their phase is continuous
across segment crossfades. Posters are static and never get layers;
no layers authored = existing movies byte-identical.

```killer
titan.layer("breathe", 0.6)          // additive clip, weight 0..=2
titan.layer("breathe", 0.5, "Hips")  // masked to one subtree
titan.breathe(3.0, 0.7)              // procedural: period s, depth
```

`hero.layer(clip, weight [, mask])` validates the clip exists
(Killer-defined or stdlib), weight `0..=2`, and the mask part.
Position deltas add, rotation deltas premultiply, scale deltas
blend toward 1 by weight.

`hero.breathe(period, depth)` is the procedural idle layer: chest
expansion, body rise, head bob, arm sway, cape lift and aura swell
as a deterministic sine of global time, posing conventional nodes
(Chest/Hips/Body/Head/LeftArm/RightArm/Cape/Aura) when present.
Period `0.5..=12` seconds, depth `0..=2` (`0` turns it off).

Demo: `examples/breathing_demo.killer` (stand+breathe, then punch
with breathing still layered underneath).

## Facial animation + auto-blink (A3)

Expressions are keyed inside clips and interpolate eased between
keys, so the face changes during a clip instead of staying static
for the whole movie. Keys are full-face poses; before the first key
the face blends in from the character's static expression
(`hero.expression(...)`), after the last key it holds, and during a
segment crossfade the face blends from the previous clip's end pose
with the same weight as the body. Posters stay static.

```killer
titan.face_key("transformation", 0, "determined", 0.8)
titan.face_key("transformation", 3.0, "happy", 0.8)
titan.face_key("power_punch", 0.5, "angry", 1.0)
titan.blendshape_key("transformation", 1.5, "jaw_open", 0.6)
titan.gaze_key("breathe", 1.5, 0.6, 0.1)
titan.blink(3.4)            // period s [, duration [, depth]]
```

Expressions: `happy`, `determined`, `surprised`, `laugh`, `sad`,
`angry`, `shocked`, `smirk`, `battle`, `neutral`. Channels for
`blendshape_key`: `blink`, `smile`, `frown`, `brow_raise`,
`brow_angry`, `jaw_open`, `cheek_raise`. Weight `0..=1.5`, key time
inside the clip, unknown clip/expression/channel are script errors.
Re-keying the same clip+time replaces the pose.

`hero.blink(period [, duration [, depth]])` is procedural
auto-blink: one close-open pulse per period (default duration
0.18s, depth 1), sampled on global movie time so the phase is
continuous across segment crossfades. Period `0.8..=12` (`0` =
off), duration `0.05..=min(1, period/2)`, depth `0..=1`. It poses
conventional parts when present — `LeftLid`/`RightLid` slide down,
and lid-less characters blink by squashing
`LeftEye`/`LeftIris`/`LeftPupil` (and Right) toward a closed line.
Blink takes the max with the expression's own blink channel, so a
laugh still squints. No blink/keys authored = existing movies and
posters byte-identical.

Demo: `examples/facial_demo.killer` (blink + determined → laugh →
angry punch).
