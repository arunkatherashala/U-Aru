# Reference Clean-Vinyl Pass (Rumi, verified run)

Reference range: glossy 3D fruit heroes — big eyes, muscular limbs,
sneakers, clean studio gradient (user reference photos 2026-12-28).

Change: STYLIZED profile now scales micro albedo variation, normal
perturbation and roughness noise by profile detail, so heroes read
clean vinyl like the reference instead of grainy. CINEMATIC/ULTRA
keep full surface detail. Compiler warnings fixed (7 -> 0); duplicate #[test] removed (was double-counted).

Verified by running (rebased onto 4ac984a): cargo test --release
269 passed (core 190, render 32, vm 47), 0 failed. No JS app in
latest tree (Rust only). Rendered fruit_heroes posters 1440x1080
and team 1920x800 and compared visually with reference.

Honest gaps vs reference: mouths still flat decals, hands blocky,
grape mouth/teeth weak, strawberry seeds read as yellow dots,
banana open hand flat, no true sculpted anatomy / GPU SSS.
Close in silhouette/color/eyes/sneakers/studio; not yet reference
range in face/hands/surface smoothness.
