# Human Generator 1.0 — K Studios Visual Quality Gate 1

One Killer call builds a complete human: realistic proportions
(hero ~6.2 heads stylized, kid ~4.5), lofted V-taper torso with
pec/ab relief, lofted skull/jaw, human face (almond eyes,
tapered brows, nose, smile/grin), swept hair, SSS skin finish,
form-system muscle limbs and fists, and a superhero suit.

```killer
let nova = studio.character("NOVA")
nova.human(1.9, 0.85, "#B87A59", "#102B65", "#D9A72E", "#1A1210", "hero", "determined")
```

`hero.human(height, muscle, skin, suit, accent, hair [, style [, expression]])`

- `height` 0.8..=2.6, `muscle` 0..=1 (validated; bad values are
  script errors). Colors are palette names or `#RRGGBB` hex.
- Styles: `hero` (armor panels, glowing emblem, belt, cape),
  `kid` (shirt, shorts, skin limbs, big head), `jacket`
  (neon-trim jacket, inner shirt, pants), `armor` (orange-style
  plates, abs panel, glow lines, gauntlets).
- Expressions: `determined`, `happy`, `confident`, `calm`
  (brow angle + smile vs open grin).
- Standard part names — `Hips`, `Torso`, `Head`, `Skull`,
  `Hair`, `LeftArm`/`RightArm`, `LeftLeg`/`RightLeg`, `Cape`,
  `Emblem` — so clips, `hero.breathe`, `hero.blink`, costume
  and rig authoring compose without new wiring.
- Finishes: `part_finish(name, "skin")` (SSS wrap + pores) and
  `"hair"` (sheen strands) are available for any part.
- Prop shape: `hero.part(parent, name, "serpent", length, ...)`
  builds an S-curve serpent staff (head, jaw, forked tongue).

Examples: `killer/characters/nova.killer` (NOVA + idle/flight
clips), `examples/human_demo.killer` (NOVA + Scratch kid +
Python hero + Java hero first-shot test).

Honest limits (Gate 1): stylized humans, not photoreal;
no skinning/muscle deformation yet (rigid pivots — A10
direction: multi-bone rig with smooth skinning weights);
hair is sculpted strands, not simulated; face is a rich
preset, not identity morphs.

## Human Finish + Sai Arun Hero

Stylized premium Marvel animation direction (not photoreal):
skin SSS + pore pattern, `hero_armor` metallic 0.85 /
roughness 0.35 with scratches, `cape_fabric` woven threads,
`suit_fabric` panel seams + stitch dashes, emblem glow spill
(halo + bloom), broad shoulders / long legs / smaller head /
heavy stance. `studio.cinematic([strength])` = hard
45-degree key, cyan rim, low fill, deep shadow/AO.

```killer
sai.human(1.75, 0.78, "#9A6642", "#142B55", "#D6A52A",
          "#2A1D16", "hero", "calm", "beard", "lightning")
studio.cinematic()
```

Optional human params: identity `none|beard` (beard +
mustache + sideburns + brown iris), symbol emblem (`lightning`|`star`|`none`, no name text)
Finishes `hero_armor` / `cape_fabric` / `suit_fabric` work
via `part_finish` on any part. Examples:
`killer/characters/sai_arun_hero.killer` (idle/fly clips),
`examples/sai_arun_demo.killer`.

## PremiumBoy — stylized premium teen

Style `premium`: big head (1.28x), narrow shoulders, big
brown eyes with double catchlight + blush, messy fringe
hair clumps (`Mesh::hair_clumps`), grey knit beanie, open
red plaid shirt over white tee, rolled sleeves, denim jeans,
backpack strap. New generic finishes via `part_finish`:
`plaid` (dark checks + white pinstripes), `knit` (V-stitch
ribs), `denim` (twill + knee fade).

```killer
boy.human(1.62, 0.35, "#F2B98A", "#B91C1C", "#767C86",
          "#6B3F1D", "premium", "calm")
studio.cinematic(0.85)
studio.dof(0.7)
studio.poster_size(1080, 1350)
```

Examples: `killer/characters/premium_boy.killer`,
`examples/premium_boy_demo.killer`.

## Phase 1 — Continuous human mesh

