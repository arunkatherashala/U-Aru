# Animation 01 — Watermelon HeroIntroduction

Actual Killer syntax/API (not proposed pseudo-syntax):

```killer
melon.clip("hero_introduction", 6.0)
melon.key("hero_introduction", "Body", 0.75, 0, 0.05, 0, 0, 0.22, 0.01)
melon.key_scale("hero_introduction", "Body", 0.75, 1.015, 1.025, 1.015)
melon.key("hero_introduction", "LeftArm", 3.35, 0, 0.24, 0, 0, 0, 0.74)
```

Sequence (6s): idle breathing (0–1.5) → crouch + arms rise
(1.5–3.0) → flex both biceps with overshoot pump (3.0–4.2) →
turn to camera + confident smile (4.2–5.0) → return idle (5–6).

- Interpolation: smoothstep ease + quaternion slerp (`Track::sample`).
- Facial: `FacialController` determined → happy (smile 0.95)
  smoothstep lerp 4.2–5.0s, gaze settles on camera.
- Secondary motion: lagged `SashTail0/1` + `Stem` follow-through keys.
- Validate: `cargo run --release -p killer-cli -- --hero-introduction`
  renders 12 frames + gate report in `output/hero_introduction/`.

Honest limits: baked flex anatomy (rotation/offset on procedural
sphere masses, not skeletal muscle deformation), head turn is body
yaw (no separate neck/head bones yet), facial is part-transform
blendshape approximation, CPU renderer. Not Pixar quality yet.
