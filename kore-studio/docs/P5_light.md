# P5 light: lighting, camera lens and particles: pre-registered acceptance tests

Written and committed BEFORE the code. Targets are not changed afterwards; a missed target is reported as missed.
Numbers are measured with a release build on the development machine (Intel Arc 140V), default adapter unless stated.
"Linear value" is the picture before exposure and tone curve. Unit: linear value 1.0 = 100 cd/m2.

| Id | Test | Pass condition |
|---|---|---|
| L1 | Point light on a matte plane | rendered linear value against `lumens / 4 pi x cos / d2 x colour / pi / 100` at 20 or more places: relative error <= 2% |
| L2 | Highlight | rendered value of a rough and a glossy surface against the GGX formula computed separately in 64 bit: relative error <= 3% where the value is above 0.01 |
| L3 | Spot light | full strength (`lumens / pi` candela) inside the inner cone (<= 2%), exactly 0 outside the outer cone, monotone in between |
| L4 | Area light | diffuse light of a rectangle against a numeric integral over its surface: relative error <= 3% |
| L5 | Colour temperature | luminance 1 within 1e-3 from 1,700 to 25,000 K; red / blue falls strictly with temperature; 6,500 K within 5% of white |
| L6 | Shadow acne and bias | plane lit from 90 down to 15 degrees by a spot, a point light and a cascaded sun: with shadows on, at least 99.9% of the lit pixels stay within 2% of the picture with shadows off; the shadow of a box standing on the plane starts within 0.04 m of the box |
| L7 | Soft shadows | the width of the shadow edge grows with the size of the light and with the distance between caster and floor |
| L8 | Cascades | in a scene 200 m long the shadow edge of a 1 m box near the camera is at least 2 times sharper than with one map, and at the same place (<= 0.1 m) |
| L9 | Light from the sky | irradiance formula against a numeric integral over the hemisphere: <= 1% for 100 directions; the rendered plane agrees within 2% |
| L10 | Exposure and old projects | +1 stop gives the same picture as doubled lamps (<= 1 of 255); all 300 frame hashes of the battle film (640x360) are the same as before this work package |
| L11 | Light budget | with more than 8 lights the 8 strongest are used, the rest is counted; the choice does not depend on the camera |
| D1 | Circle of confusion | function against the thin-lens formula in 64 bit for 1,000 random lenses: <= 1e-4 relative; focal length and sensor to view angle and back: <= 1e-4 |
| D2 | Blur in the picture | a small bright disc out of focus gets the predicted diameter within 15% at 3 distances; at the focus distance the picture differs from one without depth of field by <= 2 of 255 |
| D3 | Focus puller | a `focus` track moves the sharp plane: near object sharp and far one blurred at the start, the other way round at the end |
| D4 | Motion blur and vignette | the streak of a bright dot under a panning camera has the predicted length within 15%; corner / middle brightness equals the cos4 law within 2% |
| P1 | Determinism | same seed: same picture hash in any order of times and in two processes; another seed: another picture |
| P2 | Forces | positions under gravity, wind and drag against the closed formula (<= 1e-4 relative) and a fine step-by-step integration (<= 1%); no particle ever below the plane; bounce heights fall |
| P3 | Recipes | fire, smoke, sparks, magic burst, dust, rain and explosion come from `.killer`, load, and show particles; life, size and colour curves have the written values at start, middle and end |
| P4 | Drawing | additive and alpha sprites give the computed blend (<= 2%); a sprite cut by a floor fades instead of ending in a hard edge |
| K1 | Text round trip | 200 random projects with the new lights, lenses, look and emitters: text -> project -> text byte-identical, project bit-identical; every mistake names its line, misspelt names get a suggestion |
| K2 | Old examples | the 6 examples keep their digests (compat test unchanged) |
| K3 | Undo | the random undo / redo test (C5) includes the new kinds of light, lens and emitter |
| R1 | Speed | 100,000 particles, 8 lights (shadows from 2 point lights and 3 spots) and 100k triangles, 1920x1080, random times: pose + draw + GPU wait median <= 33.3 ms, p95 <= 50 ms |
| R2 | Scrub latency kept | C10 of P3 unchanged: median <= 16.7 ms, p95 <= 25 ms |
| R3 | Demo | 6 s night shot (spot, fire with a point light, smoke, rack focus, explosion), 1280x720, <= 0.5 s per frame, AVI written; two processes give the same 180 hashes |
| Q1 | Quality gate | all 178 existing tests pass; clippy `-D warnings` and fmt clean for `studio-*` |
| A1 | App | runs >= 5 s without panic with the demo; lights, lens and particles can be edited in the window; screenshots in `docs/screens/` |

Methods, stated in advance:

- Area light: exact diffuse polygon formula; highlight with a representative point, not LTC tables.
- Motion blur: from the camera's movement only, not from moving objects.
- Particles do not cast shadows. Smoke is lit by the lamps, without shadows on it.
- An existing test that lists every animatable property may change its count when properties are added; nothing else in it.

Out of scope: volumetric light, global illumination, fluid simulation, reflections of the scene.