Trunk, arms and legs are now ONE SDF smooth-union surface
each (`Mesh::human_trunk` / `human_arm` / `human_leg`,
polynomial smooth-min ellipsoid masses polygonized by
marching tetrahedra on a near-cubic anisotropic grid):
pelvis–waist–chest–traps–neck–shoulder-roots fused with
fillets, deltoid–bicep–elbow–forearm–wrist and
hip–thigh–knee–calf–ankle chains with joint dips. Shoulder
and hip pivot balls are centred on the animation pivots, so
arms/legs rotate in their sockets without opening gaps.
Gauntlets, thigh/shin armor are curved lofted shells
(`Mesh::armor_shell`) hugging the limb; chest/ab/shirt
plates are fused rounded plates (`Mesh::armor_plate`)
instead of beveled slabs. UVs wrap around Y (u) and run
along the body (v) for the procedural finishes.

```killer
// continuous is the default; classic keeps the old
// segmented loft+limb construction for comparison
sai.human(1.75, 0.78, "#9A6642", "#142B55", "#D6A52A",
          "#2A1D16", "hero", "calm", "beard", "lightning",
          "continuous")
```

Optional 11th param: mesh `continuous|classic` (validated).
Applies to every style (hero/kid/jacket/armor/premium) and
therefore Sai Arun, NOVA, PremiumBoy and the trio. Example:
`examples/continuous_demo.killer` (front/side/back + bend
pose acceptance views). Honest limits: still rigid pivots
(no skinning — Phase 3), head/face/hair/costume remain
separate parts over the continuous body, SDF build adds
~0.3–1s per character at script load.

`studio.export_obj(hero, "file.obj")` writes the character
world-space meshes as Wavefront OBJ (one group per part,
UVs + normals) for topology inspection in any DCC.

## Phase 2 Face Generator

Sculpted skull relief (brow ridge, eye sockets, cheekbones,
jaw, chin), almond eyes with upper/lower lids and lash arcs,
SDF nose (bridge/tip/nostril wings), SDF lips, ears with inner
ear, cheek planes, trimmed jaw beard + mustache + short
hairline identity. Expression controls in Killer:

```killer
sai.face_pose(0.55, 0.0, 0.0, 0.15)  // smile, blink, jaw, brow
// smile/blink/jaw 0..=1, brow -1 (angry) ..= 1 (raise)
```

Blendshape offsets scale with eye spacing, so human and fruit
faces share the same channels. Demo:
`examples/face_generator_demo.killer` (Sai expressions, NOVA,
PremiumBoy close-ups + full posters).

## Phase 3 Skeleton + Skinning

Every `hero.human(...)` now builds a joint hierarchy —
`Chest` (under Hips), `LeftForearm`/`RightForearm` (elbow,
under the arm pivots), `LeftShin`/`RightShin` (knee, under
the leg pivots) — and skins the continuous trunk/arm/leg
meshes across those joints with smoothstep multi-bone
weights (linear-blend skinning + blend-band volume bulge,
so elbows/knees/spine bend without candy-wrapper collapse).
Attachments below a joint (gauntlet, fist, fingers, knee,
shin armor, shoe) parent to the joint and follow rigidly.
Rest pose is identity: existing posters/clips render
unchanged. Breathing now expands the upper trunk through
the Chest joint. Key joints like any part:

```killer
sai.key("bend", "RightForearm", 0, 0, 0, 0, -2.0, 0, 0) // elbow flex
sai.key("bend", "RightShin", 0, 0, 0, 0, 1.35, 0, 0)    // knee bend
sai.key("bend", "Chest", 0, 0, 0, 0, 0.07, -0.12, 0)    // spine
```

Authoring API (all validated, errors name the bad value):

```killer
hero.joint(parent, name, x, y, z)          // new pivot node
hero.skin(part, joint_a, joint_b, y0, y1)  // smooth weights
                                           // along mesh local Y
hero.ik_plant(clip, time, limb, reach, direction)
  // limb: left_leg|right_leg|left_arm|right_arm; reach in
  // scene units from the limb pivot, direction radians from
  // straight-down toward forward. Two-bone IK writes the
  // upper+lower joint keys so foot/hand lands on target.
```

