# Killer colors: palette names + custom hex

Anywhere Killer accepts a color name, it also accepts a custom hex
color. Hex values are authored sRGB, the same as palette colors.

```killer
hero.part("Hero", "Body", "sphere", 0.5, "#3E7C3A", 0, 1, 0)
hero.part("Hero", "Eye", "sphere", 0.1, "#F2C230", 0.2, 1.3, 0.45)
hero.config("skin", "#F0B48C")
studio.model("Rock", "box", "#8A8F98", 2, 0.5, 0, 1.0)
```

- Forms: `"#RRGGBB"` and short `"#RGB"` (each digit doubles, so
  `"#36C"` is `#3366CC`). Case-insensitive.
- Palette names (`"melon"`, `"toga_blue"`, `"cream"`, ...) keep
  working exactly as before.
- Bad hex (`"#12"`, `"#GGGGGG"`) and unknown names are script
  errors with a clear message — never a silent grey fallback.

## Backdrops

`studio.background(...)`, `studio.environment(...)`, and the
background argument of `hero_poster` / `team_poster` /
`faceoff_poster` accept named backdrops (`"purple"`, `"green"`,
`"yellow"`, `"red"`, `"team"`, `"white"`, `"titan"`,
`"apple_king"`, `"dark_king"`, `"dark_castle"`, `"magic_forest"`)
or a custom hex color:

```killer
studio.background("#FFFFFF")   // seamless white cyclorama
studio.team_poster("poster.png", "#F5F5F5")
```

Hex backdrops and `"white"` are **display-exact**: the authored
color reaches the frame unchanged (no filmic tone-mapping, no
vignette), so white renders white instead of grey. The radial
gradient edge is derived from the center color (near-white stays
near-white; saturated colors get a deeper edge), and the floor
still receives the soft contact shadow. Named color backdrops keep
their existing graded look.

See `examples/hex_colors.killer` for a runnable demo.
