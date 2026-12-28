# K Studios Milestone 1 — Watermelon Benchmark

| Test | Acceptance | Result |
|---|---|---|
| Geometry | complete editable character mesh | 74 nodes, 73 meshes, 60360 faces, degenerate 0, UV errors 0; edit PASS |
| Anatomy | defined arms, chest, legs | PASS |
| Materials | procedural watermelon shader | PASS (melon_rind pattern on body+thighs) |
| Face | independent eye/mouth controls | PASS (gaze/smile/jaw/brow move parts) |
| Lighting | professional studio + contact shadows | green cyclorama, CINEMATIC profile, contact_shadow 0.85, GI 0.85 |
| Animation | raise arms, punch, jump | clips present: PASS |
| Consistency | same character across frames | PASS (node/mesh/face counts identical in 12 frames) |

| Frame | Clip | t | Expression | Luma | Clip |
|---|---|---|---|---|---|
| 0 | idle | 0.30 | happy | 0.498 | 1.01% |
| 1 | idle | 1.10 | happy | 0.497 | 1.01% |
| 2 | idle | 1.80 | happy | 0.498 | 1.01% |
| 3 | raise_arms | 0.18 | determined | 0.500 | 0.85% |
| 4 | raise_arms | 0.66 | determined | 0.496 | 0.86% |
| 5 | raise_arms | 1.08 | determined | 0.496 | 0.85% |
| 6 | punch | 0.15 | angry | 0.500 | 0.87% |
| 7 | punch | 0.55 | angry | 0.500 | 0.83% |
| 8 | punch | 0.90 | angry | 0.501 | 0.91% |
| 9 | jump | 0.18 | surprised | 0.497 | 0.66% |
| 10 | jump | 0.66 | surprised | 0.503 | 0.78% |
| 11 | jump | 1.08 | surprised | 0.499 | 0.81% |

**Gate: PASS**

Honest limits: procedural sphere-mass anatomy (not sculpted muscle mesh), CPU renderer (no GPU in this VM), facial control is part-transform blendshape approximation, contact shadow is renderer approximation. Stylized prototype, not Pixar quality yet.