Demo: `examples/skinning_demo.killer` (Sai bend + IK foot
plant, PremiumBoy full-body + bend). Honest limits: two
joints per mesh (no 4-bone chains yet), head/arms do not
follow Chest/Hips translation (flat hierarchy — key Head
with Hips), skinning is CPU LBS in the renderer collect
pass, no muscle/pose-space correctives beyond the bulge.

## Phase 4 Skin/Hair + Welding + Profiles

Vertex welding (`Mesh::weld`, boundary-edge metric) on SDF
human surfaces, isotropic cubic SDF cells, skin SSS 0.72 +
pores, hair strand locks, and male/female profiles:
`hero.human(..., "continuous", "female")` — narrower
shoulders/arms, wider legs/hips, softer jaw, longer hair.
Red boy: narrower tee behind open plaid, slimmer sleeves,
beanie band, smaller skin hands; SAI letters bolder; knee
armor shells instead of gold balls.

## Phase 5 Costume/Cloth + Phase 6 Locomotion

Premium shirt fronts are folded drape cloth panels (not armor
slabs). `hero.locomotion(clip, "walk"|"run"|"fly"|"fight" [, speed])`
generates procedural keys on Hips/Head/Chest/arms/forearms/
legs/shins using the skinning joints, plus lagged cloth sway
on Cape and shirt fronts. Speed 0.25..=2.5 validated; clip
must be defined first. Demo: `examples/phase5_demo.killer`.

## Fix V3 — checklist pass

Eyelid coverage 0.38 + deeper socket + smaller iris (no shock
face), thin beard with mouth gap, hair strands swept down
(no horns), suit stripes flush texture strips emissive 0.6
(not protruding stick geometry), small belt buckle, shoulders
0.72, abs flat with shallow lines, female proportions
(narrower shoulders, wider hips, thinner neck), PremiumBoy
tee = `Mesh::curved_plane` (white pill/dot deleted).
Demo: `examples/fix_v3_demo.killer`.

## Fix V4 — pipeline rebuild pass

Config values now rebuild geometry: clipped eyelid cap
(coverage 0.38, gaze forward), visible skin neck + low
collar, suit stripes are texture only (stripe geometry
deleted), hero hands with 5 fingers, boy fingers 0.70x
skin-matched, female long hair + sharp star emblem prism,
plaid 4 lines opacity 0.35 + uniform tee, beanie dome
0.92/0.50, curved knee shell + anatomical boot.
Demo: `examples/fix_v4_demo.killer`.

## Neck fix — half correction pass

Visible neck 0.035m class + collar band 0.045m class on both
heroes (was 0.09 over-corrected long skin cylinder, before
that no neck). `Mesh::human_neck` tapered elliptical loft:
flared base blending into traps/collar, narrow under jaw,
ends buried in torso/skull — not a separate cylinder.
Queued half-corrections in same pass: shoulders up + traps
0.45 class, girl hair side/back volume + narrower shoulders,
boy tee equal width to panel edges + small dark-red buttons
+ fingers 0.65 class + beanie dome y 0.58, hero gauntlet
shorter + finger gaps visible.
Demo: `examples/neck_fix_demo.killer`.

## Body shape V2 — full values, visible silhouette

User: half correction invisible. Full waist 0.165 class
(factor 0.94, abs/oblique/lat/pelvis move with it — measured
waist band +12% vs legacy in test), thighs 0.78 full with
taper 0.55, thigh armor slimmer, girl leg radius 0.92.
Girl cape narrowed (0.34/0.46 class, back -0.06), Sai navy
lighter + `studio.cinematic(1.25)`, red boy tee curve
0.035/width 0.17, red cap, buttons 0.005.
Demo: `examples/body_v2_demo.killer`.

## Boots + arms — half correction, visible

Boots height 0.28 / shin radius 0.062 / foot length 0.27 /
knee pad 0.035 class (half correction: shin armor shorter +
slimmer, boot shaft shorter, foot longer+narrower, knee shell
smaller — legs no longer shin-guard dabbalu). Arm blend 0.018
class (elbow dip filled, SDF blend up), gauntlet top radius
forearm*1.05 class overlapping the elbow. Girl head 1.10 half
(1.05), hair side/top/back volume, neck radius 0.045 class.
Red boy tee curve 0.018 half + width 0.19, shirt panel
thickness 0.010, sleeve radius 0.055 class. Sai brows 0.005,
mustache thickness 0.007 / width 0.055 class.
Demo: `examples/boots_arms_demo.killer`.

