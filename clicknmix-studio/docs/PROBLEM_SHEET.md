# K-Studios Problem Sheet — New + Pending

Updated: 2027-01-02 · Base head when created: `0db8d40` (verified live before push)

## One studio

**Decided by Sai:** there is one final studio, K-Studios. It is the folder `kore-studio`, and it stays. New features go there or into
the shared `killer-core`, not into the old ClickNMix program. See `K_STUDIOS.md`.

## Working rule (every fix)
0. **Build and draw:** before every push, build K-Studios, run the tests of what changed and draw one film
   (`kore-studio-cli movie examples/watermelon_cape.killer --out DIR --frames 1`). On 2027-01-01 two pushes did not build or could not draw.
1. **Pull first:** verify live `main` head and read remote file versions before editing. Local tree may be behind — never snapshot-push stale files over external work.
2. **One fix:** one character / one variable per pass, scale clamp [0.80, 1.30], change ≤ 0.10 per step, locks untouched.
3. **Proof:** clean rebuild, before/after identical framing, pixel-diff heatmap. Near-zero diff = fix did not apply, do not present.
4. **Update this sheet in the same commit:** move fixed item to DONE with commit SHA, queue exactly one next fix.
5. Honest scores only — never above Sai's verdict. Killer-only: `.killer` content, Rust engine only, everything on `main`.

## NEW / NEXT (queued, in order)
| # | Problem | Status | Next fix |
|---|---|---|---|
| N1 | Banana gi panels are flat slabs, not wrapped cloth | OPEN — Banana overall 69% | Gi wrap: soft wrapped V panels |
| N2 | Banana tongue still pink oval, grin bottom not filled | OPEN | Tongue shape inside D-cavity |
| N3 | Banana tip left edge straight diagonal, stem small | OPEN | Curved tip edge + stem size |

## PENDING (known, not started)
| # | Problem | Status / blocker | Next step |
|---|---|---|---|
| P1 | Fruit heroes below 100% match (Watermelon / Grapes / Strawberry; Banana 69%) | OPEN | One character at a time, plan + scorecard each |
| P2 | 17 warriors ~66–73% of references | OPEN | Sculpted torso integration, per-warrior mouths |
| P3 | JS zip at repo root (`clicknmix-project_0_g3bs.zip`, `e328b23`) breaks Killer-only | DECISION PENDING (Sai) | Delete (recommended) or port named behavior |
| P4 | `kore-studio/` merged into `main` | DECIDED (Sai): it stays, it is K-Studios | None |
| P5 | `benchmark_report.json` contains `NaN` (invalid JSON) | OPEN | Fix writer, regenerate |
| P6 | 3 debug overflow bugs: carve, crystal refraction, trim/cloth (release wraps silently) | OPEN — release blocker | `saturating_add` fixes + debug tests |
| P7 | No native MP4/audio mux; Episode 1 voice unresolved | OPEN | Native export + voice tool choice |
| P8 | Editor has no native window / shaded preview | OPEN | Native window pass |
| P9 | Raster is GPU-ready architecture, not real GPU execution | OPEN | Real GPU backend |
| P10 | K-Studios `.killer` DSL does not run on real Killer language runtime | OPEN — biggest proof lever | Runtime migration plan |
| P11 | Branch audit deep levels unverified (GitHub 429 stopped walk; 45 sub-branches, examples proven subset of main) | OPEN | Resume slow walk, `killer/` dirs first |
| P12 | Killer CI macOS job got no runner (head `972de89`; Ubuntu/Windows/Lint PASS) | OPEN | Rerun macOS job only (Sai choice) |
| P13 | ClickNMix promotion blocked: Instagram/Facebook not connected, caption approval pending | BLOCKED | Connect accounts + approve exact caption; daily schedule proposal ready |

## DONE (recent, with proof)
| Commit | Fix | Result |
|---|---|---|
| `5785a03` | Planning gate: pre-build plan + scorecard in K-Studios | Banana plan, overall 64%, tests 315/315 |
| `ad3dc22` | Banana face: brown iris, oval eyes, thick brows, D-grin | Face 58→65%, proof PASS 1.96% |
| `72cac9a` | Banana mouth grin: teeth band arc, dark D-cavity | Face 65→68%, proof PASS 1.17% |
| `802f3b3` | Banana silhouette: taller/narrower, gi lower, grin clear | Silhouette 60→64%, proof PASS 13.48% |
| `0db8d40` | Banana tip: curved tapered tip, brown stem end | Silhouette 64→67%, overall 69%, proof PASS 1.63% |
