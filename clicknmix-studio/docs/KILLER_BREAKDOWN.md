# K-Studios Breakdown Passes

VFX-breakdown order, native in Killer/K-Studios (concept from
breakdown reels; no outside code/stack):

```killer
studio.breakdown("grapes_breakdown.png", grapes, "poster", "#9B30FF")
```

One call renders a labelled 3x2 sheet plus one PNG per pass
(`grapes_breakdown_rig.png`, `_animation.png`, `_clay.png`,
`_normals.png`, `_textures.png`, `_final.png`). Panel size
comes from `studio.poster_size(...)` before the call
(default 540x675); framing from `studio.poster_camera/target`.

| Panel | What it proves | Source |
|---|---|---|
| RIG | topology + authored bones | depth/normal wireframe edges + `bone:<name>` hierarchy overlay (yellow segments, white joints). No rig authored = wireframe only, never fake bones |
| ANIMATION | clip motion | onion skin: clip samples at 0.38/0.86 of duration tinted red/cyan where the silhouette differs from the 0.62 poster pose, over clay |
| CLAY | form/proportions | untextured grey lambert from captured normals + shadow |
| NORMALS | surface direction | captured world-normal pass |
| TEXTURES | albedo + UVs | unlit textured albedo with UV-checker modulation; raw UV pass also captured (`RenderPasses.uv`) |
| FINAL | beauty | the normal rich/cinematic render |

Already in the engine before this pass: skeletal rig
(`hero.bone/bind/bone_key/rig_humanoid`, IK, LBS skinning),
animation clips/layers/facial, procedural UV textures +
albedo pass, normal/depth/shadow/emission passes, beauty.
Added here: clay, rig-wireframe+bone overlay, texture/UV
passes, animation onion-skin, labelled breakdown sheet, and
the `studio.breakdown(...)` Killer API.

Demo: `examples/breakdown_demo.killer` (grapes with rig,
banana wireframe-only).
