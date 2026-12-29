# Killer cloth + hair/beard (roadmap step 5)

Authored cloth and spiral curls for Killer part characters —
toga/tunic drapes with folds, woven Greek-key trim, beard/hair
curl rows — without hundreds of baked sphere/box parts.

**Honest limit:** this is *authored* folds, not cloth
simulation. The fold wave is fixed in the geometry and follows
the part transform/animation; it does not react to wind, body
collision, or gravity changes. Same for curls: sculpted spiral
clumps, not strand simulation.

## Drape shape + finish

```killer
hero.part("Phil", "Toga", "drape", 1.15, "#4E72A8", 0.42, 1.78, 0.62)
hero.part_scale("Toga", 0.62, 1.25, 1.0)
hero.part_rot("Toga", 0, 0, -0.38)
hero.part_finish("Toga", "drape", 5)   // fold count 1..=24
```

The `drape` shape is a folded panel (width = size, height =
size * 1.25, 6 folds by default) with real hem thickness,
folds deepening toward the free edge and a scalloped hem.
The `drape` finish adds fabric sheen (fresnel rim in the
cloth color), fold-valley AO, and weave noise. Pass the fold
count you scaled for so the AO phase matches the geometry.
Use it for togas, tunics, capes, sashes, headband tails.

## Woven trim bands

```killer
hero.part_finish("Toga", "trim_meander", "#EAD9AE", 5)
hero.part_finish("Cuff", "trim_checker", "#4E72A8", 8)
hero.part_finish("Sash", "trim_stripe", "#F2C230", 6)
```

`trim_meander` (Greek key), `trim_stripe` (double stripe) and
`trim_checker` draw a two-tone woven border in the UV v-edges
of the part — hem and top edge on drape/box/cylinder parts,
top/bottom bands on spheres. Params: trim color (palette or
hex) and repeats around u (1..=64). Apply after the cloth
finish; trim only sets the band, it keeps the cloth shading.

## Curls

```killer
hero.curls("Phil", "Beard", "#B4BAC2", 9, 0.12,
           0.0, 2.90, 0.14, 0.44, 0.10, 2.2, 2.75)
hero.part("Phil", "Curl", "curl", 0.3, "#B4BAC2", 0, 3.4, 0)
hero.part_finish("Curl", "curls", 0.9)
```

`hero.curls(parent, name, color, count, radius, cx, cy, cz,
rx, ry, sweep [, turns])` instances `count` spiral curl
clumps along a front arc (0 = +Z, sweep in radians) merged
into **one part** — beard fringe, hair cap, mane rows. Each
clump is a tight ringlet facing outward (spiral disc toward
the viewer, like sculpted Greek curls) with groove shading
between windings and per-curl tint variation. Edges droop
by `ry`; deterministic jitter keeps rows hand-sculpted, not
stamped. Count 1..=200, radius 0..=1, sweep 0..=6.3,
`turns` 0.5..=5 (default 2.75; 1.5 loose wave, 4+ tight
corkscrew); invalid values are script errors. The single
`curl` shape + `curls` finish covers one-off clumps — pass
the groove-shade param (`part_finish(name, "curls", shade)`,
0..=1.5) only on `curl` geometry; beard/hair base spheres
with the plain `curls` finish stay unbanded.

Demo: `examples/cloth_demo.killer` (drape panels with meander/
stripe trim, checker cuff, beard + hair curl rows). The
philosopher in `examples/reference_scene.killer` uses all of
it: tunic/toga drapes with Greek-key trim, curl beard/hair.
