# P5 character rigging: pre-registered acceptance tests

Written and committed BEFORE the code. Targets are not changed afterwards; a missed target is reported as missed.
Numbers are measured with a release build on the development machine, on the default GPU adapter unless stated.
"Length" is the length of the bone chain or of the test body.

## Design

- A bone is a group node of the scene. Gizmo, inspector, undo, auto-key, tracks and clips work on it as on any node.
- A rig (`project.rigs`) names the bones, holds their rest pose, limits, IK chains, poses and skins. IK targets and
  poles are nodes too.
- Every shown frame: tracks give the pose, then IK turns the chains, then skins bend their meshes. The film uses the
  CPU path; the viewport may use the GPU path.
- Rigs, weights, IK, poses and cycles are Killer text. The numbers of walk, run and jump are a `.killer` file.

## Tests

| Id | Test | Pass condition |
|---|---|---|
| R1 | Skinning | a cylinder bent at a joint by 0 to 150 degrees against formulas in double precision: linear blend and dual quaternion positions within 1e-5 of the length, normals within 1e-3; at 90 degrees the middle ring shrinks to cos 45 degrees with linear blend and keeps its radius within 1e-3 with dual quaternions |
| R2 | Weights | automatic weights of 100 random skeletons and meshes: at most 4 per vertex, none negative, sum 1 within 1e-6, no NaN, also with bones of length 0 and vertices on a bone; a leg has no weight of the other leg; bad weights in a file are refused |
| R3 | Two-bone IK | 10,000 random chains and targets: a target in reach is met within 1e-4 of the length; one out of reach is reported with the missing distance (within 1e-3 of the length) and the chain points at it; the knee lies on the side of the pole |
| R4 | Chain IK | 1,000 random chains of 3 to 8 bones, for FABRIK and for CCD: at least 99 % of the targets in reach are met within 1e-3 of the length; every result says truthfully whether it was met; with limits no joint leaves its limits by more than 1e-3 rad; no NaN |
| R5 | FK, blend, look-at | IK/FK blend 0 gives the FK pose bit for bit, 1 the IK pose, between them it is continuous; look-at points within 1e-3 rad when no limit stops it |
| R6 | glTF skins | joints, weights and inverse bind matrices of a generated file: skinned vertices within 1e-5 of the glTF formula in double precision, at rest and posed |
| R7 | Killer text | 200 random rigged projects: text -> model -> text byte-identical and the model equal; save and load too; at least 25 mistakes are explained with their line; cut and shuffled text never panics |
| R8 | Undo and redo | 200 random sequences of 60 edits, rig edits included: undo all gives the first project, redo all the last; a refused edit changes nothing; deleting a bone node leaves no dangling link |
| R9 | Poses and retargeting | a pose keyed in a clip gives its angles within 1e-5; two clips blend as computed by hand; a clip moved to a skeleton of the same proportions gives the same picture of bones within 1e-5; with other proportions the turns away from rest agree within 1e-4 and hip movement scales with leg length |
| R10 | Cycles | walk, run and jump from `.killer`, for 3 settings each: first and last pose agree within 1e-4; a standing foot slides at most 0.01 m on the ground during its stance; no foot goes deeper than 0.01 m; the leg IK meets its target in every frame; walk always has a foot on the ground, run has a flight phase, a jump reaches its height within 5 % |
| R11 | Determinism | the 5 s test shot rendered by two processes gives the same SHA-256 for all 150 frames; poses asked for in random order are bit-identical |
| R12 | CPU speed | 50,000 vertices with 4 influences: linear blend median <= 4 ms, dual quaternion median <= 8 ms; whole frame (pose, IK, skin, upload, draw at 1920x1080, GPU wait) median <= 16.7 ms, p95 <= 25 ms |
| R13 | GPU path | the same 50,000 vertices: whole frame median <= 8 ms, p95 <= 16.7 ms; picture against the CPU path at least 40 dB PSNR |
| R14 | App | headless test with the real window: choose a bone, turn it, undo, change an IK blend, add a pose key, make a cycle; the app runs >= 5 s without panic with the test character; screenshots in `docs/screens/` |
| R15 | Quality gate | the 178 existing tests pass; the 6 old examples keep their digests; clippy `-D warnings` and fmt clean for `studio-*` |

## Out of scope

Weight painting, muscle and cloth simulation on rigs, morph targets, facial rigs, motion capture import, retargeting
between skeletons with different bone names or a different hierarchy.
