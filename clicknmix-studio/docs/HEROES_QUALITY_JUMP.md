# K Studios — Heroes Quality Jump (SDF sculpt + studio framing)

Sai: "Your trying but we ate too far fix cheyu" — major jump attempt,
visual test iterated 6 renders, fix each time it did not look good.

## Root causes found
1. Portrait poster (1080x1350) + distant camera (8.6): hero filled
   only ~47% of frame height. Reference heroes fill ~85%.
2. Horizon line: depth fog fogged the studio floor but not the
   backdrop; DOF blurred backdrop but not floor. Both redrew the
   horizon edge over the seamless cyclorama.
3. Muscle masses were intersecting spheres with visible creases.
4. Bloom threshold 0.78 made white gloves/teeth glow with streaks.

## What changed
- **SDF smooth-union sculpt mesh** (`Mesh::sdf_blobs`): ellipsoid
  blobs fused with polynomial smooth-min, marching tetrahedra,
  gradient normals, spherical UVs. One continuous sculpted surface.
- **Killer API** `hero.sculpt(parent,name,color,smooth, blobs...)`
  and `hero.part_pos(name,x,y,z)`.
- Watermelon: body, upper arms, forearms+fists, thighs+calves,
  sash ring, wristbands are now sculpt meshes. Poster pose fists
  out at shoulder height (reference pose), rounder body, bigger
  mouth/shoes, yellow-green melon color.
- Posters landscape 1440x1080, solo camera 6.9 eye-level: hero
  fills frame like reference.
- Seamless cyclorama: floor shaded with the exact backdrop
  gradient function; depth fog + DOF disabled in studio scenes.
  Horizon-step regression test added.
- Bloom threshold 0.88 / strength 0.22; studio ambient 0.34,
  key 1.18 for modeling; mouths wider smile shape all heroes.

## Evidence
- output/heroes_jump_before_after.png
- output/heroes_jump_side_by_side_reference.png (ref left, ours right)
- output/heroes_jump_sheet.png (all 4 heroes)
- Tests: 184 pass (147+19+18), incl. sdf_blobs + horizon tests.

## Honest limits
Still far from reference/Pixar range. Sculpted SDF masses are
smoother than sphere clusters but not sculpted anatomy: arms read
as smooth tubes, belt as a sausage ring, mouth flat, eyes cartoon
flat, legs partly hidden, no painted textures, CPU renderer, no
GPU in VM. Framing/seamless backdrop now match reference style;
character sculpt quality is the remaining big gap. Next: true
sculpted mesh authoring + painted textures + GPU on Sai's machine.
