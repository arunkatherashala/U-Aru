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

## Bone rig authoring (A4)

Bones are authored in Killer and drive bound parts hierarchically
(FK through the scene graph). Bone names live in their own
namespace, so a bone called `chest` never collides with a part
called `Chest`: `hero.key` resolves part names first and falls
back to bones, `hero.bone_key` always targets the bone.

```killer
titan.bone("root", "TitanX", 0, 0, 0)
titan.bone("spine", "root", 0, 2.12, 0)
titan.bone("left_arm", "spine", -0.74, 0.72, 0)
titan.bind("LeftArm", "left_arm")        // rigid bind (weight 1)
titan.clip("wave", 2.0)
titan.bone_key("wave", "left_arm", 0, 0, 0, 0)
titan.bone_key("wave", "left_arm", 1.0, 0, 0, 2.2, "back_out")
```

- `hero.bone(name, parent, x, y, z)` — parent is the hero name
  (root bone) or an already-declared bone; offset is from the
  parent bone. Duplicate names, unknown parents and non-finite
  offsets are script errors. Parts may also be parented directly
  to a bone name with `hero.part("left_arm", ...)`.
- `hero.bind(part, bone [, weight])` — weight `1` (default)
  rigidly reparents the part under the bone, preserving its rest
  world transform, so the character looks identical until a bone
  key poses it; the part's whole subtree follows. Fractional
  weights are skinning-weight records for the skinning step (A10)
  and do not move the part yet. Unknown part/bone, weight outside
  `0..=1`, duplicate binds and cycles are script errors.
- `hero.bone_key(clip, bone, time, rx, ry, rz [, ease])` — keys a
  bone's rotation inside a clip. It is stored as a clip track, so
  segment crossfades, additive layers and posters sample it like
  any part key, and it composes with part keys, breathing, facial
  keys and blink. Unknown clip/bone and time outside the clip are
  script errors; re-keying the same time replaces the rotation.
- `hero.rig_humanoid()` — the standard skeleton in one call:
  `root, pelvis, spine, chest, neck, head, left/right_arm,
  left/right_forearm, left/right_hand, left/right_leg,
  left/right_shin, left/right_foot`. Bone pivots are derived from
  conventional part pivots (`Hips/Chest/Neck/Head/LeftArm/…`) when
  present, and `Hips/Chest/Head/LeftArm/RightArm/LeftLeg/RightLeg`
  are rigid-bound, rest pose preserved. Forearm/shin/hand/foot
  parts stay under their arm/leg pivots (they are flat children in
  the part hierarchy); their bones exist for IK (A5) and muscle
  (A9). Calling it on an already-rigged hero is a script error.
  Body-cluster characters (fruit heroes: `Body` + `LeftHand`/
  `LeftShoe` helpers, no Hips/Chest/Head) derive the spine chain
  from the Body pivot and elbow/knee joints from the authored
  arm/leg-to-hand/shoe span, so hand/foot bone tips stop inside
  the glove/shoe instead of using humanoid default proportions.

No bones authored = existing movies and posters byte-identical.

Demo: `examples/rig_demo.killer` (TitanX rig pose — spine twist,
arm raise, leg step — between breathe and power_punch).

## VFX: clip events, trails, emitters (A8)

Effects are timed to animation, not absolute timeline guesses.
An event fires at a clip-local moment every time the clip plays
(including loops inside a longer segment), anchored to a part's
world position at ignition:

```killer
titan.event("transformation", 2.1, "burst", "EnergyCore", "#168BFF", 1.5)
titan.event("power_punch", 0.32, "trail", "RightFist", "#35A5FF", 1.15)
titan.event("power_punch", 0.6, "shockwave", "RightFist", "#168BFF", 1.25)
titan.emitter("EnergyCore", "energy", 34, 1.0, 0.42, "#35A5FF")
studio.vfx("burst", 0, 2.2, 0, 7, 0.5, 1.2, "#FF7A1A", 1.3)
```

