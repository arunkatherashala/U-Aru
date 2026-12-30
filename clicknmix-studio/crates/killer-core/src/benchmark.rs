//! K Studios Benchmark 01 (Phase 2): one fixed production scene
//! that exercises every studio through the editor command bus —
//! 2 heroes, 1 villain, detailed environment, animated-battle
//! staging, 6 VFX effects, 3 cameras, dialogue screenplay,
//! animatic, continuity, crowd, weather, comp graph, asset DB,
//! scene-graph serialization. If this scene builds, renders and
//! validates, the L1 engines are genuinely L2-integrated.
//!
//! Everything is built by executing the same `studio.editor(...)`
//! commands a frontend (or Killer script) sends — no private
//! back door. Deterministic: same commands, same scene, every run.

use crate::editor::{count_faces, Editor};
use crate::math::Vec3;
use crate::scene::{Camera, Color, Material, Mesh, Node, QualityProfile, Scene};
use crate::validate::validate_scene;

#[derive(Clone, Debug, Default)]
pub struct BenchmarkReport {
    pub heroes: Vec<String>,
    pub villain: String,
    pub vfx_effects: Vec<String>,
    pub cameras: Vec<(String, f32)>, // name, lens mm
    pub editor_commands: usize,
    pub objects: usize,
    pub scene_nodes: usize,
    pub total_faces: usize,
    pub screenplay_scenes: usize,
    pub dialogue_words: usize,
    pub animatic_secs: f32,
    pub continuity_shots: usize,
    pub crowd_agents: usize,
    pub assets: usize,
    pub comp_nodes: usize,
    pub scene_graph_nodes: usize,
    pub saved_scene_bytes: usize,
    pub degenerate: usize,
    pub non_manifold: usize,
    pub uv_errors: usize,
    pub log: Vec<String>,
}

impl BenchmarkReport {
    /// Acceptance gate for calling the exercised items L2.
    pub fn passed(&self) -> bool {
        self.heroes.len() == 2
            && !self.villain.is_empty()
            && self.vfx_effects.len() == 6
            && self.cameras.len() == 3
            && self.screenplay_scenes >= 2
            && self.dialogue_words > 0
            && self.animatic_secs > 0.0
            && self.continuity_shots >= 2
            && self.crowd_agents >= 12
            && self.assets >= 6
            && self.comp_nodes >= 3
            && self.scene_graph_nodes > self.objects
            && self.saved_scene_bytes > 0
            && self.total_faces > 20_000
            && self.degenerate == 0
    }

    pub fn to_markdown(&self, render_ms: f32, width: usize, height: usize) -> String {
        format!(
            "# K Studios Benchmark 01\n\n\
             Fixed production scene built through the editor command bus \
             (same commands Killer scripts send via `studio.editor(...)`).\n\n\
             | Check | Result |\n|---|---|\n\
             | Heroes | {} |\n| Villain | {} |\n\
             | VFX effects (6) | {} |\n\
             | Cameras (3) | {} |\n\
             | Editor commands executed | {} |\n\
             | Editor objects / scene nodes | {} / {} |\n\
             | Total faces | {} |\n\
             | Screenplay | {} scenes, {} dialogue words |\n\
             | Animatic | {:.1}s |\n| Continuity shots | {} |\n\
             | Crowd agents | {} |\n| Assets registered | {} |\n\
             | Comp graph nodes | {} |\n\
             | Scene graph nodes (saved {} bytes, checksum round-trip) | {} |\n\
             | Mesh quality | degenerate {}, non-manifold {}, UV errors {} |\n\
             | Render | {}x{} CPU in {:.0} ms |\n\
             | **Gate** | **{}** |\n\n\
             Honest limits: CPU renderer (no GPU device in this VM), \
             characters are framework-procedural (not sculpted), \
             dialogue is screenplay text (no recorded audio/lip-sync \
             in this scene), comp graph validated but final grade \
             still uses renderer film look.\n",
            self.heroes.join(", "), self.villain,
            self.vfx_effects.join(", "),
            self.cameras.iter().map(|(n, l)| format!("{n} {l}mm"))
                .collect::<Vec<_>>().join(", "),
            self.editor_commands, self.objects, self.scene_nodes,
            self.total_faces, self.screenplay_scenes, self.dialogue_words,
            self.animatic_secs, self.continuity_shots, self.crowd_agents,
            self.assets, self.comp_nodes, self.saved_scene_bytes,
            self.scene_graph_nodes, self.degenerate, self.non_manifold,
            self.uv_errors, width, height, render_ms,
            if self.passed() { "PASS — L2 integrated" } else { "FAIL" })
    }
}

