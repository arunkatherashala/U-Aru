# Killer poster camera (roadmap step 6)

Framing/composition for hero, team and face-off posters,
authored in Killer instead of hardcoded in the engine. Before
this, every poster used a fixed camera (solo: orbit -0.04 rad,
radius 6.9, fov 36; team: radius 9.4, fov 38), so a wide team
overlapped in the middle and a tall scene could not be framed
like its reference picture.

**Back-compat:** framing applies to the **next poster only**
and then resets. Every field is optional — unset fields keep
the built-in framing, and a poster with no camera calls before
it renders byte-identically to before step 6.

## API

```killer
// Orbit around the look-at target: yaw/pitch in degrees
// (0, 0 = straight-on, eye-level), optional distance and
// vertical fov in degrees.
studio.poster_camera(-3, 4)
studio.poster_camera(38, 16, 8.5, 32)

// Auto-frame: fit the whole cast's world bounds in frame with
// this margin (fraction of the frame, 0..=0.45) on every side.
// Target becomes the bounds center unless poster_target is set.
// An explicit distance in poster_camera wins over the fit.
// (studio.poster_fit(margin) is an alias.)
studio.frame_all(0.05)

// Look-at target in world units.
studio.poster_target(0, 1.8, 0)

// Subject offset in frame fractions (-0.5..=0.5 each):
// +x moves the subject right, +y moves it up. Use for
// headroom/floor balance. Shift eats into the fit margin on
// its axis, so a fitted cast never clips.
studio.poster_shift(0, -0.04)

studio.team_poster("fruit_heroes.png", "team")
```

Ranges are validated as script errors: yaw -180..=180,
pitch -60..=60, distance 0.5..=80, fov 10..=90,
margin 0..=0.45, shift -0.5..=0.5.

## How fit works

`frame_all` computes the world-space bounds of every visible
mesh in the poster scene (the studio floor disc is excluded —
it is set dressing, not subject), then solves the camera
distance so every bounds corner projects inside the frame with
the authored margin, for the poster's aspect ratio and fov.
Deterministic: same scene + same calls = same framing.

Honest limits: bounds are axis-aligned boxes, so rotated or
diagonal parts frame conservatively (a little extra margin).
Fit frames the cast as posed for that poster; it does not
rearrange characters — spread/stagger them with `place(x, z)`
in Killer if faces overlap. Poster size/aspect is still fixed
at 1440x1080.

## Examples

- `examples/fruit_heroes.killer` — team spread wide with depth
  stagger + `frame_all(0.03)`: all four heroes visible,
  watermelon front-center instead of hidden.
- `examples/reference_scene.killer` — `frame_all(0.04)` +
  shift: mech towering behind, cat front-left, philosopher
  center-left, crystal front-right, floor near the bottom,
  matching the reference picture's composition.
- `examples/camera_demo.killer` — same cast three ways:
  built-in default, authored orbit, fit + shift.

## Poster size (equal pass 1)

```killer
studio.poster_size(1200, 1200)  // square, next poster only
studio.team_poster("scene.png", "#ECECEC")
```

Output pixels for the next poster only, then resets to
1440x1080. Integer 256..=4096 per side, validated.