- `hero.event(clip, time, kind [, part [, color [, power]]])` —
  kinds: `burst` (radial energy sparks with gravity + drag and
  a core flash, 1.2s), `shockwave` (expanding impact ring +
  inner ring + sparks, 0.8s), `trail` (afterimage ghosts +
  speed streaks along the part's recent positions, 0.6s).
  `part` defaults to the hero origin at chest height, `color`
  to energy blue, `power` (0.1..=3) scales count/speed/radius.
  Unknown clip/kind/part, time outside the clip and bad color
  or power are script errors. Burst/shockwave stay where they
  ignited while the part moves on; the trail follows the part.
  Seeds derive from hero+clip+kind+time, so the same script
  renders identical sparks every run.
- `hero.emitter(part, "energy", rate, life, spread [, color])` —
  continuous rising energy sparks anchored to a part. `rate` is
  particles/second (1..=240), `life` seconds each (0.2..=4),
  `spread` cone width (0..=2). Particles cycle deterministically
  on global movie time (closed-form drag + buoyancy), so phase
  is continuous across segment crossfades with no respawn pop.
- `studio.vfx(preset, x, y, z, seed, start, duration [, color
  [, power]])` — the timeline presets (`solar_sword`,
  `void_portal`, `lightning`, `energy_shield`, `shockwave`,
  `energy_beam`, and new `burst`) now accept an authored tint
  and power; absent, the preset look is unchanged.

Event/emitter particles are emissive and translucent, so they
feed the Step 7 bloom pass. Events and emitters are movie-only:
posters never show them, and no VFX authored = existing movies
and posters byte-identical.

Demo: `examples/vfx_demo.killer` (Watermelon Fighter emitter +
flex burst + punch trail/shockwave + landing ring); TitanX
transformation burst and punch impact in `examples/titanx.killer`.

## Cinematic shots, transitions, finish (A11)

Camera work is authored per segment in Killer, before the
segment's `studio.play(...)` (like `poster_camera` for posters,
the shot is consumed by the next play):

```killer
studio.grade("blockbuster", 0.85)
studio.motion_blur(4, 0.5)
studio.dof(0.55)
studio.transition("fade", 0.7)
studio.shot("dolly", 0.55)
studio.play(titan, "breathe", 3.0, "TitanX stands ready.")
studio.transition("dip", 0.45)
studio.shot("orbit", 42)
studio.play(titan, "transformation", 3.0, "TitanX awakens!", 0.4)
studio.shot("low_angle", 1.0)
studio.play(titan, "hero_entrance", 5.0, "TitanX!", 0.4)
studio.transition("cut")
studio.shot("close_up", 0.85)
studio.play(titan, "power_punch", 1.2, "Power punch!", 0.25)
```

- `studio.shot(kind [, amount])` — eased (smootherstep) camera
  move across the whole segment. Kinds: `static` (locked),
  `dolly`/`push_in` (amount = strength 0..2, default 1;
  negative or `pull_back` dollies out), `orbit` (amount =
  degrees -180..180, default 35), `low_angle` (camera drops
  below the hero and looks up, wide lens), `close_up` (pushes
  to the face, telephoto compression + extra DOF falloff),
  `crane` (rises from low to a high reveal). Unknown kind or
  out-of-range amount is a script error, as is a shot authored
  with no following `play`. No shot = the legacy segment orbit,
  frame for frame. An explicit `camera_key` path or editor
  viewport still overrides shot framing.
- `studio.transition(kind [, seconds])` — picture transition
  into the next segment: `cut` (default), `fade` (fade in from
  black), `dip` (dip to black across the cut — tail of the
  previous shot darkens, head of this one ramps back). Seconds
  (0, 3], default 0.5. Distinct from the A1 pose crossfade in
  `play(..., fade)`; the two compose.
- `studio.letterbox(aspect)` — scope bars for the movie
  (`2.39` cinema scope, `1.85` flat, `0` off). Render wide
  (`--width 960 --height 540`) for the intended framing.
- `studio.grade(name [, strength])` — movie color grade:
  `neutral`, `blockbuster` (teal/warm, contrast, vignette,
  grain), `rich`/`vivid` (saturated toy-commercial), `warm`,
  `cool`, `noir`. Strength 0..1.5, default 1; 0 is identity.
- `studio.motion_blur(samples [, shutter])` — temporal
  accumulation: the scene is built and rendered at `samples`
  sub-frame times across the shutter (fraction of the frame
  interval, default 0.5) and averaged. Samples 1..8, 1 = off.
  Cost is linear in samples. Skipped when `comp_graph` owns
  the frame, and on the static `sdf_pbr` path.
- `studio.dof(strength)` — depth-of-field aperture 0..1 for
  the movie, focus tracking the camera target (the renderer
  DOF pass from the camera engine, now authorable per movie;
  `close_up` shots add falloff on top).

Grade, letterbox, transitions and blur are movie-only:
posters keep their studio look, and a script that authors none
of A11 renders byte-identical frames and posters.

Demo: `examples/cinematic_demo.killer` (Watermelon Fighter
dolly/orbit/low-angle/close-up/crane shot list, scope
letterbox, rich grade); TitanX cinematic sequence in
`examples/titanx.killer`.

## Contact depth (Track 3): foot plant, hit contact, weight, muscle, cape pins

Contact is authored in Killer; Rust is only the solver
(`crates/killer-core/src/contact.rs`). A hero with no contact
authored renders byte-identical. Movie only; posters never see it.