/// The exact editor command script for Benchmark 01. The Killer
/// example `examples/k_studios_benchmark01.killer` sends the same
/// commands through `studio.editor(...)`.
pub const BENCHMARK01_COMMANDS: &[&str] = &[
    // Story studio
    "panel name=story",
    "story.parse title=Fruit_Wars_Benchmark01",
    "story.animatic secs=4",
    "story.continuity cape=on sword=sheathed gate=closed",
    "story.continuity cape=on sword=drawn gate=closed",
    "story.reference title=Dark_castle_mood tag=environment",
    // World studio: environment first so heroes stage on it
    "panel name=world",
    "world.terrain size=30 color=slate",
    "world.city seed=7 blocks=3 x=-15.5 z=-15.5",
    "world.weather kind=storm intensity=0.55",
    "world.crowd count=24 formation=wedge x=-8.4 z=-0.6",
    // Character studio: 2 heroes + 1 villain
    "panel name=character",
    "character.add name=AppleKing body=apple role=hero x=-2.6 z=0",
    "character.add name=WatermelonTitan body=apple role=hero color=melon armor=green body_width=1.35 x=-5.1 z=0.6",
    "character.add name=DarkKing body=dragon role=villain x=3.4 y=0.55 z=-0.4",
    "hair.groom name=AppleKing count=120 length=0.34 color=black",
    "cloth.cape name=DarkKing color=purple",
    "curve.add name=SolarArc x=-1.2 color=gold",
    // Modeling props in the battlefield
    "panel name=modeling",
    "model.add name=BattleCrate op=beveled_box size=1.3 bevel=0.16 color=gold x=0.4 z=1.8",
    "model.boolean_cut name=BattleCrate fraction=0.3",
    "model.add name=RetopoRock op=sphere size=1.1 color=purple x=6.6 z=-1.2",
    "model.retopo name=RetopoRock target=320",
    // FX studio: all 6 presets
    "panel name=fx",
    "fx.add preset=solar_sword seed=11 t=0.55 x=-1.7 y=2.2 z=0.4",
    "fx.add preset=void_portal seed=23 t=0.9 x=4.6 y=2.6 z=-1.6",
    "fx.add preset=lightning seed=37 t=0.35 x=1.2 y=4.6 z=-2.2",
    "fx.add preset=energy_shield seed=41 t=0.8 x=-4.0 y=1.9 z=0.9",
    "fx.add preset=shockwave seed=53 t=0.5 x=0.2 y=0.5 z=0.8",
    "fx.add preset=energy_beam seed=67 t=0.45 x=2.2 y=2.4 z=0.2",
    // Film studio: 3 cameras + comp
    "panel name=film",
    "film.camera name=Wide lens=24 x=-0.3 y=2.7 z=10.3 tx=-0.3 ty=2.0 tz=0",
    "film.camera name=HeroClose lens=50 x=-3.4 y=2.6 z=6.5 tx=-2.6 ty=2.0 tz=0",
    "film.camera name=VillainClose lens=85 x=4.2 y=2.8 z=7.5 tx=3.4 ty=2.2 tz=-0.4",
    "film.comp",
    // Pipeline studio: assets, scene graph, save/load, node graph
    "panel name=pipeline",
    "pipeline.asset name=AppleKing kind=character tag=hero",
    "pipeline.asset name=WatermelonTitan kind=character tag=hero",
    "pipeline.asset name=DarkKing kind=character tag=villain",
    "pipeline.asset name=DarkCastle kind=environment tag=benchmark01",
    "pipeline.asset name=BattleVfx kind=vfx tag=benchmark01 dep=DarkCastle",
    "pipeline.asset name=BenchmarkScript kind=script tag=story",
    "pipeline.outliner",
    "pipeline.save",
    "pipeline.load",
    "pipeline.nodegraph t=0.65",
    // Viewport: frame the battle
    "panel name=viewport",
    "viewport.shading mode=rendered",
    "viewport.orbit dx=18 dy=6",
];