## Hands + gauntlets — human proportions

Hero glove is `Mesh::human_hand` (generic engine mesh):
flat palm slab longer than wide (not a ball), knuckle
shelf, thenar mound, wrist taper buried in the gauntlet,
four two-segment tapered fingers with visible gaps and a
slight relaxed curl (middle longest, pinky shortest,
index on the thumb side), thumb reaching mid-index.
Glove color suit*0.78 (was dark 0.58, black-on-black).
Gauntlet is `Mesh::gauntlet_shell`: flared cuff tapering
steadily to a rounded wrist end, elliptical section
following the forearm (radii 1.24/1.22/0.94 arm_r, length
0.42 arm_len), with gold cuff + wrist trim bands.
Premium/kid/jacket hands unchanged.
Demo: `examples/hands_gauntlets_demo.killer`.

## Boots V2 — FULL values, visible

Boots height 0.28 / shin radius 0.062 / knee pad 0.035 /
arm blend 0.018 applied in FULL (half correction read as
unchanged): shin armor is now a SHORT front guard
(0.16 leg_len, radii 0.92/0.84/0.66 leg_r, offset to shin
front) so navy calf suit shows around and below it; boot
shaft short+slim (0.030t, 0.74 leg_r) with a bigger longer
foot (shoe_upper 1.22r, scale z 1.42, sole 0.165t); knee
disc small+flat; thigh shell shorter; arm SDF blend
1.05 radius, elbow filled. Girl head 1.10 FULL, hair
side/top/back volume FULL + front strand layer. Red boy
tee narrower, curve flat-ish, recessed; shirt panels wrap.
No `hero.rebuild()` call exists or is needed: `hero.human`
regenerates every mesh from the builder values on each
render — changing values in the human builder IS the
rebuild. Demo: `examples/boots_v2_demo.killer`.

## Boots Mid — middle values, donut gone

User review: V2 full values overshot (boot only foot,
gold donut rim, knee dot). Middle values now: height
0.36 / shin 0.076 / calf 0.082 / ankle 0.055 / taper
0.72 / rim height 0.008 radius calf*1.02 / knee pad
0.042 y_offset 0.035. Shin armor is a continuous boot
body ankle->calf (0.30 leg_len, radii 1.00/0.94/0.72
leg_r, wraps calf), rim is a thin gold trim at its top
(not a separate thick cylinder), boot shaft longer
(0.055t, 0.74 leg_r) meeting the boot body, knee pad
bigger and anchored on the knee. Search: `boots.height`
/ `boots.shin_radius` / `knee_pad.radius` occur 0 times
in source — no config struct, values live once in the
human builder, nothing overwrites them.
Demo: `examples/boots_mid_demo.killer`.

## Feet Fix — solid toe, dark sole, thin gauntlet rim

User gave Sai 7/10 after Boots Mid. Feet: solid rounded
toe cap (toe_roundness 0.65) + vamp + heel mass welded
into Mesh::boot, hero shoe uses hero_armor solid material
(no wireframe/pattern look), sole thickness 0.022 class
dark #14141A, foot_y_offset -0.010 ground contact. Arms:
gauntlet top forearm*1.04 class, rim_height 0.006 thin
gold lines. Girl head 1.10, hair side/top volume up,
neck 0.045 class. Demo: examples/feet_fix_demo.killer.

## Cinematic VFX human pass

`examples/cinematic_human_demo.killer` (100% Killer, existing
CPU renderer, no new crates/wgpu): Sai + Girl + thatha solo
cinematic posters (`studio.cinematic(1.3)` hard key/cyan rim,
`studio.post` bloom/AO) plus a letterboxed blockbuster-grade
DOF/motion-blur movie with emblem energy emitters + burst.
Honest: staged cinematic look over stylized humans, not
photoreal/MetaHuman; GPU renderer, facial topology, hair/cloth
sim remain future engine stages.
