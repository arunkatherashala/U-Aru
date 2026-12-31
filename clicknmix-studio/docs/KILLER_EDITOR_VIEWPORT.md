# K-Studios Editor Viewport UI (Track 1)

Usable editor viewport over the existing systems — no new crates,
no imported code. Rust mechanism in
`crates/killer-core/src/editor_viewport.rs` + commands in
`editor.rs`; camera orbit/pan/zoom/fly/picking/gizmo math reused
from `viewport.rs`; breakdown pass order from
`docs/KILLER_BREAKDOWN.md`; identity/clamp gate from
`planning.rs` (`compare_gate`, clamp `[0.80, 1.30]`).
Content is authored in Killer via `studio.editor("...")`.

Demo: `examples/editor_viewport_demo.killer`
(`cargo run --release -- examples/editor_viewport_demo.killer --frames 2`)
writes `output/editor_viewport.png` (UI preview) + movie frames
through the viewport camera.

## Hierarchy / selection
- `hierarchy.list` — nested outliner rows (`Parent/Child`, depth,
  faces, hidden flag, `*` = selected)
- `hierarchy.select path=Hero/Eye` (or `name=`), `hierarchy.next|prev`
- `hierarchy.visible mode=show|hide|toggle`
- `hierarchy.parent name=Eye parent=Hero`, `hierarchy.unparent`
  (self/subtree parenting rejected; undoable)

## Transform panel
- `transform.get` — `pos / rot(euler deg) / scale / clamp[0.80,1.30] OK|OUT`
- `transform.set x= y= z= rx= ry= rz= sx= sy= sz=` (absolute panel
  fields; `enforce_clamp=true` clamps scale into the planning range,
  otherwise out-of-clamp is reported, never silent)
- `transform.move dx= dy= dz=`, `transform.rotate axis=x|y|z deg=`,
  `transform.scale factor=` (or `sx/sy/sz`), `transform.reset`
- Panel declared as `Panel::Transform` (inspector sliders) in
  `panel_definitions()` for any frontend.

## Gizmo modes + snap
- `viewport.gizmo mode=translate|rotate|scale`
- `gizmo.drag axis=x|y|z|free dx= dy= height=` — applies the active
  mode to the selection using the viewport gizmo math
- `gizmo.snap enabled=true translate=0.25 rotate=15 scale=0.05`

## Camera controls model
- `viewport.orbit|pan dx= dy=`, `viewport.zoom steps=`,
  `viewport.fly forward= right= up=`, `viewport.lens mm=`
- `viewport.view view=perspective|front|side|top`,
  `viewport.frame` (selected), `viewport.frame_all`
- `viewport.pick ndc_x= ndc_y= aspect=` — click selection by ray
  vs object bounds spheres (rotation-ignored bounds, documented)
- `viewport.grid|axes mode=show|hide|toggle`, `viewport.state`

## Breakdown pass toggle
- `viewport.breakdown pass=rig|animation|clay|normals|textures|final`
  (or `pass=cycle`); syncs live shading
  (rig=wireframe, clay/animation=solid, normals/textures=material,
  final=rendered). Exact pass pixels: `studio.breakdown(...)` sheet.

## Identity / clamp gate display
- `identity.card character=Hero require=A,B forbid=C`
- `identity.pin part=Hero x= y= z= scale=`
- `identity.gate score= previous= min_coverage=` — present parts and
  measured pins read from the live hierarchy/transforms, so an
  out-of-clamp scale fails the banner; `identity.show` re-displays.

## UI preview
- `viewport.preview width=1280 height=800` renders toolbar /
  outliner (selection highlighted) / viewport (grid, projected
  bounds, gizmo axes, breakdown tabs, camera readout) / inspector
  (transform fields, clamp, gate banner) from real editor state
  into an RGB buffer (`Editor::render_preview`); the CLI writes
  `output/editor_viewport.png`. VM batch results:
  `editor_breakdown_pass`, `editor_hierarchy_rows`, `editor_gate_pass`.

## Honest gaps
- Preview is a software UI model, not a native window/GPU viewport;
  a desktop frontend still needs to blit it and forward mouse events
  to the same command bus (orbit/pan/zoom/drag/pick already modelled).
- Breakdown toggle switches state + live shading; per-pass beauty
  pixels come from the breakdown sheet renderer, not a live pass view.
- Picking/framing bounds ignore node rotation (approximation).
- No multi-select, rename, or drag-reparent gesture yet.