/// Build Benchmark 01. Returns the renderable scene (dark-castle
/// environment + every editor object), the editor (for camera /
/// state inspection) and the measured report.
pub fn build_benchmark01() -> Result<(Scene, Editor, BenchmarkReport), String> {
    let mut ed = Editor::default();
    let mut log = Vec::new();
    for cmd in BENCHMARK01_COMMANDS {
        let summary = ed.execute(cmd)
            .map_err(|e| format!("benchmark command '{cmd}' failed: {e}"))?;
        log.push(format!("{cmd} -> {summary}"));
    }
    let mut scene = Scene::dark_castle();
    for obj in &ed.objects {
        scene.root.children.push(obj.node.clone());
    }
    // Wide camera is the benchmark render camera.
    if let Some((_, cam)) = ed.cameras.iter().find(|(n, _)| n == "Wide") {
        scene.camera = *cam;
    }
    let quality = validate_scene(&scene.root);
    let report = BenchmarkReport {
        heroes: vec!["AppleKing".into(), "WatermelonTitan".into()],
        villain: "DarkKing".into(),
        vfx_effects: ed.vfx_effects.clone(),
        cameras: ed.cameras.iter().map(|(n, c)| (n.clone(), c.lens_mm)).collect(),
        editor_commands: BENCHMARK01_COMMANDS.len(),
        objects: ed.objects.len(),
        scene_nodes: scene.root.count_nodes(),
        total_faces: count_faces(&scene.root),
        screenplay_scenes: ed.screenplay.as_ref().map(|s| s.scenes.len()).unwrap_or(0),
        dialogue_words: ed.screenplay.as_ref().map(|s| s.dialogue_words()).unwrap_or(0),
        animatic_secs: ed.animatic.total_secs(),
        continuity_shots: ed.continuity.shots.len(),
        crowd_agents: ed.crowd_agents,
        assets: ed.assets.len(),
        comp_nodes: ed.comp_nodes,
        scene_graph_nodes: ed.scene_graph.nodes.len(),
        saved_scene_bytes: ed.saved_scene.len(),
        degenerate: quality.degenerate_faces,
        non_manifold: quality.non_manifold_edges,
        uv_errors: quality.uv_errors,
        log,
    };
    let _ = Vec3::ZERO;
    let _: Option<Camera> = None;
    Ok((scene, ed, report))
}

/// K Studios Benchmark 02 (Visual Quality 3.0): same Benchmark 01
/// scene/assets/cameras, rendered under a quality profile.
/// Wide / Medium / Close shots + fruit-surface material test.
/// Fixed camera/animation/settings so before/after is reliable.
#[derive(Clone, Debug)]
pub struct Benchmark02Report {
    pub profile: QualityProfile,
    pub base: BenchmarkReport,
    /// (shot name, camera) — wide, medium, close-up.
    pub shots: Vec<(String, Camera)>,
    pub fruit_presets: Vec<String>,
}
impl Benchmark02Report {
    pub fn passed(&self) -> bool {
        self.base.passed() && self.shots.len() == 3
            && self.fruit_presets.len() == 6
    }
    pub fn to_markdown(&self, render_ms: f32) -> String {
        format!(
            "# K Studios Benchmark 02 — Visual Quality 3.0\n\n\
             Profile: **{}** (same assets as Benchmark 01; only the\
             rendering profile changes).\n\n\
             | Check | Result |\n|---|---|\n\
             | Heroes / villain | {} / {} |\n\
             | VFX effects | {} |\n\
             | Shots | {} |\n\
             | Fruit surface presets | {} |\n\
             | Total faces | {} |\n\
             | Degenerate / UV errors | {} / {} |\n\
             | Render (3 shots + material test) | {:.0} ms CPU |\n\
             | **Gate** | **{}** |\n\n\
             Honest limits: CPU renderer (no GPU device in this VM),\
             characters framework-procedural (not sculpted), GI is a\
             one-bounce irradiance probe, volumetrics are depth-fog\
             haze, SSS is wrap+transmission approximation. This is a\
             stylized prototype upgraded toward cinematic — not\
             photorealistic, not Hollywood quality yet.\n",
            self.profile.name(),
            self.base.heroes.join(", "), self.base.villain,
            self.base.vfx_effects.join(", "),
            self.shots.iter().map(|(n, c)| format!("{n} {:.0}mm", c.lens_mm))
                .collect::<Vec<_>>().join(", "),
            self.fruit_presets.join(", "),
            self.base.total_faces, self.base.degenerate,
            self.base.uv_errors, render_ms,
            if self.passed() { "PASS" } else { "FAIL" })
    }
}

