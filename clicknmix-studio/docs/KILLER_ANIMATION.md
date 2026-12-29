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
