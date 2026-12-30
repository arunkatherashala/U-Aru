# TitanX — Original Superhero (K Studios)

Original character authored in actual Killer syntax:
`killer/characters/titanx.killer` using
`titan.part(parent,name,shape,size,color,x,y,z)`, `part_scale`,
`part_rot`, `part_finish`, `titan.clip(name,seconds)`,
`titan.key(clip,node,time,x,y,z,rx,ry,rz)`, `titan.key_scale(...)`.
Example movie: `examples/titanx.killer`.
Validation: `cargo run --release -- --titanx-motion output/titanx_motion`

Design: muscular humanoid, navy suit, electric-blue X energy core,
silver belt/gauntlets, dark cape with blue trim, translucent energy
aura (shell + rings + particles, new `aura` finish + Titan palette +
`titan` backdrop in killer-vm). No copied hero.

Clips: breathe (chest scale + cape/aura pulse), transformation
(aura grows, arms raise, core pulses), hero_entrance (drop-in landing),
power_punch (windup + forward punch), walk (in-place cycle),
jump_land (crouch/airborne/land). Expressions via FacialController
(happy/determined/angry/surprised) in validation frames.

Gate PASS, 177 tests. Honest limits: procedural sphere-mass anatomy
(not sculpted), rigid cape panels (no cloth sim on this character),
aura shell/rings (no fluid volumetrics), facial part-transform
approximation, CPU renderer. Stylized prototype, not Marvel quality yet.