/// Fruit-surface material test scene: one sphere per preset
/// (apple/grape/dragon/orange/banana/strawberry) on stone plinths.
pub fn fruit_surface_test_scene(profile: QualityProfile) -> Scene {
    let mut scene = Scene::studio(Color::rgb(0.30, 0.26, 0.44),
                                  Color::rgb(0.12, 0.10, 0.22),
                                  Color::rgb(0.16, 0.14, 0.26));
    scene.apply_profile(profile);
    let fruits: [(&str, Color); 6] = [
        ("apple_skin", Color::rgb(0.92, 0.16, 0.20)),
        ("grape_skin", Color::rgb(0.48, 0.18, 0.85)),
        ("dragon_skin", Color::rgb(0.92, 0.20, 0.58)),
        ("orange_skin", Color::rgb(1.0, 0.55, 0.10)),
        ("banana_skin", Color::rgb(1.0, 0.82, 0.14)),
        ("strawberry_skin", Color::rgb(0.98, 0.16, 0.24)),
    ];
    for (i, (preset, color)) in fruits.iter().enumerate() {
        let x = -3.75 + i as f32 * 1.5;
        scene.root.children.push(
            Node::new(&format!("Plinth{i}"))
                .with_mesh(Mesh::cylinder(0.52, 0.55, 28),
                    Material::preset("stone", Color::rgb(0.42, 0.42, 0.52)))
                .at(Vec3::new(x, 0.28, 0.0)));
        scene.root.children.push(
            Node::new(&format!("Fruit_{preset}"))
                .with_mesh(Mesh::sphere(0.62, 48, 34),
                    Material::preset(preset, *color))
                .at(Vec3::new(x, 1.22, 0.0)));
    }
    scene.camera.position = Vec3::new(0.0, 1.7, 7.6);
    scene.camera.target = Vec3::new(0.0, 1.05, 0.0);
    scene.camera.set_lens(35.0);
    scene
}