```killer
banana.contact_point("kick_foot", "RightShoe", "kick", 0.34)
banana.contact_point("left_foot", "LeftShoe", "foot", 0.12, 0, 0.12, 0)
banana.ground_clamp("left_foot", 0)
banana.foot_lock("dance_plant", "left_foot", 0.25, 1.55, -2.05, 0.17)
banana.hit_contact("kickhit", "kick_foot", durian, "Body", 1.0, 0.15, 1.05, 1.75, 1.25)
banana.weight_transfer("kickhit", 0.15, 1.05, 1.75, 0.3, 0)
banana.muscle_flex("kickhit", "RightLegMesh", 0.15, 1.05, 1.75, 0.95)
strawberry.cloth(0.5, -3.2, "cape_red")
strawberry.cape_pin(0, 1, -0.62, -1.15, 0.08)
strawberry.cape_pin(1, 1, 0.62, -1.15, 0.08)
```

- `hero.contact_point(name, part, kind [, radius [, ox, oy, oz]])`
  — a named sphere on a part that actually touches the world.
  Kinds: `foot` (shoe), `hand` (palm), `fist` (punch), `kick`,
  `body` (target). Radius `0`/absent = kind default
  (0.30/0.22/0.26/0.34/0.90), max 3. Duplicate names, unknown
  part/kind are script errors.
- `hero.foot_lock(clip, point, start, end, plant_x, plant_z
  [, ground_y])` — during the clip window the contact centre is
  world-fixed at the plant (sole on `ground_y`), blending in/out
  at the edges; inside the blend slide is exactly 0. The hero
  root compensates, so the body/dance bounce moves *over* the
  planted foot (visible weight transfer). Composes with
  `hero.ik_plant(...)` keys: IK poses the limb, the lock holds
  the foot. Plant is world x/z — author it at the shoe's staged
  position.
- `hero.ground_clamp(point [, ground_y])` — the contact sphere
  never sinks below `ground_y` in any movie frame; the root
  lifts by the penetration. Above ground is an exact no-op.
- `hero.hit_contact(clip, point, target_hero, target_part,
  target_radius, start, contact, end [, power])` — anticipation
  → contact → recover. Anticipation pulls the striker root back
  along the hit normal and loads the muscle; at the contact
  moment the hit-stop hold pins impact at 1 (≤0.09s) and the
  solver measures striker/target spheres: POW (burst +
  shockwave + star pop) ignites at the solved surface point on
  the contact frame **only if the spheres actually touch**
  (frame-sampling tolerance 0.30) — a whiffed kick fires nothing.
  Penetration is resolved every frame: striker stops at the
  surface (45% of the correction), target recoils along the
  normal (55%). Power 0.1..=3 scales drive/POW/camera kick.
  `CONTACT_DEBUG=1` prints distance/reach/penetration near the
  contact frame for tuning.
- `hero.weight_transfer(clip, start, contact, end, shift_x,
  shift_z)` — centre of mass (Body/Hips) shifts on the ACR
  curve: anticipation dips and loads opposite, contact commits
  over the support foot, recover settles. Shift within ±2.
  The core `weight_transfer` solver also reports left/right
  support weights (always summing to 1) for tooling.
- `hero.muscle_flex(clip, part, start, contact, end, amount)` —
  A9 bulge on flex/contact: the part swells radially (x/z) with
  a slight length squash on the contact curve (anticipation
  loads, contact peaks, recover releases). Amount 0..=1. This is
  the per-frame limb-scale form; mesh-level deformation remains
  `studio.muscle(...)` / `muscle::Muscle`.
- `hero.cape_pin(col_frac, row_frac, ox, oy, oz)` — A7 verlet
  pins: the cape cloth particle at that grid fraction
  (`0,1` = bottom-left corner) is held at shoulder anchor +
  offset every step, composing with wind/gravity/self-collision.
  Needs `hero.cloth(...)`. Cloth anchor and cape size now follow
  hero scale, so a 0.62x fruit hero gets a fruit-sized cape.

Timing invariant for hit/weight/muscle: `0 <= start < contact <
end <= clip duration`, validated in Killer. Curves are exact
zeros at the window edges, so contacts never pop the pose.

Demo: `examples/contact_demo.killer` (dance foot plant for
Banana + Strawberry, Banana kick contact POW on Durian, weight
transfer, muscle flex, ground clamp, Strawberry cape pins;
54 frames, contact sheet `output/contact_demo_sheet.png`).

Honest limits: contact shapes are spheres (no capsule/mesh
collision), the plant is world-authored (no automatic step
detection from locomotion), hit-stop is a pose/impact hold +
camera kick (not a timeline time-remap), and muscle flex is
limb scale, not skin deformation. Next levers: capsule contact
along limbs, auto foot-lock windows from locomotion phase, and
target hit-reaction clips driven by the solved impulse.
