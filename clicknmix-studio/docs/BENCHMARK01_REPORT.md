# K Studios Benchmark 01

Fixed production scene built through the editor command bus (same commands Killer scripts send via `studio.editor(...)`).

| Check | Result |
|---|---|
| Heroes | AppleKing, WatermelonTitan |
| Villain | DarkKing |
| VFX effects (6) | solar_sword, void_portal, lightning, energy_shield, shockwave, energy_beam |
| Cameras (3) | Wide 24mm, HeroClose 50mm, VillainClose 85mm |
| Editor commands executed | 49 |
| Editor objects / scene nodes | 18 / 1285 |
| Total faces | 313766 |
| Screenplay | 2 scenes, 15 dialogue words |
| Animatic | 8.0s |
| Continuity shots | 2 |
| Crowd agents | 24 |
| Assets registered | 6 |
| Comp graph nodes | 4 |
| Scene graph nodes (saved 1523 bytes, checksum round-trip) | 19 |
| Mesh quality | degenerate 0, non-manifold 1130, UV errors 0 |
| Render | 960x540 CPU in 1731 ms |
| **Gate** | **PASS — L2 integrated** |

Honest limits: CPU renderer (no GPU device in this VM), characters are framework-procedural (not sculpted), dialogue is screenplay text (no recorded audio/lip-sync in this scene), comp graph validated but final grade still uses renderer film look.