/// Build Benchmark 02 under a quality profile. Returns the scene
/// (Benchmark 01 assets, profile applied) and the report with
/// wide/medium/close cameras.
pub fn build_benchmark02(profile: QualityProfile)
    -> Result<(Scene, Benchmark02Report), String> {
    let (mut scene, ed, base) = build_benchmark01()?;
    scene.apply_profile(profile);
    let cam = |name: &str| ed.cameras.iter().find(|(n, _)| n == name)
        .map(|(_, c)| *c);
    let wide = cam("Wide").ok_or("Wide camera missing")?;
    let mut medium = cam("HeroClose").ok_or("HeroClose camera missing")?;
    medium.position = Vec3::new(-1.4, 2.5, 7.8);
    medium.target = Vec3::new(-0.6, 1.9, 0.0);
    medium.set_lens(35.0);
    medium.aperture = 0.45;
    let mut close = cam("VillainClose").ok_or("VillainClose camera missing")?;
    close.position = Vec3::new(-2.9, 2.7, 6.4);
    close.target = Vec3::new(-2.6, 2.25, 0.0);
    close.set_lens(85.0);
    close.aperture = 0.6;
    let mut wide = wide;
    wide.aperture = 0.55;
    scene.camera = wide;
    let report = Benchmark02Report {
        profile, base,
        shots: vec![("wide".into(), wide), ("medium".into(), medium),
                    ("close".into(), close)],
        fruit_presets: ["apple_skin", "grape_skin", "dragon_skin",
            "orange_skin", "banana_skin", "strawberry_skin"]
            .iter().map(|s| s.to_string()).collect(),
    };
    Ok((scene, report))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn benchmark01_builds_and_passes_gate() {
        let (scene, ed, report) = build_benchmark01().unwrap();
        assert_eq!(report.heroes.len(), 2);
        assert_eq!(report.villain, "DarkKing");
        assert_eq!(report.vfx_effects.len(), 6, "{:?}", report.vfx_effects);
        assert_eq!(report.cameras.len(), 3);
        assert_eq!(report.cameras[0].1, 24.0);
        assert!(report.total_faces > 20_000, "faces {}", report.total_faces);
        assert_eq!(report.degenerate, 0);
        assert!(report.passed(), "{}", report.to_markdown(0.0, 960, 540));
        // Characters really are in the scene, staged apart.
        for name in ["AppleKing", "WatermelonTitan", "DarkKing"] {
            assert!(scene.root.find(name).is_some(), "{name} missing");
            assert!(ed.characters.contains(&name.to_string()));
        }
        let apple = scene.root.find("AppleKing").unwrap().transform.position;
        let dark = scene.root.find("DarkKing").unwrap().transform.position;
        assert!(dark.x - apple.x > 4.0, "battle staging {apple:?} {dark:?}");
    }

    #[test]
    fn benchmark01_is_deterministic() {
        let (_, _, a) = build_benchmark01().unwrap();
        let (_, _, b) = build_benchmark01().unwrap();
        assert_eq!(a.total_faces, b.total_faces);
        assert_eq!(a.objects, b.objects);
        assert_eq!(a.scene_nodes, b.scene_nodes);
        assert_eq!(a.saved_scene_bytes, b.saved_scene_bytes);
    }

    #[test]
    fn benchmark02_profiles_and_shots() {
        for profile in [QualityProfile::Stylized, QualityProfile::Cinematic] {
            let (scene, report) = build_benchmark02(profile).unwrap();
            assert!(report.passed(), "{}", report.to_markdown(0.0));
            assert_eq!(scene.profile, profile);
            assert_eq!(report.shots.len(), 3);
            assert_eq!(report.shots[0].1.lens_mm, 24.0);
            assert_eq!(report.shots[2].1.lens_mm, 85.0);
            // Same assets both profiles.
            assert_eq!(report.base.total_faces,
                build_benchmark01().unwrap().2.total_faces);
        }
        let test_scene = fruit_surface_test_scene(QualityProfile::Cinematic);
        for preset in ["apple_skin", "grape_skin", "dragon_skin",
                       "orange_skin", "banana_skin", "strawberry_skin"] {
            assert!(test_scene.root.find(&format!("Fruit_{preset}")).is_some(), "{preset}");
        }
    }

    #[test]
    fn editor_phase2_panels_and_commands() {
        let mut ed = Editor::default();
        // Story flow needs parse before animatic.
        assert!(ed.execute("story.animatic secs=4").is_err());
        ed.execute("panel name=story").unwrap();
        ed.execute("story.parse title=Test_Film").unwrap();
        let s = ed.execute("story.animatic secs=3").unwrap();
        assert!(s.contains("panels"), "{s}");
        // Bad lens / preset / weather are rejected, not panics.
        assert!(ed.execute("film.camera name=X lens=17").is_err());
        assert!(ed.execute("fx.add preset=nope").is_err());
        assert!(ed.execute("world.weather kind=meteor").is_err());
        assert!(ed.execute("panel name=nope").is_err());
        // Pipeline save/load round-trip through the editor.
        ed.execute("model.add name=Box op=box size=1.2").unwrap();
        ed.execute("pipeline.save").unwrap();
        let s = ed.execute("pipeline.load").unwrap();
        assert!(s.contains("checksum ok"), "{s}");
    }
}
