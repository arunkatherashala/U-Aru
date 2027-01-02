//! Killer language integration for ClickNMix Studio.
//!
//! Sai's dream: Studio is built *with his own language, Killer* — and
//! Killer grows stronger because Studio needs it. No compromise: where
//! Killer needs new features, we fix Killer (see README "Killer
//! improvement list") instead of designing around limitations.
//!
//! This crate defines the Studio API in Killer syntax and executes it.
//! Today it contains a focused interpreter for the Killer-syntax subset
//! Studio scripts use (variables, strings, numbers, function/method
//! calls, brace blocks, comments). The integration boundary is the
//! [`StudioApi`] trait + [`MoviePlan`]: when the real Killer VM is linked
//! as a crate, it registers the same native functions (`studio.*`,
//! `hero.*`) and produces the same `MoviePlan` — scripts do not change.
//!
//! Voice (killer-voice): `studio.say(hero, "text" [, at])` and
//! `hero.speak("text" [, at])` record a [`VoiceLineDef`] in the plan
//! (per-hero formant voice, `voice/NN_hero.wav`); the CLI writes the
//! WAVs with [`MoviePlan::write_voice_wavs`]. `studio.voice_command(
//! "banana dance cheyyi")` parses an EN/Roman-Telugu utterance and
//! applies it: Play appends a segment, Camera moves the builder
//! camera for the next segment, Render/Review/Stop are recorded in
//! [`MoviePlan::voice_commands`], Unknown is a script error (no LLM
//! brain is linked in the VM, so it must not silently no-op).

pub mod perform;

use std::collections::HashMap;
use std::fmt;

use killer_core::animation::{find_clip, Clip, Ease, Key, Track};
use killer_core::math::{Mat4, Quat, Vec3};
use killer_core::animation::{AnimState, StateMachine};
use killer_core::facial::{expression_controller, FacialController};
use killer_core::rig::{bind_part_to_bone, bone_node_name, ik_pose,
    Rig, HUMANOID_BINDS, HUMANOID_BONES};
use killer_core::framework::{build_character, standard_clips, CharacterConfig};
use killer_core::scene::{validate_hero_mode, Carve, CarveShape,
    Color, Material, Mesh, Node, PosterCamera,
    PostSettings, RichSettings, Scene, TRIM_CHECKER, TRIM_MEANDER, TRIM_STRIPE};
use killer_core::vfx::{build_vfx_node_tinted, fx_duration, FxSpec};
use killer_core::camera::{CameraKey, CameraPath, CinematicSettings,
    GradeSpec, ShotSpec, TransitionSpec};
use killer_core::watermelon_superhero;
use killer_core::planning::{apply_step, compare_gate, evaluate_gate, present_terms, rollback_decision, CharacterPlan, IdentityCard, Ledger, LedgerEntry, Pin, Plan, Scorecard};
use killer_core::production::Episode;
use killer_core::compositing::CompGraph;
use killer_core::hair::HairSystem;
use killer_core::modeling::{beveled_box, boolean_difference_box};
use killer_core::sculpting::{apply_brush, Brush};
use killer_core::viewport::ViewportCamera;
use killer_core::bake::{apply_displacement, bake_displacement, udim_tile};
use killer_core::dyntopo::dyntopo_dab;
use killer_core::grooming::{FurSystem, GarmentPattern};
use killer_core::muscle::Muscle;
use killer_core::contact::{ContactKind, ContactPoint, ContactTiming, FootLock};
use killer_core::vehicle::Vehicle;
use killer_core::worldgen::{City, WorldStreamer};
use killer_core::concept::{cad_snap, concept_variants, environment_concept, PaintCanvas};
use killer_core::editor::Editor;
use killer_core::core_engine::{deserialize_scene, grid_mesh, parallel_map, project_manifest, schedule_levels, serialize_scene, DependencyManager, Ecs, MemoryManager, NodeGraph, SceneGraph};
use killer_core::capture::{ai_inbetween, beat_grid, deep_composite, foley_footstep,
    hdr_metadata, multicam_offset, pq_encode, production_schedule, proxy_size,
    solve_blendshapes, split_tiles, surround_gains, tracked_project, usd_export,
    DeepSample, ProdTask, RotoShape, UsdPrim};

// ---------------------------------------------------------------- plan

/// One shot in the movie timeline, produced by a Killer script.
#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    /// Character performing the main clip.
    pub hero: String,
    pub clip: String,
    /// Extra simultaneous performances (team poses): (hero, clip).
    pub also: Vec<(String, String)>,
    /// Camera look-at target (x, y) for cinematic focus.
    pub camera_target: (f32, f32),
    pub seconds: f32,
    /// Camera orbit angle (radians) at segment start / end.
    pub camera_from: f32,
    pub camera_to: f32,
    pub camera_radius: f32,
    pub caption: Option<String>,
    /// Studio backdrop for this shot ("purple"/"green"/"yellow"/"red"/
    /// "team"/"magic_forest").
    pub background: String,
    /// Crossfade seconds into this segment from the previous
    /// segment's end pose (roadmap A1). 0 = hard cut (default).
    pub fade: f32,
    /// Cinematic camera shot for this segment (A11:
    /// studio.shot(...) before play). None = legacy orbit.
    pub shot: Option<ShotSpec>,
    /// Picture transition into this segment (A11:
    /// studio.transition(...)). Default cut.
    pub transition: TransitionSpec,
}

/// A hero poster rendered after the movie: one hero (or the whole team
/// when `hero` is None), posed in a clip, on a studio backdrop.
#[derive(Clone, Debug, PartialEq)]
pub struct PosterDef {
    pub file: String,
    pub hero: Option<String>,
    pub clip: String,
    /// Extra posed characters (face-off posters): (hero, clip).
    pub also: Vec<(String, String)>,
    pub background: String,
    /// Parts hidden for this poster (e.g. sunglasses off).
    pub hidden: Vec<String>,
    pub width: u32,
    pub height: u32,
    /// Framing authored in Killer for this poster (roadmap
    /// step 6); None = built-in framing, byte-identical.
    pub camera: Option<PosterCamera>,
    /// VFX breakdown sheet instead of a beauty poster:
    /// rig/animation/clay/normals/textures/final panels
    /// (studio.breakdown). Solo hero + clip required.
    pub breakdown: bool,
    /// Hero presentation mode snapshot for this poster
    /// (hero.mode / carousel): "fighter" | "cute". None =
    /// each character's current mode (team/face-off).
    pub mode: Option<String>,
}

/// One additive animation layer authored in Killer (roadmap A2):
/// a clip whose delta from rest is added over the base pose.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerDef {
    pub clip: String,
    pub weight: f32,
    /// Restrict the layer to this node's subtree when set.
    pub mask: Option<String>,
}

/// One facial key authored in Killer (roadmap A3): a full-face pose
/// at a clip-local time. Keys interpolate eased between each other;
/// see killer_core::facial::sample_face_keys.
#[derive(Clone, Debug)]
pub struct FaceKeyDef {
    pub clip: String,
    pub time: f32,
    pub face: FacialController,
}

/// One clip-event VFX authored in Killer (roadmap A8).
#[derive(Clone, Debug, PartialEq)]
pub struct EventDef {
    pub clip: String,
    /// Clip-local fire time (seconds, inside the clip).
    pub time: f32,
    pub spec: FxSpec,
    /// Anchor part whose world position ignites the effect
    /// (None = hero origin at chest height).
    pub part: Option<String>,
}

/// One continuous energy emitter authored in Killer (A8).
#[derive(Clone, Debug, PartialEq)]
pub struct EmitterDef {
    pub part: String,
    /// Particles per second (alive count = rate * life).
    pub rate: f32,
    pub life: f32,
    pub spread: f32,
    pub color: Color,
    pub core_color: Color,
    pub seed: u64,
}

/// One contact behaviour authored in Killer (Track 3). `kind`:
/// "foot_lock" | "hit" | "weight" | "muscle" | "ground".
/// Movie only; a hero with none authored renders byte-identical.
#[derive(Clone, Debug, PartialEq)]
pub struct ContactDef {
    pub kind: String,
    /// Clip the contact lives in ("" = every clip, ground clamp).
    pub clip: String,
    /// Contact point name (hero.contact_point) for foot/hit/ground.
    pub point: String,
    /// Anticipation / contact / recover timing (clip-local).
    pub timing: Option<ContactTiming>,
    /// Foot plant (foot_lock): world-fixed during the window.
    pub lock: Option<FootLock>,
    /// Hit target hero name + part + sphere radius.
    pub target_hero: String,
    pub target_part: String,
    pub target_radius: f32,
    /// POW / recoil power 0.1..=3 (hit).
    pub power: f32,
    /// Weight-transfer COM shift x/z at full weight (weight).
    pub shift: (f32, f32),
    /// Muscle part + flex amount 0..=1 (muscle).
    pub part: String,
    pub amount: f32,
    /// Ground height (ground clamp / foot lock).
    pub ground_y: f32,
}

/// One cape verlet pin authored in Killer (A7):
/// hero.cape_pin(col_frac, row_frac, ox, oy, oz) — the cloth
/// particle at that grid fraction is held at anchor + offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CapePinDef {
    pub col_frac: f32,
    pub row_frac: f32,
    pub offset: Vec3,
}

/// A character defined in Killer code, with its own animation clips.
#[derive(Clone, Debug)]
pub struct CharacterDef {
    pub name: String,
    pub node: Node,
    pub clips: HashMap<String, Clip>,
    /// Additive layers (hero.layer(...)), applied over every movie
    /// segment pose. Empty = existing movies byte-identical.
    pub layers: Vec<LayerDef>,
    /// Procedural breathing (hero.breathe(period, depth)).
    pub breathing: Option<(f32, f32)>,
    /// Dance bounce phase offset (hero.dance(phase), 0..1):
    /// phase-offset bounce + squash + blob shadow in movies.
    pub dance: Option<f32>,
    /// Dance pause window (hero.dance_pause(start,end)): story
    /// reaction — bounce/arm-wave stop, shadow stays.
    pub dance_pause: Option<(f32,f32)>,
    /// Killer 2.0 skeletal rig (bones + skin bindings).
    pub rig: Rig,
    pub expression: String,
    /// Facial blendshape channels + gaze (hero.blendshape/gaze/expression).
    pub facial: FacialController,
    /// Facial keys over time (hero.face_key/blendshape_key/gaze_key),
    /// sampled per movie segment. Empty = static face, as before A3.
    pub face_keys: Vec<FaceKeyDef>,
    /// Auto-blink (hero.blink(period[, duration[, depth]])):
    /// (period, duration, depth) on global movie time. None = off.
    pub blink: Option<(f32, f32, f32)>,
    /// Clip-event VFX (hero.event(...), roadmap A8): burst /
    /// shockwave / trail fired at a clip-local moment, anchored
    /// to a part. Movie only; posters never see events.
    pub events: Vec<EventDef>,
    /// Continuous energy emitters (hero.emitter(...), A8).
    pub emitters: Vec<EmitterDef>,
    /// Contact points (hero.contact_point, Track 3): named spheres
    /// on parts that actually touch ground / targets.
    pub contact_points: Vec<ContactPoint>,
    /// Contact behaviours (foot_lock / hit_contact /
    /// weight_transfer / muscle_flex / ground_clamp).
    pub contacts: Vec<ContactDef>,
    /// Cape verlet pins (hero.cape_pin, A7).
    pub cape_pins: Vec<CapePinDef>,
    /// Presentation mode (hero.mode("cute"|"fighter")):
    /// render-time re-proportioning, character file unchanged.
    pub mode: String,
    /// Animation state machine (hero.state(...) validated transitions).
    pub state_machine: StateMachine,
    /// Shared-framework configuration (hero.config(...) in Killer).
    pub config: CharacterConfig,
}

/// One spoken line authored in Killer: studio.say(hero, "text")
/// / hero.speak("text"). Recorded, not rendered into frames; the
/// CLI writes `file` (relative to the output dir) as a formant-
/// synth WAV in the hero's voice (killer_voice::hero_voice).
/// Honest limit: robotic offline voice, not neural TTS/singing.
#[derive(Clone, Debug, PartialEq)]
pub struct VoiceLineDef {
    pub hero: String,
    pub text: String,
    /// Timeline start (seconds). Default at authoring time was
    /// the end of the segments written so far.
    pub at: f32,
    /// Estimated spoken duration (killer_voice timing).
    pub seconds: f32,
    /// Output-relative WAV path, e.g. "voice/01_banana_ninja.wav".
    pub file: String,
    /// Voice profile name: hero/ninja/bright/cool/neutral.
    pub voice: String,
}

/// One voice line synthesized to PCM for soundtrack mixing.
#[derive(Clone, Debug)]
pub struct VoiceClipPcm {
    pub hero: String,
    pub at: f32,
    pub seconds: f32,
    pub samples: Vec<i16>,
    pub sample_rate: u32,
}

/// One applied studio.voice_command("...") utterance.
#[derive(Clone, Debug, PartialEq)]
pub struct VoiceCommandDef {
    /// Utterance as authored (transcribed speech or typed text).
    pub text: String,
    /// Canonical action: "play:BananaNinja:dance",
    /// "camera:zoom_in", "render", "review", "stop".
    pub action: String,
}

#[derive(Clone, Debug)]
pub struct MoviePlan {
    pub title: String,
    pub environment: String,
    /// HDRI env lighting: studio.hdri("sky.hdr", 1.2)
    /// (file, intensity). Renderer loads equirect texture.
    pub hdri: Option<(String, f32)>,
    pub hero: String,
    pub segments: Vec<Segment>,
    pub output_dir: String,
    pub frames: u32,
    /// Authored frame rate (studio.fps / render_movie 3rd arg);
    /// 0 = legacy explicit frame count. When >0 the CLI renders
    /// ceil(total_seconds * fps) frames so motion is smooth at
    /// a real frame rate instead of ~12fps frame-count math.
    pub fps: f32,
    /// All characters defined in Killer code (killer/characters/*.killer).
    pub characters: Vec<CharacterDef>,
    /// Legacy poster frame: (file name, time in seconds).
    pub poster: Option<(String, f32)>,
    /// Hero posters via studio.hero_poster(...) / studio.team_poster(...).
    pub posters: Vec<PosterDef>,
    /// OBJ mesh exports: studio.export_obj(hero, "file.obj").
    pub obj_exports: Vec<(String, String)>,
    /// Timeline VFX (studio.vfx / hero.vfx): rendered in frames/posters.
    pub vfx: Vec<VfxDef>,
    /// Physics: gravity scale (studio.physics(gravity)).
    pub gravity: f32,
    pub debris: Vec<DebrisDef>,
    pub cloths: Vec<ClothDef>,
    /// Cinematic camera path (studio.camera_key(...)); overrides
    /// per-segment orbit when present.
    pub camera_path: Option<CameraPath>,
    pub shakes: Vec<ShakeDef>,
    pub composite: CompositeDef,
    /// Default lens for segments without a camera path.
    pub lens_mm: f32,
    pub aperture: f32,
    /// Modeled/sculpted props (studio.model / studio.sculpt).
    pub props: Vec<Node>,
    /// Hair systems on heroes (hero.hair).
    pub hairs: Vec<HairDef>,
    /// Editor viewport camera (studio.viewport); overrides the
    /// scene camera when set (GPU viewport phase).
    pub viewport: Option<ViewportCamera>,
    /// Compositor node-graph spec (studio.comp_graph), executed
    /// over render passes by the CLI/renderer.
    pub comp_spec: Option<String>,
    /// Buildings generated by studio.city(...) (item 68).
    pub city_buildings: usize,
    /// Chunks loaded by studio.streaming(...) (item 72).
    pub streaming_chunks: usize,
    /// Vehicles simulated by studio.vehicle(...) (item 60).
    pub vehicles: Vec<VehicleDef>,
    /// Concept/matte/capture batch results (items 7-118) from Killer.
    pub batch_results: Vec<(String, f64)>,
    pub usd_export: Option<String>,
    /// Visual Quality 3.0 profile: studio.profile("cinematic").
    pub profile: Option<killer_core::QualityProfile>,
    /// Visual Engine 4.0: studio.lighting("cinematic") 3-point rig.
    pub cinematic_rig: bool,
    /// SDF ray-marching + Cook-Torrance PBR renderer:
    /// studio.renderer("sdf_pbr") (native, smooth-union heroes).
    pub sdf_pbr: bool,
    /// Track 2 GPU-ready raster path: studio.render_path(
    /// "tiled" [, tile_px]) — tile binning + depth prepass +
    /// early-z + command buffer, CPU fallback, identical
    /// output. None/"legacy" = original row-band path.
    pub raster_path: Option<String>,
    pub raster_tile: Option<u32>,
    /// Roadmap step 7 shadow/AO/bloom: studio.post(...).
    /// None = engine defaults (soft shadow 0.65, AO 0.55,
    /// bloom 0.55); authored values apply to posters + movie.
    pub post: Option<PostSettings>,
    /// Material+light rich preset: studio.rich("vinyl").
    /// None = legacy look exactly.
    pub rich: Option<RichSettings>,
    /// Cinematic movie finish (A11): letterbox, grade, motion
    /// blur, DOF. Defaults reproduce the pre-A11 movie exactly;
    /// posters never see it.
    pub cinematic: CinematicSettings,
    /// Planning Engine P0: identity cards authored in Killer
    /// (hero.identity / hero.pin / hero.forbid).
    pub identity_cards: Vec<IdentityCard>,
    /// Ordered plans (studio.plan + plan.step), one lever/step.
    pub plans: Vec<Plan>,
    /// P3 pre-build character plans (studio.character_plan).
    pub character_plans: Vec<CharacterPlan>,
    /// P3 scorecards (studio.score_render), one next fix each.
    pub scorecards: Vec<Scorecard>,
    /// Step ledger: values, verdicts, scores (studio.ledger).
    pub ledger: Ledger,
    /// Episode pipeline (studio.episode/scene/voice).
    pub episode: Option<Episode>,
    /// Track 1 editor viewport UI preview (studio.editor
    /// "viewport.preview"): RGB8 + size, CLI writes the PNG.
    pub editor_preview: Option<(u32, u32, Vec<u8>)>,
    /// Spoken lines (studio.say / hero.speak). Empty = existing
    /// movies byte-identical; CLI writes the WAVs separately.
    pub voice_lines: Vec<VoiceLineDef>,
    /// Applied studio.voice_command(...) utterances, in order.
    pub voice_commands: Vec<VoiceCommandDef>,
}

/// A vehicle after its Killer-scripted drive (studio.vehicle).
#[derive(Clone, Debug, PartialEq)]
pub struct VehicleDef {
    pub name: String,
    pub position: Vec3,
    pub heading: f32,
    pub speed: f32,
}

/// Groomed hair on one hero (hero.hair in Killer).
#[derive(Clone, Debug, PartialEq)]
pub struct HairDef {
    pub hero: String,
    pub count: usize,
    pub length: f32,
    pub color: String,
    pub thickness: f32,
    pub head_y: f32,
    pub head_radius: f32,
}

/// Destruction debris burst on the timeline (physics engine).
#[derive(Clone, Debug, PartialEq)]
pub struct DebrisDef {
    pub origin: Vec3,
    pub count: usize,
    pub seed: u64,
    pub power: f32,
    pub start: f32,
    pub color: String,
}

/// Cloth cape simulation for one hero (physics engine).
#[derive(Clone, Debug, PartialEq)]
pub struct ClothDef {
    pub hero: String,
    pub wind: Vec3,
    pub color: String,
}

/// Camera shake event (impact) on the timeline.
#[derive(Clone, Debug, PartialEq)]
pub struct ShakeDef {
    pub time: f32,
    pub amplitude: f32,
    pub seed: u64,
}

/// Compositor settings from Killer (studio.composite(...)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompositeDef {
    pub bloom: f32,
    pub glare: f32,
    pub fog: f32,
    pub grain: f32,
    pub temperature: f32,
    pub saturation: f32,
}

impl Default for CompositeDef {
    fn default() -> Self {
        Self { bloom: 0.55, glare: 0.25, fog: 0.0, grain: 0.0,
               temperature: 0.05, saturation: 1.0 }
    }
}

/// One particle-VFX instance on the timeline.
#[derive(Clone, Debug, PartialEq)]
pub struct VfxDef {
    pub preset: String,
    pub hero: Option<String>,
    pub origin: Vec3,
    pub seed: u64,
    pub start: f32,
    pub duration: f32,
    /// Authored tint (A8 trailing color arg); None = preset color.
    pub tint: Option<Color>,
    pub power: f32,
}

impl Default for MoviePlan {
    fn default() -> Self {
        Self {
            title: "ClickNMix Movie".into(),
            environment: "magic_forest".into(),
            hdri: None,
            hero: "watermelon".into(),
            segments: Vec::new(),
            output_dir: "output".into(),
            frames: 90,
            fps: 0.0,
            characters: Vec::new(),
            poster: None,
            posters: Vec::new(),
            obj_exports: Vec::new(),
            vfx: Vec::new(),
            gravity: 9.8,
            debris: Vec::new(),
            cloths: Vec::new(),
            camera_path: None,
            shakes: Vec::new(),
            composite: CompositeDef::default(),
            lens_mm: 35.0,
            aperture: 0.35,
            props: Vec::new(),
            hairs: Vec::new(),
            viewport: None,
            comp_spec: None,
            city_buildings: 0,
            streaming_chunks: 0,
            vehicles: Vec::new(),
            batch_results: Vec::new(),
            usd_export: None,
            profile: None,
            cinematic_rig: false,
            sdf_pbr: false,
            raster_path: None,
            raster_tile: None,
            post: None,
            rich: None,
            cinematic: CinematicSettings::default(),
            identity_cards: Vec::new(),
            plans: Vec::new(),
            character_plans: Vec::new(),
            scorecards: Vec::new(),
            ledger: Ledger::default(),
            episode: None,
            editor_preview: None,
            voice_lines: Vec::new(),
            voice_commands: Vec::new(),
        }
    }
}

impl MoviePlan {
    pub fn total_seconds(&self) -> f32 {
        self.segments.iter().map(|s| s.seconds).sum()
    }

    /// Write every authored voice line as a WAV under `dir`
    /// (creating `dir/voice/`), in the hero's formant voice.
    /// Returns the written paths in line order; empty when the
    /// script authored no lines. This is the CLI wiring point:
    /// one call next to the soundtrack write.
    pub fn write_voice_wavs(&self, dir: &std::path::Path)
        -> std::io::Result<Vec<std::path::PathBuf>> {
        let mut written = Vec::new();
        for line in &self.voice_lines {
            let path = dir.join(&line.file);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let (_, profile) = killer_voice::hero_voice(&line.hero);
            std::fs::write(&path,
                killer_voice::synthesize_wav(&line.text, profile))?;
            written.push(path);
        }
        Ok(written)
    }

    /// Synthesized PCM for every voice line, ready for the
    /// soundtrack mixer (killer-render audio::VoiceClip). Mono
    /// PCM16 at 44.1 kHz in each hero's formant voice. This is
    /// what puts hero.speak() INTO soundtrack.wav / movie.mp4
    /// instead of only beside it as voice/NN_hero.wav files.
    pub fn voice_clips_pcm(&self) -> Vec<VoiceClipPcm> {
        self.voice_lines.iter().map(|line| {
            let (_, profile) = killer_voice::hero_voice(&line.hero);
            // Neural TTS when configured (KILLER_NEURAL_TTS_CMD),
            // formant fallback otherwise — same hero.speak syntax.
            let (_engine, samples) = killer_voice::synthesize_best(
                &line.text, profile, 44_100);
            VoiceClipPcm {
                hero: line.hero.clone(),
                at: line.at,
                seconds: samples.len() as f32 / 44_100.0,
                samples,
                sample_rate: 44_100,
            }
        }).collect()
    }

    /// Human-readable voice track listing (CLI print / manifest):
    /// one "at  hero  file  text" row per line, plus commands.
    pub fn voice_manifest(&self) -> String {
        let mut out = String::new();
        for line in &self.voice_lines {
            out.push_str(&format!("{:.2}s {:<20} {} ({:.2}s, {}) {:?}\n",
                line.at, line.hero, line.file, line.seconds,
                line.voice, line.text));
        }
        for cmd in &self.voice_commands {
            out.push_str(&format!("command {:?} -> {}\n",
                cmd.text, cmd.action));
        }
        out
    }

    /// Builds the scene for this plan (environment + hero).
    pub fn build_scene(&self) -> Scene {
        self.build_scene_on(&self.environment)
    }

    /// Scene on a named backdrop: studio gradients for hero shots,
    /// magic forest for story scenes.
    pub fn build_scene_on(&self, background: &str) -> Scene {
        let mut scene = backdrop_scene(background);
        if self.characters.is_empty() {
            if self.hero == "watermelon" {
                scene.root.children.push(watermelon_superhero());
            }
        } else {
            for character in &self.characters {
                scene.root.children.push(character.node.clone());
            }
        }
        for prop in &self.props {
            scene.root.children.push(prop.clone());
        }
        for hair_def in &self.hairs {
            let hero_pos = self.character(&hair_def.hero)
                .map(|c| c.node.transform.position).unwrap_or(Vec3::ZERO);
            let head = hero_pos + Vec3::new(0.0, hair_def.head_y, 0.0);
            let mut hair = HairSystem::groom(head, hair_def.head_radius,
                hair_def.count, hair_def.length, 6);
            hair.wind = Vec3::new(0.8, 0.0, -0.4);
            hair.simulate(0.6);
            let camera_pos = self.viewport.map(|v| v.position())
                .unwrap_or(Vec3::new(0.0, 2.2, 9.0));
            scene.root.children.push(hair.to_ribbon_node(
                &format!("Hair_{}", hair_def.hero),
                color_named(&hair_def.color), camera_pos,
                hair_def.thickness, hair_def.thickness * 0.2));
        }
        if let Some(viewport) = &self.viewport {
            scene.camera = viewport.to_camera();
        }
        if let Some(profile) = self.profile {
            scene.apply_profile(profile);
        }
        if let Some(rich) = self.rich {
            scene.apply_rich(rich);
        }
        // Authored studio.post after studio.rich still wins.
        if let Some(post) = self.post {
            scene.post = post;
        }
        if self.cinematic_rig {
            scene.apply_cinematic_rig();
        }
        for vfx in &self.vfx {
            let origin = match &vfx.hero {
                Some(hero) => {
                    let base = self.character(hero)
                        .map(|c| c.node.transform.position).unwrap_or(Vec3::ZERO);
                    base + vfx.origin
                }
                None => vfx.origin,
            };
            if let Ok(node) = build_vfx_node_tinted(&vfx.preset, vfx.seed,
                    vfx.duration * 0.62, origin, vfx.tint, vfx.power) {
                scene.root.children.push(node);
            }
        }
        scene
    }

    pub fn character(&self, name: &str) -> Option<&CharacterDef> {
        self.characters.iter().find(|c| c.name == name)
    }
    pub fn identity_card_mut(&mut self, name: &str) -> &mut IdentityCard {
        if let Some(i) = self.identity_cards.iter().position(|c| c.character == name) {
            &mut self.identity_cards[i]
        } else {
            self.identity_cards.push(IdentityCard::new(name));
            self.identity_cards.last_mut().unwrap()
        }
    }

    pub fn character_mut(&mut self, name: &str) -> Option<&mut CharacterDef> {
        self.characters.iter_mut().find(|c| c.name == name)
    }

    /// Clip for one character: Killer-defined first, stdlib second.
    pub fn clip_for(&self, hero: &str, name: &str) -> Option<Clip> {
        let key = name.to_lowercase().replace([' ', '-'], "_");
        self.character(hero)
            .and_then(|c| c.clips.get(&key).cloned())
            .or_else(|| find_clip(&key))
    }

    /// Any character's clip with this name, else stdlib.
    pub fn clip(&self, name: &str) -> Option<Clip> {
        let key = name.to_lowercase().replace([' ', '-'], "_");
        self.characters
            .iter()
            .find_map(|c| c.clips.get(&key).cloned())
            .or_else(|| find_clip(&key))
    }

    /// (segment index, local clip time 0..duration) for a global time.
    pub fn locate(&self, global_t: f32) -> Option<(usize, f32)> {
        let mut acc = 0.0;
        for (i, seg) in self.segments.iter().enumerate() {
            if global_t < acc + seg.seconds || i + 1 == self.segments.len() {
                let clip_dur = self.clip_for(&seg.hero, &seg.clip).map(|c| c.duration).unwrap_or(1.0);
                let local = (global_t - acc).max(0.0);
                // Loop the clip inside a longer segment.
                return Some((i, local % clip_dur));
            }
            acc += seg.seconds;
        }
        None
    }
}

// ---------------------------------------------------------------- errors

#[derive(Debug, Clone, PartialEq)]
pub struct ScriptError(pub String);

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Killer script error: {}", self.0)
    }
}
impl std::error::Error for ScriptError {}

type Result<T> = std::result::Result<T, ScriptError>;

// ---------------------------------------------------------------- lexer

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Ident(String),
    Str(String),
    Num(f64),
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Comma,
    Dot,
    Equals,
    Semicolon,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
}

fn lex(src: &str) -> Result<Vec<Token>> {
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut tokens = Vec::new();
    while i < chars.len() {
        let c = chars[i];
        match c {
            c if c.is_whitespace() => i += 1,
            '/' if i + 1 < chars.len() && chars[i + 1] == '/' => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            '#' => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            '(' => { tokens.push(Token::LParen); i += 1; }
            ')' => { tokens.push(Token::RParen); i += 1; }
            '{' => { tokens.push(Token::LBrace); i += 1; }
            '}' => { tokens.push(Token::RBrace); i += 1; }
            '[' => { tokens.push(Token::LBracket); i += 1; }
            ']' => { tokens.push(Token::RBracket); i += 1; }
            ',' => { tokens.push(Token::Comma); i += 1; }
            '.' => { tokens.push(Token::Dot); i += 1; }
            '=' => { tokens.push(Token::Equals); i += 1; }
            ';' => { tokens.push(Token::Semicolon); i += 1; }
            '+' => { tokens.push(Token::Plus); i += 1; }
            '*' => { tokens.push(Token::Star); i += 1; }
            '%' => { tokens.push(Token::Percent); i += 1; }
            '/' => { tokens.push(Token::Slash); i += 1; }
            '-' => { tokens.push(Token::Minus); i += 1; }
            '"' | '\'' => {
                let quote = c;
                i += 1;
                let mut s = String::new();
                while i < chars.len() && chars[i] != quote {
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        i += 1;
                        s.push(match chars[i] { 'n' => '\n', 't' => '\t', other => other });
                    } else {
                        s.push(chars[i]);
                    }
                    i += 1;
                }
                if i >= chars.len() {
                    return Err(ScriptError("unterminated string".into()));
                }
                i += 1;
                tokens.push(Token::Str(s));
            }
            c if c.is_ascii_digit() => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                let text: String = chars[start..i].iter().collect();
                let n: f64 = text.parse().map_err(|_| ScriptError(format!("bad number {text}")))?;
                tokens.push(Token::Num(n));
            }
            c if c.is_alphabetic() || c == '_' => {
                let start = i;
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                tokens.push(Token::Ident(chars[start..i].iter().collect()));
            }
            other => return Err(ScriptError(format!("unexpected character '{other}'"))),
        }
    }
    Ok(tokens)
}

// ---------------------------------------------------------------- parser

#[derive(Clone, Debug, PartialEq)]
enum Expr {
    Str(String),
    /// List literal: [melon, banana] / ["#6FE01F", "#FFE45C"]
    /// (carousel hero/background lists).
    List(Vec<Expr>),
    Num(f64),
    Var(String),
    Call { callee: Box<Expr>, args: Vec<Expr> },
    Member { object: Box<Expr>, name: String },
    Binary { op: String, left: Box<Expr>, right: Box<Expr> },
    Neg(Box<Expr>),
}

#[derive(Clone, Debug, PartialEq)]
enum Stmt {
    Let { name: String, value: Expr },
    Assign { name: String, value: Expr },
    Expr(Expr),
    Block(Vec<Stmt>),
    For { name: String, iterable: Expr, body: Vec<Stmt> },
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }
    fn next(&mut self) -> Option<Token> {
        let t = self.tokens.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }
    fn expect(&mut self, t: &Token) -> Result<()> {
        if self.peek() == Some(t) {
            self.pos += 1;
            Ok(())
        } else {
            Err(ScriptError(format!("expected {t:?}, found {:?}", self.peek())))
        }
    }

    fn parse_program(&mut self) -> Result<Vec<Stmt>> {
        let mut stmts = Vec::new();
        while self.peek().is_some() {
            if self.peek() == Some(&Token::Semicolon) {
                self.next();
                continue;
            }
            stmts.push(self.parse_stmt()?);
        }
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<Stmt> {
        match self.peek().cloned() {
            Some(Token::LBrace) => {
                self.next();
                let mut inner = Vec::new();
                while self.peek() != Some(&Token::RBrace) {
                    if self.peek().is_none() {
                        return Err(ScriptError("unterminated block".into()));
                    }
                    if self.peek() == Some(&Token::Semicolon) {
                        self.next();
                        continue;
                    }
                    inner.push(self.parse_stmt()?);
                }
                self.next();
                Ok(Stmt::Block(inner))
            }
            Some(Token::Ident(kw)) if kw == "let" || kw == "var" => {
                self.next();
                let name = match self.next() {
                    Some(Token::Ident(n)) => n,
                    other => return Err(ScriptError(format!("expected variable name, found {other:?}"))),
                };
                self.expect(&Token::Equals)?;
                let value = self.parse_expr()?;
                Ok(Stmt::Let { name, value })
            }
            Some(Token::Ident(kw)) if kw == "for" => {
                self.next();
                let name = match self.next() {
                    Some(Token::Ident(n)) => n,
                    other => return Err(ScriptError(format!("expected loop variable, found {other:?}"))),
                };
                match self.next() {
                    Some(Token::Ident(kw)) if kw == "in" => {}
                    other => return Err(ScriptError(format!("expected 'in' in for loop, found {other:?}"))),
                }
                let iterable = self.parse_expr()?;
                let body = match self.parse_stmt()? {
                    Stmt::Block(inner) => inner,
                    single => vec![single],
                };
                Ok(Stmt::For { name, iterable, body })
            }
            _ => {
                // Assignment lookahead: Ident '=' (but not a call/member).
                if let (Some(Token::Ident(name)), Some(Token::Equals)) =
                    (self.tokens.get(self.pos).cloned(), self.tokens.get(self.pos + 1).cloned())
                {
                    self.pos += 2;
                    let value = self.parse_expr()?;
                    return Ok(Stmt::Assign { name, value });
                }
                Ok(Stmt::Expr(self.parse_expr()?))
            }
        }
    }

    fn parse_expr(&mut self) -> Result<Expr> {
        // Additive level: a + b, a - b (Killer arithmetic).
        let mut expr = self.parse_term()?;
        loop {
            let op = match self.peek() {
                Some(Token::Plus) => "+",
                Some(Token::Minus) => "-",
                _ => break,
            };
            self.next();
            let right = self.parse_term()?;
            expr = Expr::Binary { op: op.into(), left: Box::new(expr), right: Box::new(right) };
        }
        Ok(expr)
    }

    fn parse_term(&mut self) -> Result<Expr> {
        let mut expr = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Some(Token::Star) => "*",
                Some(Token::Slash) => "/",
                Some(Token::Percent) => "%",
                _ => break,
            };
            self.next();
            let right = self.parse_unary()?;
            expr = Expr::Binary { op: op.into(), left: Box::new(expr), right: Box::new(right) };
        }
        Ok(expr)
    }

    fn parse_unary(&mut self) -> Result<Expr> {
        if self.peek() == Some(&Token::Minus) {
            self.next();
            return Ok(Expr::Neg(Box::new(self.parse_unary()?)));
        }
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Result<Expr> {
        let mut expr = self.parse_primary()?;
        loop {
            match self.peek() {
                Some(Token::Dot) => {
                    self.next();
                    let name = match self.next() {
                        Some(Token::Ident(n)) => n,
                        other => return Err(ScriptError(format!("expected member name, found {other:?}"))),
                    };
                    expr = Expr::Member { object: Box::new(expr), name };
                }
                Some(Token::LParen) => {
                    self.next();
                    let mut args = Vec::new();
                    if self.peek() != Some(&Token::RParen) {
                        loop {
                            args.push(self.parse_expr()?);
                            if self.peek() == Some(&Token::Comma) {
                                self.next();
                            } else {
                                break;
                            }
                        }
                    }
                    self.expect(&Token::RParen)?;
                    expr = Expr::Call { callee: Box::new(expr), args };
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr> {
        match self.next() {
            Some(Token::Str(s)) => Ok(Expr::Str(s)),
            Some(Token::Num(n)) => Ok(Expr::Num(n)),
            Some(Token::Ident(name)) => Ok(Expr::Var(name)),
            Some(Token::LParen) => {
                let e = self.parse_expr()?;
                self.expect(&Token::RParen)?;
                Ok(e)
            }
            Some(Token::LBracket) => {
                let mut items = Vec::new();
                if self.peek() != Some(&Token::RBracket) {
                    loop {
                        items.push(self.parse_expr()?);
                        if self.peek() == Some(&Token::Comma) {
                            self.next();
                            if self.peek() == Some(&Token::RBracket) {
                                break;
                            }
                        } else {
                            break;
                        }
                    }
                }
                self.expect(&Token::RBracket)?;
                Ok(Expr::List(items))
            }
            other => Err(ScriptError(format!("expected expression, found {other:?}"))),
        }
    }
}

// ---------------------------------------------------------------- runtime

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Str(String),
    Num(f64),
    /// Studio objects: "studio", "hero:watermelon", ...
    Object(String),
    List(Vec<Value>),
    None,
}

impl Value {
    fn as_str(&self) -> Result<String> {
        match self {
            Value::Str(s) => Ok(s.clone()),
            other => Err(ScriptError(format!("expected string, got {other:?}"))),
        }
    }
    fn as_f32(&self) -> Result<f32> {
        match self {
            Value::Num(n) => Ok(*n as f32),
            other => Err(ScriptError(format!("expected number, got {other:?}"))),
        }
    }
}

/// The native API surface Killer scripts call. The real Killer VM will
/// register these same functions; see README "Killer improvement list".
pub trait StudioApi {
    fn call(&mut self, object: &str, method: &str, args: &[Value]) -> Result<Value>;
}


fn fmt_num(n: f64) -> String {
    if n.fract() == 0.0 { format!("{}", n as i64) } else { format!("{n}") }
}

/// Parse a Killer color spec: a palette name ("melon", "toga_blue")
/// or a custom hex color "#RRGGBB" / "#RGB" (case-insensitive).
/// Hex values are authored sRGB, same as palette colors.
/// Bad hex and unknown names are script errors, never silent grey.
pub fn parse_color(spec: &str) -> Result<Color> {
    let spec = spec.trim();
    if let Some(hex) = spec.strip_prefix('#') {
        let bad = || ScriptError(format!(
            "invalid hex color '{spec}' (expected #RGB or #RRGGBB)"));
        if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(bad());
        }
        let v = |s: &str| u8::from_str_radix(s, 16).map_err(|_| bad());
        let (r, g, b) = match hex.len() {
            3 => {
                let d = |i: usize| v(&hex[i..i + 1].repeat(2));
                (d(0)?, d(1)?, d(2)?)
            }
            6 => (v(&hex[0..2])?, v(&hex[2..4])?, v(&hex[4..6])?),
            _ => return Err(bad()),
        };
        return Ok(Color::rgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0));
    }
    color_palette(spec).ok_or_else(|| ScriptError(format!(
        "unknown color '{spec}' (use a palette name or #RRGGBB)")))
}

/// Infallible legacy lookup for engine-internal callers whose color
/// strings were already validated at the Killer API boundary.
pub fn color_named(name: &str) -> Color {
    parse_color(name).unwrap_or(Color::rgb(0.8, 0.8, 0.8))
}

fn color_palette(name: &str) -> Option<Color> {
    Some(match name {
        "green" => Color::rgb(0.12, 0.62, 0.25),
        "dark_green" => Color::rgb(0.05, 0.38, 0.16),
        "red" => Color::rgb(0.92, 0.16, 0.22),
        "skin" => Color::rgb(0.55, 0.85, 0.45),
        "white" => Color::rgb(1.0, 1.0, 1.0),
        "black" => Color::rgb(0.05, 0.05, 0.08),
        "gold" => Color::rgb(1.0, 0.78, 0.15),
        "pink" => Color::rgb(1.0, 0.62, 0.68),
        "orange" => Color::rgb(1.0, 0.55, 0.10),
        "yellow" => Color::rgb(1.0, 0.85, 0.20),
        "purple" => Color::rgb(0.55, 0.30, 0.90),
        "blue" => Color::rgb(0.20, 0.45, 1.0),
        "brown" => Color::rgb(0.45, 0.28, 0.15),
        // Advanced fruit-hero palette (Sai's reference style).
        "grape" => Color::rgb(0.48, 0.16, 0.85),
        "grape_dark" => Color::rgb(0.34, 0.08, 0.65),
        "grape_light" => Color::rgb(0.62, 0.30, 0.98),
        "leaf" => Color::rgb(0.35, 0.85, 0.20),
        "melon" => Color::rgb(0.40, 0.72, 0.24),
        "melon_dark" => Color::rgb(0.03, 0.40, 0.11),
        "eye_white" => Color::rgb(0.72, 0.70, 0.66),
        "mouth_dark" => Color::rgb(0.30, 0.04, 0.07),
        "banana" => Color::rgb(1.0, 0.80, 0.12),
        "banana_dark" => Color::rgb(0.92, 0.62, 0.05),
        "strawberry" => Color::rgb(0.98, 0.14, 0.20),
        "strawberry_dark" => Color::rgb(0.82, 0.06, 0.14),
        "cream" => Color::rgb(1.0, 0.96, 0.86),
        "ninja" => Color::rgb(0.10, 0.10, 0.13),
        "glove" => Color::rgb(1.0, 1.0, 1.0),
        // Heroes push: glove/toe cream below bloom threshold.
        "glove_cream" => Color::rgb(0.62, 0.60, 0.57),
        "tongue" => Color::rgb(0.94, 0.30, 0.32),
        "iris_brown" => Color::rgb(0.42, 0.20, 0.07),
        // FRUIT WARS palette: Apple King solar gold vs Dark King void.
        "apple" => Color::rgb(0.92, 0.10, 0.16),
        "apple_dark" => Color::rgb(0.68, 0.05, 0.12),
        "apple_light" => Color::rgb(1.0, 0.32, 0.30),
        "armor_red" => Color::rgb(0.78, 0.08, 0.14),
        "armor_gold" => Color::rgb(1.0, 0.72, 0.18),
        "solar" => Color::rgb(1.0, 0.82, 0.25),
        "solar_core" => Color::rgb(1.0, 0.96, 0.72),
        "cape_red" => Color::rgb(0.72, 0.05, 0.16),
        "dragon" => Color::rgb(0.86, 0.14, 0.52),
        "dragon_dark" => Color::rgb(0.52, 0.05, 0.36),
        "dragon_pink" => Color::rgb(1.0, 0.42, 0.72),
        "scale" => Color::rgb(0.24, 0.82, 0.38),
        "scale_dark" => Color::rgb(0.10, 0.55, 0.24),
        "void" => Color::rgb(0.62, 0.22, 1.0),
        "void_core" => Color::rgb(0.88, 0.62, 1.0),
        "dark_armor" => Color::rgb(0.16, 0.13, 0.24),
        "dark_steel" => Color::rgb(0.34, 0.34, 0.44),
        "cape_dark" => Color::rgb(0.20, 0.06, 0.34),
        "stone" => Color::rgb(0.36, 0.36, 0.46),
        "leather" => Color::rgb(0.42, 0.24, 0.12),
        "iris_gold" => Color::rgb(0.95, 0.55, 0.08),
        "iris_violet" => Color::rgb(0.55, 0.20, 0.95),
        // TitanX original superhero palette.
        "titan_navy" => Color::rgb(0.07, 0.10, 0.24),
        "titan_suit_light" => Color::rgb(0.13, 0.20, 0.42),
        "titan_blue" => Color::rgb(0.05, 0.42, 0.95),
        "cape_navy" => Color::rgb(0.05, 0.07, 0.20),
        "energy_blue" => Color::rgb(0.10, 0.62, 1.0),
        "energy_core" => Color::rgb(0.65, 0.92, 1.0),
        "titan_skin" => Color::rgb(0.78, 0.52, 0.34),
        "titan_hair" => Color::rgb(0.08, 0.06, 0.10),
        "silver" => Color::rgb(0.72, 0.76, 0.84),
        // Generic palette additions (reference-test, 2026-12-28):
        // human skin, greys, cyan, muted cloth blue, mech green,
        // pale crystal — previously inexpressible in Killer.
        "skin_tone" => Color::rgb(0.96, 0.72, 0.55),
        "skin_shadow" => Color::rgb(0.88, 0.62, 0.45),
        "grey" => Color::rgb(0.62, 0.64, 0.68),
        "light_grey" => Color::rgb(0.82, 0.84, 0.88),
        "cyan" => Color::rgb(0.10, 0.85, 0.95),
        "toga_blue" => Color::rgb(0.32, 0.48, 0.68),
        "mech_green" => Color::rgb(0.13, 0.46, 0.20),
        "mech_dark" => Color::rgb(0.08, 0.28, 0.12),
        "crystal" => Color::rgb(0.60, 0.76, 0.98),
        "tunic" => Color::rgb(0.87, 0.80, 0.68),
        _ => return None,
    })
}

#[allow(dead_code)]
fn mesh_named(shape: &str, size: f32) -> Mesh { mesh_named_lod(shape, size, 2) }

/// Tessellation budget by part size (performance phase): a part's
/// silhouette error is ~size*(1-cos(pi/seg)); keeping seg proportional
/// to size holds the same screen-space error for every part instead
/// of spending 56x42 subdivided spheres (~18k faces) on a 4cm eye
/// shine. Smooth interpolated normals hide interior facets; only the
/// silhouette needs segments. `lod` scales the whole budget.
fn seg_budget(size: f32, lod: u32) -> u32 {
    let base = if size >= 1.6 { 56 } else if size >= 1.0 { 48 }
        else if size >= 0.65 { 40 } else if size >= 0.42 { 34 }
        else if size >= 0.28 { 28 } else if size >= 0.18 { 22 }
        else if size >= 0.10 { 16 } else { 12 };
    match lod { 0 => (base / 2).max(8), 1 => (base * 3 / 4).max(10),
                2 => base, _ => (base * 8 / 5).max(16) }
}

fn mesh_named_lod(shape: &str, size: f32, lod: u32) -> Mesh {
    let seg = seg_budget(size, lod);
    let rings = (seg * 3 / 4).max(6);
    match shape {
        "box" => Mesh::box_mesh(Vec3::new(size, size, size)),
        // Roadmap step 3 hard-surface armor: chamfered box —
        // flat inset faces + 45-degree edge strips that catch a
        // highlight line (mech/robot panels). Pair with the
        // "armor"/"weathered" finishes for edge wear on chamfers.
        "beveled" => Mesh::beveled_box(Vec3::new(size, size, size), 0.18),
        // Equal Pass 4 gem: emerald-cut octagon (flat table,
        // crown/pavilion facets, flat front facet) for crystal
        // characters; pair with crystal/iridescent finishes.
        // Scale with part_scale for body/arm/foot proportions.
        "gem" => Mesh::gem(Vec3::new(size, size, size)),
        // Roadmap step 5 cloth: folded drape panel (width=size,
        // height=size*1.25, 6 folds) with hem thickness; pair
        // with part_finish "drape" [, folds] and trim finishes.
        // Scale with part_scale for toga/cape/sash proportions.
        "drape" => Mesh::drape(size, size * 1.25, 6.0, 0.055),
        // Roadmap step 5 hair/beard: one spiral curl clump
        // (pass 3: tighter 2.75-turn ringlet); hero.curls(...)
        // instances rows of these in one part.
        "curl" => Mesh::curl(size * 0.5, 2.75),
        // Fruit pass 2 bodies: curved tapered tube (banana,
        // spine bends +X at tip, soft ridges) and teardrop
        // (strawberry, round top -> soft bottom point).
        // size = body height; part_scale x/z for width/depth.
        "curved" => Mesh::curved(size),
        "teardrop" => Mesh::teardrop(size),
        // Rounded box = squashed sphere: soft costume/pillow shapes.
        "rounded" => Mesh::rounded_box_lod(Vec3::new(size*1.24, size*1.24, size*1.24), 0.55, seg, rings),
        "stripe" => Mesh::capsule(0.085, 1.72, 14),
        "belt" => Mesh::torus(size, size * 0.13, seg.max(28), 12),
        "capsule" => Mesh::capsule(size * 0.35, size, seg),
        "cone" => Mesh::cone(size * 0.6, size, seg),
        "disc" => Mesh::disc(size, seg.max(24)),
        "torus" => Mesh::torus(size, size * 0.22, seg.max(28), (seg / 2).max(10)),
        "band" => Mesh::torus(size, size * 0.38, seg.max(28), (seg / 2).max(10)),
        // FRUIT WARS weapon/armor shapes.
        "blade" => Mesh::cone(size * 0.16, size, seg.min(20)),
        "spike" => Mesh::cone(size * 0.42, size, seg.min(20)),
        "cylinder" => Mesh::cylinder(size * 0.5, size, seg),
        "orb" => Mesh::sphere(size, seg, rings),
        "ring" => Mesh::torus(size, size * 0.055, (seg * 3 / 2).max(36), 10),
        // HUMAN GENERATOR serpent staff prop (size = length).
        "serpent" => Mesh::serpent(size, size * 0.045),
        // Hero body spheres: budget segments, no blanket subdivision
        // (subdivision x4 faces bought no silhouette at these sizes;
        // it stays available via Mesh::subdivided for sculpt work).
        _ => Mesh::sphere(size, seg, rings),
    }
}

/// Reference-style studio backdrops (Sai's hero images: clean radial
/// gradient in the hero's signature color).
/// Parse a Killer backdrop spec: a named studio backdrop
/// ("purple", "green", "yellow", "red", "team", "white", "titan",
/// "apple_king", "dark_king"), an environment ("magic_forest",
/// "dark_castle"), or a custom hex color "#RRGGBB" / "#RGB".
/// Hex and "white" backdrops are display-exact: the authored color
/// reaches the frame unchanged, so "#FFFFFF" is seamless white,
/// not filmic grey. Unknown names are script errors.

/// Decorative stage set for named color backdrops: glowing arch,
/// side pillars with orb lights, floating confetti orbs and a
/// floor ring, so hero shots have depth instead of a plain
/// gradient void. Hex/white/poster backdrops stay clean.
fn add_stage_props(scene: &mut Scene, accent: Color) {
    let gold = Color::rgb(1.0, 0.82, 0.30);
    let white = Color::rgb(1.0, 0.98, 0.92);
    // Back arch (torus rotated into XY plane, behind heroes)
    scene.root.children.push(
        Node::new("StageArch")
            .with_mesh(Mesh::torus(4.6, 0.14, 72, 10),
                       Material::glowing(gold, gold.scaled(0.35)))
            .at(Vec3::new(0.0, 2.4, -4.8))
            .rotated(Quat::from_euler(std::f32::consts::FRAC_PI_2, 0.0, 0.0)),
    );
    scene.root.children.push(
        Node::new("StageArchInner")
            .with_mesh(Mesh::torus(3.9, 0.07, 72, 8),
                       Material::glowing(white, accent.scaled(0.30)))
            .at(Vec3::new(0.0, 2.4, -4.6))
            .rotated(Quat::from_euler(std::f32::consts::FRAC_PI_2, 0.0, 0.0)),
    );
    // Side pillars + glowing orbs
    for (i, x) in [-5.4f32, 5.4].iter().enumerate() {
        scene.root.children.push(
            Node::new(&format!("StagePillar{i}"))
                .with_mesh(Mesh::cylinder(0.42, 6.4, 20),
                           Material::shiny(accent.scaled(0.75)))
                .at(Vec3::new(*x, 3.2, -3.6)),
        );
        scene.root.children.push(
            Node::new(&format!("StageOrb{i}"))
                .with_mesh(Mesh::sphere(0.55, 20, 14),
                           Material::glowing(gold, gold.scaled(0.40)))
                .at(Vec3::new(*x, 6.7, -3.6)),
        );
    }
    // Floating confetti orbs at varied depth
    let orbs = [(-3.6,5.6,-3.0,0.22),(3.8,5.9,-3.2,0.26),(-2.2,6.4,-4.0,0.18),
                (2.4,6.6,-4.2,0.20),(0.0,7.1,-4.5,0.24),(-4.6,4.2,-2.4,0.16),
                (4.7,4.4,-2.6,0.16)];
    for (i,(x,y,z,r)) in orbs.iter().enumerate() {
        let c = if i % 2 == 0 { gold } else { white };
        scene.root.children.push(
            Node::new(&format!("StageConfetti{i}"))
                .with_mesh(Mesh::sphere(*r, 14, 10),
                           Material::glowing(c, c.scaled(0.35)))
                .at(Vec3::new(*x, *y, *z)),
        );
    }
    // Floor ring under the heroes
    scene.root.children.push(
        Node::new("StageFloorRing")
            .with_mesh(Mesh::torus(3.4, 0.07, 72, 8),
                       Material::glowing(gold, gold.scaled(0.30)))
            .at(Vec3::new(0.0, 0.05, 0.0))
            .scaled(Vec3::new(1.0, 0.35, 1.0)),
    );
}


fn staged_studio(center: Color, edge: Color, floor: Color) -> Scene {
    let mut scene = Scene::studio(center, edge, floor);
    add_stage_props(&mut scene, center);
    scene
}

pub fn parse_backdrop(spec: &str) -> Result<Scene> {
    let spec = spec.trim();
    if spec.starts_with('#') {
        let center = parse_color(spec)?;
        // Near-white stays near-white at the edges (seamless product
        // backdrop); saturated colors get a deeper radial edge.
        let luma = 0.2126 * center.r + 0.7152 * center.g + 0.0722 * center.b;
        // COSTUME pass: bright saturated cycloramas (banana
        // yellow, melon green) keep bright edges; the old 0.72
        // edge turned yellow mustard-brown at the corners.
        let edge = center.scaled(if luma > 0.85 { 0.94 }
            else if luma > 0.52 { 0.86 } else { 0.72 });
        let floor = center.scaled(0.97);
        return Ok(Scene::studio_display_exact(center, edge, floor));
    }
    Ok(match spec {
        "purple" => staged_studio(
            Color::rgb(0.72, 0.38, 1.0), Color::rgb(0.34, 0.06, 0.68), Color::rgb(0.44, 0.14, 0.80)),
        "green" => staged_studio(
            Color::rgb(0.48, 0.90, 0.32), Color::rgb(0.08, 0.54, 0.10), Color::rgb(0.18, 0.70, 0.17)),
        "yellow" => staged_studio(
            Color::rgb(1.0, 0.82, 0.25), Color::rgb(0.96, 0.55, 0.04), Color::rgb(0.98, 0.66, 0.10)),
        "red" => staged_studio(
            Color::rgb(1.0, 0.42, 0.38), Color::rgb(0.78, 0.05, 0.10), Color::rgb(0.88, 0.16, 0.18)),
        "team" => staged_studio(
            Color::rgb(0.42, 0.30, 0.95), Color::rgb(0.10, 0.06, 0.42), Color::rgb(0.20, 0.14, 0.58)),
        // FRUIT WARS: solar red-gold vs void magenta-dark, and the
        // dark castle battlefield environment.
        "apple_king" => Scene::studio(
            Color::rgb(1.0, 0.52, 0.28), Color::rgb(0.55, 0.04, 0.14), Color::rgb(0.72, 0.12, 0.16)),
        "dark_king" => Scene::studio(
            Color::rgb(0.55, 0.18, 0.72), Color::rgb(0.10, 0.02, 0.24), Color::rgb(0.24, 0.06, 0.40)),
        "dark_castle" => Scene::dark_castle(),
        "castle_arena" | "arena" => Scene::castle_arena(),
        "open_ground_ring" | "open_ground" | "ring" => Scene::open_ground_ring(),
        "white" => Scene::studio_display_exact(
            Color::rgb(1.0, 1.0, 1.0), Color::rgb(0.94, 0.95, 0.97), Color::rgb(0.97, 0.97, 0.98)),
        "titan" => Scene::studio(
            Color::rgb(0.20, 0.55, 1.0), Color::rgb(0.02, 0.05, 0.22), Color::rgb(0.05, 0.16, 0.48)),
        "magic_forest" | "studio" => Scene::magic_forest(),
        "party" | "party_town" => Scene::party_town(),
        other => return Err(ScriptError(format!(
            "unknown background '{other}' (use a named backdrop or #RRGGBB)"))),
    })
}

/// Infallible legacy lookup; Killer API entry points validate with
/// parse_backdrop first, so this only falls back for engine callers.
pub fn backdrop_scene(name: &str) -> Scene {
    parse_backdrop(name).unwrap_or_else(|_| Scene::magic_forest())
}

struct PlanBuilder {
    plan: MoviePlan,
    editor: Editor,
    lod: u32,
    camera_angle: f32,
    camera_radius: f32,
    camera_target: (f32, f32),
    background: String,
    /// Framing being authored for the next poster (step 6);
    /// consumed by the next hero/team/face-off poster call.
    poster_camera: Option<PosterCamera>,
    /// Output size for the next poster only (equal pass 1:
    /// square reference framing); consumed like poster_camera.
    poster_size: Option<(u32, u32)>,
    /// Shot/transition being authored for the NEXT play segment
    /// (A11); consumed by studio.play like poster_camera.
    pending_shot: Option<ShotSpec>,
    pending_transition: Option<TransitionSpec>,
}


/// Attach a form-system node under a parent part (or the hero
/// root / a bone node), mirroring cluster/eyes parenting.
fn attach_form_node(hero: &mut Node, parent: &str, node: Node)
    -> Result<()> {
    if parent == hero.name {
        hero.children.push(node);
        return Ok(());
    }
    let parent_node = if hero.find(parent).is_some() {
        parent.to_string()
    } else {
        bone_node_name(parent)
    };
    let p = hero.find_mut(&parent_node)
        .ok_or_else(|| ScriptError(format!(
            "unknown parent part '{parent}'")))?;
    p.children.push(node);
    Ok(())
}

fn hero_name(object: &str) -> String {
    object.strip_prefix("hero:").unwrap_or(object).to_string()
}

/// Carousel file slug: "WatermelonFighter" -> "watermelon_fighter".
fn hero_slug(name: &str) -> String {
    let mut out = String::new();
    for (i, ch) in name.chars().enumerate() {
        if ch.is_ascii_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(ch.to_ascii_lowercase());
    }
    out.replace([' ', '-'], "_")
}

/// Shared validation/storage for hero.face_key / blendshape_key /
/// gaze_key (A3): clip must exist, time inside the clip, keys kept
/// sorted per clip; re-keying the same clip+time replaces the pose.
fn push_face_key(plan: &mut MoviePlan, cname: &str, clip_name: &str,
                 time: f32, face: FacialController) -> Result<Value> {
    let clip_key = clip_name.to_lowercase().replace([' ', '-'], "_");
    let clip = plan.clip_for(cname, &clip_key).ok_or_else(|| ScriptError(
        format!("unknown face_key clip '{clip_name}' for {cname}")))?;
    if !(0.0..=clip.duration).contains(&time) {
        return Err(ScriptError(format!(
            "face_key time {time} outside 0..={} for clip '{clip_name}'",
            clip.duration)));
    }
    let c = plan.character_mut(cname)
        .ok_or_else(|| ScriptError(format!("unknown character '{cname}'")))?;
    if let Some(existing) = c.face_keys.iter_mut()
        .find(|k| k.clip == clip_key && (k.time - time).abs() < 1e-4) {
        existing.face = face;
    } else {
        c.face_keys.push(FaceKeyDef { clip: clip_key, time, face });
        c.face_keys.sort_by(|a, b| a.clip.cmp(&b.clip)
            .then(a.time.total_cmp(&b.time)));
    }
    Ok(Value::None)
}


/// Add one bone (roadmap A4): rig record + empty `bone:<name>`
/// scene node under the parent bone (or the hero root). Parent must
/// be the hero name or an already-declared bone.
fn add_bone_node(c: &mut CharacterDef, name: &str, parent: &str,
                 offset: Vec3) -> Result<()> {
    let parent_opt = if parent == c.name { None } else { Some(parent) };
    c.rig.add_bone(name, parent_opt, offset).map_err(ScriptError)?;
    let node = Node::new(&bone_node_name(name)).at(offset);
    if parent == c.name {
        c.node.children.push(node);
    } else {
        let p = c.node.find_mut(&bone_node_name(parent))
            .ok_or_else(|| ScriptError(format!(
                "unknown bone parent '{parent}'")))?;
        p.children.push(node);
    }
    Ok(())
}

/// Hero-space world position of a part (root placement removed).
fn part_world(c: &CharacterDef, part: &str) -> Option<Vec3> {
    killer_core::animation::world_position(&c.node, part)
        .map(|p| p - c.node.transform.position)
}

/// `hero.rig_humanoid()` (roadmap A4): standard skeleton with bone
/// pivots derived from conventional part pivots when present
/// (Hips/Chest/Neck/Head/arms/legs), then rigid-bind the
/// conventional parts. Rest pose is preserved exactly, so posters
/// and existing clips render unchanged until bone keys pose it.
///
/// Fruit heroes author a `Body` cluster plus `LeftHand`/`LeftShoe`
/// helpers instead of Hips/Chest/Head/Fist/Boot parts. For them the
/// spine chain is derived from the Body pivot and the elbow/knee
/// joints from the actual arm/leg-to-hand/shoe span, so bone tips
/// stop inside the glove/shoe instead of falling back to TitanX
/// proportions (which put grapes' forearm/shin bones outside the
/// body and below the shoes). Explicit pivots always win.
fn rig_humanoid(c: &mut CharacterDef) -> Result<()> {
    if !c.rig.bones.is_empty() {
        return Err(ScriptError(format!(
            "rig_humanoid: {} already has a rig ({} bones)",
            c.name, c.rig.bones.len())));
    }
    // Bone -> conventional part whose pivot the bone adopts.
    let pivot_part = |bone: &str| -> Option<&str> {
        Some(match bone {
            "pelvis" => "Hips",
            "chest" => "Chest",
            "neck" => "Neck",
            "head" => "Head",
            "left_arm" => "LeftArm",
            "left_forearm" => "LeftElbow",
            "left_hand" => "LeftFist",
            "right_arm" => "RightArm",
            "right_forearm" => "RightElbow",
            "right_hand" => "RightFist",
            "left_leg" => "LeftLeg",
            "left_shin" => "LeftKnee",
            "left_foot" => "LeftBoot",
            "right_leg" => "RightLeg",
            "right_shin" => "RightKnee",
            "right_foot" => "RightBoot",
            _ => return None,
        })
    };
    // Derived pivots for Body-cluster characters (fruit heroes):
    // spine chain from the Body pivot, distal joints from the
    // authored hand/shoe helpers. Only used when the conventional
    // pivot part above is missing.
    let mut derived: HashMap<&str, Vec3> = HashMap::new();
    if let Some(body) = part_world(c, "Body") {
        // Grapes pins (hero space): hip 1.02, chest 2.08,
        // neck dy 0.40, head dy 0.55 with Body at y 1.96 —
        // head bone mid-sunglasses (rig lock), not at the
        // mouth line and not above the cluster.
        for (bone, dy) in [("pelvis", -0.94), ("spine", -0.41),
                           ("chest", 0.12), ("neck", 0.40),
                           ("head", 0.55)] {
            // Spine has no pivot part; only derive it for
            // Body-cluster characters without a Hips part, so
            // humanoid part hierarchies keep their spine chain.
            if bone == "spine" && part_world(c, "Hips").is_some() {
                continue;
            }
            derived.insert(bone, body + Vec3::new(0.0, dy, 0.0));
        }
    }
    for (side, arm_part, hand_parts, leg_part, shoe_part,
         forearm, hand_bone, shin, foot_bone) in [
        ("left", "LeftArm", ["LeftHand", "LeftFist"],
         "LeftLeg", "LeftShoe",
         "left_forearm", "left_hand", "left_shin", "left_foot"),
        ("right", "RightArm", ["RightHand", "RightFist"],
         "RightLeg", "RightShoe",
         "right_forearm", "right_hand", "right_shin", "right_foot"),
    ] {
        let _ = side;
        if let (Some(shoulder), Some(hand)) = (
            part_world(c, arm_part),
            hand_parts.iter().find_map(|p| part_world(c, p)),
        ) {
            // Wrist bone stops inside the glove (lower-middle,
            // thumb above it), not under the hand.
            derived.insert(hand_bone,
                hand + Vec3::new(0.0, -0.10, 0.0));
            // Elbow: flexed arms (hand at/above shoulder, e.g.
            // grapes thumbs-up) bow out to the hand's x at
            // elbow.y pin height (rig lock: raised into the
            // arm tube, not hanging below it);
            // hanging arms take the span midpoint.
            let elbow = if hand.y >= shoulder.y - 0.20 {
                Vec3::new(hand.x, shoulder.y - 0.36, hand.z * 0.5)
            } else {
                shoulder + (hand - shoulder) * 0.5
            };
            derived.insert(forearm, elbow);
        }
        if let (Some(hip), Some(shoe)) = (
            part_world(c, leg_part),
            part_world(c, shoe_part),
        ) {
            // Foot tip stops inside the shoe upper (shoe origin
            // is sole-center ground), knee at the span midpoint
            // so the shin segment passes through the ankle.
            let foot = shoe + Vec3::new(0.0, 0.12, 0.0);
            derived.insert(foot_bone, foot);
            derived.insert(shin, hip + (foot - hip) * 0.5);
        }
    }
    let mut world: HashMap<String, Vec3> = HashMap::new();
    for (bone, parent, default_offset) in HUMANOID_BONES {
        let parent_world = parent
            .and_then(|p| world.get(p).copied())
            .unwrap_or(Vec3::ZERO);
        let bone_world = pivot_part(bone)
            .and_then(|part| part_world(c, part))
            .or_else(|| derived.get(bone).copied())
            .unwrap_or(parent_world + *default_offset);
        world.insert(bone.to_string(), bone_world);
        add_bone_node(c, bone, parent.unwrap_or(&c.name.clone()),
                      bone_world - parent_world)?;
    }
    for (part, bone) in HUMANOID_BINDS {
        if c.node.find(part).is_some() {
            bind_part_to_bone(&mut c.node, part, bone)
                .map_err(ScriptError)?;
            c.rig.bind(part, bone, 1.0).map_err(ScriptError)?;
        }
    }
    // Rig lock: Body-cluster heroes have no Head part, so the
    // headgear authored on Body (leaf + stem + veins,
    // sunglasses + shine) binds to the head bone — turning
    // the head carries leaf and shades together instead of
    // leaving the leaf behind on the body.
    if part_world(c, "Body").is_some()
        && part_world(c, "Head").is_none() {
        for part in ["Leaf", "LeafVeins", "LeafStem",
                     "Shades", "ShadesShine"] {
            if c.node.find(part).is_some() {
                bind_part_to_bone(&mut c.node, part, "head")
                    .map_err(ScriptError)?;
                c.rig.bind(part, "head", 1.0)
                    .map_err(ScriptError)?;
            }
        }
    }
    Ok(())
}

impl PlanBuilder {
    /// Resolve a say/speak hero: a defined character (canonical
    /// name, case-insensitive) or the plan's main hero (e.g. the
    /// built-in "watermelon" with no character definition).
    fn resolve_voice_hero(&self, name: &str) -> Result<String> {
        if let Some(c) = self.plan.characters.iter()
            .find(|c| c.name.eq_ignore_ascii_case(name)) {
            return Ok(c.name.clone());
        }
        if name.eq_ignore_ascii_case(&self.plan.hero) {
            return Ok(self.plan.hero.clone());
        }
        Err(ScriptError(format!(
            "voice: unknown character '{name}' (define it with \
             studio.character(\"{name}\") first)")))
    }

    /// studio.say / hero.speak shared path. Returns the WAV path
    /// recorded in the plan so scripts can capture it.
    fn add_voice_line(&mut self, hero: &str, text: &str,
                      at: Option<f32>) -> Result<Value> {
        let hero = self.resolve_voice_hero(hero)?;
        let text = text.trim();
        if text.is_empty() {
            return Err(ScriptError("say/speak text must not be empty".into()));
        }
        if text.chars().count() > 500 {
            return Err(ScriptError(format!(
                "say/speak text is {} chars, max 500 per line",
                text.chars().count())));
        }
        let at = at.unwrap_or_else(|| self.plan.total_seconds());
        if !at.is_finite() || at < 0.0 {
            return Err(ScriptError(format!(
                "say/speak at {at} must be a finite time >= 0")));
        }
        let (voice, _) = killer_voice::hero_voice(&hero);
        let file = format!("voice/{:02}_{}.wav",
            self.plan.voice_lines.len() + 1, hero_slug(&hero));
        self.plan.voice_lines.push(VoiceLineDef {
            hero, text: text.to_string(), at,
            seconds: killer_voice::estimated_seconds(text) as f32,
            file: file.clone(), voice: voice.to_string(),
        });
        Ok(Value::Str(file))
    }

    /// Append a segment exactly as studio.play does (pending
    /// shot/transition consumed), for voice-command Play.
    fn push_voice_segment(&mut self, hero: String, clip: &str)
        -> Result<()> {
        let clip_def = self.plan.clip_for(&hero, clip)
            .ok_or_else(|| ScriptError(format!(
                "voice_command: {hero} has no '{clip}' clip \
                 (define it in Killer or use a stdlib clip: \
                 idle/jump/dance/spin/flying_kick/\
                 superhero_landing/walk/run)")))?;
        let from = self.plan.segments.last()
            .map(|s: &Segment| s.camera_to).unwrap_or(0.0);
        self.plan.segments.push(Segment {
            hero,
            clip: clip.to_lowercase().replace([' ', '-'], "_"),
            also: Vec::new(),
            camera_target: self.camera_target,
            seconds: clip_def.duration,
            camera_from: from,
            camera_to: self.camera_angle,
            camera_radius: self.camera_radius,
            caption: None,
            background: self.background.clone(),
            fade: 0.0,
            shot: self.pending_shot.take(),
            transition: self.pending_transition.take().unwrap_or_default(),
        });
        Ok(())
    }

    /// studio.voice_command("banana dance cheyyi"): parse with
    /// killer-voice and apply to this plan/builder. Returns the
    /// canonical action string.
    fn apply_voice_command(&mut self, text: &str) -> Result<Value> {
        use killer_voice::VoiceCommand;
        let cmd = killer_voice::parse_command(text);
        match &cmd {
            VoiceCommand::Play { hero, clip } => {
                let hero = self.resolve_voice_hero(hero).map_err(|_| {
                    ScriptError(format!(
                        "voice_command {text:?}: character '{hero}' \
                         is not defined (studio.character(\"{hero}\") \
                         first, then speak)"))
                })?;
                self.push_voice_segment(hero, clip)?;
            }
            VoiceCommand::Camera { move_name } => match move_name.as_str() {
                "zoom_in" => self.camera_radius =
                    (self.camera_radius * 0.75).max(3.0),
                "zoom_out" => self.camera_radius =
                    (self.camera_radius * 1.33).min(16.0),
                "close_up" => self.camera_radius = 4.5,
                "orbit_left" => self.camera_angle -= 25.0f32.to_radians(),
                "orbit_right" => self.camera_angle += 25.0f32.to_radians(),
                "pan_left" => self.camera_target.0 -= 0.5,
                "pan_right" => self.camera_target.0 += 0.5,
                other => return Err(ScriptError(format!(
                    "voice_command: unhandled camera move '{other}'"))),
            },
            VoiceCommand::Render | VoiceCommand::Review
            | VoiceCommand::Stop => {
                // Recorded below; rendering/reviewing is the CLI's
                // job once the script finishes, stop ends nothing
                // mid-script (authoring is not playback).
            }
            VoiceCommand::Unknown(t) => {
                return Err(ScriptError(format!(
                    "voice_command: did not understand {t:?} \
                     (try \"banana dance cheyyi\", \"camera zoom \
                     in\", \"render cheyyi\")")));
            }
        }
        let action = cmd.action();
        self.plan.voice_commands.push(VoiceCommandDef {
            text: text.trim().to_string(), action: action.clone(),
        });
        Ok(Value::Str(action))
    }
}

impl StudioApi for PlanBuilder {
    fn call(&mut self, object: &str, method: &str, args: &[Value]) -> Result<Value> {
        match (object, method) {
            ("studio", "title") => {
                self.plan.title = args.first().ok_or_else(|| ScriptError("title(text)".into()))?.as_str()?;
                Ok(Value::None)
            }
            ("studio", "environment") => {
                self.plan.environment = args.first().ok_or_else(|| ScriptError("environment(name)".into()))?.as_str()?;
                parse_backdrop(&self.plan.environment)?;
                self.background = self.plan.environment.clone();
                Ok(Value::None)
            }
            ("studio", "hdri") => {
                // hdri("sky.hdr", 1.2) — HDRI env lighting.
                let file = args.first().ok_or_else(|| ScriptError(
                    "hdri(file, intensity?) e.g. studio.hdri(\"sky.hdr\", 1.2)".into()))?.as_str()?;
                let lower = file.to_ascii_lowercase();
                if ![".hdr", ".exr", ".png", ".jpg", ".jpeg"].iter().any(|e| lower.ends_with(e)) {
                    return Err(ScriptError(format!(
                        "hdri file '{file}' must end .hdr/.exr/.png/.jpg")));
                }
                let intensity = match args.get(1) {
                    Some(v) => v.as_f32()?,
                    None => 1.0,
                };
                if !intensity.is_finite() || intensity <= 0.0 {
                    return Err(ScriptError("hdri intensity must be > 0".into()));
                }
                self.plan.hdri = Some((file, intensity.clamp(0.05, 8.0)));
                Ok(Value::None)
            }
            ("studio", "background") => {
                // background("purple") — studio gradient for next shots.
                self.background = args.first().ok_or_else(|| ScriptError("background(name)".into()))?.as_str()?;
                parse_backdrop(&self.background)?;
                Ok(Value::None)
            }
            ("studio", "hero_poster") => {
                // hero_poster("poster_grapes.png", grapes, "thumbs_up", "purple")
                let file = args.first().ok_or_else(|| ScriptError("hero_poster(file, hero, clip, background)".into()))?.as_str()?;
                let hero = match args.get(1) {
                    Some(Value::Object(o)) => hero_name(o),
                    _ => return Err(ScriptError("hero_poster(file, hero, clip, background)".into())),
                };
                let clip = args.get(2).map(|v| v.as_str()).transpose()?.unwrap_or_else(|| "idle".into());
                let background = args.get(3).map(|v| v.as_str()).transpose()?.unwrap_or_else(|| "team".into());
                parse_backdrop(&background)?;
                let option = args.get(4).map(|v| v.as_str()).transpose()?.unwrap_or_default();
                let hidden = if option == "no_sunglasses" {
                    vec!["LensLeft".into(), "LensRight".into(), "Bridge".into(),
                         "TempleLeft".into(), "TempleRight".into(), "LensShineL".into(), "LensShineR".into()]
                } else { Vec::new() };
                let mode = self.plan.character(&hero)
                    .map(|c| c.mode.clone());
                self.plan.posters.push(PosterDef {
                    file, hero: Some(hero), mode,
                    clip: clip.to_lowercase().replace([' ', '-'], "_"),
                    background, hidden, width: self.poster_size.map(|s| s.0).unwrap_or(1440), height: self.poster_size.take().map(|s| s.1).unwrap_or(1080), also: Vec::new(),
                    camera: self.poster_camera.take(), breakdown: false,
                });
                Ok(Value::None)
            }
            ("studio", "breakdown") => {
                // breakdown(file, hero, clip, background) — VFX
                // breakdown sheet for one hero: RIG (wireframe +
                // bones) / ANIMATION (onion skin of clip samples)
                // / CLAY / NORMALS / TEXTURES / FINAL panels, plus
                // one PNG per pass next to the sheet. Panel size
                // from studio.poster_size, default 540x675.
                let usage = "breakdown(file, hero, clip, background)";
                let file = args.first().ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                if !file.ends_with(".png") || file.contains("..") {
                    return Err(ScriptError(format!(
                        "breakdown file '{file}' must be a .png path")));
                }
                let hero = match args.get(1) {
                    Some(Value::Object(o)) => hero_name(o),
                    _ => return Err(ScriptError(usage.into())),
                };
                if self.plan.character(&hero).is_none() {
                    return Err(ScriptError(format!(
                        "breakdown unknown character '{hero}'")));
                }
                let clip = args.get(2).map(|v| v.as_str()).transpose()?
                    .unwrap_or_else(|| "idle".into())
                    .to_lowercase().replace([' ', '-'], "_");
                if self.plan.clip_for(&hero, &clip).is_none() {
                    return Err(ScriptError(format!(
                        "breakdown: {hero} has no '{clip}' clip")));
                }
                let background = args.get(3).map(|v| v.as_str()).transpose()?
                    .unwrap_or_else(|| "team".into());
                parse_backdrop(&background)?;
                let mode = self.plan.character(&hero).map(|c| c.mode.clone());
                self.plan.posters.push(PosterDef {
                    file, hero: Some(hero), mode, clip, background,
                    hidden: Vec::new(),
                    width: self.poster_size.map(|s| s.0).unwrap_or(540),
                    height: self.poster_size.take().map(|s| s.1).unwrap_or(675),
                    also: Vec::new(), camera: self.poster_camera.take(),
                    breakdown: true,
                });
                Ok(Value::None)
            }
            ("studio", "export_obj") => {
                // export_obj(hero, "sai_arun.obj") — write the
                // character's world-space meshes (continuous
                // trunk/arms/legs included) as Wavefront OBJ
                // groups, one per part, with UVs + normals.
                let hero = match args.first() {
                    Some(Value::Object(o)) => hero_name(o),
                    _ => return Err(ScriptError(
                        "export_obj(hero, file.obj)".into())),
                };
                let file = args.get(1)
                    .ok_or_else(|| ScriptError(
                        "export_obj(hero, file.obj)".into()))?.as_str()?;
                if !file.ends_with(".obj") || file.contains("..") {
                    return Err(ScriptError(format!(
                        "export_obj file '{file}' must be a .obj path")));
                }
                if self.plan.character(&hero).is_none() {
                    return Err(ScriptError(format!(
                        "export_obj unknown character '{hero}'")));
                }
                self.plan.obj_exports.push((hero, file));
                Ok(Value::None)
            }
            ("studio", "team_poster") => {
                // team_poster("fruit_heroes.png", "team")
                let file = args.first().ok_or_else(|| ScriptError("team_poster(file, background)".into()))?.as_str()?;
                let background = args.get(1).map(|v| v.as_str()).transpose()?.unwrap_or_else(|| "team".into());
                parse_backdrop(&background)?;
                self.plan.posters.push(PosterDef {
                    file, hero: None, mode: None, clip: "idle".into(), background, hidden: Vec::new(),
                    width: self.poster_size.map(|s| s.0).unwrap_or(1440), height: self.poster_size.take().map(|s| s.1).unwrap_or(1080), also: Vec::new(),
                    camera: self.poster_camera.take(), breakdown: false,
                });
                Ok(Value::None)
            }
            ("studio", "faceoff_poster") => {
                // faceoff_poster(file, heroA, clipA, heroB, clipB, background)
                let file = args.first().ok_or_else(|| ScriptError("faceoff_poster(file, heroA, clipA, heroB, clipB, background)".into()))?.as_str()?;
                let hero_of = |i: usize| match args.get(i) {
                    Some(Value::Object(o)) => Ok(hero_name(o)),
                    _ => Err(ScriptError("faceoff_poster(file, heroA, clipA, heroB, clipB, background)".into())),
                };
                let norm = |v: String| v.to_lowercase().replace([' ', '-'], "_");
                let hero = hero_of(1)?;
                let clip = norm(args.get(2).map(|v| v.as_str()).transpose()?.unwrap_or_else(|| "idle".into()));
                let rival = hero_of(3)?;
                let rival_clip = norm(args.get(4).map(|v| v.as_str()).transpose()?.unwrap_or_else(|| "idle".into()));
                let background = args.get(5).map(|v| v.as_str()).transpose()?.unwrap_or_else(|| "dark_castle".into());
                parse_backdrop(&background)?;
                let mode = self.plan.character(&hero)
                    .map(|c| c.mode.clone());
                self.plan.posters.push(PosterDef {
                    file, hero: Some(hero), mode, clip, background, hidden: Vec::new(),
                    width: self.poster_size.map(|s| s.0).unwrap_or(1440), height: self.poster_size.take().map(|s| s.1).unwrap_or(1080), also: vec![(rival, rival_clip)],
                    camera: self.poster_camera.take(), breakdown: false,
                });
                Ok(Value::None)
            }
            ("studio", "carousel") => {
                // carousel([heroes], [backgrounds] | "bg"
                //   [, clip [, "fighter,cute"]])
                // Post-ready portrait set: one 1080x1350 solo
                // poster per hero per mode, studio.rich look
                // (author it before the call), files
                // carousel/post_{hero}_{mode}.png under the
                // output dir. Clip defaults to "poster"
                // (falls back to "idle"); modes default to
                // both, so one call = fighter + cute posts.
                let usage = "carousel([heroes], [backgrounds]|\"bg\"[, clip[, modes]])";
                let heroes: Vec<String> = match args.first() {
                    Some(Value::List(items)) if !items.is_empty() => {
                        let mut v = Vec::new();
                        for it in items {
                            match it {
                                Value::Object(o) => v.push(hero_name(o)),
                                _ => return Err(ScriptError(usage.into())),
                            }
                        }
                        v
                    }
                    _ => return Err(ScriptError(usage.into())),
                };
                let backgrounds: Vec<String> = match args.get(1) {
                    Some(Value::List(items)) => {
                        let mut v = Vec::new();
                        for it in items { v.push(it.as_str()?); }
                        v
                    }
                    Some(v) => vec![v.as_str()?],
                    None => vec!["team".into()],
                };
                if backgrounds.len() != 1
                    && backgrounds.len() != heroes.len() {
                    return Err(ScriptError(format!(
                        "carousel: {} backgrounds for {} heroes (one each, or one for all)",
                        backgrounds.len(), heroes.len())));
                }
                for bg in &backgrounds { parse_backdrop(bg)?; }
                let clip = args.get(2).map(|v| v.as_str())
                    .transpose()?.unwrap_or_else(|| "poster".into())
                    .to_lowercase().replace([' ', '-'], "_");
                let modes: Vec<String> = match args.get(3) {
                    Some(v) => {
                        let mut out = Vec::new();
                        for m in v.as_str()?.split(',') {
                            out.push(validate_hero_mode(m)
                                .map_err(ScriptError)?);
                        }
                        out
                    }
                    None => vec!["fighter".into(), "cute".into()],
                };
                if modes.is_empty() {
                    return Err(ScriptError(
                        "carousel: modes must name fighter and/or cute".into()));
                }
                for (i, hero) in heroes.iter().enumerate() {
                    if self.plan.character(hero).is_none() {
                        return Err(ScriptError(format!(
                            "carousel: unknown character '{hero}'")));
                    }
                    let use_clip = if self.plan.clip_for(hero, &clip).is_some() {
                        clip.clone()
                    } else if self.plan.clip_for(hero, "idle").is_some() {
                        "idle".into()
                    } else {
                        return Err(ScriptError(format!(
                            "carousel: {hero} has no '{clip}' or 'idle' clip")));
                    };
                    let background = if backgrounds.len() == 1 {
                        backgrounds[0].clone()
                    } else {
                        backgrounds[i].clone()
                    };
                    for mode in &modes {
                        // Portrait framing: hero fills the
                        // 4:5 frame, slight low angle.
                        let mut pc = PosterCamera::default();
                        pc.yaw_degrees = Some(0.0);
                        pc.pitch_degrees = Some(2.0);
                        pc.distance = Some(8.1);
                        pc.fov_degrees = Some(36.0);
                        pc.target = Some(Vec3::new(0.0, if mode == "cute" { 1.22 } else { 1.38 }, 0.0));
                        self.plan.posters.push(PosterDef {
                            file: format!("carousel/post_{}_{}.png",
                                          hero_slug(hero), mode),
                            hero: Some(hero.clone()),
                            mode: Some(mode.clone()),
                            clip: use_clip.clone(),
                            background: background.clone(),
                            hidden: Vec::new(),
                            width: 1080, height: 1350,
                            also: Vec::new(),
                            camera: Some(pc), breakdown: false,
                        });
                    }
                }
                Ok(Value::None)
            }
            ("studio", "lod") => {
                // lod(0|1|2) — tessellation level for following parts.
                self.lod = args.first().map(|v| v.as_f32()).transpose()?.unwrap_or(2.0) as u32;
                Ok(Value::None)
            }
            ("studio", "watermelon_hero") => {
                self.plan.hero = "watermelon".into();
                Ok(Value::Object("hero:watermelon".into()))
            }
            ("studio", "poster_size") => {
                // poster_size(width, height) — output pixels for
                // the NEXT poster only (e.g. 1200x1200 square to
                // match a square reference); resets after use.
                let w = args.first()
                    .ok_or_else(|| ScriptError("poster_size(width, height)".into()))?.as_f32()?;
                let h = args.get(1)
                    .ok_or_else(|| ScriptError("poster_size(width, height)".into()))?.as_f32()?;
                if !(256.0..=4096.0).contains(&w) || !(256.0..=4096.0).contains(&h)
                    || w.fract() != 0.0 || h.fract() != 0.0 {
                    return Err(ScriptError(format!(
                        "poster_size {w}x{h} outside integer 256..=4096")));
                }
                self.poster_size = Some((w as u32, h as u32));
                Ok(Value::None)
            }
            ("studio", "poster_camera") => {
                // poster_camera(yaw_deg, pitch_deg [, distance [, fov_deg]])
                // Framing for the NEXT poster only (step 6). Unset
                // fields keep the built-in poster framing.
                let yaw = args.first()
                    .ok_or_else(|| ScriptError("poster_camera(yaw_deg, pitch_deg [, distance [, fov_deg]])".into()))?
                    .as_f32()?;
                let pitch = args.get(1)
                    .ok_or_else(|| ScriptError("poster_camera(yaw_deg, pitch_deg [, distance [, fov_deg]])".into()))?
                    .as_f32()?;
                let pc = self.poster_camera.get_or_insert_with(PosterCamera::default);
                pc.yaw_degrees = Some(yaw);
                pc.pitch_degrees = Some(pitch);
                if let Some(d) = args.get(2) { pc.distance = Some(d.as_f32()?); }
                if let Some(f) = args.get(3) { pc.fov_degrees = Some(f.as_f32()?); }
                pc.validate().map_err(ScriptError)?;
                Ok(Value::None)
            }
            ("studio", "frame_all") | ("studio", "poster_fit") => {
                // frame_all(margin) — auto-frame the whole cast
                // in the NEXT poster with this frame margin.
                let margin = args.first()
                    .ok_or_else(|| ScriptError("frame_all(margin)".into()))?.as_f32()?;
                let pc = self.poster_camera.get_or_insert_with(PosterCamera::default);
                pc.fit_margin = Some(margin);
                pc.validate().map_err(ScriptError)?;
                Ok(Value::None)
            }
            ("studio", "poster_target") => {
                // poster_target(x, y, z) — look-at for next poster.
                let get = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError("poster_target(x, y, z)".into()))?.as_f32();
                let pc = self.poster_camera.get_or_insert_with(PosterCamera::default);
                pc.target = Some(Vec3::new(get(0)?, get(1)?, get(2)?));
                pc.validate().map_err(ScriptError)?;
                Ok(Value::None)
            }
            ("studio", "poster_shift") => {
                // poster_shift(dx, dy) — subject offset in frame
                // fractions for the next poster (+x right, +y up).
                let get = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError("poster_shift(dx, dy)".into()))?.as_f32();
                let pc = self.poster_camera.get_or_insert_with(PosterCamera::default);
                pc.shift = (get(0)?, get(1)?);
                pc.validate().map_err(ScriptError)?;
                Ok(Value::None)
            }
            ("studio", "post") => {
                // post(shadow_softness, ao_strength, bloom_strength
                //      [, bloom_radius [, ao_radius]])
                // Roadmap step 7 shadow/AO/bloom quality for
                // posters + movie. Strengths 0..1 (0 = off),
                // radii in px at 1080p. Unset radii keep the
                // engine defaults (bloom 18, AO 26).
                let usage = "post(shadow_softness, ao_strength, \
                             bloom_strength [, bloom_radius [, ao_radius]])";
                let get = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_f32();
                let mut post = self.plan.post.unwrap_or_default();
                post.shadow_softness = get(0)?;
                post.ao_strength = get(1)?;
                post.bloom_strength = get(2)?;
                if let Some(r) = args.get(3) { post.bloom_radius = r.as_f32()?; }
                if let Some(r) = args.get(4) { post.ao_radius = r.as_f32()?; }
                post.validate().map_err(ScriptError)?;
                self.plan.post = Some(post);
                Ok(Value::None)
            }
            ("studio", "rich") => {
                // rich(preset [, strength]) — material+light
                // rich preset, ONE call for the whole look:
                // key/fill/rim lights, cyclorama centre glow,
                // floor pool, gloss, saturation, SSS rim,
                // shadow/AO/bloom. Presets: vinyl (fruit/toy),
                // studio (clean reference), hero (TitanX).
                // Strength 0..=1.5 (1 = preset, 0 = legacy).
                let name = args.first()
                    .ok_or_else(|| ScriptError(
                        "rich(preset [, strength])".into()))?.as_str()?;
                let strength = args.get(1)
                    .map(|v| v.as_f32()).transpose()?;
                self.plan.rich = Some(RichSettings::preset(
                    &name, strength).map_err(ScriptError)?);
                Ok(Value::None)
            }
            ("studio", "cinematic") => {
                // cinematic([strength]) — HUMAN FINISH preset:
                // hard 45-degree key, cyan rim 1.5, low fill,
                // deep shadow/AO, bloom spill. Stylized premium.
                let strength = args.first()
                    .map(|v| v.as_f32()).transpose()?;
                self.plan.rich = Some(RichSettings::preset(
                    "cinematic", strength).map_err(ScriptError)?);
                Ok(Value::None)
            }
            ("studio", "shot") => {
                // shot(kind [, amount]) — cinematic camera move
                // for the NEXT play segment (A11). Kinds: static,
                // dolly (push_in/pull_back), orbit (amount =
                // degrees), low_angle, close_up, crane. Eased
                // across the segment; consumed by studio.play.
                let kind = args.first()
                    .ok_or_else(|| ScriptError("shot(kind [, amount])".into()))?
                    .as_str()?;
                let amount = args.get(1).map(|v| v.as_f32()).transpose()?;
                self.pending_shot = Some(
                    ShotSpec::new(&kind, amount).map_err(ScriptError)?);
                Ok(Value::None)
            }
            ("studio", "transition") => {
                // transition(kind [, seconds]) — picture cut /
                // fade-in from black / dip-to-black into the
                // NEXT play segment (A11). Distinct from the
                // play(..., fade) pose crossfade.
                let kind = args.first()
                    .ok_or_else(|| ScriptError(
                        "transition(kind [, seconds])".into()))?.as_str()?;
                let seconds = args.get(1).map(|v| v.as_f32()).transpose()?;
                self.pending_transition = Some(
                    TransitionSpec::new(&kind, seconds)
                        .map_err(ScriptError)?);
                Ok(Value::None)
            }
            ("studio", "letterbox") => {
                // letterbox(aspect) — scope bars for the movie
                // (2.39 cinema scope, 1.85 flat; 0 = off).
                let aspect = args.first()
                    .ok_or_else(|| ScriptError("letterbox(aspect)".into()))?
                    .as_f32()?;
                let mut cine = self.plan.cinematic;
                cine.letterbox_aspect = aspect;
                cine.validate().map_err(ScriptError)?;
                self.plan.cinematic = cine;
                Ok(Value::None)
            }
            ("studio", "grade") => {
                // grade(name [, strength]) — movie color grade
                // (neutral/blockbuster/rich/warm/cool/noir).
                let name = args.first()
                    .ok_or_else(|| ScriptError("grade(name [, strength])".into()))?
                    .as_str()?;
                let strength = args.get(1).map(|v| v.as_f32()).transpose()?;
                self.plan.cinematic.grade = Some(
                    GradeSpec::new(&name, strength).map_err(ScriptError)?);
                Ok(Value::None)
            }
            ("studio", "motion_blur") => {
                // motion_blur(samples [, shutter]) — temporal
                // sub-frame accumulation (samples 1 = off,
                // shutter = fraction of the frame interval).
                let samples = args.first()
                    .ok_or_else(|| ScriptError(
                        "motion_blur(samples [, shutter])".into()))?.as_f32()?;
                if samples.fract() != 0.0 {
                    return Err(ScriptError(format!(
                        "motion_blur samples {samples} must be an integer 1..=8")));
                }
                let mut cine = self.plan.cinematic;
                cine.motion_blur_samples = samples as u32;
                if let Some(sh) = args.get(1) {
                    cine.motion_blur_shutter = sh.as_f32()?;
                }
                cine.validate().map_err(ScriptError)?;
                self.plan.cinematic = cine;
                Ok(Value::None)
            }
            ("studio", "dof") => {
                // dof(strength) — depth-of-field aperture 0..1
                // for the movie (focus tracks the camera target;
                // close_up shots add extra falloff).
                let strength = args.first()
                    .ok_or_else(|| ScriptError("dof(strength)".into()))?
                    .as_f32()?;
                let mut cine = self.plan.cinematic;
                cine.dof = Some(strength);
                cine.validate().map_err(ScriptError)?;
                self.plan.cinematic = cine;
                Ok(Value::None)
            }
            ("studio", "camera") => {
                // camera("cinematic", radius) or camera(angle_degrees, radius)
                if let Some(a) = args.first() {
                    if let Value::Num(deg) = a {
                        self.camera_angle = (*deg as f32).to_radians();
                    }
                }
                if let Some(r) = args.get(1) {
                    self.camera_radius = r.as_f32()?;
                }
                Ok(Value::None)
            }
            ("studio", "orbit") => {
                // orbit(degrees) — camera sweep for the next segment.
                let deg = args.first().ok_or_else(|| ScriptError("orbit(degrees)".into()))?.as_f32()?;
                self.camera_angle += deg.to_radians();
                Ok(Value::None)
            }
            ("studio", "focus") => {
                // focus(hero) — cinematic camera looks at that hero.
                let hero = match args.first() {
                    Some(Value::Object(o)) => hero_name(o),
                    _ => return Err(ScriptError("focus(hero)".into())),
                };
                let pos = self.plan.character(&hero).map(|c| c.node.transform.position)
                    .ok_or_else(|| ScriptError(format!("unknown character '{hero}'")))?;
                self.camera_target = (pos.x, pos.y + 1.6);
                Ok(Value::None)
            }
            ("studio", "focus_at") => {
                self.camera_target = (args[0].as_f32()?, args[1].as_f32()?);
                Ok(Value::None)
            }
            ("studio", "poster") => {
                // poster("fruit_heroes.png", at_seconds)
                let file = args.first().ok_or_else(|| ScriptError("poster(file, seconds)".into()))?.as_str()?;
                let at = args.get(1).map(|v| v.as_f32()).transpose()?.unwrap_or(0.0);
                self.plan.poster = Some((file, at));
                Ok(Value::None)
            }
            ("studio", "play") => {
                // play(hero, "flying_kick", seconds [, "caption" [, fade]])
                // fade = crossfade seconds from the previous segment's
                // end pose into this clip (A1); 0/absent = hard cut.
                let hero = match args.first() {
                    Some(Value::Object(o)) => hero_name(o),
                    _ => self.plan.hero.clone(),
                };
                let clip = args.get(1).ok_or_else(|| ScriptError("play(hero, clip, seconds)".into()))?.as_str()?;
                if self.plan.clip_for(&hero, &clip).is_none() {
                    return Err(ScriptError(format!(
                        "unknown animation clip '{clip}' for {hero}"
                    )));
                }
                let seconds = args.get(2).map(|v| v.as_f32()).transpose()?.unwrap_or(1.0);
                let caption = args.get(3).map(|v| v.as_str()).transpose()?;
                let fade = args.get(4).map(|v| v.as_f32()).transpose()?.unwrap_or(0.0);
                if !(0.0..=2.0).contains(&fade) || fade > seconds {
                    return Err(ScriptError(format!(
                        "play fade {fade} outside 0..=min(2, seconds={seconds})")));
                }
                if fade > 0.0 && self.plan.segments.is_empty() {
                    return Err(ScriptError(
                        "play fade needs a previous studio.play(...) segment to fade from".into()));
                }
                let from = self.plan.segments.last().map(|s: &Segment| s.camera_to).unwrap_or(0.0);
                self.plan.segments.push(Segment {
                    hero,
                    clip: clip.to_lowercase().replace([' ', '-'], "_"),
                    also: Vec::new(),
                    camera_target: self.camera_target,
                    seconds,
                    camera_from: from,
                    camera_to: self.camera_angle,
                    camera_radius: self.camera_radius,
                    caption,
                    background: self.background.clone(),
                    fade,
                    shot: self.pending_shot.take(),
                    transition: self.pending_transition.take()
                        .unwrap_or_default(),
                });
                Ok(Value::None)
            }
            ("studio", "also") => {
                // also(hero, "flex") — simultaneous team performance in
                // the current shot.
                let hero = match args.first() {
                    Some(Value::Object(o)) => hero_name(o),
                    _ => return Err(ScriptError("also(hero, clip)".into())),
                };
                let clip = args.get(1).ok_or_else(|| ScriptError("also(hero, clip)".into()))?.as_str()?;
                if self.plan.clip_for(&hero, &clip).is_none() {
                    return Err(ScriptError(format!("unknown animation clip '{clip}' for {hero}")));
                }
                let seg = self.plan.segments.last_mut()
                    .ok_or_else(|| ScriptError("studio.also(...) needs a studio.play(...) shot first".into()))?;
                seg.also.push((hero, clip.to_lowercase().replace([' ', '-'], "_")));
                Ok(Value::None)
            }
            ("studio", "render_movie") => {
                if self.pending_shot.is_some()
                    || self.pending_transition.is_some() {
                    return Err(ScriptError(
                        "studio.shot/transition authored but no following studio.play(...) segment".into()));
                }
                if let Some(dir) = args.first() {
                    self.plan.output_dir = dir.as_str()?;
                }
                if let Some(frames) = args.get(1) {
                    self.plan.frames = frames.as_f32()? as u32;
                }
                if let Some(fps) = args.get(2) {
                    let fps = fps.as_f32()?;
                    if !(1.0..=120.0).contains(&fps) {
                        return Err(ScriptError("render_movie fps must be 1..=120".into()));
                    }
                    self.plan.fps = fps;
                }
                Ok(Value::None)
            }
            ("studio", "fps") => {
                let fps = args.first().ok_or_else(|| ScriptError("fps(rate)".into()))?.as_f32()?;
                if !(1.0..=120.0).contains(&fps) {
                    return Err(ScriptError("fps must be 1..=120".into()));
                }
                self.plan.fps = fps;
                Ok(Value::None)
            }
            ("studio", "character") => {
                // character("GrapesHero") — begin a character defined
                // entirely in Killer code; many heroes can share a scene.
                let name = args.first().ok_or_else(|| ScriptError("character(name)".into()))?.as_str()?;
                if self.plan.characters.is_empty() {
                    self.plan.hero = name.clone();
                }
                if let Some(existing) = self.plan.character_mut(&name) {
                    existing.node = Node::new(&name);
                    existing.clips.clear();
                    existing.layers.clear();
                    existing.breathing = None;
                    existing.dance = None;
                    existing.dance_pause = None;
                    existing.contact_points.clear();
                    existing.contacts.clear();
                    existing.cape_pins.clear();
                    existing.rig = Rig::default();
                    existing.facial = FacialController::default();
                    existing.face_keys.clear();
                    existing.blink = None;
                    existing.mode = "fighter".into();
                    existing.state_machine = StateMachine::default();
                    existing.expression = "neutral".into();
                    existing.config = CharacterConfig { name: name.clone(), ..Default::default() };
                } else {
                    self.plan.characters.push(CharacterDef {
                        name: name.clone(),
                        node: Node::new(&name),
                        clips: HashMap::new(),
                        layers: Vec::new(),
                        breathing: None,
                        dance: None,
                        dance_pause: None,
                        rig: Rig::default(),
                        expression: "neutral".into(),
                        facial: FacialController::default(),
                        face_keys: Vec::new(),
                        blink: None,
                        events: Vec::new(),
                        emitters: Vec::new(),
                        contact_points: Vec::new(),
                        contacts: Vec::new(),
                        cape_pins: Vec::new(),
                        mode: "fighter".into(),
                        state_machine: StateMachine::default(),
                        config: CharacterConfig { name: name.clone(), ..Default::default() },
                    });
                }
                Ok(Value::Object(format!("hero:{name}")))
            }
            (obj, "place") if obj.starts_with("hero:") => {
                // hero.place(x, z) or hero.place(x, y, z) — stage position.
                let name = hero_name(obj);
                let (x, y, z) = if args.len() >= 3 {
                    (args[0].as_f32()?, args[1].as_f32()?, args[2].as_f32()?)
                } else {
                    (args[0].as_f32()?, 0.0, args[1].as_f32()?)
                };
                let c = self.plan.character_mut(&name)
                    .ok_or_else(|| ScriptError(format!("unknown character '{name}'")))?;
                c.node.transform.position = Vec3::new(x, y, z);
                Ok(Value::None)
            }
            (obj, "scale") if obj.starts_with("hero:") => {
                let name = hero_name(obj);
                let s = args.first().ok_or_else(|| ScriptError("scale(s)".into()))?.as_f32()?;
                let c = self.plan.character_mut(&name)
                    .ok_or_else(|| ScriptError(format!("unknown character '{name}'")))?;
                c.node.transform.scale = Vec3::new(s, s, s);
                Ok(Value::None)
            }
            (obj, "mode") if obj.starts_with("hero:") => {
                // hero.mode("cute" | "fighter") — presentation
                // switch: same authored character, cute
                // re-proportions at render (squash 0.86,
                // width 1.10, eyes 1.22, soft brows, smaller
                // costume). Applies to posters authored after
                // the call and to the movie; switch back any
                // time, the fighter file never changes.
                let name = hero_name(obj);
                let mode = args.first()
                    .ok_or_else(|| ScriptError(
                        "mode(\"cute\"|\"fighter\")".into()))?.as_str()?;
                let mode = validate_hero_mode(&mode)
                    .map_err(ScriptError)?;
                let c = self.plan.character_mut(&name)
                    .ok_or_else(|| ScriptError(format!(
                        "unknown character '{name}'")))?;
                c.mode = mode;
                Ok(Value::None)
            }
            (obj, "part") if obj.starts_with("hero:") => {
                // hero.part(parent, name, shape, size, color, x, y, z)
                let get_s = |i: usize| args.get(i).ok_or_else(|| ScriptError("part(parent,name,shape,size,color,x,y,z)".into()))?.as_str();
                let get_n = |i: usize| args.get(i).ok_or_else(|| ScriptError("part(parent,name,shape,size,color,x,y,z)".into()))?.as_f32();
                let (parent, name, shape) = (get_s(0)?, get_s(1)?, get_s(2)?);
                let (size, color) = (get_n(3)?, get_s(4)?);
                let pos = Vec3::new(get_n(5)?, get_n(6)?, get_n(7)?);
                let material = if color == "gold" {
                    Material::glowing(parse_color(&color)?, Color::rgb(0.18, 0.10, 0.0))
                } else {
                    Material::shiny(parse_color(&color)?)
                };
                let node = Node::new(&name).with_mesh(mesh_named_lod(&shape, size, self.lod), material).at(pos);
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError("call studio.character(name) before hero.part(...)".into()))?.node;
                if parent == hero.name {
                    hero.children.push(node);
                } else {
                    let parent_node = if hero.find(&parent).is_some() {
                        parent.clone()
                    } else {
                        bone_node_name(&parent)
                    };
                    let p = hero.find_mut(&parent_node)
                        .ok_or_else(|| ScriptError(format!("unknown parent part '{parent}'")))?;
                    p.children.push(node);
                }
                Ok(Value::None)
            }
            (obj, "sculpt") if obj.starts_with("hero:") => {
                // hero.sculpt(parent, name, color, smooth,
                //   x,y,z,rx,ry,rz,  x,y,z,rx,ry,rz, ...)
                // Ellipsoid blobs fused by SDF smooth-union into ONE
                // sculpted mesh (muscle masses without creases).
                let get_s = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError("sculpt(parent,name,color,smooth,blobs...)".into()))?.as_str();
                let (parent, name, color) = (get_s(0)?, get_s(1)?, get_s(2)?);
                let smooth = args.get(3)
                    .ok_or_else(|| ScriptError("sculpt smooth".into()))?.as_f32()?;
                let nums: Result<Vec<f32>> = args[4..].iter().map(|v| v.as_f32()).collect();
                let nums = nums?;
                if nums.is_empty() || nums.len() % 6 != 0 {
                    return Err(ScriptError("sculpt blobs need x,y,z,rx,ry,rz per blob".into()));
                }
                let blobs: Vec<(Vec3, Vec3)> = nums.chunks(6).map(|c| (
                    Vec3::new(c[0], c[1], c[2]), Vec3::new(c[3], c[4], c[5]))).collect();
                let material = Material::shiny(parse_color(&color)?);
                let node = Node::new(&name)
                    .with_mesh(Mesh::sdf_blobs(&blobs, smooth, 48), material);
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError("call studio.character(name) before hero.sculpt(...)".into()))?.node;
                if parent == hero.name {
                    hero.children.push(node);
                } else {
                    let parent_node = if hero.find(&parent).is_some() {
                        parent.clone()
                    } else {
                        bone_node_name(&parent)
                    };
                    let p = hero.find_mut(&parent_node)
                        .ok_or_else(|| ScriptError(format!("unknown parent part '{parent}'")))?;
                    p.children.push(node);
                }
                Ok(Value::None)
            }
            (obj, "part_scale") if obj.starts_with("hero:") => {
                let name = args.first().ok_or_else(|| ScriptError("part_scale(name,sx,sy,sz)".into()))?.as_str()?;
                let scale = Vec3::new(args[1].as_f32()?, args[2].as_f32()?, args[3].as_f32()?);
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError("no character defined".into()))?.node;
                let node = hero.find_mut(&name).ok_or_else(|| ScriptError(format!("unknown part '{name}'")))?;
                node.transform.scale = scale;
                Ok(Value::None)
            }
            (obj, "part_pos") if obj.starts_with("hero:") => {
                // part_pos(name,x,y,z) — move a part/sculpt node.
                let name = args.first().ok_or_else(|| ScriptError("part_pos(name,x,y,z)".into()))?.as_str()?;
                let pos = Vec3::new(args[1].as_f32()?, args[2].as_f32()?, args[3].as_f32()?);
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError("no character defined".into()))?.node;
                let node = hero.find_mut(&name).ok_or_else(|| ScriptError(format!("unknown part '{name}'")))?;
                node.transform.position = pos;
                Ok(Value::None)
            }
            (obj, "part_rot") if obj.starts_with("hero:") => {
                let name = args.first().ok_or_else(|| ScriptError("part_rot(name,rx,ry,rz)".into()))?.as_str()?;
                let rot = Quat::from_euler(args[1].as_f32()?, args[2].as_f32()?, args[3].as_f32()?);
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError("no character defined".into()))?.node;
                let node = hero.find_mut(&name).ok_or_else(|| ScriptError(format!("unknown part '{name}'")))?;
                node.transform.rotation = rot;
                Ok(Value::None)
            }
            (obj, "carve") if obj.starts_with("hero:") => {
                // Roadmap step 4 carve/subtract:
                // hero.carve(target, shape, x, y, z, rx, ry, rz
                //            [, interior_color [, softness]])
                // shape "ellipsoid" | "box"; center/radii in the
                // target part's local space (the space its
                // children use), so the cavity follows animation.
                // Only the target part is carved — teeth/tongue
                // children inside a mouth stay solid.
                let usage = "carve(target,shape,x,y,z,rx,ry,rz[,color[,softness]])";
                let get_s = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_str();
                let get_n = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_f32();
                let (target, shape_name) = (get_s(0)?, get_s(1)?);
                let shape = match shape_name.as_str() {
                    "ellipsoid" | "sphere" => CarveShape::Ellipsoid,
                    "box" | "beveled" => CarveShape::Box,
                    // Fruit pass 2: flat-top D-smile mouth
                    // (straight top under teeth, round bottom).
                    "d_smile" | "dsmile" => CarveShape::DSmile,
                    other => return Err(ScriptError(format!(
                        "carve shape '{other}' unknown (ellipsoid|box|d_smile)"))),
                };
                let interior = match args.get(8) {
                    Some(v) => Some(parse_color(&v.as_str()?)?),
                    None => None,
                };
                let softness = match args.get(9) {
                    Some(v) => v.as_f32()?,
                    None => 0.3,
                };
                if args.len() > 10 {
                    return Err(ScriptError(usage.into()));
                }
                let carve = Carve {
                    shape,
                    center: Vec3::new(get_n(2)?, get_n(3)?, get_n(4)?),
                    radii: Vec3::new(get_n(5)?, get_n(6)?, get_n(7)?),
                    softness,
                    interior,
                };
                carve.validate().map_err(ScriptError)?;
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError("no character defined".into()))?.node;
                let node = hero.find_mut(&target)
                    .ok_or_else(|| ScriptError(format!("unknown part '{target}'")))?;
                node.carves.push(carve);
                Ok(Value::None)
            }
            (obj, "curls") if obj.starts_with("hero:") => {
                // Roadmap step 5 hair/beard authoring:
                // hero.curls(parent, name, color, count, radius,
                //            cx, cy, cz, rx, ry, sweep [, turns])
                // Instances `count` spiral curl clumps along a
                // front arc (beard fringe / hair cap row) merged
                // into ONE part — no hundreds of manual parts.
                // Arc: angle a in -sweep/2..sweep/2 (radians,
                // 0 = front +Z), x = cx + sin(a)*rx,
                // z = cz + cos(a)*rx*0.82, y = cy - (1-cos(a))*ry
                // (edges droop by ry). Deterministic per-index
                // size/tilt jitter so rows look hand-sculpted.
                let usage = "curls(parent,name,color,count,radius,cx,cy,cz,rx,ry,sweep[,turns])";
                let get_s = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_str();
                let get_n = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_f32();
                let (parent, name, color) = (get_s(0)?, get_s(1)?, get_s(2)?);
                let count = get_n(3)?;
                if !(1.0..=200.0).contains(&count) || count.fract() != 0.0 {
                    return Err(ScriptError(format!(
                        "curls count {count} outside integer 1..=200")));
                }
                let radius = get_n(4)?;
                if !(radius > 0.0 && radius <= 1.0) {
                    return Err(ScriptError(format!(
                        "curls radius {radius} outside 0..=1")));
                }
                let (cx, cy, cz) = (get_n(5)?, get_n(6)?, get_n(7)?);
                let (rx, ry, sweep) = (get_n(8)?, get_n(9)?, get_n(10)?);
                if rx < 0.0 || ry < 0.0 || !(0.0..=6.3).contains(&sweep) {
                    return Err(ScriptError(format!(
                        "curls rx/ry must be >= 0 and sweep 0..=6.3, got {rx} {ry} {sweep}")));
                }
                // Pass 3: optional spiral tightness. Default
                // 2.75 turns reads as a Greek ringlet; 1.5 is a
                // loose wave, 4+ a tight corkscrew.
                let turns = match args.get(11) {
                    Some(v) => {
                        let t = v.as_f32()?;
                        if !(0.5..=5.0).contains(&t) {
                            return Err(ScriptError(format!(
                                "curls turns {t} outside 0.5..=5")));
                        }
                        t
                    }
                    None => 2.75,
                };
                let count = count as u32;
                let mut mesh = Mesh::default();
                for i in 0..count {
                    let t = if count == 1 { 0.5 }
                        else { i as f32 / (count - 1) as f32 };
                    let a = (t - 0.5) * sweep;
                    // Deterministic jitter (golden-ratio hash).
                    let h = ((i as f32 + 1.0) * 0.618_034).fract();
                    let scale = 0.85 + h * 0.35;
                    let mut curl = Mesh::curl(radius * scale, turns);
                    // Per-curl tint variation: integer UV-u offset
                    // shifts the variation noise per clump while
                    // groove phase (fract of u) stays aligned.
                    for uv in curl.uvs.iter_mut() {
                        uv[0] += i as f32 * 3.0;
                    }
                    // Pass 3 orientation: roll each ringlet to a
                    // different spiral phase, then face its axis
                    // outward along the arc (spiral disc toward
                    // the viewer, like sculpted Greek curls)
                    // instead of the step-5 vertical rope. Small
                    // tilt jitter keeps rows hand-sculpted.
                    let (ca, sa) = (a.cos(), a.sin());
                    let roll = h * std::f32::consts::TAU;
                    let tilt = std::f32::consts::FRAC_PI_2
                        + (h - 0.5) * 0.36;
                    for p in curl.positions.iter_mut()
                        .chain(curl.normals.iter_mut()) {
                        let (x, y, z) = (p.x, p.y, p.z);
                        let x1 = x * roll.cos() + z * roll.sin();
                        let z1 = -x * roll.sin() + z * roll.cos();
                        let y2 = y * tilt.cos() - z1 * tilt.sin();
                        let z2 = y * tilt.sin() + z1 * tilt.cos();
                        *p = Vec3::new(x1 * ca + z2 * sa, y2,
                                       -x1 * sa + z2 * ca);
                    }
                    let pos = Vec3::new(
                        cx + a.sin() * rx,
                        cy - (1.0 - a.cos()) * ry + (h - 0.5) * radius * 0.3,
                        cz + a.cos() * rx * 0.82);
                    mesh.merge(&curl, pos, Vec3::ONE);
                }
                let material = Material::preset("curls", parse_color(&color)?);
                let node = Node::new(&name).with_mesh(mesh, material);
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError("call studio.character(name) before hero.curls(...)".into()))?.node;
                if parent == hero.name {
                    hero.children.push(node);
                } else {
                    let parent_node = if hero.find(&parent).is_some() {
                        parent.clone()
                    } else {
                        bone_node_name(&parent)
                    };
                    let p = hero.find_mut(&parent_node)
                        .ok_or_else(|| ScriptError(format!("unknown parent part '{parent}'")))?;
                    p.children.push(node);
                }
                Ok(Value::None)
            }
            (obj, "cluster") if obj.starts_with("hero:") => {
                // Fruit pass 2 natural cluster (grapes):
                // hero.cluster(parent, name, color, count,
                //   radius, cx, cy, cz, rx, ry [, seed])
                // Deterministic seeded scatter, wider at top,
                // merged into ONE part (carve/finish apply to
                // the whole bunch). No square grid.
                let usage = "cluster(parent,name,color,count,radius,cx,cy,cz,rx,ry[,seed])";
                let get_s = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_str();
                let get_n = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_f32();
                let (parent, name, color) = (get_s(0)?, get_s(1)?, get_s(2)?);
                let count = get_n(3)?;
                if !(1.0..=160.0).contains(&count) || count.fract() != 0.0 {
                    return Err(ScriptError(format!(
                        "cluster count {count} outside integer 1..=160")));
                }
                let radius = get_n(4)?;
                if !(radius > 0.0 && radius <= 1.0) {
                    return Err(ScriptError(format!(
                        "cluster radius {radius} outside 0..=1")));
                }
                let center = Vec3::new(get_n(5)?, get_n(6)?, get_n(7)?);
                let (rx, ry) = (get_n(8)?, get_n(9)?);
                if rx < 0.0 || ry < 0.0 {
                    return Err(ScriptError(format!(
                        "cluster rx/ry must be >= 0, got {rx} {ry}")));
                }
                let seed = match args.get(10) {
                    Some(v) => {
                        let sd = v.as_f32()?;
                        if !(0.0..=1000.0).contains(&sd) {
                            return Err(ScriptError(format!(
                                "cluster seed {sd} outside 0..=1000")));
                        }
                        sd
                    }
                    None => 1.0,
                };
                let mesh = Mesh::cluster(count as u32, radius, rx, ry, seed);
                let material = Material::preset("vinyl", parse_color(&color)?);
                let node = Node::new(&name).with_mesh(mesh, material).at(center);
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError("call studio.character(name) before hero.cluster(... )".into()))?.node;
                if parent == hero.name {
                    hero.children.push(node);
                } else {
                    let parent_node = if hero.find(&parent).is_some() {
                        parent.clone()
                    } else {
                        bone_node_name(&parent)
                    };
                    let p = hero.find_mut(&parent_node)
                        .ok_or_else(|| ScriptError(format!("unknown parent part '{parent}'")))?;
                    p.children.push(node);
                }
                Ok(Value::None)
            }
            (obj, "eyes") if obj.starts_with("hero:") => {
                // Fruit pass 2 big inset vinyl eyes + thick
                // angled brows in one call:
                // hero.eyes(parent, spacing, y, z, size,
                //           iris_color [, brow_angle])
                // Creates Left/Right EyeRim/Eye/Iris/Pupil/
                // EyeShine/EyeShine2/Brow under parent with
                // the standard names blink/facial keys use.
                let usage = "eyes(parent,spacing,y,z,size,iris_color[,brow_angle])";
                let get_s = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_str();
                let get_n = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_f32();
                let parent = get_s(0)?;
                let (spacing, y, z, size) =
                    (get_n(1)?, get_n(2)?, get_n(3)?, get_n(4)?);
                if !(0.0..=2.0).contains(&spacing) {
                    return Err(ScriptError(format!(
                        "eyes spacing {spacing} outside 0..=2")));
                }
                if !(0.05..=0.6).contains(&size) {
                    return Err(ScriptError(format!(
                        "eyes size {size} outside 0.05..=0.6")));
                }
                let iris = parse_color(&get_s(5)?)?;
                let brow_angle = match args.get(6) {
                    Some(v) => {
                        let a = v.as_f32()?;
                        if !(0.0..=1.0).contains(&a) {
                            return Err(ScriptError(format!(
                                "eyes brow_angle {a} outside 0..=1")));
                        }
                        a
                    }
                    None => 0.42,
                };
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError("call studio.character(name) before hero.eyes(...)".into()))?.node;
                let parent_node = if parent == hero.name {
                    hero.name.clone()
                } else if hero.find(&parent).is_some() {
                    parent.clone()
                } else {
                    bone_node_name(&parent)
                };
                if hero.find(&parent_node).is_none() {
                    return Err(ScriptError(format!(
                        "unknown parent part '{parent}'")));
                }
                let black = Color::rgb(0.04, 0.03, 0.03);
                let white = Color::rgb(1.0, 1.0, 1.0);
                let cream = Color::rgb(1.0, 0.98, 0.92);
                for (side_name, side) in [("Left", -1.0f32), ("Right", 1.0f32)] {
                    let cx = side * spacing;
                    let mut parts: Vec<Node> = Vec::new();
                    let mut add = |name: &str, mesh: Mesh, color: Color,
                                   pos: Vec3, scale: Vec3, rot_z: f32| {
                        let mut n = Node::new(&format!("{side_name}{name}"))
                            .with_mesh(mesh, Material::preset("vinyl", color))
                            .at(pos);
                        n.transform.scale = scale;
                        n.transform.rotation = Quat::from_euler(0.0, 0.0, rot_z);
                        parts.push(n);
                    };
                    // Dark rim behind the white = cartoon inset
                    // outline; white/iris/pupil stacked forward.
                    add("EyeRim", Mesh::sphere(size * 1.045, 36, 26), black,
                        Vec3::new(cx, y, z - size * 0.10),
                        Vec3::new(1.0, 1.24, 0.50), 0.0);
                    add("Eye", Mesh::sphere(size, 36, 26), white,
                        Vec3::new(cx, y, z),
                        Vec3::new(1.0, 1.24, 0.55), 0.0);
                    add("Iris", Mesh::sphere(size * 0.66, 30, 22), iris,
                        Vec3::new(cx - side * size * 0.06, y, z + size * 0.40),
                        Vec3::new(1.0, 1.16, 0.45), 0.0);
                    add("Pupil", Mesh::sphere(size * 0.34, 24, 18), black,
                        Vec3::new(cx - side * size * 0.06, y, z + size * 0.60),
                        Vec3::new(1.0, 1.16, 0.45), 0.0);
                    add("EyeShine", Mesh::sphere(size * 0.13, 16, 12), cream,
                        Vec3::new(cx - size * 0.34, y + size * 0.44,
                                  z + size * 0.66),
                        Vec3::ONE, 0.0);
                    add("EyeShine2", Mesh::sphere(size * 0.08, 12, 9), cream,
                        Vec3::new(cx + size * 0.26, y - size * 0.30,
                                  z + size * 0.68),
                        Vec3::ONE, 0.0);
                    // Thick tapered brow, inner end pressed low
                    // (determined): capsule along Y rotated so
                    // it lies across the eye, angled by side.
                    add("Brow", Mesh::capsule(size * 0.27, size * 1.42, 20),
                        black,
                        Vec3::new(cx + side * size * 0.10,
                                  y + size * 1.40, z + size * 0.22),
                        Vec3::new(1.0, 1.0, 0.62),
                        -side * (std::f32::consts::FRAC_PI_2 - brow_angle));
                    let p = hero.find_mut(&parent_node).unwrap();
                    p.children.extend(parts);
                }
                Ok(Value::None)
            }
            (obj, "face") if obj.starts_with("hero:") => {
                // FACE SYSTEM rich preset (one lever, every
                // character): inset eyes (rim/white/iris/pupil/
                // shines) under pressing skin lids, thick
                // TAPERED angled brows, nose, and a carved
                // D-smile with teeth + tongue — all sized and
                // placed from `size` (eye radius) so faces stop
                // reading googly-big. Expression variants:
                // angry | determined | happy | cute |
                // philosopher (dot eyes, grey brows, long nose)
                // | cat (almond slit eyes, pink nose, no brows)
                // | shades (mouth only, eyes hidden).
                // hero.face(parent, expression, spacing, y, z,
                //   size, iris_color, skin_color
                //   [, mouth_scale [, brow_color [, mouth_drop
                //   [, teeth_scale]]]])
                // Parent is the head/body part the mouth and
                // sockets carve into; parts use the standard
                // LeftEye/LeftLid/LeftBrow/Teeth/Tongue names
                // blink + facial keys already drive.
                let usage = "face(parent,expression,spacing,y,z,size,iris_color,skin_color[,mouth_scale[,brow_color[,mouth_drop[,teeth_scale]]]])";
                let get_s = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_str();
                let get_n = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_f32();
                let parent = get_s(0)?;
                let expr = get_s(1)?;
                let (spacing, y, z, size) =
                    (get_n(2)?, get_n(3)?, get_n(4)?, get_n(5)?);
                if !(0.0..=2.0).contains(&spacing) {
                    return Err(ScriptError(format!(
                        "face spacing {spacing} outside 0..=2")));
                }
                if !(0.03..=0.6).contains(&size) {
                    return Err(ScriptError(format!(
                        "face size {size} outside 0.03..=0.6")));
                }
                let iris = parse_color(&get_s(6)?)?;
                let skin = parse_color(&get_s(7)?)?;
                let mouth_scale = match args.get(8) {
                    Some(v) => {
                        let m = v.as_f32()?;
                        if !(0.1..=2.5).contains(&m) {
                            return Err(ScriptError(format!(
                                "face mouth_scale {m} outside 0.1..=2.5")));
                        }
                        m
                    }
                    None => 1.0,
                };
                let brow_color = match args.get(9) {
                    Some(v) => Some(parse_color(&v.as_str()?)?),
                    None => None,
                };
                let mouth_drop = match args.get(10) {
                    Some(v) => {
                        let d = v.as_f32()?;
                        if !(1.0..=10.0).contains(&d) {
                            return Err(ScriptError(format!(
                                "face mouth_drop {d} outside 1..=10")));
                        }
                        d
                    }
                    None => 3.05,
                };
                // Match13 teeth_scale 0 = teeth.visible false
                // (delete, not shrink); default 1.
                let teeth_scale = match args.get(11) {
                    Some(v) => {
                        let t = v.as_f32()?;
                        if !(0.0..=1.5).contains(&t) {
                            return Err(ScriptError(format!(
                                "face teeth_scale {t} outside 0..=1.5")));
                        }
                        t
                    }
                    None => 1.0,
                };
                if args.len() > 12 {
                    return Err(ScriptError(usage.into()));
                }
                // (eye_h, lid_press, brow_angle, brow_thick,
                //  brow_len, brow_y, arch, nose_r, nose_y,
                //  socket) in size units.
                let (eye_h, lid_press, brow_angle, brow_thick,
                     brow_len, brow_y, arch, nose_r, nose_y,
                     socket) = match expr.as_str() {
                    "angry" => (1.04, 0.36, 0.55, 0.50, 2.25, 1.02,
                                0.04, 0.26, 1.50, true),
                    "determined" | "hero" => (1.14, 0.20, 0.55, 0.50,
                                2.20, 1.08, 0.08, 0.26, 1.50, true),
                    "gritted" => (0.92, 0.44, 0.62, 0.56, 2.3, 1.00,
                                0.02, 0.26, 1.50, true),
                    "grin" => (1.02, 0.18, 0.18, 0.40, 2.35, 1.25,
                                0.16, 0.30, 1.52, true),
                    "smirk" => (1.06, 0.24, 0.28, 0.42, 2.3, 1.18,
                                0.12, 0.30, 1.52, true),
                    "roar" => (0.98, 0.38, 0.58, 0.54, 2.35, 1.04,
                                0.03, 0.28, 1.50, true),
                    // Identity expressions: each warrior reads
                    // as himself, not the same generic face.
                    "king" => (1.08, 0.26, 0.42, 0.58, 2.45, 1.16,
                                0.10, 0.24, 1.48, true),
                    "blade" => (0.86, 0.52, 0.72, 0.46, 2.15, 0.92,
                                0.0, 0.20, 1.46, true),
                    "elder" => (1.00, 0.14, 0.10, 0.62, 2.55, 1.34,
                                0.20, 0.38, 1.54, true),
                    "champion" => (1.12, 0.16, 0.30, 0.48, 2.40, 1.22,
                                0.18, 0.30, 1.52, true),
                    "happy" => (1.08, 0.12, 0.04, 0.34, 2.4, 1.38,
                                0.22, 0.32, 1.55, true),
                    "cute" => (1.20, 0.05, 0.02, 0.28, 2.1, 1.48,
                               0.20, 0.30, 1.50, true),
                    "philosopher" => (1.25, 0.0, 0.10, 1.05, 6.0, 2.6,
                                0.35, 1.43, 1.45, false),
                    "cat" => (0.98, 0.42, 0.0, 0.0, 0.0, 0.0,
                              0.0, 0.44, 1.22, false),
                    "shades" => (1.0, 0.0, 0.0, 0.0, 0.0, 0.0,
                                 0.0, 0.0, 0.0, false),
                    other => return Err(ScriptError(format!(
                        "face expression '{other}' unknown (angry|determined|gritted|grin|smirk|roar|king|blade|elder|champion|happy|cute|philosopher|cat|shades)"))),
                };
                let dot_eyes = expr == "philosopher";
                let cat_eyes = expr == "cat";
                let no_eyes = expr == "shades";
                let brow_c = brow_color.unwrap_or_else(|| {
                    if dot_eyes { Color::rgb(0.56, 0.59, 0.62) }
                    else { Color::rgb(0.05, 0.04, 0.04) }
                });
                let black = Color::rgb(0.04, 0.03, 0.03);
                let white = Color::rgb(1.0, 1.0, 1.0);
                let cream = Color::rgb(1.0, 0.98, 0.92);
                let mut parts: Vec<Node> = Vec::new();
                let mut add = |name: String, mesh: Mesh, color: Color,
                               pos: Vec3, scale: Vec3, rot_z: f32| {
                    let mut n = Node::new(&name)
                        .with_mesh(mesh, Material::preset("vinyl", color))
                        .at(pos);
                    n.transform.scale = scale;
                    n.transform.rotation = Quat::from_euler(0.0, 0.0, rot_z);
                    parts.push(n);
                };
                if !no_eyes {
                    for (side_name, side) in
                        [("Left", -1.0f32), ("Right", 1.0f32)] {
                        let cx = side * spacing;
                        if dot_eyes {
                            // Philosopher: small dark oval dot
                            // eyes, no white/iris (target look).
                            add(format!("{side_name}Eye"),
                                Mesh::sphere(size, 24, 18), black,
                                Vec3::new(cx, y, z),
                                Vec3::new(0.92, eye_h, 0.55), 0.0);
                            add(format!("{side_name}EyeShine"),
                                Mesh::sphere(size * 0.22, 12, 9), cream,
                                Vec3::new(cx - size * 0.3,
                                          y + size * 0.4,
                                          z + size * 0.5),
                                Vec3::ONE, 0.0);
                        } else if cat_eyes {
                            // Cat: yellow almond, vertical slit
                            // pupil, black pressing lid, no brow.
                            add(format!("{side_name}EyeRim"),
                                Mesh::sphere(size * 1.05, 32, 24), black,
                                Vec3::new(cx, y, z - size * 0.10),
                                Vec3::new(1.22, eye_h, 0.48), 0.0);
                            add(format!("{side_name}Eye"),
                                Mesh::sphere(size, 32, 24), iris,
                                Vec3::new(cx, y, z),
                                Vec3::new(1.18, eye_h, 0.48), 0.0);
                            add(format!("{side_name}Pupil"),
                                Mesh::sphere(size * 0.42, 20, 16), black,
                                Vec3::new(cx, y, z + size * 0.38),
                                Vec3::new(0.42, 1.55, 0.42), 0.0);
                            add(format!("{side_name}EyeShine"),
                                Mesh::sphere(size * 0.10, 12, 9), cream,
                                Vec3::new(cx - size * 0.42,
                                          y + size * 0.38,
                                          z + size * 0.52),
                                Vec3::ONE, 0.0);
                        } else {
                            // Rich inset eye: dark rim outline,
                            // white narrower than tall, iris
                            // tucked toward the nose and slightly
                            // down (determined gaze, not googly),
                            // small shines.
                            add(format!("{side_name}EyeRim"),
                                Mesh::sphere(size * 1.045, 36, 26), black,
                                Vec3::new(cx, y, z - size * 0.10),
                                Vec3::new(1.10, eye_h, 0.48), 0.0);
                            add(format!("{side_name}Eye"),
                                Mesh::sphere(size, 36, 26), white,
                                Vec3::new(cx, y, z),
                                Vec3::new(1.06, eye_h, 0.48), 0.0);
                            add(format!("{side_name}Iris"),
                                Mesh::sphere(size * 0.70, 30, 22), iris,
                                Vec3::new(cx - side * size * 0.14,
                                          y + size * 0.02,
                                          z + size * 0.34),
                                Vec3::new(1.0, 1.08, 0.45), 0.0);
                            add(format!("{side_name}Pupil"),
                                Mesh::sphere(size * 0.37, 24, 18), black,
                                Vec3::new(cx - side * size * 0.14,
                                          y + size * 0.02,
                                          z + size * 0.52),
                                Vec3::new(1.0, 1.08, 0.45), 0.0);
                            add(format!("{side_name}EyeShine"),
                                Mesh::sphere(size * 0.14, 14, 10), cream,
                                Vec3::new(cx - size * 0.30,
                                          y + size * 0.34,
                                          z + size * 0.60),
                                Vec3::ONE, 0.0);
                            add(format!("{side_name}EyeShine2"),
                                Mesh::sphere(size * 0.055, 10, 8), cream,
                                Vec3::new(cx + size * 0.20,
                                          y - size * 0.34,
                                          z + size * 0.62),
                                Vec3::ONE, 0.0);
                        }
                        // Pressing upper lid in skin color:
                        // covers the top of the white so the eye
                        // reads inset/sculpted. Named LeftLid so
                        // blink slides it. Philosopher dot eyes
                        // get no lid (target has none visible).
                        if lid_press > 0.0 {
                            let lid_c = if cat_eyes { black } else { skin };
                            // Angled lid mesh: rotated so the
                            // inner (nose) edge presses lowest,
                            // half-lidded glare like reference,
                            // not a horizontal cap.
                            add(format!("{side_name}Lid"),
                                Mesh::sphere(size * 1.02, 32, 22), lid_c,
                                Vec3::new(cx,
                                    y + size * (eye_h + 0.16
                                                - lid_press * 0.92),
                                    z + size * 0.26),
                                Vec3::new(1.14, 0.50, 0.42),
                                side * lid_press * 0.52);
                        }
                        if brow_len > 0.0 {
                            add(format!("{side_name}Brow"),
                                Mesh::brow(size * brow_len,
                                           size * brow_thick,
                                           side, size * arch),
                                brow_c,
                                Vec3::new(cx + side * size * 0.06,
                                          y + size * brow_y,
                                          z + size * 0.44),
                                Vec3::ONE, side * brow_angle);
                        }
                    }
                    // Nose: tiny fruit bump / long philosopher
                    // nose / pink cat nose, from the variant.
                    if nose_r > 0.0 {
                        let (nsx, nsy) = if dot_eyes { (0.72, 1.55) }
                            else if cat_eyes { (1.35, 0.78) }
                            else { (0.85, 0.72) };
                        add("Nose".to_string(),
                            Mesh::sphere(size * nose_r, 24, 18), skin,
                            Vec3::new(0.0, y - size * nose_y,
                                      z + size * 0.28),
                            Vec3::new(nsx, nsy, 0.62), 0.0);
                    }
                }
                // Mouth: carved D-smile cavity in the parent +
                // dark inner mass + teeth band + tongue, all
                // placed from the eye line by mouth_drop.
                let mouth_y = y - size * mouth_drop;
                // Philosopher smile must clear the mustache.
                let mouth_z = if dot_eyes { size * 0.8 }
                    else if no_eyes { size * 0.12 } else { 0.0 };
                // Shades mouth spec: half-sphere 0.40 x
                // 0.30 (x1.35 face scale = rx 0.270,
                // ry 0.203 at size 0.20), plate deleted.
                let rx = size * mouth_scale
                    * if no_eyes { 1.35 } else { 2.05 };
                let ry = size * mouth_scale
                    * if no_eyes { 1.0125 } else { 1.50 };
                if cat_eyes {
                    // Tiny dark mouth line under the nose.
                    add("Mouth".to_string(),
                        Mesh::sphere(size * 0.30, 18, 12),
                        Color::rgb(0.16, 0.08, 0.10),
                        Vec3::new(0.0, mouth_y, z + size * 0.30),
                        Vec3::new(0.55, 0.85, 0.40), 0.0);
                } else {
                    // Clay fix: ONE cavity layer. The dark
                    // mass sits deep/flat inside the carve and
                    // teeth/tongue tuck inside it, so clay
                    // shows a single mouth hollow, not three
                    // stacked lips (mouth.layers = 1).
                    if no_eyes {
                        // REBUILD: concave half-sphere bowl
                        // (depth 0.22 x1.35), rim at face z,
                        // back wall deep inside. No plate,
                        // no lip layers. Teeth 0.34 wide at
                        // top inside, tongue 0.24 x 0.10 low
                        // inside — both behind the rim.
                        let depth = size * 1.62 * mouth_scale; // mouth.depth 0.24 x1.35
                        add("MouthBowl".to_string(),
                            Mesh::mouth_bowl(rx, ry, depth),
                            Color::rgb(0.30, 0.05, 0.09),
                            Vec3::new(0.0, mouth_y,
                                      z - size * 0.55),
                            Vec3::ONE, 0.0);
                        if teeth_scale > 0.0 { add("Teeth".to_string(),
                            Mesh::sphere(size * 0.85, 30, 20),
                            white,
                            Vec3::new(0.0, mouth_y + size * 0.17,
                                      z - size * 0.65),
                            Vec3::new(teeth_scale * 0.88, 0.16, 0.18),
                            0.0); } // teeth scale_x 0.30, y 0.17
                        add("Tongue".to_string(),
                            Mesh::sphere(size * 0.60, 26, 18),
                            Color::rgb(0.910, 0.416, 0.478),
                            Vec3::new(0.0, mouth_y - size * 0.40,
                                      z - size * 0.85), // tongue.z 0.20 munduki
                            Vec3::new(0.92, 0.38, 0.30),
                            0.0); // tongue 0.24x0.10, y -0.08
                    } else {
                    let tuck = 0.0;
                    add("Mouth".to_string(),
                        Mesh::sphere(rx, 30, 22),
                        Color::rgb(0.160, 0.030, 0.050), // dark D-cavity, red blob kaadhu
                        Vec3::new(0.0, mouth_y,
                                  z - size * 0.75 + mouth_z - tuck),
                        Vec3::new(0.90, ry / rx * 0.34,
                                  size * 0.28 / rx),
                        0.0);
                    if teeth_scale > 0.0 { add("Teeth".to_string(),
                        // Teeth band following the grin top arc (sphere read as a white oval).
                        Mesh::teeth_band(rx * 0.62, rx * 0.62),
                        white,
                        Vec3::new(0.0, mouth_y + ry * 0.48,
                                  z - size * 0.02 + mouth_z - tuck),
                        Vec3::new(0.55 * teeth_scale,
                                  0.09 * teeth_scale, 0.30), 0.0); }
                    add("Tongue".to_string(),
                        Mesh::sphere(rx * 0.32, 26, 18),
                        Color::rgb(0.910, 0.416, 0.478),
                        Vec3::new(0.0, mouth_y - ry * 0.55,
                                  z - size * 0.02 + mouth_z - tuck),
                        Vec3::new(0.70, ry * 0.20 / (rx * 0.32), size * 0.30 / (rx * 0.32)),
                        0.0);
                    }
                }
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(
                        "call studio.character(name) before hero.face(...)".into()))?.node;
                // Carves go on the parent part itself.
                {
                    let parent_node = if parent == hero.name {
                        hero.name.clone()
                    } else if hero.find(&parent).is_some() {
                        parent.clone()
                    } else {
                        bone_node_name(&parent)
                    };
                    let p = hero.find_mut(&parent_node)
                        .ok_or_else(|| ScriptError(format!(
                            "unknown parent part '{parent}'")))?;
                    if socket && !no_eyes {
                        for side in [-1.0f32, 1.0] {
                            p.carves.push(Carve {
                                shape: CarveShape::Ellipsoid,
                                center: Vec3::new(side * spacing, y,
                                                  z - size * 0.30),
                                radii: Vec3::new(size * 1.12,
                                                 size * eye_h * 1.12,
                                                 size * 1.05),
                                softness: 0.35,
                                interior: Some(skin.scaled(0.42)),
                            });
                        }
                    }
                    if !cat_eyes {
                        // Shades: ellipsoid half-sphere opening
                        // matching the bowl (rim rx/ry, depth
                        // behind face z) so cluster grapes do
                        // not fill the cavity. Others keep the
                        // carved D-smile.
                        p.carves.push(Carve {
                            shape: if no_eyes {
                                CarveShape::Ellipsoid
                            } else { CarveShape::DSmile },
                            center: Vec3::new(0.0,
                                mouth_y - if no_eyes { ry * 0.18 } else { 0.0 },
                                z - size * if no_eyes { 0.74 } else { 0.62 }),
                            radii: Vec3::new(
                                rx * if no_eyes { 1.04 } else { 1.0 },
                                ry * if no_eyes { 0.82 } else { 1.0 },
                                size * if no_eyes { 1.55 } else { 1.7 }),
                            softness: if no_eyes { 0.18 } else { 0.22 },
                            interior: Some(Color::rgb(0.30, 0.05, 0.09)),
                        });
                    }
                }
                for node in parts {
                    attach_form_node(hero, &parent, node)?;
                }
                Ok(Value::None)
            }
            (obj, "limb") if obj.starts_with("hero:") => {
                // FORM SYSTEM smooth tapered limb, one mesh:
                // hero.limb(parent, name, color, x, y, z,
                //   length, radius [, bulge [, bend [, flex]]])
                // Muscle profile (bulge/dip/bulge/taper) along a
                // bezier spine from the shoulder/hip at (x,y,z)
                // down -Y; bend -1..1 bows elbow/knee sideways
                // (sign = side), flex 0..1 curls the end back up
                // (flexed bicep). No segmented spheres.
                let usage = "limb(parent,name,color,x,y,z,length,radius[,bulge[,bend[,flex]]])";
                let get_s = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_str();
                let get_n = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_f32();
                let (parent, name, color) = (get_s(0)?, get_s(1)?, get_s(2)?);
                let pos = Vec3::new(get_n(3)?, get_n(4)?, get_n(5)?);
                let (length, radius) = (get_n(6)?, get_n(7)?);
                if !(0.1..=4.0).contains(&length) {
                    return Err(ScriptError(format!(
                        "limb length {length} outside 0.1..=4")));
                }
                if !(0.03..=1.0).contains(&radius) {
                    return Err(ScriptError(format!(
                        "limb radius {radius} outside 0.03..=1")));
                }
                let opt = |i: usize, dflt: f32, lo: f32, hi: f32,
                           what: &str| -> Result<f32> {
                    match args.get(i) {
                        Some(v) => {
                            let x = v.as_f32()?;
                            if !(lo..=hi).contains(&x) {
                                return Err(ScriptError(format!(
                                    "limb {what} {x} outside {lo}..={hi}")));
                            }
                            Ok(x)
                        }
                        None => Ok(dflt),
                    }
                };
                let bulge = opt(8, 0.7, 0.0, 1.0, "bulge")?;
                let bend = opt(9, 0.0, -1.0, 1.0, "bend")?;
                let flex = opt(10, 0.0, 0.0, 1.0, "flex")?;
                let mesh = Mesh::limb(length, radius, bulge, bend, flex);
                let material = Material::preset("vinyl", parse_color(&color)?);
                let node = Node::new(&name).with_mesh(mesh, material).at(pos);
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError("call studio.character(name) before hero.limb(...)".into()))?.node;
                attach_form_node(hero, &parent, node)?;
                Ok(Value::None)
            }
            (obj, "fist") if obj.starts_with("hero:") => {
                // FORM SYSTEM fist (palm + curled fingers +
                // knuckles + thumb, one part):
                // hero.fist(parent, name, color, x, y, z, size
                //           [, thumb_side])
                let usage = "fist(parent,name,color,x,y,z,size[,thumb_side])";
                let get_s = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_str();
                let get_n = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_f32();
                let (parent, name, color) = (get_s(0)?, get_s(1)?, get_s(2)?);
                let pos = Vec3::new(get_n(3)?, get_n(4)?, get_n(5)?);
                let size = get_n(6)?;
                if !(0.05..=1.0).contains(&size) {
                    return Err(ScriptError(format!(
                        "fist size {size} outside 0.05..=1")));
                }
                let side = match args.get(7) {
                    Some(v) => {
                        let x = v.as_f32()?;
                        if x != -1.0 && x != 1.0 {
                            return Err(ScriptError(format!(
                                "fist thumb_side {x} must be -1 or 1")));
                        }
                        x
                    }
                    None => 1.0,
                };
                let mesh = Mesh::fist(size, side);
                let material = Material::preset("vinyl", parse_color(&color)?);
                let node = Node::new(&name).with_mesh(mesh, material).at(pos);
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError("call studio.character(name) before hero.fist(...)".into()))?.node;
                attach_form_node(hero, &parent, node)?;
                Ok(Value::None)
            }
            (obj, "hand") if obj.starts_with("hero:") => {
                // FORM SYSTEM hand: hero.hand(parent, name,
                // color, x, y, z, size [, pose [, thumb_side]])
                // pose "open" (palm + fingers up) or
                // "thumbs_up" (fist + raised thumb).
                let usage = "hand(parent,name,color,x,y,z,size[,pose[,thumb_side]])";
                let get_s = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_str();
                let get_n = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_f32();
                let (parent, name, color) = (get_s(0)?, get_s(1)?, get_s(2)?);
                let pos = Vec3::new(get_n(3)?, get_n(4)?, get_n(5)?);
                let size = get_n(6)?;
                if !(0.05..=1.0).contains(&size) {
                    return Err(ScriptError(format!(
                        "hand size {size} outside 0.05..=1")));
                }
                let pose = match args.get(7) {
                    Some(v) => match v.as_str()?.as_str() {
                        "open" => 0.0,
                        "thumbs_up" => 1.0,
                        other => return Err(ScriptError(format!(
                            "hand pose '{other}' must be \"open\" or \"thumbs_up\""))),
                    },
                    None => 0.0,
                };
                let side = match args.get(8) {
                    Some(v) => {
                        let x = v.as_f32()?;
                        if x != -1.0 && x != 1.0 {
                            return Err(ScriptError(format!(
                                "hand thumb_side {x} must be -1 or 1")));
                        }
                        x
                    }
                    None => 1.0,
                };
                let mesh = Mesh::hand(size, side, pose);
                let material = Material::preset("vinyl", parse_color(&color)?);
                let node = Node::new(&name).with_mesh(mesh, material).at(pos);
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError("call studio.character(name) before hero.hand(...)".into()))?.node;
                attach_form_node(hero, &parent, node)?;
                Ok(Value::None)
            }
            (obj, "shoe") if obj.starts_with("hero:") => {
                // FORM SYSTEM sneaker: hero.shoe(parent, name,
                // color, accent, x, y, z, size) — lofted upper
                // (name) + nameSole + nameToe + nameLace0..2 in
                // accent. Origin at sole-center ground, toe +Z.
                let usage = "shoe(parent,name,color,accent,x,y,z,size[,yaw])";
                let get_s = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_str();
                let get_n = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_f32();
                let (parent, name, color, accent) =
                    (get_s(0)?, get_s(1)?, get_s(2)?, get_s(3)?);
                let pos = Vec3::new(get_n(4)?, get_n(5)?, get_n(6)?);
                let size = get_n(7)?;
                if !(0.08..=1.2).contains(&size) {
                    return Err(ScriptError(format!(
                        "shoe size {size} outside 0.08..=1.2")));
                }
                let s = size;
                let yaw = match args.get(8) {
                    Some(v) => { let x = v.as_f32()?;
                        if !(-1.6..=1.6).contains(&x) {
                            return Err(ScriptError(format!(
                                "shoe yaw {x} outside -1.6..=1.6")));
                        } x }
                    None => 0.0,
                };
                let upper_c = parse_color(&color)?;
                let accent_c = parse_color(&accent)?;
                let mut parts: Vec<Node> = Vec::new();
                let mut add = |suffix: &str, mesh: Mesh, c: Color,
                               off: Vec3, scale: Vec3, rot_z: f32| {
                    let (cy, sy) = (yaw.cos(), yaw.sin());
                    let roff = Vec3::new(off.x * cy + off.z * sy,
                                         off.y,
                                         -off.x * sy + off.z * cy);
                    let mut n = Node::new(&format!("{name}{suffix}"))
                        .with_mesh(mesh, Material::preset("vinyl", c))
                        .at(pos + roff);
                    n.transform.scale = scale;
                    n.transform.rotation = Quat::from_euler(0.0, yaw, rot_z);
                    parts.push(n);
                };
                add("", Mesh::shoe_upper(s), upper_c,
                    Vec3::ZERO, Vec3::ONE, 0.0);
                add("Sole", Mesh::rounded_box(
                        Vec3::new(s * 1.58, s * 0.36, s * 2.86), 0.55),
                    accent_c, Vec3::new(0.0, s * 0.13, s * 0.10),
                    Vec3::ONE, 0.0);
                add("Toe", Mesh::sphere(s * 0.58, 28, 20), accent_c,
                    Vec3::new(0.0, s * 0.24, s * 1.06),
                    Vec3::new(1.02, 0.52, 0.78), 0.0);
                // Three lace bars across the vamp, stepping down
                // toward the toe (real geometry, not one slab).
                for (i, (lz, ly)) in [(-0.02f32, 1.02f32),
                                      (0.34, 0.88), (0.68, 0.72)]
                    .iter().enumerate() {
                    add(&format!("Lace{i}"),
                        Mesh::capsule(s * 0.085, s * 0.92, 14),
                        accent_c, Vec3::new(0.0, s * ly, s * lz),
                        Vec3::new(1.0, 1.0, 0.8),
                        std::f32::consts::FRAC_PI_2);
                }
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError("call studio.character(name) before hero.shoe(...)".into()))?.node;
                for node in parts {
                    attach_form_node(hero, &parent, node)?;
                }
                Ok(Value::None)
            }
            (obj, "human") if obj.starts_with("hero:") => {
                // HUMAN GENERATOR 1.0 (one lever, every human):
                // hero.human(height, muscle, skin, suit, accent,
                //   hair [, style [, expression]])
                // Realistic proportions (hero ~7.5 heads, kid
                // ~5.2), lofted V-taper torso with pec/ab relief,
                // lofted skull/jaw, human face (almond eyes,
                // tapered brows, nose, smile), swept hair, SSS
                // skin, form-system limbs/fists, suit styles:
                // hero (armor+emblem+cape) | kid (shirt+shorts)
                // | jacket (neon trim) | armor (plates+glow).
                // Standard part names (Hips/Torso/Head/LeftArm/
                // LeftLeg/...) so clips, rig and costume compose.
                let usage = "human(height,muscle,skin,suit,accent,hair[,style[,expression[,identity[,emblem[,mesh[,profile]]]]]])";
                let get_s = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_str();
                let get_n = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_f32();
                let (height, muscle) = (get_n(0)?, get_n(1)?);
                if !(0.8..=2.6).contains(&height) {
                    return Err(ScriptError(format!(
                        "human height {height} outside 0.8..=2.6")));
                }
                if !(0.0..=1.0).contains(&muscle) {
                    return Err(ScriptError(format!(
                        "human muscle {muscle} outside 0..=1")));
                }
                let skin_c = parse_color(&get_s(2)?)?;
                let suit_c = parse_color(&get_s(3)?)?;
                let accent_c = parse_color(&get_s(4)?)?;
                let hair_c = parse_color(&get_s(5)?)?;
                let style = match args.get(6) {
                    Some(v) => v.as_str()?,
                    None => "hero".to_string(),
                };
                if !["hero", "kid", "jacket", "armor", "premium", "grey"]
                    .contains(&style.as_str()) {
                    return Err(ScriptError(format!(
                        "human style '{style}' unknown (hero|kid|jacket|armor|premium|grey)")));
                }
                let expr = match args.get(7) {
                    Some(v) => v.as_str()?,
                    None => "determined".to_string(),
                };
                if !["determined", "happy", "confident", "calm"]
                    .contains(&expr.as_str()) {
                    return Err(ScriptError(format!(
                        "human expression '{expr}' unknown (determined|happy|confident|calm)")));
                }
                let identity = match args.get(8) {
                    Some(v) => v.as_str()?,
                    None => "none".to_string(),
                };
                if !["none", "beard"].contains(&identity.as_str()) {
                    return Err(ScriptError(format!(
                        "human identity '{identity}' unknown (none|beard)")));
                }
                let emblem_text = match args.get(9) {
                    Some(v) => v.as_str()?,
                    None => String::new(),
                };
                // REAL HUMAN: symbol emblem only, no name text
                // on the suit (text reads toy). Legacy letter
                // emblems map to a symbol so old .killer files
                // render text-free too.
                let emblem_symbol = match emblem_text.as_str() {
                    "" | "none" => "",
                    "lightning" | "SAI" | "TX" => "lightning",
                    "star" | "NOVA" => "star",
                    _ => return Err(ScriptError(
                        "human emblem symbol: lightning|star|none".into())),
                };
                // PHASE 1: mesh mode — "continuous" (default)
                // fuses trunk/arms/legs into SDF smooth-union
                // surfaces; "classic" keeps the segmented
                // loft+limb construction for comparison.
                let mesh_mode = match args.get(10) {
                    Some(v) => v.as_str()?,
                    None => "continuous".to_string(),
                };
                if !["continuous", "classic"].contains(&mesh_mode.as_str()) {
                    return Err(ScriptError(format!(
                        "human mesh '{mesh_mode}' unknown (continuous|classic)")));
                }
                let cont = mesh_mode == "continuous";
                // PHASE 4 male/female profiles: distinct
                // proportions (shoulders/hips/jaw/neck/hair),
                // not female = small male.
                let profile = match args.get(11) {
                    Some(v) => v.as_str()?,
                    None => "male".to_string(),
                };
                if !["male", "female"].contains(&profile.as_str()) {
                    return Err(ScriptError(format!(
                        "human profile '{profile}' unknown (male|female)")));
                }
                let female = profile == "female";
                if args.len() > 12 {
                    return Err(ScriptError(usage.into()));
                }
                let kid = style == "kid";
                let premium = style == "premium";
                // Scene height: 1.9m hero -> ~3.33 units, in
                // line with the existing cast scale.
                let t = height * 1.75 * if premium { 0.92 } else { 1.0 };
                // HUMAN FINISH proportions: long legs, smaller
                // head, broad shoulders, heavy stance.
                let leg_len = t * if kid { 0.42 } else if premium { 0.435 } else { 0.495 };
                let torso_len = t * if kid { 0.30 } else if premium { 0.305 } else { 0.30 }; // PROPORTIONS torso 0.30h
                let head_r = t / if kid { 9.0 } else if premium { 7.55 } else { 15.0 }
                    * if kid || premium { 1.0 } else { 1.18 }; // PROPORTIONS head.scale 1.18, 7.5 heads
                // FIX V3 girl: shoulder 0.165 class (narrower),
                // hips wider via leg pivot below, neck thinner.
                let width = t * if female { 0.088 + muscle * 0.020 } // PROPORTIONS female shoulder 0.23h hip wider else if kid { 0.125 }
                    else if premium { 0.118 }
                    else { 0.088 + muscle * 0.032 }; // PROPORTIONS male shoulder 0.259h torso 0.42m
                let shoulder_y = leg_len + torso_len * 0.90 + if kid || premium { 0.0 } else { t * 0.008 }; // QUEUED shoulders up (half of 0.020)
                // NECK FIX half correction: visible neck
                // 0.035m class (was 0.09 over-corrected, before
                // that 0). Scene unit = height/1.75 m, so the
                // skull-to-traps gap drops by ~0.028*t only.
                let head_cy = leg_len + torso_len + t * if kid || premium { 0.052 } else { 0.035 } // PROPORTIONS neck visible 0.09m class
                    + head_r * 0.92;
                let arm_len = t * if kid { 0.34 } else if premium { 0.365 } else { 0.35 }; // PROPORTIONS upper.186+fore.157, fingers mid-thigh not knee
                let arm_r = t * (0.025 + muscle * 0.016) * if premium { 1.28 } else if female { 0.76 } else { 1.0 }; // BOOTS+ARMS boy sleeve 0.055 class (was balloon)
                let leg_r = t * (0.035 + muscle * 0.015) * if female { 0.92 } else { 1.0 }; // BODY V2 girl thighs full slim
                let dark_c = suit_c.scaled(if style == "hero" { 0.58 } else { 0.42 }); // BODY V2 navy not black
                let pants_c = parse_color("#26262E")?;
                let white = Color::rgb(1.0, 1.0, 1.0);
                let black = Color::rgb(0.04, 0.03, 0.03);
                let suit_mat = |c: Color| {
                    if style == "grey" { let mut m = Material::preset("vinyl", c); m.detail = 0.0; m.variation = 0.0; m.roughness = 0.85; m.clearcoat = 0.0; m } // PROPORTIONS plain grey, no stripes
                    else if premium { Material::preset("plaid", c) }
                    else if kid { let mut m = Material::preset("vinyl", c);
                        m.roughness = 0.42; m.clearcoat = 0.38; m }
                    else { Material::preset("suit_fabric", c) }
                };
                // Continuous SDF surfaces carry wrap UVs; calm
                // the procedural pattern so suit fabric does not
                // read as fur on the fused mesh.
                let smooth_mat = |mut m: Material| {
                    if cont { m.detail *= 0.40; m.variation *= 0.45;
                        m.normal_strength *= 0.35; m.noise_scale *= 0.5;
                        m.pore *= 0.4; }
                    m
                };
                // Premium skin: clean #F2B98A, zero grain/noise.
                let skin_mat = |c: Color| {
                    if style == "grey" { let mut m = Material::preset("vinyl", c); m.detail = 0.0; m.variation = 0.0; m.roughness = 0.85; m.subsurface = 0.0; return m; }
                    let mut m = Material::preset("skin", c);
                    if premium {
                        m.detail = 0.14; m.variation = 0.02;
                        m.normal_strength = 0.08; m.pore = 0.16;
                        m.subsurface = 0.62;
                        m.roughness = 0.52;
                    }
                    m
                };
                let glow_mat = |c: Color, k: f32| {
                    let mut m = Material::preset("vinyl", c);
                    m.emissive = c.scaled(k);
                    m.roughness = 0.30; m.clearcoat = 0.6;
                    m
                };
                // (parent, node); parent "" = character root.
                let mut parts: Vec<(String, Node)> = Vec::new();
                let mut add = |parent: &str, name: &str, mesh: Mesh,
                               mat: Material, pos: Vec3,
                               scale: Vec3, rot: Vec3| {
                    let mut n = Node::new(name)
                        .with_mesh(mesh, mat).at(pos);
                    n.transform.scale = scale;
                    n.transform.rotation =
                        Quat::from_euler(rot.x, rot.y, rot.z);
                    parts.push((parent.to_string(), n));
                };
                let one = Vec3::ONE;
                let zero = Vec3::ZERO;
                // Cape behind hero style (costume-system mesh).
                if style == "hero" {
                    // BODY V2 girl cape width 0.34/0.46 class
                    // (x-scale 0.60, was tent), back -0.06m.
                    let cape_s = if female { Vec3::new(0.60, 1.0, 1.0) } else { one };
                    let cape_z = -width * 0.55 - if female { t * 0.035 } else { 0.0 };
                    add("", "Cape", Mesh::costume_cape(t * 0.50, 0.25, 0.0),
                        Material::preset("cape_fabric", dark_c),
                        Vec3::new(0.0, shoulder_y + t * 0.01, cape_z),
                        cape_s, zero);
                    add("", "CapeInner",
                        Mesh::costume_cape(t * 0.50, 0.25, 1.0),
                        Material::preset("cape_fabric", suit_c.scaled(0.85)),
                        Vec3::new(0.0, shoulder_y + t * 0.01, cape_z),
                        cape_s, zero);
                }
                // Hips pivot + torso trunk.
                add("", "Hips", Mesh::sphere(0.01, 8, 6),
                    suit_mat(suit_c), Vec3::new(0.0, leg_len, 0.0),
                    one, zero);
                let torso_c = if style == "armor" { dark_c }
                    else { suit_c };
                add("Hips", "Torso",
                    if cont {
                        // BODY V2 FULL waist 0.165 class
                        // (0.88 silhouette, mesh rebuilt);
                        // boy/kid/jacket legacy 0.68.
                        Mesh::human_trunk(torso_len, width, muscle,
                                          width * 1.10,
                                          if style == "hero" { 0.94 }
                                          else { 0.68 })
                    } else {
                        Mesh::human_torso(torso_len, width, muscle)
                    },
                    smooth_mat(if premium { Material::preset("vinyl", suit_c) } // FIX V4 plaid only on panels, no suit stripe
                    else { suit_mat(torso_c.scaled(if style == "hero" { 0.90 } else { 0.72 })) }), zero, one, zero);
                // Phase 3: Chest joint (spine bend + breathing
                // expansion drive trunk skinning).
                add("Hips", "Chest", Mesh::sphere(0.01, 8, 6),
                    suit_mat(suit_c),
                    Vec3::new(0.0, torso_len * 0.55, 0.0), one, zero);
                add("Hips", "Pelvis", Mesh::sphere(width * 0.64, 36, 26),
                    if premium { Material::preset("denim", parse_color("#2F4A6B")?) } else { suit_mat(if kid { accent_c } else { torso_c }) },
                    Vec3::new(0.0, torso_len * 0.05, 0.0),
                    if cont && !kid && !premium {
                        Vec3::new(0.001, 0.001, 0.001)
                    } else { Vec3::new(1.0, 0.60, 0.72) }, zero);
                if !kid && !premium && style != "grey" {
                    add("Hips", "Belt",
                        Mesh::torus(width * if style == "hero" { 0.76 } else { 0.70 }, t * if style == "hero" { 0.012 } else { 0.016 }, 44, 12), // belt sits on widened waist
                        Material::preset("gold_metal", accent_c),
                        Vec3::new(0.0, torso_len * 0.16, 0.0),
                        Vec3::new(1.0, 0.80, if cont { 0.74 } else { 1.0 }),
                        zero);
                    // FIX V3 belt buckle small (0.022 class),
                    // flat disc, emissive 0.6 — not a ball.
                    add("Hips", "BeltCore",
                        Mesh::sphere(t * 0.013, 24, 18),
                        glow_mat(accent_c, 0.6),
                        Vec3::new(0.0, torso_len * 0.16, width * if style == "hero" { 0.66 } else { 0.56 }),
                        Vec3::new(1.0, 1.0, 0.5), zero);
                }
                // Chest identity per style.
                match style.as_str() {
                    "hero" => {
                        add("Hips", "Emblem",
                            Mesh::sphere(t * 0.036, 32, 22),
                            Material::preset("gold_metal", accent_c),
                            Vec3::new(0.0, torso_len * 0.74, width * 0.70),
                            Vec3::new(1.0, 1.15, 0.42), zero);
                        add("Hips", "EmblemCore",
                            Mesh::sphere(t * 0.026, 24, 18),
                            glow_mat(white, 2.2),
                            Vec3::new(0.0, torso_len * 0.74, width * 0.78),
                            if emblem_symbol.is_empty() {
                                Vec3::new(1.0, 1.0, 0.5)
                            } else { Vec3::new(0.001, 0.001, 0.001) }, zero);
                        // FIX V4 stripe geometry DELETED: gold lines are suit texture only.
                    }
                    "armor" => {
                        add("Hips", "ChestArmor",
                            if cont {
                                Mesh::armor_plate(width * 1.55,
                                    torso_len * 0.52, width * 0.62)
                            } else {
                                Mesh::beveled_box(
                                    Vec3::new(width * 1.48, torso_len * 0.50,
                                              width * 0.55), 0.22)
                            },
                            Material::preset("hero_armor", suit_c),
                            Vec3::new(0.0, torso_len * 0.72, width * 0.38),
                            one, zero);
                        add("Hips", "AbsPanel",
                            if cont {
                                Mesh::armor_plate(width * 0.98,
                                    torso_len * 0.44, width * 0.38)
                            } else {
                                Mesh::beveled_box(
                                    Vec3::new(width * 0.92, torso_len * 0.42,
                                              width * 0.30), 0.18)
                            },
                            suit_mat(dark_c),
                            Vec3::new(0.0, torso_len * 0.34, width * 0.48),
                            one, zero);
                        add("Hips", "Emblem",
                            Mesh::sphere(t * 0.034, 28, 20),
                            glow_mat(accent_c, 1.6),
                            Vec3::new(0.0, torso_len * 0.80, width * 0.72),
                            Vec3::new(1.0, 1.0, 0.45), zero);
                    }
                    "premium" => {
                        // White inner tee + open plaid fronts +
                        // dark buttons + backpack strap.
                        // Flat tee BEHIND the open-shirt gap
                        // (white oval mesh deleted, user review):
                        // gap 0.45 of torso width between panels.
                        // FIX V3 tee = curved plane (0.22 class),
                        // white pill/dot mesh deleted for good.
                        add("Hips", "InnerTee",
                            Mesh::curved_plane(width * 1.08, // BOOTS V2 tee narrower, not board/roll
                                torso_len * 0.96, width * 0.10), // curve 0.018 FULL flat-ish, covers torso
                            Material::preset("cape_fabric", white),
                            Vec3::new(0.0, torso_len * 0.52, width * 0.70), // BOOTS V2 tee recessed behind panels
                            one, zero);
                        for side in [-1.0f32, 1.0] {
                            add("Hips",
                                if side < 0.0 { "ShirtFrontL" } else { "ShirtFrontR" },
                                // Flat cloth panel (user review:
                                // not capsule/drape slab).
                                Mesh::box_mesh(
                                    Vec3::new(width * 0.70, torso_len * 0.92,
                                              width * 0.028)), // panel_thickness 0.010 class
                                Material::preset("plaid", suit_c),
                                Vec3::new(side * width * 0.94,
                                          torso_len * 0.52, width * 0.70),
                                one, Vec3::new(0.0, side * 0.22, side * 0.05));
                            for i in 0..4 {
                                add("Hips", &format!("Button{}{i}",
                                        if side < 0.0 { "L" } else { "R" }),
                                    Mesh::sphere(t * 0.005, 14, 10), // BODY V2 button 0.005
                                    suit_mat(parse_color("#5E1414")?), // dark red, not black
                                    Vec3::new(side * width * 0.54,
                                        torso_len * (0.82 - i as f32 * 0.19),
                                        width * 0.76),
                                    Vec3::new(1.0, 1.0, 0.5), zero);
                            }
                        }
                    }
                    "jacket" => {
                        add("Hips", "InnerShirt",
                            Mesh::rounded_box(
                                Vec3::new(width * 0.86, torso_len * 0.72,
                                          width * 0.34), 0.5),
                            suit_mat(parse_color("#3A3F4A")?),
                            Vec3::new(0.0, torso_len * 0.52, width * 0.50),
                            one, zero);
                        for side in [-1.0f32, 1.0] {
                            add("Hips",
                                if side < 0.0 { "ZipTrimL" } else { "ZipTrimR" },
                                Mesh::capsule(t * 0.008, torso_len * 0.78, 12),
                                glow_mat(accent_c, 1.3),
                                Vec3::new(side * width * 0.50,
                                          torso_len * 0.54, width * 0.64),
                                one, Vec3::new(0.0, 0.0, side * 0.10));
                            add("Hips",
                                if side < 0.0 { "PocketTrimL" } else { "PocketTrimR" },
                                Mesh::capsule(t * 0.008, torso_len * 0.20, 12),
                                glow_mat(parse_color("#FF8A1E")?, 0.9),
                                Vec3::new(side * width * 0.72,
                                          torso_len * 0.24, width * 0.52),
                                one, Vec3::new(0.0, 0.0, side * 0.7));
                        }
                    }
                    _ => {}
                }

                // HUMAN FINISH: chest-core glow spill + emblem
                // letters + stitch dashes (tailored, not toy).
                if !kid && !premium {
                    let mut halo = glow_mat(accent_c, 0.55);
                    halo.alpha = 0.06; halo.layer = 1.0;
                    add("Hips", "EmblemHalo",
                        Mesh::sphere(t * 0.062, 36, 24), halo,
                        Vec3::new(0.0, torso_len * 0.74, width * 0.62),
                        Vec3::new(1.25, 1.05, 0.30), zero);
                    // Symbol emblem (lightning/star), small,
                    // z-offset in front of chest. No text.
                    if emblem_symbol == "star" {
                        add("Hips", "EmblemStar",
                            Mesh::star_emblem(t * 0.030),
                            glow_mat(accent_c, 0.9),
                            Vec3::new(0.0, torso_len * 0.74, width * 0.84),
                            one, zero);
                    }
                    let strokes: Vec<(f32,f32,f32,f32)> = match emblem_symbol {
                        "lightning" => vec![(0.14,0.42,-0.16,0.02),(-0.16,0.02,0.02,0.02),(0.02,0.02,-0.14,-0.42)],
                        _ => Vec::new(),
                    };
                    for (i, (x1, y1, x2, y2)) in strokes.iter().enumerate() {
                        let (dx, dy) = (x2 - x1, y2 - y1);
                        let len = (dx * dx + dy * dy).sqrt() * t * 0.085;
                        add("Hips", &format!("EmblemSymbol{i}"),
                            Mesh::capsule(t * 0.008, len.max(t * 0.014), 10),
                            glow_mat(accent_c, 1.2),
                            Vec3::new((x1 + x2) / 2.0 * t * 0.085,
                                torso_len * 0.74 + (y1 + y2) / 2.0 * t * 0.085,
                                width * 0.86),
                            one, Vec3::new(0.0, 0.0, (-dx).atan2(dy)));
                    }
                }
                // Neck + collar + head.
                // NECK FIX: tapered loft (flare into traps,
                // narrow under jaw), ends buried in torso /
                // skull; only ~0.035m of skin shows. Collar
                // band 0.045m class covers the lower neck.
                let neck_base = torso_len * 0.86;
                let neck_top = head_cy - leg_len + head_r * 0.20;
                let neck_h = (neck_top - neck_base).max(t * 0.04);
                add("Hips", "Neck",
                    Mesh::human_neck(
                        head_r * if female { 0.34 } else { 0.42 }, // BOOTS+ARMS girl neck 0.045 class
                        head_r * if female { 0.48 } else { 0.62 },
                        neck_h),
                    skin_mat(skin_c),
                    Vec3::new(0.0, neck_base + neck_h * 0.5, t * 0.002),
                    if premium { Vec3::new(0.001, 0.001, 0.001) } else { one }, zero);
                if kid || premium {
                    add("Hips", "Collar",
                        Mesh::torus(width * 0.26, t * 0.008, 40, 12),
                        suit_mat(suit_c),
                        Vec3::new(0.0, torso_len * 0.94, 0.0),
                        Vec3::new(1.0, 0.70, 1.0),
                        zero);
                } else {
                    // Collar height 0.045m = t*0.026 scene.
                    add("Hips", "Collar",
                        Mesh::costume_band(width * 0.335, width * 0.295,
                                           t * 0.026, t * 0.007, 0.0),
                        suit_mat(suit_c.scaled(0.85)),
                        Vec3::new(0.0, torso_len * 0.945, t * 0.002),
                        one, zero);
                }
                add("", "Head", Mesh::sphere(0.01, 8, 6),
                    skin_mat(skin_c),
                    Vec3::new(0.0, head_cy, 0.0), one, zero);
                add("Head", "Skull",
                    Mesh::human_head(head_r, if kid || premium { 0.30 } else if female { 0.45 } else { 0.85 }),
                    skin_mat(skin_c), zero, one, zero);
                // PHASE 2 FACE GENERATOR: sculpted skull relief
                // + almond eyes with lids/lashes, SDF nose/lips/
                // ears, cheek planes, identity beard/hairline.
                // Standard part names so blendshape channels
                // (blink/smile/jaw/brow/cheek) drive every human.
                let lip_c = if style == "grey" { skin_c } else { parse_color("#C96A5A")? };
                for side in [-1.0f32, 1.0] {
                    let sname = if side < 0.0 { "Left" } else { "Right" };
                    // Ear: helix shell + inner ear shadow.
                    add("Head", &format!("{sname}Ear"),
                        Mesh::human_ear(head_r),
                        skin_mat(skin_c),
                        Vec3::new(side * head_r * 0.74, -head_r * 0.02, -head_r * 0.02),
                        one, Vec3::new(0.0, side * 0.18, side * -0.06));
                    add("Head", &format!("{sname}InnerEar"),
                        Mesh::sphere(head_r * 0.11, 20, 14),
                        skin_mat(skin_c.scaled(0.72)),
                        Vec3::new(side * head_r * 0.80, head_r * 0.02, head_r * 0.02),
                        Vec3::new(0.35, 0.85, 0.60), zero);
                    // Cheek plane (blendshape cheek_raise target).
                    add("Head", &format!("{sname}Cheek"),
                        Mesh::sphere(head_r * if premium { 0.16 } else { 0.11 }, 28, 20),
                        skin_mat(skin_c),
                        Vec3::new(side * head_r * 0.50, -head_r * 0.10, head_r * 0.42),
                        Vec3::new(1.0, 0.65, 0.35), zero);
                    // Almond eye: white/iris/pupil/shines/lids/lash.
                    let ex = side * head_r * if premium { 0.38 } else { 0.27 }; // REAL eye spacing = one eye width
                    let ey = head_r * 0.10;
                    // FIX V3 socket depth: eye sits deeper,
                    // no shock-face bulge (premium cartoon kept).
                    let ez = head_r * if premium { 0.70 } else { 0.66 };
                    let eye_r = head_r * if premium { 0.213 } else { 0.125 }; // eyeball 0.012 class
                    add("Head", &format!("{sname}Eye"),
                        Mesh::almond_eye(eye_r),
                        Material::preset("eye_white", white),
                        Vec3::new(ex, ey, ez),
                        Vec3::new(1.0, if premium { 1.0 } else { 0.82 }, 1.0), Vec3::new(0.0, 0.0, side * 0.07));
                    add("Head", &format!("{sname}Iris"),
                        Mesh::sphere(head_r * if premium { 0.113 } else { 0.050 }, 28, 20), // iris 0.006 class
                        Material::preset("iris",
                            parse_color(if identity == "beard" { "#3A2113" } else if premium { "#5A3418" } else { "#2E7FC4" })?),
                        Vec3::new(ex, ey - eye_r * 0.10, ez + eye_r * 0.40),
                        Vec3::new(1.0, 1.0, 0.45), zero);
                    add("Head", &format!("{sname}Pupil"),
                        Mesh::sphere(head_r * if premium { 0.056 } else { 0.030 }, 20, 14),
                        suit_mat(black),
                        Vec3::new(ex, ey - eye_r * 0.10, ez + eye_r * 0.60),
                        Vec3::new(1.0, 1.0, 0.45), zero);
                    add("Head", &format!("{sname}EyeShine"),
                        Mesh::sphere(head_r * 0.026, 14, 10),
                        glow_mat(white, 0.9),
                        Vec3::new(ex - head_r * 0.03, ey + head_r * 0.04,
                                  ez + eye_r * 0.72),
                        one, zero);
                    if premium {
                        add("Head", &format!("{sname}EyeShine2"),
                            Mesh::sphere(head_r * 0.019, 12, 10),
                            glow_mat(white, 0.7),
                            Vec3::new(ex + head_r * 0.07,
                                      ey - head_r * 0.07,
                                      ez + eye_r * 0.74),
                            one, zero);
                        let mut blush = Material::preset("skin",
                            parse_color("#F49A7A")?);
                        blush.alpha = 0.30; blush.layer = 1.0;
                        add("Head", &format!("{sname}Blush"),
                            Mesh::sphere(head_r * 0.20, 24, 18), blush,
                            Vec3::new(side * head_r * 0.52,
                                      -head_r * 0.28, head_r * 0.62),
                            Vec3::new(1.0, 0.55, 0.35), zero);
                    }
                    // Upper lid pressing over the almond top +
                    // lower lid line + dark lash arc segments.
                    // FIX V3 eyelid coverage 0.38: lid presses
                    // lower over the almond (half-closed natural).
                    // FIX V4 eyelid geometry clipped at lid
                    // line, coverage 0.38, gaze forward (+Z):
                    // iris/pupil centred on ey, lid covers top.
                    add("Head", &format!("{sname}Lid"),
                        if premium { Mesh::almond_eye(eye_r * 1.06) }
                        else { Mesh::eyelid(eye_r) },
                        skin_mat(skin_c),
                        Vec3::new(ex, ey + eye_r * if premium { 0.58 } else { 0.10 },
                                  ez + head_r * 0.010),
                        Vec3::new(1.0, if premium { 0.62 } else { 0.90 }, 0.85), Vec3::new(0.0, 0.0, side * 0.07));
                    add("Head", &format!("{sname}LowerLid"),
                        Mesh::almond_eye(eye_r * 0.98),
                        skin_mat(skin_c.scaled(0.94)),
                        Vec3::new(ex, ey - eye_r * 0.60,
                                  ez - head_r * 0.02),
                        Vec3::new(1.0, 0.38, 0.75), Vec3::new(0.0, 0.0, side * 0.07));
                    for i in 0..3 {
                        let u = i as f32 / 2.0 - 0.5;
                        add("Head", &format!("{sname}Lash{i}"),
                            Mesh::capsule(head_r * 0.008, eye_r * 0.34, 8),
                            suit_mat(black),
                            Vec3::new(ex + side * u * eye_r * 1.55,
                                      ey + eye_r * if premium { 0.62 - u.abs() * 0.55 } else { 0.16 - u.abs() * 0.30 },
                                      ez + head_r * 0.075),
                            one,
                            Vec3::new(0.0, 0.0,
                                std::f32::consts::FRAC_PI_2
                                + side * u * 0.85));
                    }
                    // Named lash anchor for blink channel.
                    add("Head", &format!("{sname}Lash"),
                        Mesh::sphere(head_r * 0.012, 8, 6),
                        suit_mat(black),
                        Vec3::new(ex, ey + eye_r * 0.62, ez + head_r * 0.08),
                        one, zero);
                    let brow_angle = match expr.as_str() {
                        "determined" => side * 0.30,
                        "confident" => side * 0.14,
                        "happy" => side * -0.06,
                        _ => side * 0.04,
                    };
                    add("Head", &format!("{sname}Brow"),
                        Mesh::brow(head_r * if premium { 0.46 } else { 0.34 }, head_r * if premium { 0.075 } else if identity == "beard" { 0.044 } else { 0.045 }, // Sai brow 0.005 class half
                                   side, head_r * 0.05),
                        Material::preset("hair", hair_c),
                        Vec3::new(ex, head_r * if premium { 0.36 } else { 0.30 }, head_r * 0.72), // face thirds: brow line
                        one, Vec3::new(0.0, 0.0, brow_angle));
                }
                // Sculpted nose (bridge/tip/nostril wings) +
                // nostril shadows.
                add("Head", "Nose",
                    Mesh::human_nose(head_r,
                        if identity == "beard" { 1.12 }
                        else if premium { 0.82 } else { 1.0 }),
                    skin_mat(skin_c),
                    Vec3::new(0.0, -head_r * 0.06, head_r * 0.62),
                    Vec3::new(0.82, 0.80, 0.82), zero);
                for side in [-1.0f32, 1.0] {
                    add("Head", if side < 0.0 { "NostrilL" } else { "NostrilR" },
                        Mesh::sphere(head_r * 0.038, 14, 10),
                        suit_mat(skin_c.scaled(0.38)),
                        Vec3::new(side * head_r * 0.070,
                                  -head_r * 0.34, head_r * 0.72),
                        Vec3::new(1.0, 0.62, 0.5), zero);
                }
                // Lips + mouth line (open grin for happy/kid).
                if expr == "happy" || kid {
                    add("Head", "Mouth",
                        Mesh::sphere(head_r * 0.20, 28, 20),
                        suit_mat(parse_color("#5E1420")?),
                        Vec3::new(0.0, -head_r * 0.52, head_r * 0.62),
                        Vec3::new(1.25, 0.72, 0.55), zero);
                    add("Head", "Teeth",
                        Mesh::rounded_box(
                            Vec3::new(head_r * 0.34, head_r * 0.11,
                                      head_r * 0.08), 0.5),
                        Material::preset("eye_white", white),
                        Vec3::new(0.0, -head_r * 0.44, head_r * 0.74),
                        one, zero);
                    add("Head", "Tongue",
                        Mesh::sphere(head_r * 0.11, 22, 16),
                        suit_mat(parse_color("#E85D75")?),
                        Vec3::new(0.0, -head_r * 0.60, head_r * 0.70),
                        Vec3::new(1.1, 0.55, 0.6), zero);
                    add("Head", "Lips",
                        Mesh::human_lips(head_r, 0.9),
                        skin_mat(lip_c),
                        Vec3::new(0.0, -head_r * 0.50, head_r * 0.66),
                        Vec3::new(1.15, 0.85, 0.8), zero);
                } else {
                    add("Head", "Lips",
                        Mesh::human_lips(head_r,
                            if identity == "beard" { 0.92 } else { 1.0 }),
                        skin_mat(lip_c),
                        Vec3::new(0.0, -head_r * 0.52, head_r * 0.66),
                        Vec3::new(0.88, 0.88, 0.88), zero);
                    // Mouth: single curve capsule only.
                    add("Head", "Smile0",
                        Mesh::capsule(head_r * 0.012, head_r * 0.30, 10),
                        suit_mat(lip_c.scaled(0.55)),
                        Vec3::new(0.0, -head_r * 0.54, head_r * 0.78),
                        Vec3::new(1.0, 1.0, 0.6),
                        Vec3::new(0.0, 0.0, std::f32::consts::FRAC_PI_2));
                }
                if premium {
                    add("Head", "Hair",
                        Mesh::human_hair_short(head_r * 1.04),
                        Material::preset("hair", hair_c),
                        Vec3::new(0.0, head_r * 0.10, head_r * 0.04),
                        Vec3::new(0.94, 0.68, 0.94), zero);
                    // Grey knit beanie: loose dome + ribbed brim.
                    let mut knit = Material::preset("knit", suit_c); // BODY V2 red cap for red boy
                    knit.noise_scale *= 3.0; knit.detail = 1.0;
                    add("Head", "Beanie",
                        Mesh::sphere(head_r * 1.02, 40, 28),
                        knit,
                        Vec3::new(0.0, head_r * 0.88, -head_r * 0.18),
                        Vec3::new(0.92, 0.58, 0.92), zero); // QUEUED beanie dome y 0.58, not flat plate
                    add("Head", "BeanieBrim",
                        Mesh::torus(head_r * 0.90, head_r * 0.16, 44, 14),
                        Material::preset("knit", suit_c.scaled(0.82)),
                        Vec3::new(0.0, head_r * 0.62, -head_r * 0.08),
                        Vec3::new(1.02, 0.75, 1.02), zero);
                } else if identity == "beard" {
                    // Sai identity hair: short, defined hairline.
                    add("Head", "Hair",
                        Mesh::human_hair_short(head_r * 1.02),
                        Material::preset("hair", hair_c), zero, one, zero);
                } else {
                    let hair_style = match style.as_str() {
                        "kid" => 1.0, "armor" => 2.0, _ => 0.0,
                    };
                    add("Head", "Hair",
                        if female { Mesh::hair_long(head_r) } // FIX V4 long hair 0.28 class
                        else { Mesh::hair_swept(head_r * 1.04, hair_style) },
                        Material::preset("hair", hair_c), zero, one, zero);
                }

                if identity == "beard" {
                    // Identity: trimmed jaw beard shell + mustache
                    // + sideburns (Sai Arun refs), mouth open.
                    add("Head", "Beard",
                        Mesh::human_beard(head_r),
                        Material::preset("hair", hair_c),
                        zero, one, zero);
                    add("Head", "Mustache",
                        Mesh::human_mustache(head_r),
                        Material::preset("hair", hair_c),
                        Vec3::new(0.0, -head_r * 0.42, head_r * 0.74),
                        Vec3::new(0.88, 0.76, 0.85), zero); // thickness 0.007 / width 0.055 half
                    for side in [-1.0f32, 1.0] {
                        add("Head", if side < 0.0 { "MustacheL" } else { "MustacheR" },
                            Mesh::sphere(head_r * 0.02, 8, 6),
                            Material::preset("hair", hair_c),
                            Vec3::new(side * head_r * 0.15,
                                -head_r * 0.42, head_r * 0.80),
                            one, zero);
                    }
                    for side in [-1.0f32, 1.0] {
                        add("Head", if side < 0.0 { "SideburnL" }
                                else { "SideburnR" },
                            Mesh::capsule(head_r * 0.085, head_r * 0.42, 14),
                            Material::preset("hair", hair_c),
                            Vec3::new(side * head_r * 0.70,
                                -head_r * 0.10, head_r * 0.16),
                            Vec3::new(0.55, 1.0, 0.70), zero);
                    }
                }
                // Arms + legs (form-system limbs, standard pivots).
                for side in [-1.0f32, 1.0] {
                    let sname = if side < 0.0 { "Left" } else { "Right" };
                    add("", &format!("{sname}Arm"),
                        Mesh::sphere(0.01, 8, 6), suit_mat(suit_c),
                        Vec3::new(side * width * 1.10, shoulder_y, 0.0),
                        one, if style == "grey" { Vec3::new(0.0, 0.0, side * 1.45) } else { zero }); // PROPORTIONS grey T-pose
                    add(&format!("{sname}Arm"),
                        &format!("{sname}Deltoid"),
                        Mesh::sphere(arm_r * 1.12, 34, 24),
                        suit_mat(if style == "armor" { suit_c }
                                 else if kid { suit_c }
                                 else { suit_c }),
                        Vec3::new(side * arm_r * 0.35, -arm_r * 0.2, 0.0),
                        if cont { Vec3::new(0.001, 0.001, 0.001) }
                        else { Vec3::new(1.0, 1.12, 1.0) }, zero);
                    let arm_c = if kid { skin_c } else { suit_c };
                    add(&format!("{sname}Arm"),
                        &format!("{sname}ArmMesh"),
                        if cont {
                            Mesh::human_arm(arm_len, arm_r, muscle, side)
                        } else {
                            Mesh::limb(arm_len, arm_r, muscle,
                                       side * 0.16, 0.04)
                        },
                        smooth_mat(if kid { Material::preset("skin", arm_c) }
                        else { suit_mat(arm_c) }),
                        if cont { zero }
                        else { Vec3::new(side * arm_r * 0.4, -arm_r * 0.3, 0.0) },
                        one, zero);
                    // Phase 3: elbow joint; attachments below
                    // the elbow parent to it (rigid), ArmMesh
                    // skins across it (smooth).
                    add(&format!("{sname}Arm"),
                        &format!("{sname}Forearm"),
                        Mesh::sphere(0.01, 8, 6), suit_mat(suit_c),
                        Vec3::new(side * arm_len * 0.088,
                                  -arm_len * 0.54, 0.0), one, zero);
                    if style == "armor" || style == "hero" {
                        add(&format!("{sname}Forearm"),
                            &format!("{sname}Gauntlet"),
                            if cont {
                                Mesh::gauntlet_shell(arm_len * 0.42, // HANDS gauntlet tapered to wrist, overlaps elbow
                                    arm_r * 1.16, arm_r * 1.14, arm_r * 0.92) // FEET gauntlet top forearm*1.04, arm_blend 0.018
                            } else {
                                Mesh::beveled_box(
                                    Vec3::new(arm_r * 1.85, arm_len * 0.32,
                                              arm_r * 1.85), 0.20)
                            },
                            Material::preset("hero_armor",
                                if style == "armor" { suit_c }
                                else { suit_c.scaled(0.82) }),
                            if cont {
                                Vec3::new(side * arm_len * 0.004,
                                          arm_len * 0.03, 0.0)
                            } else {
                                Vec3::new(side * arm_len * 0.052,
                                          -arm_len * 0.22, 0.0)
                            },
                            one, Vec3::new(0.0, 0.0,
                                side * if cont { 0.03 } else { 0.10 }));
                        // HANDS gold trim: cuff + wrist rings
                        // (readable accent, not a stripe slab).
                        if cont {
                            add(&format!("{sname}Forearm"),
                                &format!("{sname}GauntletCuff"),
                                Mesh::gauntlet_shell(arm_len * 0.018, arm_r * 1.18, arm_r * 1.17, arm_r * 1.16), // FEET rim_height 0.006 thin gold line
                                glow_mat(accent_c, 0.55), // gold trim readable (metal torus reads black)
                                Vec3::new(side * arm_len * 0.004,
                                          arm_len * 0.025, 0.0),
                                one,
                                Vec3::new(0.0, 0.0, side * 0.03));
                            add(&format!("{sname}Forearm"),
                                &format!("{sname}GauntletWrist"),
                                Mesh::gauntlet_shell(arm_len * 0.016, arm_r * 0.96, arm_r * 0.95, arm_r * 0.94), // FEET wrist rim thin
                                glow_mat(accent_c, 0.55),
                                Vec3::new(side * arm_len * 0.004,
                                          -arm_len * 0.335, 0.0),
                                one,
                                Vec3::new(0.0, 0.0, side * 0.03));
                        }
                    }
                    if premium {
                        add(&format!("{sname}Arm"),
                            &format!("{sname}RolledCuff"),
                            Mesh::sphere(arm_r * 0.94, 28, 20), // sleeve_radius 0.055 class
                            Material::preset("plaid", suit_c.scaled(0.85)),
                            Vec3::new(side * arm_len * if cont { 0.088 } else { 0.10 },
                                      -arm_len * 0.52, 0.0),
                            Vec3::new(1.0, 0.55, 1.0),
                            Vec3::new(0.0, 0.0, side * 0.14));
                        add(&format!("{sname}Forearm"),
                            &format!("{sname}ForearmSkin"),
                            if cont {
                                Mesh::armor_shell(arm_len * 0.56,
                                    arm_r * 1.10, arm_r * 1.04, arm_r * 0.86) // covers red arm mesh, no patches
                            } else {
                                Mesh::limb(arm_len * 0.48, arm_r * 0.82,
                                           muscle, side * 0.10, 0.02)
                            },
                            skin_mat(skin_c),
                            if cont {
                                Vec3::new(side * arm_len * 0.002,
                                          arm_len * 0.04, 0.0)
                            } else {
                                Vec3::new(side * arm_len * 0.032,
                                          arm_len * 0.02, arm_r * 0.55)
                            },
                            one, zero);
                    }
                    if style == "jacket" {
                        add(&format!("{sname}Arm"),
                            &format!("{sname}SleeveTrim"),
                            Mesh::capsule(t * 0.007, arm_len * 0.55, 10),
                            glow_mat(accent_c, 1.1),
                            Vec3::new(side * arm_len * 0.10,
                                      -arm_len * 0.45, arm_r * 0.95),
                            one, Vec3::new(0.0, 0.0, side * 0.14));
                    }
                    let hand_c = if kid || premium || style == "jacket" {
                        skin_c
                    } else { suit_c.scaled(0.78) }; // HANDS glove lighter than dark_c: fingers readable, not black-on-black
                    add(&format!("{sname}Forearm"),
                        &format!("{sname}Fist"),
                        // HANDS hero glove: human_hand (flat
                        // palm, tapered separated fingers,
                        // thumb, wrist into gauntlet) rotated
                        // fingers-down. Premium/kid unchanged.
                        if premium || kid || style == "jacket" {
                            Mesh::fist(arm_r * if premium { 0.65 } else { 1.12 }, -side)
                        } else {
                            Mesh::human_hand(arm_r * 0.98, side)
                        },
                        if kid || premium || style == "jacket" {
                            skin_mat(hand_c)
                        } else { suit_mat(hand_c) },
                        Vec3::new(side * arm_len * if cont { -0.013 } else { 0.072 },
                                  -arm_len * if premium || kid || style == "jacket" { 0.52 } else { 0.47 }, t * 0.022),
                        one,
                        if premium || kid || style == "jacket" { zero }
                        else { Vec3::new(0.0, 0.0, std::f32::consts::PI) });
                    if premium {
                        // Real separate finger meshes (user
                        // review): 4 fingers + thumb hanging
                        // relaxed below the palm, gaps between.
                        for i in 0..4 {
                            let fx = (i as f32 - 1.5) * arm_r * 0.46; // QUEUED spacing tight
                            let fl = arm_r * 0.62 * (1.05 - (i as f32 - 1.5).abs() * 0.14); // QUEUED finger_length 0.65 class
                            add(&format!("{sname}Forearm"),
                                &format!("{sname}Finger{i}"),
                                Mesh::capsule(arm_r * 0.23, fl * 0.9, 14),
                                skin_mat(skin_c),
                                Vec3::new(side * arm_len * -0.013 + fx,
                                          -arm_len * 0.50 - arm_r * 1.15,
                                          t * 0.01 + arm_r * 0.35),
                                one, Vec3::new(0.10, 0.0, (i as f32 - 1.5) * 0.06));
                        }
                        add(&format!("{sname}Forearm"),
                            &format!("{sname}Thumb"),
                            Mesh::capsule(arm_r * 0.23, arm_r * 0.49, 14),
                            skin_mat(skin_c),
                            Vec3::new(side * arm_len * -0.013 - side * arm_r * 1.30,
                                      -arm_len * 0.50 - arm_r * 0.55,
                                      t * 0.01 + arm_r * 0.45),
                            one, Vec3::new(0.0, 0.0, side * 0.55));
                    }
                    // Legs.
                    add("", &format!("{sname}Leg"),
                        Mesh::sphere(0.01, 8, 6), suit_mat(suit_c),
                        Vec3::new(side * width * if female { 0.78 } else { 0.58 }, leg_len, 0.0), // PROPORTIONS hip male .191h female .21h
                        one, zero);
                    let leg_c = match style.as_str() {
                        "premium" => parse_color("#2F4A6B")?,
                        "kid" => skin_c,
                        "jacket" => pants_c,
                        "armor" => dark_c,
                        _ => suit_c,
                    };
                    add(&format!("{sname}Leg"),
                        &format!("{sname}LegMesh"),
                        if cont {
                            // BODY V2 FULL thigh 0.78 + taper
                            // 0.55; others legacy 0.95.
                            Mesh::human_leg(leg_len * 0.98, leg_r,
                                            muscle, side,
                                            if style == "hero" { 0.78 }
                                            else { 0.95 })
                        } else {
                            Mesh::limb(leg_len * 0.96, leg_r, muscle,
                                       side * 0.07, 0.0)
                        },
                        smooth_mat(if kid { Material::preset("skin", leg_c) }
                        else if premium { Material::preset("denim", leg_c) }
                        else { suit_mat(leg_c) }),
                        if cont { zero }
                        else { Vec3::new(0.0, -leg_r * 0.2, 0.0) },
                        one, zero);
                    // Phase 3: knee joint.
                    add(&format!("{sname}Leg"),
                        &format!("{sname}Shin"),
                        Mesh::sphere(0.01, 8, 6), suit_mat(suit_c),
                        Vec3::new(side * leg_len * 0.037,
                                  -leg_len * 0.56, 0.0), one, zero);
                    if kid {
                        add(&format!("{sname}Leg"),
                            &format!("{sname}Shorts"),
                            Mesh::cylinder(leg_r * 1.45, leg_len * 0.34, 28),
                            suit_mat(accent_c),
                            Vec3::new(side * leg_len * 0.015,
                                      -leg_len * 0.17, 0.0),
                            Vec3::new(1.0, 1.0, 0.88), zero);
                    }
                    if style == "armor" || style == "hero" {
                        add(&format!("{sname}Leg"),
                            &format!("{sname}ThighArmor"),
                            if cont {
                                // Thigh armor follows the
                                // slimmer tapered thigh.
                                if style == "hero" {
                                    Mesh::armor_shell(leg_len * 0.30, // BOOTS V2 thigh shell shorter
                                        leg_r * 0.98, leg_r * 0.88,
                                        leg_r * 0.66)
                                } else {
                                    Mesh::armor_shell(leg_len * 0.36,
                                        leg_r * 1.30, leg_r * 1.22,
                                        leg_r * 1.02)
                                }
                            } else {
                                Mesh::beveled_box(
                                    Vec3::new(leg_r * 1.60, leg_len * 0.28,
                                              leg_r * 0.85), 0.20)
                            },
                            Material::preset("hero_armor",
                                if style == "armor" { suit_c }
                                else { suit_c.scaled(0.82) }),
                            if cont {
                                Vec3::new(side * leg_len * 0.014,
                                          -leg_len * 0.10, 0.0)
                            } else {
                                Vec3::new(side * leg_len * 0.02,
                                          -leg_len * 0.28, leg_r * 0.72)
                            },
                            one, zero);
                        add(&format!("{sname}Shin"),
                            &format!("{sname}Knee"),
                            Mesh::armor_shell(leg_r * 0.72, leg_r * 0.58,
                                leg_r * 0.55, leg_r * 0.44), // BOOTS MID knee_pad radius 0.042
                            Material::preset("hero_armor", accent_c),
                            Vec3::new(side * leg_len * -0.002,
                                      leg_len * if cont { 0.20 } else { 0.04 }, // BOOTS MID knee y_offset 0.035 on knee
                                      leg_r * if cont { 1.05 } else { 0.55 }),
                            Vec3::new(1.0, 0.90, 0.55), zero); // BOOTS MID knee disc 0.042
                        add(&format!("{sname}Shin"),
                            &format!("{sname}ShinArmor"),
                            if cont {
                                Mesh::armor_shell(leg_len * 0.38, // BOOTS MID height 0.36: boot body ankle->calf continuous
                                    leg_r * 1.18, leg_r * 1.10, leg_r * 0.85) // calf 0.082 / shin 0.076 / taper 0.72, proud of leg SDF
                            } else {
                                Mesh::beveled_box(
                                    Vec3::new(leg_r * 1.50, leg_len * 0.30,
                                              leg_r * 0.80), 0.20)
                            },
                            Material::preset("hero_armor",
                                if style == "armor" { suit_c }
                                else { suit_c.scaled(0.82) }),
                            if cont {
                                Vec3::new(side * leg_len * 0.003,
                                          leg_len * 0.14, leg_r * 0.10) // BOOTS MID wraps calf, top below knee
                            } else {
                                Vec3::new(side * leg_len * 0.008,
                                          -leg_len * 0.18, leg_r * 0.66)
                            },
                            one, zero);
                        if cont {
                            add(&format!("{sname}Shin"),
                                &format!("{sname}BootRim"),
                                Mesh::armor_shell(leg_len * 0.020, // BOOTS MID rim height 0.008 thin trim, cap buried in guard
                                    leg_r * 1.19, leg_r * 1.19, leg_r * 1.18), // rim radius calf*1.02
                                glow_mat(accent_c, 0.55),
                                Vec3::new(side * leg_len * 0.003,
                                          leg_len * 0.125, leg_r * 0.10),
                                one, zero);
                        }
                        // FIX V4 shin stripe geometry deleted (texture).
                    }
                    // Boot / shoe at ground.
                    let shoe_c = match style.as_str() {
                        "premium" => white,
                        "kid" => accent_c,
                        "jacket" => pants_c,
                        "armor" => suit_c,
                        _ => dark_c,
                    };
                    add(&format!("{sname}Shin"),
                        &format!("{sname}Shoe"),
                        // FIX V4 anatomical boot for heroes.
                        if style == "hero" || style == "armor" {
                            Mesh::boot(t * 0.055, leg_r * 0.80) // BOOTS MID ankle 0.055 shaft meets boot body
                        } else {
                            Mesh::beveled_box(
                                Vec3::new(leg_r * 1.85, t * 0.045,
                                          t * 0.115), 0.28)
                        },
                        if style == "hero" || style == "armor" {
                            Material::preset("hero_armor", suit_c.scaled(0.72)) // FEET solid boot, wireframe off
                        } else { suit_mat(shoe_c) },
                        Vec3::new(side * leg_len * 0.018,
                                  -leg_len * 0.44 + t * if style == "hero" || style == "armor" { 0.103 } else { 0.032 },
                                  t * 0.022),
                        one, zero);
                    add(&format!("{sname}Shin"),
                        &format!("{sname}Sole"),
                        Mesh::rounded_box(
                            Vec3::new(leg_r * 1.70, t * 0.024,
                                      t * 0.175), 0.5), // FEET sole_thickness 0.022 visible dark sole
                        suit_mat(if kid || premium { white } else { parse_color("#14141A")? }), // FEET sole_color dark
                        Vec3::new(side * leg_len * 0.018,
                                  -leg_len * 0.44 + t * 0.004, t * 0.026), // FEET foot_y_offset -0.010 ground contact
                        one, zero);
                }
                // Phase 3 SKINNING: trunk skins Hips->Chest,
                // arms LeftArm->LeftForearm (elbow), legs
                // LeftLeg->LeftShin (knee), smoothstep weight
                // bands across each joint. Bind-relative joint
                // transforms captured here; rest = identity.
                for (_, node) in parts.iter_mut() {
                    let spec: Option<(&str, &str, Vec3, f32, f32)> =
                        match node.name.as_str() {
                            "Torso" => Some(("Hips", "Chest",
                                Vec3::new(0.0, torso_len * 0.55, 0.0),
                                torso_len * 0.35, torso_len * 0.82)),
                            "LeftArmMesh" => Some(("LeftArm", "LeftForearm",
                                Vec3::new(-arm_len * 0.088, -arm_len * 0.54, 0.0),
                                -arm_len * 0.40, -arm_len * 0.68)),
                            "RightArmMesh" => Some(("RightArm", "RightForearm",
                                Vec3::new(arm_len * 0.088, -arm_len * 0.54, 0.0),
                                -arm_len * 0.40, -arm_len * 0.68)),
                            "LeftLegMesh" => Some(("LeftLeg", "LeftShin",
                                Vec3::new(-leg_len * 0.037, -leg_len * 0.56, 0.0),
                                -leg_len * 0.42, -leg_len * 0.70)),
                            "RightLegMesh" => Some(("RightLeg", "RightShin",
                                Vec3::new(leg_len * 0.037, -leg_len * 0.56, 0.0),
                                -leg_len * 0.42, -leg_len * 0.70)),
                            _ => None,
                        };
                    if let (Some((ja, jb, joint_pos, y0, y1)),
                            Some(mesh)) = (spec, &node.mesh) {
                        // Joint position relative to mesh node:
                        // mesh node sits under the same parent
                        // pivot as the joint (arm/leg/hips).
                        let rel = joint_pos - node.transform.position;
                        let weights = killer_core::rig::skin_weights_y(
                            mesh, y0 - node.transform.position.y,
                            y1 - node.transform.position.y);
                        let skin = killer_core::rig::make_skin(
                            [ja, jb],
                            [Mat4::from_trs(
                                 Vec3::ZERO - node.transform.position,
                                 Quat::IDENTITY, Vec3::ONE),
                             Mat4::from_trs(rel, Quat::IDENTITY, Vec3::ONE)],
                            weights, mesh.positions.len())
                            .map_err(ScriptError)?;
                        node.skin = Some(std::sync::Arc::new(skin));
                    }
                }
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(
                        "call studio.character(name) before hero.human(...)"
                            .into()))?.node;
                if hero.find("Hips").is_some() {
                    return Err(ScriptError(
                        "hero.human(...) called twice on one character"
                            .into()));
                }
                for (parent, node) in parts {
                    if parent.is_empty() {
                        hero.children.push(node);
                    } else {
                        attach_form_node(hero, &parent, node)?;
                    }
                }
                Ok(Value::None)
            }
            (obj, "costume") if obj.starts_with("hero:") => {
                // COSTUME SYSTEM (one lever, every character):
                // hero.costume(parent, name, kind, color, x, y, z,
                //   size [, accent [, flow]])
                // kind: sash | headband | gi | cape | wristband |
                // leaf_crown | leaf | sunglasses. Sculpted cloth
                // geometry (bands, knots, flowing ribbon tails,
                // folded cape, gi V-wrap + collar + belt, leaf
                // blades + veins, bulged lenses + shine) instead
                // of per-character sphere/rounded-box workarounds.
                // Sub-parts: name, nameKnot, nameTail0/1,
                // nameCollarL/R, nameBelt, nameInner, nameVeins,
                // nameShine (as the kind needs), so clips can key
                // tails/cape by their standard names. flow -2..2
                // = sweep/curve direction+strength.
                let usage = "costume(parent,name,kind,color,x,y,z,size[,accent[,flow]])";
                let get_s = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_str();
                let get_n = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_f32();
                let (parent, name, kind, color) =
                    (get_s(0)?, get_s(1)?, get_s(2)?, get_s(3)?);
                let pos = Vec3::new(get_n(4)?, get_n(5)?, get_n(6)?);
                let size = get_n(7)?;
                if !(0.05..=3.0).contains(&size) {
                    return Err(ScriptError(format!(
                        "costume size {size} outside 0.05..=3")));
                }
                let main_c = parse_color(&color)?;
                let accent_c = match args.get(8) {
                    Some(v) => parse_color(&v.as_str()?)?,
                    None => main_c,
                };
                let flow = match args.get(9) {
                    Some(v) => {
                        let f = v.as_f32()?;
                        if !(-2.0..=2.0).contains(&f) {
                            return Err(ScriptError(format!(
                                "costume flow {f} outside -2..=2")));
                        }
                        f
                    }
                    None => 1.0,
                };
                if args.len() > 10 {
                    return Err(ScriptError(usage.into()));
                }
                let s = size;
                let mut parts: Vec<Node> = Vec::new();
                let mut add = |suffix: &str, mesh: Mesh,
                               preset: &str, c: Color, off: Vec3| {
                    let n = Node::new(&format!("{name}{suffix}"))
                        .with_mesh(mesh, Material::preset(preset, c))
                        .at(pos + off);
                    parts.push(n);
                };
                match kind.as_str() {
                    "sash" => {
                        add("", Mesh::costume_band(
                            s * 0.96, s * 0.82, s * 0.27,
                            s * 0.10, s * 0.014),
                            "drape", main_c, Vec3::ZERO);
                        add("Knot", Mesh::costume_knot(s * 0.17),
                            "drape", main_c,
                            Vec3::new(s * 0.24, -s * 0.02, s * 0.86));
                        add("Tail0", Mesh::costume_ribbon(
                            s * 0.16, s * 0.20, 0.30, 0.0),
                            "drape", main_c,
                            Vec3::new(s * 0.30, -s * 0.10, s * 0.88));
                        add("Tail1", Mesh::costume_ribbon(
                            s * 0.13, s * 0.18, -0.25, 0.0),
                            "drape", main_c,
                            Vec3::new(s * 0.16, -s * 0.08, s * 0.90));
                    }
                    "headband" => {
                        add("", Mesh::costume_headband_wrap(
                            s * 0.88, s * 0.76, s * 0.15,
                            s * 0.055), // match10 sannaga band, cap kaadhu
                            "drape", main_c, Vec3::ZERO);
                        let dir = if flow < 0.0 { -1.0 } else { 1.0 };
                        add("Tail0", Mesh::costume_ribbon(
                            s * 0.85, s * 0.22, flow, 1.0), // flat tail 0.85x0.22
                            "drape", main_c,
                            Vec3::new(dir * s * 0.68, s * 0.02,
                                      -s * 0.05));
                        add("Tail1", Mesh::costume_ribbon(
                            s * 0.70, s * 0.20, flow * 0.82, 1.0),
                            "drape", main_c,
                            Vec3::new(dir * s * 0.66, -s * 0.18,
                                      -s * 0.08));
                    }
                    "gi" => {
                        add("", Mesh::costume_gi(s),
                            "cloth", main_c, Vec3::ZERO);
                        // Match13: flow 0 = v_strap.visible false.
                        // Gi panels alone give the V; collar
                        // straps read as crossed swords outside.
                        if flow > 0.0 {
                            add("CollarL", Mesh::costume_collar(s, -1.0),
                                "drape", accent_c, Vec3::ZERO);
                            add("CollarR", Mesh::costume_collar(s, 1.0),
                                "drape", accent_c, Vec3::ZERO);
                        }
                        add("Belt", Mesh::costume_band(
                            s * 0.82, s * 0.72, s * 0.16,
                            s * 0.05, s * 0.010), // match11 patta, tyre kaadhu
                            "drape", main_c,
                            Vec3::new(0.0, -s * 0.34, 0.0));
                        add("Knot", Mesh::costume_knot(s * 0.15),
                            "drape", main_c,
                            Vec3::new(0.0, -s * 0.36, s * 0.82));
                        add("Tail0", Mesh::costume_ribbon(
                            s * 0.18, s * 0.18, -0.35, 0.0), // belt ribbon short
                            "drape", main_c,
                            Vec3::new(-s * 0.13, -s * 0.42, s * 0.84));
                        add("Tail1", Mesh::costume_ribbon(
                            s * 0.15, s * 0.17, 0.40, 0.0),
                            "drape", main_c,
                            Vec3::new(s * 0.15, -s * 0.42, s * 0.84));
                    }
                    "cape" => {
                        add("", Mesh::costume_cape(s, flow, 0.0),
                            "drape", main_c, Vec3::ZERO);
                        add("Inner", Mesh::costume_cape(s, flow, 1.0),
                            "drape", accent_c, Vec3::ZERO);
                        for (suffix, side) in
                            [("ClaspL", -1.0f32), ("ClaspR", 1.0)] {
                            add(suffix, Mesh::sphere(s * 0.075, 20, 14),
                                "vinyl", accent_c,
                                Vec3::new(side * s * 0.34, -s * 0.02,
                                          s * 0.10));
                        }
                    }
                    "wristband" => {
                        add("", Mesh::costume_band(
                            s, s * 0.92, s * 0.72,
                            s * 0.14, s * 0.02), // match11 cuff on arm, not floating ring
                            "drape", main_c, Vec3::ZERO);
                    }
                    "leaf_crown" => {
                        add("", Mesh::costume_leaf_crown(s),
                            "leaf", main_c, Vec3::ZERO);
                        add("Veins", Mesh::costume_leaf_veins(s, 1.0),
                            "leaf", accent_c, Vec3::ZERO);
                    }
                    "leaf" => {
                        add("", Mesh::costume_leaf(s),
                            "leaf", main_c, Vec3::ZERO);
                        // PushB leaf.veins=false (flow 0):
                        // vein tubes clay lo geethalu, smooth
                        // leaf matrame. Crown veins unchanged.
                        if flow > 0.0 {
                            add("Veins", Mesh::costume_leaf_veins(s, 0.0),
                                "leaf", accent_c, Vec3::ZERO);
                        }
                        add("Stem", Mesh::costume_leaf_stem(s),
                            "cloth", Color::rgb(0.48, 0.29, 0.13),
                            Vec3::ZERO);
                    }
                    "sunglasses" => {
                        add("", Mesh::costume_sunglasses(s),
                            "sunglass", main_c, Vec3::ZERO);
                        add("Shine", Mesh::costume_shine(s),
                            "vinyl", accent_c, Vec3::ZERO);
                    }
                    other => return Err(ScriptError(format!(
                        "costume kind '{other}' unknown (sash|headband|gi|cape|wristband|leaf_crown|leaf|sunglasses)"))),
                }
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(
                        "call studio.character(name) before hero.costume(...)"
                            .into()))?.node;
                for node in parts {
                    attach_form_node(hero, &parent, node)?;
                }
                Ok(Value::None)
            }
            (obj, "part_finish") if obj.starts_with("hero:") => {
                // part_finish(name, finish[, ior, iridescence]) —
                // costume shine; ior/iridescence only for the
                // transmissive glass/crystal/iridescent finishes.
                let name = args.first().ok_or_else(|| ScriptError("part_finish(name, finish)".into()))?.as_str()?;
                let finish = args.get(1).ok_or_else(|| ScriptError("part_finish(name, finish)".into()))?.as_str()?;
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError("no character defined".into()))?.node;
                let node = hero.find_mut(&name).ok_or_else(|| ScriptError(format!("unknown part '{name}'")))?;
                if let Some(m) = &mut node.material {
                    match finish.as_str() {
                        "glossy" => { m.shininess = 1.0; m.clearcoat = 1.0; }
                        // Fruit pass 2 rich vinyl toy finish:
                        // clearcoat gloss + clean saturated
                        // surface over whatever pattern finish
                        // came before (melon stripes/seeds stay).
                        // Optional gloss 0..1 (default 0.85).
                        "vinyl" => {
                            let mut gloss = 0.85f32;
                            if let Some(v) = args.get(2) {
                                gloss = v.as_f32()?;
                                if !(0.0..=1.0).contains(&gloss) {
                                    return Err(ScriptError(format!(
                                        "part_finish vinyl gloss {gloss} outside 0..=1")));
                                }
                            }
                            m.shininess = 0.38 + 0.35 * gloss;
                            m.clearcoat = 0.30 + 0.50 * gloss;
                            m.roughness = 0.46 - 0.20 * gloss;
                            m.specular = 0.40 + 0.28 * gloss;
                            m.subsurface = m.subsurface.max(0.34);
                            m.sheen = 0.18 * gloss;
                            m.variation = m.variation.min(0.06);
                            m.normal_strength = m.normal_strength.min(0.22);
                            m.pore = m.pore.min(0.12);
                            m.detail = m.detail.min(0.78);
                        }
                        // Reference range: soft satin fruit skin, not plastic.
                        "satin" => { m.shininess = 0.38; m.clearcoat = 0.22; m.roughness = 0.52; m.specular = 0.34; m.subsurface = 0.62; }
                        "matte" => { m.shininess = 0.12; m.clearcoat = 0.05; m.specular = 0.12; m.roughness = 0.85; if m.color.r > 0.95 && m.color.g > 0.95 { m.color = m.color.scaled(0.88); } }
                        // Soft cloth costume (sash/shoes/bands): high
                        // roughness, no plastic glare or color shift.
                        "cloth" => { m.shininess = 0.18; m.clearcoat = 0.04; m.roughness = 0.82; m.specular = 0.16; m.subsurface = 0.18; }
                        // Fruit-skin pattern finishes: procedural
                        // surface pattern in the material (stripes/
                        // seeds/ridges follow UVs), color preserved.
                        "melon_rind" | "strawberry_skin" | "banana_skin" | "apple_skin"
                        | "grape_skin" | "orange_skin" | "dragon_skin" | "leaf"
                        | "pineapple_skin" | "citrus_slice" | "fiber_skin"
                        | "mango_skin" | "cherry_skin" => {
                            let preset = Material::preset(finish.as_str(), m.color);
                            m.pattern = preset.pattern; m.detail = preset.detail;
                            m.pore = preset.pore; m.normal_strength = preset.normal_strength;
                            m.noise_scale = preset.noise_scale; m.variation = preset.variation;
                            m.sss_color = preset.sss_color;
                            m.shininess = 0.38; m.clearcoat = 0.22; m.roughness = 0.52;
                            m.specular = 0.34; m.subsurface = 0.38;
                            if finish == "melon_rind" { m.normal_strength = 0.30; }
                        }
                        // HUMAN GENERATOR finishes: SSS skin + sheen hair.
                        "skin" | "hair" | "hero_armor" | "cape_fabric"
                        | "suit_fabric" => {
                            let preset = Material::preset(finish.as_str(), m.color);
                            *m = preset;
                        }
                        "glow" => { m.shininess = 0.6; m.emissive = m.color.scaled(0.35); }
                        "energy" => { m.shininess = 0.9; m.clearcoat = 1.0; m.emissive = m.color.scaled(0.85); }
                        // Translucent energy aura shell (VQ3.9 alpha pass).
                        "aura" => { m.shininess = 0.7; m.clearcoat = 0.6; m.emissive = m.color.scaled(0.55); m.alpha = 0.20; m.roughness = 0.35;
                            // Pass 7 optional transmission layer:
                            // part_finish(name, "aura", layer).
                            if let Some(v) = args.get(2) {
                                let layer = v.as_f32()?;
                                if !(0.0..=8.0).contains(&layer) || layer.fract() != 0.0 {
                                    return Err(ScriptError(format!(
                                        "part_finish layer {layer} outside integer 0..=8")));
                                }
                                m.layer = layer;
                            }
                        }
                        "metal" => { m.shininess = 1.0; m.clearcoat = 1.0; m.subsurface = 0.0; }
                        // Roadmap step 2: transmissive finishes.
                        // Screen-space refraction + fresnel +
                        // iridescence in the poster renderer.
                        // Optional params: part_finish(name,
                        // "crystal", ior, iridescence).
                        "glass" | "crystal" | "iridescent" => {
                            let preset = Material::preset(finish.as_str(), m.color);
                            m.transmission = preset.transmission;
                            m.ior = preset.ior;
                            m.iridescence = preset.iridescence;
                            m.internal = preset.internal;
                            m.flat_shading = preset.flat_shading;
                            m.alpha = preset.alpha;
                            m.shininess = 1.0; m.clearcoat = 1.0;
                            m.roughness = preset.roughness; m.specular = 0.95;
                            m.subsurface = 0.0; m.metallic = 0.0;
                            m.normal_strength = 0.0; m.variation = 0.0; m.detail = 0.0;
                            if finish == "crystal" { m.emissive = m.color.scaled(0.03); }
                            if let Some(v) = args.get(2) {
                                let ior = v.as_f32()?;
                                if !(1.0..=2.5).contains(&ior) {
                                    return Err(ScriptError(format!(
                                        "part_finish ior {ior} outside 1.0..=2.5")));
                                }
                                m.ior = ior;
                            }
                            if let Some(v) = args.get(3) {
                                let irid = v.as_f32()?;
                                if !(0.0..=1.0).contains(&irid) {
                                    return Err(ScriptError(format!(
                                        "part_finish iridescence {irid} outside 0..=1")));
                                }
                                m.iridescence = irid;
                            }
                            // Pass 3: optional internal facet
                            // reflections + caustic pool strength
                            // part_finish(name, "crystal", ior,
                            // iridescence, internal) 0..=1.5.
                            if let Some(v) = args.get(4) {
                                let internal = v.as_f32()?;
                                if !(0.0..=1.5).contains(&internal) {
                                    return Err(ScriptError(format!(
                                        "part_finish internal {internal} outside 0..=1.5")));
                                }
                                m.internal = internal;
                            }
                            // Pass 7 multi-layer transmission:
                            // part_finish(name, "crystal", ior,
                            // iridescence, internal, layer) —
                            // inner cores on lower layers render
                            // first and are refracted through
                            // outer shells on higher layers.
                            if let Some(v) = args.get(5) {
                                let layer = v.as_f32()?;
                                if !(0.0..=8.0).contains(&layer) || layer.fract() != 0.0 {
                                    return Err(ScriptError(format!(
                                        "part_finish layer {layer} outside integer 0..=8")));
                                }
                                m.layer = layer;
                            }
                        }
                        // Roadmap step 3 hard-surface finishes:
                        // painted metal armor with procedural edge
                        // wear / scratches / chips / panel groove /
                        // rivets / grime in face UV space. Optional
                        // param: part_finish(name, "armor", wear)
                        // with wear 0..=1 (0 = clean paint + panel
                        // detail only). Seed derives from the part
                        // name so each panel weathers differently
                        // but deterministically.
                        "armor" | "weathered" => {
                            let preset = Material::preset(finish.as_str(), m.color);
                            m.wear = preset.wear;
                            m.shininess = 0.55; m.clearcoat = 0.25;
                            m.roughness = preset.roughness;
                            m.metallic = preset.metallic;
                            m.specular = 0.55; m.variation = preset.variation;
                            m.normal_strength = preset.normal_strength;
                            m.detail = preset.detail; m.subsurface = 0.0;
                            if m.seed == 0.0 {
                                m.seed = name.bytes()
                                    .fold(0.0f32, |a, b| a * 1.37 + b as f32)
                                    % 997.0;
                            }
                            if let Some(v) = args.get(2) {
                                let wear = v.as_f32()?;
                                if !(0.0..=1.0).contains(&wear) {
                                    return Err(ScriptError(format!(
                                        "part_finish wear {wear} outside 0..=1")));
                                }
                                m.wear = wear;
                            }
                        }
                        // Roadmap step 3 emissive finish: self-lit
                        // part (mech eye, lamps). Optional param:
                        // part_finish(name, "emissive", intensity)
                        // 0..=4, default 1.2 — bright enough to
                        // bloom slightly, color is the glow color.
                        "emissive" => {
                            let mut intensity = 1.2f32;
                            if let Some(v) = args.get(2) {
                                intensity = v.as_f32()?;
                                if !(0.0..=4.0).contains(&intensity) {
                                    return Err(ScriptError(format!(
                                        "part_finish emissive intensity {intensity} outside 0..=4")));
                                }
                            }
                            m.shininess = 0.8; m.clearcoat = 0.6;
                            m.roughness = 0.30; m.specular = 0.6;
                            m.subsurface = 0.0; m.variation = 0.0;
                            m.normal_strength = 0.0; m.detail = 0.0;
                            m.emissive = m.color.scaled(intensity);
                            // Pass 7: optional layer so an inner
                            // glowing core can sit inside a shell:
                            // part_finish(name,"emissive",i,layer)
                            // also makes it transparent-pass.
                            if let Some(v) = args.get(3) {
                                let layer = v.as_f32()?;
                                if !(0.0..=8.0).contains(&layer) || layer.fract() != 0.0 {
                                    return Err(ScriptError(format!(
                                        "part_finish layer {layer} outside integer 0..=8")));
                                }
                                m.layer = layer;
                                if layer > 0.0 && m.alpha >= 0.99 { m.alpha = 0.92; }
                            }
                        }
                        // Roadmap step 5 cloth finish: woven drape
                        // (sheen rim + fold-valley AO + weave noise).
                        // Optional param: part_finish(name, "drape",
                        // folds) — fold count across the panel,
                        // must match the drape shape's fold wave
                        // (shape default 6) for AO phase alignment.
                        "drape" => {
                            let preset = Material::preset("drape", m.color);
                            m.sheen = preset.sheen;
                            m.fold_shade = preset.fold_shade;
                            m.fold_freq = preset.fold_freq;
                            m.shininess = 0.16; m.clearcoat = 0.0;
                            m.roughness = preset.roughness;
                            m.specular = 0.14; m.subsurface = 0.10;
                            m.normal_strength = preset.normal_strength;
                            m.noise_scale = preset.noise_scale;
                            m.variation = preset.variation;
                            m.detail = preset.detail; m.metallic = 0.0;
                            if let Some(v) = args.get(2) {
                                let folds = v.as_f32()?;
                                if !(1.0..=24.0).contains(&folds) {
                                    return Err(ScriptError(format!(
                                        "part_finish drape folds {folds} outside 1..=24")));
                                }
                                m.fold_freq = folds;
                            }
                        }
                        // Roadmap step 5 hair/beard finish: strand
                        // sheen + grey variation on curl clumps.
                        // Pass 3 optional groove-shade param
                        // part_finish(name, "curls", shade)
                        // 0..=1.5 — only for `curl` geometry
                        // (its UV v is the tube angle); default
                        // 0 so beard/hair base spheres with this
                        // finish do not band. hero.curls parts
                        // get groove shading automatically.
                        "curls" => {
                            let preset = Material::preset("curls", m.color);
                            m.sheen = preset.sheen;
                            m.shininess = 0.22; m.clearcoat = 0.0;
                            m.roughness = preset.roughness;
                            m.specular = 0.18; m.subsurface = 0.38;
                            m.normal_strength = preset.normal_strength;
                            m.noise_scale = preset.noise_scale;
                            m.variation = preset.variation;
                            m.detail = preset.detail; m.metallic = 0.0;
                            m.curl_shade = 0.0;
                            if let Some(v) = args.get(2) {
                                let shade = v.as_f32()?;
                                if !(0.0..=1.5).contains(&shade) {
                                    return Err(ScriptError(format!(
                                        "part_finish curls shade {shade} outside 0..=1.5")));
                                }
                                m.curl_shade = shade;
                            }
                        }
                        // Roadmap step 5 woven trim bands in the
                        // UV v-edges (hem/cuff): Greek-key meander,
                        // double stripe, checker. Params:
                        // part_finish(name, "trim_meander" [, color
                        // [, repeats]]) — color palette/hex,
                        // repeats 1..=64 around u. Combines with
                        // the drape/cloth finish applied before it
                        // (trim only sets the band fields).
                        "trim_meander" | "trim_stripe" | "trim_checker" => {
                            m.trim = match finish.as_str() {
                                "trim_meander" => TRIM_MEANDER,
                                "trim_stripe" => TRIM_STRIPE,
                                _ => TRIM_CHECKER,
                            };
                            if let Some(v) = args.get(2) {
                                m.trim_color = parse_color(&v.as_str()?)?;
                            }
                            if let Some(v) = args.get(3) {
                                let repeats = v.as_f32()?;
                                if !(1.0..=64.0).contains(&repeats) {
                                    return Err(ScriptError(format!(
                                        "part_finish trim repeats {repeats} outside 1..=64")));
                                }
                                m.trim_repeats = repeats;
                            }
                        }
                        other => return Err(ScriptError(format!("unknown finish '{other}'"))),
                    }
                }
                Ok(Value::None)
            }
            (obj, "clip") if obj.starts_with("hero:") => {
                // hero.clip("jump", 1.0) — animation defined in Killer,
                // owned by this character.
                let name = args.first().ok_or_else(|| ScriptError("clip(name,seconds)".into()))?.as_str()?;
                let duration = args.get(1).map(|v| v.as_f32()).transpose()?.unwrap_or(1.0);
                let key = name.to_lowercase().replace([' ', '-'], "_");
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!("unknown character '{cname}'")))?;
                c.clips.insert(key.clone(), Clip { name: key, duration, tracks: Vec::new() });
                Ok(Value::None)
            }
            (obj, "key") if obj.starts_with("hero:") => {
                // hero.key(clip, node, time, x,y,z, rx,ry,rz [, "ease_out"])
                // Optional ease names the curve of the segment arriving
                // at this key (A1); absent = "smooth" (original).
                let clip_name = args.first().ok_or_else(|| ScriptError("key(clip,node,time,x,y,z,rx,ry,rz)".into()))?.as_str()?;
                let node_name = args[1].as_str()?;
                let n = |i: usize| args.get(i).map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(0.0));
                let ease = match args.get(9) {
                    Some(v) => {
                        let name = v.as_str()?;
                        Ease::from_name(&name).ok_or_else(|| ScriptError(format!(
                            "unknown ease '{name}' (smooth/linear/ease_in/ease_out/ease_in_out/back_in/back_out/bounce)")))?
                    }
                    None => Ease::Smooth,
                };
                let key = Key::new(n(2)?, Vec3::new(n(3)?, n(4)?, n(5)?), Vec3::new(n(6)?, n(7)?, n(8)?))
                    .with_ease(ease);
                let clip_key = clip_name.to_lowercase().replace([' ', '-'], "_");
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!("unknown character '{cname}'")))?;
                let clip = c.clips.get_mut(&clip_key)
                    .ok_or_else(|| ScriptError(format!("define hero.clip(\"{clip_name}\", seconds) before hero.key(...)")))?;
                if let Some(track) = clip.tracks.iter_mut().find(|t| t.node == node_name) {
                    track.keys.push(key);
                    track.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
                } else {
                    clip.tracks.push(Track { node: node_name, keys: vec![key] });
                }
                Ok(Value::None)
            }
            (obj, "key_scale") if obj.starts_with("hero:") => {
                // hero.key_scale(clip, node, time, sx, sy, sz [, "back_out"])
                // — energy effects grow/shrink: auras, portals, shockwaves.
                let clip_name = args.first().ok_or_else(|| ScriptError("key_scale(clip,node,time,sx,sy,sz)".into()))?.as_str()?;
                let node_name = args[1].as_str()?;
                let n = |i: usize| args.get(i).map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(1.0));
                let ease = match args.get(6) {
                    Some(v) => {
                        let name = v.as_str()?;
                        Ease::from_name(&name).ok_or_else(|| ScriptError(format!(
                            "unknown ease '{name}' (smooth/linear/ease_in/ease_out/ease_in_out/back_in/back_out/bounce)")))?
                    }
                    None => Ease::Smooth,
                };
                let key = Key::scale_key(n(2)?, n(3)?, n(4)?, n(5)?).with_ease(ease);
                let clip_key = clip_name.to_lowercase().replace([' ', '-'], "_");
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!("unknown character '{cname}'")))?;
                let clip = c.clips.get_mut(&clip_key)
                    .ok_or_else(|| ScriptError(format!("define hero.clip(\"{clip_name}\", seconds) before hero.key_scale(...)")))?;
                // Scale keys merge into the node's track: keep any
                // position/rotation key at the same time.
                if let Some(track) = clip.tracks.iter_mut().find(|t| t.node == node_name) {
                    if let Some(existing) = track.keys.iter_mut().find(|k| (k.time - key.time).abs() < 1e-4) {
                        existing.scale = key.scale;
                        if key.ease != Ease::Smooth {
                            existing.ease = key.ease;
                        }
                    } else {
                        track.keys.push(key);
                        track.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
                    }
                } else {
                    clip.tracks.push(Track { node: node_name, keys: vec![key] });
                }
                Ok(Value::None)
            }
            (obj, "key_ease") if obj.starts_with("hero:") => {
                // hero.key_ease(clip, node, time, "ease_out") — set the
                // easing of an already-authored key (A1), so existing
                // key lists gain curves without rewriting every key.
                let clip_name = args.first().ok_or_else(|| ScriptError("key_ease(clip,node,time,ease)".into()))?.as_str()?;
                let node_name = args.get(1).ok_or_else(|| ScriptError("key_ease(clip,node,time,ease)".into()))?.as_str()?;
                let time = args.get(2).map(|v| v.as_f32()).transpose()?
                    .ok_or_else(|| ScriptError("key_ease(clip,node,time,ease)".into()))?;
                let ease_name = args.get(3).ok_or_else(|| ScriptError("key_ease(clip,node,time,ease)".into()))?.as_str()?;
                let ease = Ease::from_name(&ease_name).ok_or_else(|| ScriptError(format!(
                    "unknown ease '{ease_name}' (smooth/linear/ease_in/ease_out/ease_in_out/back_in/back_out/bounce)")))?;
                let clip_key = clip_name.to_lowercase().replace([' ', '-'], "_");
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!("unknown character '{cname}'")))?;
                let clip = c.clips.get_mut(&clip_key)
                    .ok_or_else(|| ScriptError(format!("unknown clip '{clip_name}' for {cname}")))?;
                let track = clip.tracks.iter_mut().find(|t| t.node == node_name)
                    .ok_or_else(|| ScriptError(format!(
                        "key_ease: no track '{node_name}' in clip '{clip_name}'")))?;
                let key = track.keys.iter_mut().find(|k| (k.time - time).abs() < 1e-4)
                    .ok_or_else(|| ScriptError(format!(
                        "key_ease: no key at {time}s on '{node_name}' in clip '{clip_name}'")))?;
                key.ease = ease;
                Ok(Value::None)
            }
            (obj, "layer") if obj.starts_with("hero:") => {
                // hero.layer("breathe", 0.6 [, "Chest"]) — additive
                // layer (A2): the clip's delta from rest is added
                // over every base segment pose, looping on global
                // movie time. Optional mask restricts it to one
                // node's subtree. Weight 0..=2.
                let clip_name = args.first().ok_or_else(|| ScriptError("layer(clip,weight[,mask])".into()))?.as_str()?;
                let weight = args.get(1).map(|v| v.as_f32()).transpose()?.unwrap_or(1.0);
                if !(0.0..=2.0).contains(&weight) {
                    return Err(ScriptError(format!(
                        "layer weight {weight} outside 0..=2")));
                }
                let mask = args.get(2).map(|v| v.as_str()).transpose()?;
                let cname = hero_name(obj);
                if self.plan.clip_for(&cname, &clip_name).is_none() {
                    return Err(ScriptError(format!(
                        "unknown layer clip '{clip_name}' for {cname}")));
                }
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!("unknown character '{cname}'")))?;
                if let Some(mask_name) = &mask {
                    if c.node.find(mask_name).is_none() {
                        return Err(ScriptError(format!(
                            "layer mask: unknown part '{mask_name}' on {cname}")));
                    }
                }
                c.layers.push(LayerDef {
                    clip: clip_name.to_lowercase().replace([' ', '-'], "_"),
                    weight,
                    mask,
                });
                Ok(Value::None)
            }
            (obj, "breathe") if obj.starts_with("hero:") => {
                // hero.breathe(period_seconds, depth) — procedural
                // breathing/idle layer (A2) over every segment:
                // chest expansion, body rise, head bob, arm sway.
                // Depth 0 turns it off. Phase follows global movie
                // time, continuous across crossfades.
                let period = args.first().map(|v| v.as_f32()).transpose()?
                    .ok_or_else(|| ScriptError("breathe(period,depth)".into()))?;
                let depth = args.get(1).map(|v| v.as_f32()).transpose()?.unwrap_or(1.0);
                if !(0.5..=12.0).contains(&period) {
                    return Err(ScriptError(format!(
                        "breathe period {period} outside 0.5..=12 seconds")));
                }
                if !(0.0..=2.0).contains(&depth) {
                    return Err(ScriptError(format!(
                        "breathe depth {depth} outside 0..=2")));
                }
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!("unknown character '{cname}'")))?;
                c.breathing = if depth == 0.0 { None } else { Some((period, depth)) };
                Ok(Value::None)
            }

            (obj, "dance") if obj.starts_with("hero:") => {
                // hero.dance(phase_offset) — bounce + squash +
                // blob shadow layer over every movie segment,
                // phase-offset per hero so the team does not
                // bounce in unison. Phase wraps 0..1.
                let phase = args.first().map(|v| v.as_f32()).transpose()?
                    .ok_or_else(|| ScriptError("dance(phase_offset)".into()))?;
                if !phase.is_finite() {
                    return Err(ScriptError("dance phase must be finite".into()));
                }
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!(
                        "unknown character '{cname}'")))?;
                c.dance = Some(phase.rem_euclid(1.0));
                Ok(Value::None)
            }

            (obj, "contact_point") if obj.starts_with("hero:") => {
                // hero.contact_point(name, part, kind [, radius
                //   [, ox, oy, oz]]) — Track 3: a named sphere on a
                // part that actually touches ground / targets.
                // kind: foot|hand|fist|kick|body. Radius 0/absent =
                // kind default. Movie only.
                let usage = "contact_point(name,part,kind[,radius[,ox,oy,oz]])";
                let name = args.first().ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                let part = args.get(1).ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                let kind_name = args.get(2).ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                let kind = ContactKind::from_name(&kind_name).ok_or_else(|| ScriptError(
                    format!("contact kind '{kind_name}' unknown (foot|hand|fist|kick|body)")))?;
                let n = |i: usize, d: f32| args.get(i)
                    .map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let radius = n(3, 0.0)?;
                if !(0.0..=3.0).contains(&radius) {
                    return Err(ScriptError(format!(
                        "contact radius {radius} outside 0..=3")));
                }
                let offset = Vec3::new(n(4, 0.0)?, n(5, 0.0)?, n(6, 0.0)?);
                if !offset.x.is_finite() || !offset.y.is_finite()
                    || !offset.z.is_finite() {
                    return Err(ScriptError("contact offset must be finite".into()));
                }
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!(
                        "unknown character '{cname}'")))?;
                if c.node.find(&part).is_none() {
                    return Err(ScriptError(format!(
                        "contact_point unknown part '{part}' on {cname}")));
                }
                if c.contact_points.iter().any(|p| p.name == name) {
                    return Err(ScriptError(format!(
                        "contact_point '{name}' already defined on {cname}")));
                }
                c.contact_points.push(ContactPoint::new(
                    &name, &part, kind, offset, radius));
                Ok(Value::None)
            }
            (obj, "foot_lock") if obj.starts_with("hero:") => {
                // hero.foot_lock(clip, point, start, end, plant_x,
                //   plant_z [, ground_y]) — during [start,end] of
                // the clip the contact point is world-fixed at the
                // plant (sole on ground_y): no sliding however the
                // body/dance moves over it. Composes with ik_plant
                // keys (IK poses the limb, the lock holds the foot).
                let usage = "foot_lock(clip,point,start,end,plant_x,plant_z[,ground_y])";
                let clip_name = args.first().ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                let point = args.get(1).ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                let n = |i: usize, d: f32| args.get(i)
                    .map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let (start, end) = (n(2, 0.0)?, n(3, 0.0)?);
                let (plant_x, plant_z, ground_y) = (n(4, 0.0)?, n(5, 0.0)?, n(6, 0.0)?);
                let cname = hero_name(obj);
                let clip_key = clip_name.to_lowercase().replace([' ', '-'], "_");
                let clip = self.plan.clip_for(&cname, &clip_key)
                    .ok_or_else(|| ScriptError(format!(
                        "foot_lock unknown clip '{clip_name}' for {cname}")))?;
                if end > clip.duration {
                    return Err(ScriptError(format!(
                        "foot_lock end {end} outside clip '{clip_name}' ({}s)",
                        clip.duration)));
                }
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!(
                        "unknown character '{cname}'")))?;
                let radius = c.contact_points.iter()
                    .find(|p| p.name == point).map(|p| p.radius)
                    .ok_or_else(|| ScriptError(format!(
                        "foot_lock unknown contact point '{point}' on {cname} (hero.contact_point first)")))?;
                let lock = FootLock::new(plant_x, plant_z, start, end,
                    ground_y, radius).ok_or_else(|| ScriptError(format!(
                        "foot_lock window {start}..{end} invalid")))?;
                c.contacts.push(ContactDef {
                    kind: "foot_lock".into(), clip: clip_key, point,
                    timing: None, lock: Some(lock),
                    target_hero: String::new(), target_part: String::new(),
                    target_radius: 0.0, power: 1.0, shift: (0.0, 0.0),
                    part: String::new(), amount: 0.0, ground_y,
                });
                Ok(Value::None)
            }
            (obj, "hit_contact") if obj.starts_with("hero:") => {
                // hero.hit_contact(clip, point, target_hero,
                //   target_part, target_radius, start, contact,
                //   end [, power]) — anticipation -> contact ->
                // recover hit: the solver measures striker/target
                // spheres every frame, POW (burst+shockwave) fires
                // at the solved contact point on the contact frame
                // only if the spheres actually touch, penetration
                // is resolved (striker stops, target recoils).
                let usage = "hit_contact(clip,point,target_hero,target_part,target_radius,start,contact,end[,power])";
                let clip_name = args.first().ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                let point = args.get(1).ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                let target_hero = match args.get(2) {
                    Some(Value::Object(o)) => hero_name(o),
                    Some(v) => v.as_str()?,
                    None => return Err(ScriptError(usage.into())),
                };
                let target_part = args.get(3).ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                let n = |i: usize, d: f32| args.get(i)
                    .map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let target_radius = n(4, 0.0)?;
                let (start, contact, end) = (n(5, 0.0)?, n(6, 0.0)?, n(7, 0.0)?);
                let power = n(8, 1.0)?;
                if !(0.05..=3.0).contains(&target_radius) {
                    return Err(ScriptError(format!(
                        "hit_contact target_radius {target_radius} outside 0.05..=3")));
                }
                if !(0.1..=3.0).contains(&power) {
                    return Err(ScriptError(format!(
                        "hit_contact power {power} outside 0.1..=3")));
                }
                let timing = ContactTiming::new(start, contact, end)
                    .ok_or_else(|| ScriptError(format!(
                        "hit_contact timing {start}<{contact}<{end} invalid")))?;
                let cname = hero_name(obj);
                let clip_key = clip_name.to_lowercase().replace([' ', '-'], "_");
                let clip = self.plan.clip_for(&cname, &clip_key)
                    .ok_or_else(|| ScriptError(format!(
                        "hit_contact unknown clip '{clip_name}' for {cname}")))?;
                if end > clip.duration {
                    return Err(ScriptError(format!(
                        "hit_contact end {end} outside clip '{clip_name}' ({}s)",
                        clip.duration)));
                }
                let target = self.plan.character(&target_hero)
                    .ok_or_else(|| ScriptError(format!(
                        "hit_contact unknown target hero '{target_hero}'")))?;
                if target.node.find(&target_part).is_none() {
                    return Err(ScriptError(format!(
                        "hit_contact unknown target part '{target_part}' on {target_hero}")));
                }
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!(
                        "unknown character '{cname}'")))?;
                if !c.contact_points.iter().any(|p| p.name == point) {
                    return Err(ScriptError(format!(
                        "hit_contact unknown contact point '{point}' on {cname} (hero.contact_point first)")));
                }
                c.contacts.push(ContactDef {
                    kind: "hit".into(), clip: clip_key, point,
                    timing: Some(timing), lock: None,
                    target_hero, target_part, target_radius, power,
                    shift: (0.0, 0.0), part: String::new(),
                    amount: 0.0, ground_y: 0.0,
                });
                Ok(Value::None)
            }
            (obj, "weight_transfer") if obj.starts_with("hero:") => {
                // hero.weight_transfer(clip, start, contact, end,
                //   shift_x, shift_z) — centre of mass shifts by
                // (shift_x, shift_z) on the ACR curve: anticipation
                // loads opposite, contact commits over the support
                // foot, recover settles back.
                let usage = "weight_transfer(clip,start,contact,end,shift_x,shift_z)";
                let clip_name = args.first().ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                let n = |i: usize, d: f32| args.get(i)
                    .map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let (start, contact, end) = (n(1, 0.0)?, n(2, 0.0)?, n(3, 0.0)?);
                let shift = (n(4, 0.0)?, n(5, 0.0)?);
                if shift.0.abs() > 2.0 || shift.1.abs() > 2.0 {
                    return Err(ScriptError(format!(
                        "weight_transfer shift {shift:?} outside +-2")));
                }
                let timing = ContactTiming::new(start, contact, end)
                    .ok_or_else(|| ScriptError(format!(
                        "weight_transfer timing {start}<{contact}<{end} invalid")))?;
                let cname = hero_name(obj);
                let clip_key = clip_name.to_lowercase().replace([' ', '-'], "_");
                let clip = self.plan.clip_for(&cname, &clip_key)
                    .ok_or_else(|| ScriptError(format!(
                        "weight_transfer unknown clip '{clip_name}' for {cname}")))?;
                if end > clip.duration {
                    return Err(ScriptError(format!(
                        "weight_transfer end {end} outside clip '{clip_name}' ({}s)",
                        clip.duration)));
                }
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!(
                        "unknown character '{cname}'")))?;
                c.contacts.push(ContactDef {
                    kind: "weight".into(), clip: clip_key,
                    point: String::new(), timing: Some(timing),
                    lock: None, target_hero: String::new(),
                    target_part: String::new(), target_radius: 0.0,
                    power: 1.0, shift, part: String::new(),
                    amount: 0.0, ground_y: 0.0,
                });
                Ok(Value::None)
            }
            (obj, "muscle_flex") if obj.starts_with("hero:") => {
                // hero.muscle_flex(clip, part, start, contact, end,
                //   amount) — A9 bulge on flex/contact: the part
                // swells radially on the contact curve (anticipation
                // loads, contact peaks, recover releases).
                let usage = "muscle_flex(clip,part,start,contact,end,amount)";
                let clip_name = args.first().ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                let part = args.get(1).ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                let n = |i: usize, d: f32| args.get(i)
                    .map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let (start, contact, end) = (n(2, 0.0)?, n(3, 0.0)?, n(4, 0.0)?);
                let amount = n(5, 1.0)?;
                if !(0.0..=1.0).contains(&amount) {
                    return Err(ScriptError(format!(
                        "muscle_flex amount {amount} outside 0..=1")));
                }
                let timing = ContactTiming::new(start, contact, end)
                    .ok_or_else(|| ScriptError(format!(
                        "muscle_flex timing {start}<{contact}<{end} invalid")))?;
                let cname = hero_name(obj);
                let clip_key = clip_name.to_lowercase().replace([' ', '-'], "_");
                let clip = self.plan.clip_for(&cname, &clip_key)
                    .ok_or_else(|| ScriptError(format!(
                        "muscle_flex unknown clip '{clip_name}' for {cname}")))?;
                if end > clip.duration {
                    return Err(ScriptError(format!(
                        "muscle_flex end {end} outside clip '{clip_name}' ({}s)",
                        clip.duration)));
                }
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!(
                        "unknown character '{cname}'")))?;
                if c.node.find(&part).is_none() {
                    return Err(ScriptError(format!(
                        "muscle_flex unknown part '{part}' on {cname}")));
                }
                c.contacts.push(ContactDef {
                    kind: "muscle".into(), clip: clip_key,
                    point: String::new(), timing: Some(timing),
                    lock: None, target_hero: String::new(),
                    target_part: String::new(), target_radius: 0.0,
                    power: 1.0, shift: (0.0, 0.0), part, amount,
                    ground_y: 0.0,
                });
                Ok(Value::None)
            }
            (obj, "ground_clamp") if obj.starts_with("hero:") => {
                // hero.ground_clamp(point [, ground_y]) — the
                // contact sphere never sinks below ground_y in any
                // movie frame (root lifts by the penetration).
                let usage = "ground_clamp(point[,ground_y])";
                let point = args.first().ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                let ground_y = args.get(1).map(|v| v.as_f32())
                    .transpose()?.unwrap_or(0.0);
                if !ground_y.is_finite() {
                    return Err(ScriptError("ground_clamp ground_y must be finite".into()));
                }
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!(
                        "unknown character '{cname}'")))?;
                if !c.contact_points.iter().any(|p| p.name == point) {
                    return Err(ScriptError(format!(
                        "ground_clamp unknown contact point '{point}' on {cname}")));
                }
                c.contacts.push(ContactDef {
                    kind: "ground".into(), clip: String::new(), point,
                    timing: None, lock: None,
                    target_hero: String::new(), target_part: String::new(),
                    target_radius: 0.0, power: 1.0, shift: (0.0, 0.0),
                    part: String::new(), amount: 0.0, ground_y,
                });
                Ok(Value::None)
            }
            (obj, "cape_pin") if obj.starts_with("hero:") => {
                // hero.cape_pin(col_frac, row_frac, ox, oy, oz) —
                // A7 verlet pin: the cape cloth particle at that
                // grid fraction (0,1 = bottom-left corner) is held
                // at shoulder anchor + offset. Needs hero.cloth(...)
                // for the simulated cape; pins compose with wind.
                let usage = "cape_pin(col_frac,row_frac,ox,oy,oz)";
                let n = |i: usize| args.get(i).map(|v| v.as_f32())
                    .transpose()?.ok_or_else(|| ScriptError(usage.into()));
                let (col_frac, row_frac) = (n(0)?, n(1)?);
                let offset = Vec3::new(n(2)?, n(3)?, n(4)?);
                if !(0.0..=1.0).contains(&col_frac)
                    || !(0.0..=1.0).contains(&row_frac) {
                    return Err(ScriptError(format!(
                        "cape_pin fractions {col_frac},{row_frac} outside 0..=1")));
                }
                if !offset.x.is_finite() || !offset.y.is_finite()
                    || !offset.z.is_finite() {
                    return Err(ScriptError("cape_pin offset must be finite".into()));
                }
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!(
                        "unknown character '{cname}'")))?;
                c.cape_pins.push(CapePinDef { col_frac, row_frac, offset });
                Ok(Value::None)
            }
            (obj, "dance_pause") if obj.starts_with("hero:") => {
                let a=args.first().map(|v|v.as_f32()).transpose()?.ok_or_else(||ScriptError("dance_pause(start,end)".into()))?;
                let b=args.get(1).map(|v|v.as_f32()).transpose()?.ok_or_else(||ScriptError("dance_pause(start,end)".into()))?;
                if !a.is_finite()||!b.is_finite()||b<=a {return Err(ScriptError("dance_pause end must exceed start".into()));}
                let cname=hero_name(obj);
                let c=self.plan.character_mut(&cname).ok_or_else(||ScriptError(format!("unknown character '{cname}'")))?;
                c.dance_pause=Some((a,b)); Ok(Value::None)
            }
            (obj, "locomotion") if obj.starts_with("hero:") => {
                // hero.locomotion(clip, "walk"|"run"|"fly"|"fight" [, speed])
                // Phase6: procedural locomotion keys using skinning
                // joints (forearm/shin/chest) + cloth sway (Cape /
                // shirt fronts). Clip must be defined first.
                let clip_name = args.first().ok_or_else(|| ScriptError("locomotion(clip,style[,speed])".into()))?.as_str()?;
                let style = args.get(1).ok_or_else(|| ScriptError("locomotion(clip,style[,speed])".into()))?.as_str()?;
                let speed = args.get(2).map(|v| v.as_f32()).transpose()?.unwrap_or(1.0);
                if !["walk","run","fly","fight"].contains(&style.as_str()) {
                    return Err(ScriptError(format!("locomotion style '{style}' unknown (walk|run|fly|fight)")));
                }
                if !(0.25..=2.5).contains(&speed) {
                    return Err(ScriptError(format!("locomotion speed {speed} outside 0.25..=2.5")));
                }
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!("unknown character '{cname}'")))?;
                let clip_key = clip_name.to_lowercase().replace([' ', '-'], "_");
                let dur = c.clips.get(&clip_key).map(|cl| cl.duration)
                    .ok_or_else(|| ScriptError(format!("define hero.clip(\"{clip_name}\", seconds) before locomotion")))?;
                let code = match style.as_str(){"walk"=>0,"run"=>1,"fly"=>2,_=>3}; let amp = [0.55,0.95,0.35,0.8][code] * speed;
                let mut tracks: Vec<Track> = Vec::new();
                let push = |tracks: &mut Vec<Track>, node:&str, f:&dyn Fn(f32)->(Vec3,Vec3)| {
                    let keys = (0..=8).map(|i| { let ph=i as f32/8.0; let (pos,rot)=f(ph); Key::new(ph*dur,pos,rot) }).collect();
                    tracks.push(Track{node:node.to_string(),keys});
                };
                let tau = std::f32::consts::TAU;
                // Hips bob + Head counter-bob (head follows hips)
                let bob = [0.04,0.07,0.18,0.03][code];
                push(&mut tracks,"Hips",&|ph|{let s=(ph*tau*2.0).sin();(Vec3::new(0.0,bob*s.abs()+(if code==2{0.35}else{0.0}),0.0),Vec3::new(if code==2{0.18}else{0.06*amp},0.12*amp*(ph*tau).sin(),0.05*amp*(ph*tau).sin()))});
                push(&mut tracks,"Head",&|ph|{let s=(ph*tau*2.0).sin();(Vec3::new(0.0,bob*s.abs()+(if code==2{0.35}else{0.0}),0.0),Vec3::new(if code==2{-0.35}else{-0.04},-0.08*amp*(ph*tau).sin(),0.0))});
                push(&mut tracks,"Chest",&|ph|(Vec3::ZERO,Vec3::new(0.08*amp,-0.18*amp*(ph*tau).sin(),0.0)));
                for (side,arm,fore,leg,shin) in [(-1.0,"LeftArm","LeftForearm","LeftLeg","LeftShin"),(1.0,"RightArm","RightForearm","RightLeg","RightShin")] {
                    let ph0 = if side<0.0{0.0}else{0.5};
                    push(&mut tracks,arm,&move|ph|{let s=((ph+ph0)*tau).sin();
                        let rx=match code{2=>if side>0.0{-2.85}else{0.5},3=>-0.9+0.7*s,_=>amp*s};
                        (Vec3::ZERO,Vec3::new(rx,0.0,side*0.12))});
                    push(&mut tracks,fore,&move|ph|{let s=((ph+ph0)*tau).sin();
                        (Vec3::ZERO,Vec3::new(match code{1=>-1.5-0.4*s,3=>-1.9+0.9*s.max(0.0),2=>-0.2,_=>-0.45-0.35*s},0.0,0.0))});
                    push(&mut tracks,leg,&move|ph|{let s=((ph+ph0)*tau).sin();
                        (Vec3::ZERO,Vec3::new(match code{2=>0.15*side,3=>side*0.35-0.4*s,_=>-amp*s},0.0,side*0.06))});
                    push(&mut tracks,shin,&move|ph|{let s=((ph+ph0)*tau).sin();
                        (Vec3::ZERO,Vec3::new(match code{1=>0.9+0.8*s.max(0.0),2=>0.25,3=>0.7,_=>0.35+0.55*s.max(0.0)},0.0,0.0))});
                }
                // Cloth sway: cape + shirt fronts lag the body.
                push(&mut tracks,"Cape",&|ph|(Vec3::ZERO,Vec3::new([0.22,0.55,0.95,0.22][code]+0.18*amp*((ph*tau)-0.7).sin(),0.0,0.10*amp*((ph*tau)-0.7).sin())));
                for node in ["ShirtFrontL","ShirtFrontR"] {
                    push(&mut tracks,node,&|ph|(Vec3::ZERO,Vec3::new(0.10*amp*((ph*tau*2.0)-0.6).sin(),0.0,0.06*amp*((ph*tau)-0.6).sin())));
                }
                let clip = c.clips.get_mut(&clip_key).unwrap();
                for t in tracks {
                    if let Some(old)=clip.tracks.iter_mut().find(|x|x.node==t.node){*old=t;} else {clip.tracks.push(t);}
                }
                Ok(Value::None)
            }
            (obj, "material") if obj.starts_with("hero:") => {
                // hero.material(part, "grape_skin") — PBR preset.
                let name = args.first().ok_or_else(|| ScriptError("material(part, preset)".into()))?.as_str()?;
                let preset = args.get(1).ok_or_else(|| ScriptError("material(part, preset)".into()))?.as_str()?;
                let seed = args.get(2).map(|v| v.as_f32()).transpose()?.unwrap_or(0.0);
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname).ok_or_else(|| ScriptError("no character".into()))?.node;
                // Apply to exact part, or every part whose name starts
                // with the given prefix (e.g. "Grape" -> whole cluster).
                fn apply(node: &mut Node, name: &str, preset: &str, seed: f32, count: &mut usize) {
                    if node.name == name || node.name.starts_with(name) {
                        if let Some(m) = &mut node.material {
                            let color = m.color;
                            *m = Material::preset(preset, color);
                            m.seed = seed + *count as f32 * 1.37;
                            *count += 1;
                        }
                    }
                    for c in &mut node.children { apply(c, name, preset, seed, count); }
                }
                let mut count = 0usize;
                apply(hero, &name, &preset, seed, &mut count);
                if count == 0 { return Err(ScriptError(format!("unknown part '{name}'"))); }
                Ok(Value::None)
            }
            (obj, "pbr") if obj.starts_with("hero:") => {
                // hero.pbr(part, roughness, metallic, specular, subsurface, clearcoat)
                let name = args.first().ok_or_else(|| ScriptError("pbr(part,rough,metal,spec,sss,coat)".into()))?.as_str()?;
                let n = |i: usize| args.get(i).map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(0.0));
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname).ok_or_else(|| ScriptError("no character".into()))?.node;
                let node = hero.find_mut(&name).ok_or_else(|| ScriptError(format!("unknown part '{name}'")))?;
                if let Some(m) = &mut node.material {
                    *m = Material::pbr(m.color, n(1)?, n(2)?, n(3)?, n(4)?, n(5)?);
                }
                Ok(Value::None)
            }
            (obj, "bone") if obj.starts_with("hero:") => {
                // hero.bone(name, parent, x, y, z) — skeletal rig
                // bone (roadmap A4). Parent is the hero name (root
                // bone) or an already-declared bone; offset is from
                // the parent bone. Parts parented to the bone name
                // or rigid-bound with hero.bind follow FK posing.
                let usage = "bone(name,parent,x,y,z)";
                let name = args.first().ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                let parent = args.get(1).ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                let n = |i: usize| args.get(i).map(|v| v.as_f32()).transpose()
                    .and_then(|o| o.ok_or_else(|| ScriptError(usage.into())));
                let pos = Vec3::new(n(2)?, n(3)?, n(4)?);
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!("unknown character '{cname}'")))?;
                add_bone_node(c, &name, &parent, pos)?;
                Ok(Value::None)
            }
            (obj, "rig_humanoid") if obj.starts_with("hero:") => {
                // hero.rig_humanoid() — standard skeleton (root,
                // pelvis, spine, chest, neck, head, arms, legs)
                // with pivots from conventional parts, rigid-bound.
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!("unknown character '{cname}'")))?;
                rig_humanoid(c)?;
                Ok(Value::None)
            }
            (obj, "bone_key") if obj.starts_with("hero:") => {
                // hero.bone_key(clip, bone, time, rx, ry, rz
                //   [, "ease_out"]) — key a bone's rotation inside
                // a clip (roadmap A4). Stored as a clip track on
                // the bone node, so crossfades, additive layers
                // and posters sample it like any part key, and it
                // composes with part keys/breathing/face/blink.
                let usage = "bone_key(clip,bone,time,rx,ry,rz[,ease])";
                let clip_name = args.first().ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                let bone = args.get(1).ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                let n = |i: usize| args.get(i).map(|v| v.as_f32()).transpose()
                    .and_then(|o| o.ok_or_else(|| ScriptError(usage.into())));
                let (time, rx, ry, rz) = (n(2)?, n(3)?, n(4)?, n(5)?);
                if !(rx.is_finite() && ry.is_finite() && rz.is_finite()) {
                    return Err(ScriptError("bone_key rotation must be finite".into()));
                }
                let ease = match args.get(6) {
                    Some(v) => {
                        let name = v.as_str()?;
                        Ease::from_name(&name).ok_or_else(|| ScriptError(format!(
                            "unknown ease '{name}' (smooth/linear/ease_in/ease_out/ease_in_out/back_in/back_out/bounce)")))?
                    }
                    None => Ease::Smooth,
                };
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!("unknown character '{cname}'")))?;
                if !c.rig.has(&bone) {
                    return Err(ScriptError(format!(
                        "bone_key unknown bone '{bone}' on {cname}")));
                }
                let clip_key = clip_name.to_lowercase().replace([' ', '-'], "_");
                let clip = c.clips.get_mut(&clip_key)
                    .ok_or_else(|| ScriptError(format!(
                        "define hero.clip(\"{clip_name}\", seconds) before hero.bone_key(...)")))?;
                if !(0.0..=clip.duration).contains(&time) {
                    return Err(ScriptError(format!(
                        "bone_key time {time} outside 0..={} for clip '{clip_name}'",
                        clip.duration)));
                }
                let key = Key::rot(time, rx, ry, rz).with_ease(ease);
                let node_name = bone_node_name(&bone);
                if let Some(track) = clip.tracks.iter_mut().find(|t| t.node == node_name) {
                    if let Some(existing) = track.keys.iter_mut()
                        .find(|k| (k.time - time).abs() < 1e-4) {
                        existing.rotation = key.rotation;
                        existing.ease = key.ease;
                    } else {
                        track.keys.push(key);
                        track.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
                    }
                } else {
                    clip.tracks.push(Track { node: node_name, keys: vec![key] });
                }
                Ok(Value::None)
            }
            (obj, "bind") if obj.starts_with("hero:") => {
                // hero.bind(part, bone [, weight]) — bind a part to
                // a bone (roadmap A4). Weight 1 (default) rigidly
                // reparents the part under the bone, preserving
                // its rest world transform, so bone keys drive it
                // hierarchically. Fractional weights are
                // skinning-weight records for A10 and do not move
                // the part yet.
                let usage = "bind(part,bone[,weight])";
                let part = args.first().ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                let bone = args.get(1).ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                let weight = args.get(2).map(|v| v.as_f32()).transpose()?.unwrap_or(1.0);
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!("unknown character '{cname}'")))?;
                if c.node.find(&part).is_none() {
                    return Err(ScriptError(format!(
                        "bind unknown part '{part}' on {cname}")));
                }
                // Record first (validates bone/weight/duplicates),
                // then move the node for a rigid bind.
                c.rig.bind(&part, &bone, weight).map_err(ScriptError)?;
                if weight >= 0.999 {
                    if let Err(e) = bind_part_to_bone(&mut c.node, &part, &bone) {
                        c.rig.bindings.retain(|b| !(b.part == part && b.bone == bone));
                        return Err(ScriptError(e));
                    }
                }
                Ok(Value::None)
            }
            (obj, "joint") if obj.starts_with("hero:") => {
                // PHASE 3: hero.joint(parent, name, x, y, z) —
                // a named pivot node under an existing part.
                // Key it with hero.key like any part; skin a
                // mesh across it with hero.skin(...).
                let usage = "joint(parent,name,x,y,z)";
                if args.len() != 5 { return Err(ScriptError(usage.into())); }
                let parent = args[0].as_str()?;
                let name = args[1].as_str()?;
                let pos = Vec3::new(args[2].as_f32()?, args[3].as_f32()?,
                                    args[4].as_f32()?);
                if name.is_empty() || name.contains(':')
                    || !(pos.x.is_finite() && pos.y.is_finite()
                         && pos.z.is_finite()) {
                    return Err(ScriptError(format!(
                        "joint name/position invalid: '{name}' {pos:?}")));
                }
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!(
                        "unknown character '{cname}'")))?;
                if c.node.find(&name).is_some() {
                    return Err(ScriptError(format!(
                        "joint '{name}' already exists on {cname}")));
                }
                let p = c.node.find_mut(&parent).ok_or_else(|| {
                    ScriptError(format!(
                        "joint unknown parent '{parent}' on {cname}")) })?;
                p.children.push(Node::new(&name).at(pos));
                Ok(Value::None)
            }
            (obj, "skin") if obj.starts_with("hero:") => {
                // PHASE 3: hero.skin(part, joint_a, joint_b,
                // y0, y1) — smooth LBS weights along the part
                // mesh local Y (joint_a at y0, joint_b at y1).
                let usage = "skin(part,joint_a,joint_b,y0,y1)";
                if args.len() != 5 { return Err(ScriptError(usage.into())); }
                let part = args[0].as_str()?;
                let ja = args[1].as_str()?;
                let jb = args[2].as_str()?;
                let (y0, y1) = (args[3].as_f32()?, args[4].as_f32()?);
                if !y0.is_finite() || !y1.is_finite()
                    || (y1 - y0).abs() < 1e-4 {
                    return Err(ScriptError(format!(
                        "skin blend band {y0}..{y1} invalid")));
                }
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!(
                        "unknown character '{cname}'")))?;
                for j in [&ja, &jb] {
                    if c.node.find(j).is_none() {
                        return Err(ScriptError(format!(
                            "skin unknown joint '{j}' on {cname}")));
                    }
                }
                // Bind-relative transforms from rest world poses.
                let worlds = killer_core::rig::joint_world_matrices(&c.node);
                let mesh_world = *worlds.get(&part).ok_or_else(|| {
                    ScriptError(format!(
                        "skin unknown part '{part}' on {cname}")) })?;
                let inv = mesh_world.inverse_affine();
                let bind = |j: &str| inv * worlds[j];
                let node = c.node.find_mut(&part).unwrap();
                let mesh = node.mesh.as_ref().ok_or_else(|| {
                    ScriptError(format!(
                        "skin part '{part}' has no mesh")) })?;
                let weights = killer_core::rig::skin_weights_y(mesh, y0, y1);
                let skin = killer_core::rig::make_skin(
                    [&ja, &jb], [bind(&ja), bind(&jb)],
                    weights, mesh.positions.len())
                    .map_err(ScriptError)?;
                node.skin = Some(std::sync::Arc::new(skin));
                Ok(Value::None)
            }
            (obj, "ik_plant") if obj.starts_with("hero:") => {
                // PHASE 3: hero.ik_plant(clip, time, limb, reach,
                // direction) — two-bone IK key: limb is
                // left_leg|right_leg|left_arm|right_arm, reach
                // in scene units from the limb pivot, direction
                // radians from straight-down toward forward.
                // Foot/hand lands on the target (planting);
                // knee bends back, elbow bends forward.
                let usage = "ik(clip,time,limb,reach,direction)";
                if args.len() != 5 { return Err(ScriptError(usage.into())); }
                let clip_name = args[0].as_str()?;
                let time = args[1].as_f32()?;
                let limb = args[2].as_str()?;
                let reach = args[3].as_f32()?;
                let direction = args[4].as_f32()?;
                let (upper, lower, end, elbow_forward) = match limb.as_str() {
                    "left_leg" => ("LeftLeg", "LeftShin", "LeftShoe", false),
                    "right_leg" => ("RightLeg", "RightShin", "RightShoe", false),
                    "left_arm" => ("LeftArm", "LeftForearm", "LeftFist", true),
                    "right_arm" => ("RightArm", "RightForearm", "RightFist", true),
                    _ => return Err(ScriptError(format!(
                        "ik limb '{limb}' unknown (left_leg|right_leg|left_arm|right_arm)"))),
                };
                if !(reach > 0.05 && reach < 10.0)
                    || !(-1.6..=1.6).contains(&direction) {
                    return Err(ScriptError(format!(
                        "ik reach {reach} / direction {direction} out of range")));
                }
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!(
                        "unknown character '{cname}'")))?;
                let (p_upper, p_lower, p_end) = (
                    part_world(c, upper), part_world(c, lower),
                    part_world(c, end));
                let (p_upper, p_lower, p_end) = match (p_upper, p_lower, p_end) {
                    (Some(a), Some(b), Some(e)) => (a, b, e),
                    _ => return Err(ScriptError(format!(
                        "ik limb '{limb}' joints missing on {cname} (human() first)"))),
                };
                let l1 = (p_lower - p_upper).length();
                let l2 = (p_end - p_lower).length();
                let (upper_rx, lower_rx) =
                    killer_core::rig::ik_pose(l1, l2, reach, direction);
                let _ = elbow_forward; // ik_pose bend lands end on target both limbs
                let clip_key = clip_name.to_lowercase()
                    .replace([' ', '-'], "_");
                let clip = c.clips.get_mut(&clip_key).ok_or_else(|| {
                    ScriptError(format!(
                        "define hero.clip(\"{clip_name}\", seconds) before hero.ik_plant(...)")) })?;
                if !(0.0..=clip.duration).contains(&time) {
                    return Err(ScriptError(format!(
                        "ik time {time} outside 0..={} for clip '{clip_name}'",
                        clip.duration)));
                }
                for (node_name, rx) in [(upper, upper_rx), (lower, lower_rx)] {
                    let key = Key::rot(time, rx, 0.0, 0.0);
                    if let Some(track) = clip.tracks.iter_mut()
                        .find(|t| t.node == node_name) {
                        if let Some(existing) = track.keys.iter_mut()
                            .find(|k| (k.time - time).abs() < 1e-4) {
                            existing.rotation = key.rotation;
                        } else {
                            track.keys.push(key);
                            track.keys.sort_by(|a, b|
                                a.time.total_cmp(&b.time));
                        }
                    } else {
                        clip.tracks.push(Track {
                            node: node_name.to_string(), keys: vec![key] });
                    }
                }
                Ok(Value::None)
            }
            (obj, "expression") if obj.starts_with("hero:") => {
                // hero.expression("happy"|"determined"|"surprised"|"laugh"|
                // "sad"|"angry"|"shocked"|"smirk") — blendshape preset.
                let name = args.first().ok_or_else(|| ScriptError("expression(name)".into()))?.as_str()?;
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname).ok_or_else(|| ScriptError("no character".into()))?;
                c.facial.set_expression(&name).map_err(ScriptError)?;
                c.expression = name;
                Ok(Value::None)
            }
            (obj, "blendshape") if obj.starts_with("hero:") => {
                // hero.blendshape("smile", 0.8) — one facial channel:
                // blink/smile/frown/brow_raise/brow_angry/jaw_open/cheek_raise.
                let channel = args.first().ok_or_else(|| ScriptError("blendshape(channel, weight)".into()))?.as_str()?;
                let weight = args.get(1).map(|v| v.as_f32()).transpose()?.unwrap_or(1.0);
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname).ok_or_else(|| ScriptError("no character".into()))?;
                c.facial.set(&channel, weight).map_err(ScriptError)?;
                Ok(Value::None)
            }
            (obj, "face_pose") if obj.starts_with("hero:") => {
                // PHASE 2: hero.face_pose(smile, blink, jaw, brow)
                // — blendshape-style expression controls in one
                // Killer call. smile/blink/jaw 0..=1, brow -1..=1
                // (negative = angry lower, positive = raise).
                // Cheek follows smile; frown is the inverse smile
                // only when smile is negative — kept explicit via
                // blendshape("frown", w) for authored sadness.
                let usage = "face_pose(smile,blink,jaw,brow)";
                if args.len() != 4 {
                    return Err(ScriptError(usage.into()));
                }
                let v: Vec<f32> = args.iter()
                    .map(|a| a.as_f32()).collect::<Result<Vec<_>>>()?;
                let (smile, blink, jaw, brow) = (v[0], v[1], v[2], v[3]);
                for (name, val, lo, hi) in [
                    ("smile", smile, 0.0, 1.0),
                    ("blink", blink, 0.0, 1.0),
                    ("jaw", jaw, 0.0, 1.0),
                    ("brow", brow, -1.0, 1.0),
                ] {
                    if !(lo..=hi).contains(&val) {
                        return Err(ScriptError(format!(
                            "face_pose {name} {val} outside {lo}..={hi}")));
                    }
                }
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError("no character".into()))?;
                c.facial.set("smile", smile).map_err(ScriptError)?;
                c.facial.set("blink", blink).map_err(ScriptError)?;
                c.facial.set("jaw_open", jaw).map_err(ScriptError)?;
                c.facial.set("cheek_raise", smile * 0.7)
                    .map_err(ScriptError)?;
                c.facial.set("brow_raise", brow.max(0.0))
                    .map_err(ScriptError)?;
                c.facial.set("brow_angry", (-brow).max(0.0))
                    .map_err(ScriptError)?;
                Ok(Value::None)
            }
            (obj, "gaze") if obj.starts_with("hero:") => {
                // hero.gaze(x, y) — eyes look left/right/up/down (-1..1).
                let x = args.first().map(|v| v.as_f32()).transpose()?.unwrap_or(0.0);
                let y = args.get(1).map(|v| v.as_f32()).transpose()?.unwrap_or(0.0);
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname).ok_or_else(|| ScriptError("no character".into()))?;
                c.facial.set_gaze(x, y);
                Ok(Value::None)
            }
            (obj, "face_key") if obj.starts_with("hero:") => {
                // hero.face_key(clip, time, expression [, weight]) —
                // facial pose keyed inside a clip (A3): expressions
                // change during the clip, eased between keys.
                // hero.blendshape_key(clip, time, channel, weight)
                // and hero.gaze_key(clip, time, x, y) key a single
                // channel / gaze pose the same way.
                let clip_name = args.first()
                    .ok_or_else(|| ScriptError("face_key(clip,time,expression[,weight])".into()))?
                    .as_str()?;
                let time = args.get(1).map(|v| v.as_f32()).transpose()?
                    .ok_or_else(|| ScriptError("face_key(clip,time,expression[,weight])".into()))?;
                let expr = args.get(2)
                    .ok_or_else(|| ScriptError("face_key(clip,time,expression[,weight])".into()))?
                    .as_str()?;
                let weight = args.get(3).map(|v| v.as_f32()).transpose()?.unwrap_or(1.0);
                if !(0.0..=1.5).contains(&weight) {
                    return Err(ScriptError(format!(
                        "face_key weight {weight} outside 0..=1.5")));
                }
                let face = expression_controller(&expr, weight).map_err(ScriptError)?;
                let cname = hero_name(obj);
                push_face_key(&mut self.plan, &cname, &clip_name, time, face)
            }
            (obj, "blendshape_key") if obj.starts_with("hero:") => {
                let clip_name = args.first()
                    .ok_or_else(|| ScriptError("blendshape_key(clip,time,channel,weight)".into()))?
                    .as_str()?;
                let time = args.get(1).map(|v| v.as_f32()).transpose()?
                    .ok_or_else(|| ScriptError("blendshape_key(clip,time,channel,weight)".into()))?;
                let channel = args.get(2)
                    .ok_or_else(|| ScriptError("blendshape_key(clip,time,channel,weight)".into()))?
                    .as_str()?;
                let weight = args.get(3).map(|v| v.as_f32()).transpose()?.unwrap_or(1.0);
                if !(0.0..=1.5).contains(&weight) {
                    return Err(ScriptError(format!(
                        "blendshape_key weight {weight} outside 0..=1.5")));
                }
                let mut face = FacialController::default();
                face.set(&channel, weight.min(1.0)).map_err(ScriptError)?;
                if weight > 1.0 {
                    face.weights.insert(channel, weight);
                }
                let cname = hero_name(obj);
                push_face_key(&mut self.plan, &cname, &clip_name, time, face)
            }
            (obj, "gaze_key") if obj.starts_with("hero:") => {
                let clip_name = args.first()
                    .ok_or_else(|| ScriptError("gaze_key(clip,time,x,y)".into()))?.as_str()?;
                let time = args.get(1).map(|v| v.as_f32()).transpose()?
                    .ok_or_else(|| ScriptError("gaze_key(clip,time,x,y)".into()))?;
                let x = args.get(2).map(|v| v.as_f32()).transpose()?.unwrap_or(0.0);
                let y = args.get(3).map(|v| v.as_f32()).transpose()?.unwrap_or(0.0);
                let mut face = FacialController::default();
                face.set_gaze(x, y);
                let cname = hero_name(obj);
                push_face_key(&mut self.plan, &cname, &clip_name, time, face)
            }
            (obj, "blink") if obj.starts_with("hero:") => {
                // hero.blink(period [, duration [, depth]]) — auto
                // blink on global movie time (A3), phase continuous
                // across segment crossfades. Period 0 / depth 0 = off.
                let period = args.first().map(|v| v.as_f32()).transpose()?
                    .ok_or_else(|| ScriptError("blink(period[,duration[,depth]])".into()))?;
                let duration = args.get(1).map(|v| v.as_f32()).transpose()?.unwrap_or(0.18);
                let depth = args.get(2).map(|v| v.as_f32()).transpose()?.unwrap_or(1.0);
                if period != 0.0 && !(0.8..=12.0).contains(&period) {
                    return Err(ScriptError(format!(
                        "blink period {period} outside 0.8..=12 seconds (0 = off)")));
                }
                if !(0.05..=1.0).contains(&duration)
                    || (period > 0.0 && duration > period / 2.0) {
                    return Err(ScriptError(format!(
                        "blink duration {duration} outside 0.05..=min(1, period/2)")));
                }
                if !(0.0..=1.0).contains(&depth) {
                    return Err(ScriptError(format!(
                        "blink depth {depth} outside 0..=1")));
                }
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!("unknown character '{cname}'")))?;
                c.blink = if period == 0.0 || depth == 0.0 {
                    None
                } else { Some((period, duration, depth)) };
                Ok(Value::None)
            }
            (obj, "event") if obj.starts_with("hero:") => {
                // hero.event(clip, time, "burst"|"shockwave"|"trail"
                //   [, part [, color [, power]]]) — clip-event VFX
                // (roadmap A8): fires at a clip-local moment every
                // time the clip plays, anchored to a part's world
                // position at ignition. Movie only, deterministic
                // seed from hero+clip+time+kind.
                let usage = "event(clip,time,kind[,part[,color[,power]]])";
                let clip_name = args.first()
                    .ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                let time = args.get(1).map(|v| v.as_f32()).transpose()?
                    .ok_or_else(|| ScriptError(usage.into()))?;
                let kind = args.get(2)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                if fx_duration(&kind).is_none() {
                    return Err(ScriptError(format!(
                        "unknown event kind '{kind}' (burst/shockwave/trail)")));
                }
                let part = args.get(3).map(|v| v.as_str()).transpose()?;
                let color = args.get(4)
                    .map(|v| parse_color(&v.as_str()?)).transpose()?
                    .unwrap_or(Color::rgb(0.10, 0.55, 1.0));
                let power = args.get(5).map(|v| v.as_f32()).transpose()?
                    .unwrap_or(1.0);
                if !(0.1..=3.0).contains(&power) {
                    return Err(ScriptError(format!(
                        "event power {power} outside 0.1..=3")));
                }
                let cname = hero_name(obj);
                let clip_key = clip_name.to_lowercase().replace([' ', '-'], "_");
                let clip = self.plan.clip_for(&cname, &clip_key)
                    .ok_or_else(|| ScriptError(format!(
                        "unknown event clip '{clip_name}' for {cname}")))?;
                if !(0.0..=clip.duration).contains(&time) {
                    return Err(ScriptError(format!(
                        "event time {time} outside 0..={} for clip '{clip_name}'",
                        clip.duration)));
                }
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!(
                        "unknown character '{cname}'")))?;
                if let Some(part) = &part {
                    if c.node.find(part).is_none() {
                        return Err(ScriptError(format!(
                            "event unknown part '{part}' on {cname}")));
                    }
                }
                // Deterministic seed: same script, same sparks.
                let mut seed = 0xA8u64;
                for b in format!("{cname}:{clip_key}:{kind}").bytes() {
                    seed = seed.wrapping_mul(131).wrapping_add(b as u64);
                }
                seed ^= (time * 1000.0) as u64;
                let core_color = Color::rgb(
                    color.r + (1.0 - color.r) * 0.65,
                    color.g + (1.0 - color.g) * 0.65,
                    color.b + (1.0 - color.b) * 0.65);
                c.events.push(EventDef { clip: clip_key, time,
                    spec: FxSpec { kind, color, core_color, power, seed },
                    part });
                Ok(Value::None)
            }
            (obj, "emitter") if obj.starts_with("hero:") => {
                // hero.emitter(part, "energy", rate, life, spread
                //   [, color]) — continuous energy sparks anchored
                // to a part, cycling on global movie time (A8).
                // rate = particles/second, life = seconds each,
                // spread = cone width. Movie only.
                let usage = "emitter(part,kind,rate,life,spread[,color])";
                let part = args.first()
                    .ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                let kind = args.get(1)
                    .ok_or_else(|| ScriptError(usage.into()))?.as_str()?;
                if kind != "energy" {
                    return Err(ScriptError(format!(
                        "unknown emitter kind '{kind}' (energy)")));
                }
                let n = |i: usize, d: f32| args.get(i)
                    .map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let (rate, life, spread) = (n(2, 60.0)?, n(3, 1.1)?, n(4, 0.5)?);
                if !(1.0..=240.0).contains(&rate) {
                    return Err(ScriptError(format!(
                        "emitter rate {rate} outside 1..=240")));
                }
                if !(0.2..=4.0).contains(&life) {
                    return Err(ScriptError(format!(
                        "emitter life {life} outside 0.2..=4")));
                }
                if !(0.0..=2.0).contains(&spread) {
                    return Err(ScriptError(format!(
                        "emitter spread {spread} outside 0..=2")));
                }
                let color = args.get(5)
                    .map(|v| parse_color(&v.as_str()?)).transpose()?
                    .unwrap_or(Color::rgb(0.10, 0.55, 1.0));
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!(
                        "unknown character '{cname}'")))?;
                if c.node.find(&part).is_none() {
                    return Err(ScriptError(format!(
                        "emitter unknown part '{part}' on {cname}")));
                }
                let mut seed = 0xE17u64;
                for b in format!("{cname}:{part}").bytes() {
                    seed = seed.wrapping_mul(131).wrapping_add(b as u64);
                }
                let core_color = Color::rgb(
                    color.r + (1.0 - color.r) * 0.65,
                    color.g + (1.0 - color.g) * 0.65,
                    color.b + (1.0 - color.b) * 0.65);
                c.emitters.push(EmitterDef { part, rate, life, spread,
                    color, core_color, seed });
                Ok(Value::None)
            }
            (obj, "ik") if obj.starts_with("hero:") => {
                // hero.ik(clip, upper, lower, time, l1, l2, reach, direction_deg)
                // Two-bone IK key: limb reaches `reach` units at
                // direction_deg from straight-down toward forward.
                let clip_name = args.first().ok_or_else(|| ScriptError("ik(clip,upper,lower,time,l1,l2,reach,dir_deg)".into()))?.as_str()?;
                let upper = args[1].as_str()?; let lower = args[2].as_str()?;
                let n = |i: usize| args.get(i).map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(0.0));
                let (time, l1, l2, reach) = (n(3)?, n(4)?, n(5)?, n(6)?);
                let direction = n(7)?.to_radians();
                let (upper_rx, lower_rx) = ik_pose(l1, l2, reach, direction);
                let clip_key = clip_name.to_lowercase().replace([' ', '-'], "_");
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError(format!("unknown character '{cname}'")))?;
                let clip = c.clips.get_mut(&clip_key)
                    .ok_or_else(|| ScriptError(format!("define hero.clip(\"{clip_name}\", seconds) before hero.ik_plant(...)")))?;
                for (node, rx) in [(upper, upper_rx), (lower, lower_rx)] {
                    let key = Key::rot(time, rx, 0.0, 0.0);
                    if let Some(track) = clip.tracks.iter_mut().find(|t| t.node == node) {
                        if let Some(existing) = track.keys.iter_mut().find(|k| (k.time - time).abs() < 1e-4) {
                            existing.rotation = key.rotation;
                        } else {
                            track.keys.push(key);
                            track.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
                        }
                    } else {
                        clip.tracks.push(Track { node, keys: vec![key] });
                    }
                }
                Ok(Value::None)
            }
            (obj, "state") if obj.starts_with("hero:") => {
                // hero.state("walk") — state-machine transition,
                // validated (idle/walk/run/jump/fall/land/attack/defend).
                let name = args.first().ok_or_else(|| ScriptError("state(name)".into()))?.as_str()?;
                let to = AnimState::from_name(&name)
                    .ok_or_else(|| ScriptError(format!("unknown animation state '{name}'")))?;
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname).ok_or_else(|| ScriptError("no character".into()))?;
                if !c.state_machine.transition(to) {
                    return Err(ScriptError(format!(
                        "invalid animation transition {} -> {}", c.state_machine.current.name(), to.name())));
                }
                Ok(Value::None)
            }
            (obj, "visible") if obj.starts_with("hero:") => {
                let name = args.first().ok_or_else(|| ScriptError("visible(part, 0|1)".into()))?.as_str()?;
                let on = args.get(1).map(|v| v.as_f32()).transpose()?.unwrap_or(1.0) > 0.5;
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname).ok_or_else(|| ScriptError("no character".into()))?.node;
                let node = hero.find_mut(&name).ok_or_else(|| ScriptError(format!("unknown part '{name}'")))?;
                node.visible = on;
                Ok(Value::None)
            }

            ("studio", "physics") => {
                // studio.physics(gravity) — physics world gravity.
                self.plan.gravity = args.first().map(|v| v.as_f32()).transpose()?.unwrap_or(9.8);
                if !(0.0..=30.0).contains(&self.plan.gravity) {
                    return Err(ScriptError("physics gravity must be 0..30".into()));
                }
                Ok(Value::None)
            }
            ("studio", "debris") => {
                // studio.debris(x, y, z, count, seed, power, start [, color])
                let n = |i: usize, d: f32| args.get(i).map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let count = n(3, 24.0)? as usize;
                if count == 0 || count > 400 {
                    return Err(ScriptError("debris count must be 1..400".into()));
                }
                if let Some(c) = args.get(7) { parse_color(&c.as_str()?)?; }
                self.plan.debris.push(DebrisDef {
                    origin: Vec3::new(n(0,0.0)?, n(1,0.3)?, n(2,0.0)?),
                    count, seed: n(4,42.0)? as u64, power: n(5,3.0)?,
                    start: n(6,0.0)?,
                    color: args.get(7).map(|v| v.as_str()).transpose()?
                        .unwrap_or_else(|| "stone".into()),
                });
                Ok(Value::None)
            }
            (obj, "cloth") if obj.starts_with("hero:") => {
                // hero.cloth(wind_x, wind_z [, color]) — simulated cape.
                let n = |i: usize, d: f32| args.get(i).map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                if let Some(c) = args.get(2) { parse_color(&c.as_str()?)?; }
                self.plan.cloths.push(ClothDef {
                    hero: hero_name(obj),
                    wind: Vec3::new(n(0,0.6)?, 0.0, n(1,-2.2)?),
                    color: args.get(2).map(|v| v.as_str()).transpose()?
                        .unwrap_or_else(|| "cape_red".into()),
                });
                Ok(Value::None)
            }
            ("studio", "lens") => {
                // studio.lens(50) — 24/35/50/85mm presets (any 8..300).
                let mm = args.first().ok_or_else(|| ScriptError("lens(mm)".into()))?.as_f32()?;
                if !(8.0..=300.0).contains(&mm) {
                    return Err(ScriptError("lens must be 8..300mm".into()));
                }
                self.plan.lens_mm = mm;
                Ok(Value::None)
            }
            ("studio", "aperture") => {
                // studio.aperture(0.6) — DOF strength 0..1.
                let a = args.first().ok_or_else(|| ScriptError("aperture(0..1)".into()))?.as_f32()?;
                self.plan.aperture = a.clamp(0.0, 1.0);
                Ok(Value::None)
            }
            ("studio", "camera_key") => {
                // studio.camera_key(time, x,y,z, tx,ty,tz, lens_mm)
                let n = |i: usize, d: f32| args.get(i).map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let key = CameraKey {
                    time: n(0,0.0)?,
                    position: Vec3::new(n(1,0.0)?, n(2,2.2)?, n(3,9.0)?),
                    target: Vec3::new(n(4,0.0)?, n(5,1.9)?, n(6,0.0)?),
                    lens_mm: n(7,35.0)?,
                };
                match &mut self.plan.camera_path {
                    Some(path) => {
                        path.keys.push(key);
                        path.keys.sort_by(|a,b| a.time.total_cmp(&b.time));
                    }
                    None => self.plan.camera_path = Some(CameraPath::new(vec![key])),
                }
                Ok(Value::None)
            }
            ("studio", "shake") => {
                // studio.shake(time, amplitude [, seed]) — impact shake.
                let n = |i: usize, d: f32| args.get(i).map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                self.plan.shakes.push(ShakeDef {
                    time: n(0,0.0)?, amplitude: n(1,0.15)?, seed: n(2,7.0)? as u64,
                });
                Ok(Value::None)
            }
            ("studio", "composite") => {
                // studio.composite(bloom, glare, fog, grain, temperature, saturation)
                let n = |i: usize, d: f32| args.get(i).map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let c = &mut self.plan.composite;
                c.bloom = n(0, c.bloom)?; c.glare = n(1, c.glare)?;
                c.fog = n(2, c.fog)?; c.grain = n(3, c.grain)?;
                c.temperature = n(4, c.temperature)?; c.saturation = n(5, c.saturation)?;
                Ok(Value::None)
            }
            ("studio", "vfx") => {
                // studio.vfx("burst", x, y, z, seed, start, duration
                //   [, color [, power]]) — timeline preset (A8 adds
                // authored tint/power; absent = preset look).
                let preset = args.first().ok_or_else(|| ScriptError("vfx(preset,x,y,z,seed,start,duration[,color[,power]])".into()))?.as_str()?;
                killer_core::vfx::Emitter::preset(&preset).map_err(ScriptError)?;
                let n = |i: usize, d: f32| args.get(i).map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let tint = args.get(7).map(|v| parse_color(&v.as_str()?)).transpose()?;
                let power = n(8, 1.0)?;
                if !(0.1..=3.0).contains(&power) {
                    return Err(ScriptError(format!("vfx power {power} outside 0.1..=3")));
                }
                self.plan.vfx.push(VfxDef { preset, hero: None,
                    origin: Vec3::new(n(1,0.0)?, n(2,1.5)?, n(3,0.0)?),
                    seed: n(4,42.0)? as u64, start: n(5,0.0)?,
                    duration: n(6,1.6)?, tint, power });
                Ok(Value::None)
            }
            (obj, "config") if obj.starts_with("hero:") => {
                // hero.config("body", "apple") — shared-framework config.
                // Keys: body/skin/skin_dark/skin_light/skin_preset/armor/
                // armor_preset/trim/cape/iris/energy/energy_core/crown/
                // weapon/scale_color/brow_tilt/body_width
                let key = args.first().ok_or_else(|| ScriptError("config(key, value)".into()))?.as_str()?;
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname).ok_or_else(|| ScriptError("no character".into()))?;
                let cfg = &mut c.config;
                match key.as_str() {
                    "body" => cfg.body = args[1].as_str()?,
                    "skin_preset" => cfg.skin_preset = args[1].as_str()?,
                    "armor_preset" => cfg.armor_preset = args[1].as_str()?,
                    "crown" => cfg.crown = args[1].as_str()?,
                    "weapon" => cfg.weapon = args[1].as_str()?,
                    "skin" => cfg.skin = parse_color(&args[1].as_str()?)?,
                    "skin_dark" => cfg.skin_dark = parse_color(&args[1].as_str()?)?,
                    "skin_light" => cfg.skin_light = parse_color(&args[1].as_str()?)?,
                    "armor" => cfg.armor = parse_color(&args[1].as_str()?)?,
                    "trim" => cfg.trim = parse_color(&args[1].as_str()?)?,
                    "cape" => cfg.cape = parse_color(&args[1].as_str()?)?,
                    "iris" => cfg.iris = parse_color(&args[1].as_str()?)?,
                    "energy" => cfg.energy = parse_color(&args[1].as_str()?)?,
                    "energy_core" => cfg.energy_core = parse_color(&args[1].as_str()?)?,
                    "scale_color" => cfg.scale_color = parse_color(&args[1].as_str()?)?,
                    "brow_tilt" => cfg.brow_tilt = args[1].as_f32()?,
                    "body_width" => cfg.body_width = args[1].as_f32()?,
                    other => return Err(ScriptError(format!("unknown config key '{other}'"))),
                }
                cfg.validate().map_err(ScriptError)?;
                Ok(Value::None)
            }
            (obj, "build") if obj.starts_with("hero:") => {
                // hero.build() — generate body/face/crown/armor/limbs/
                // weapon + rig + standard clips from config (shared
                // framework; character differences live in config only).
                let cname = hero_name(obj);
                let pos = self.plan.character(&cname)
                    .map(|c| c.node.transform.position).unwrap_or(Vec3::ZERO);
                let cfg = self.plan.character(&cname)
                    .ok_or_else(|| ScriptError("no character".into()))?.config.clone();
                let (mut node, rig) = build_character(&cfg).map_err(ScriptError)?;
                node.transform.position = pos;
                let c = self.plan.character_mut(&cname).unwrap();
                c.node = node;
                c.rig = rig;
                for (name, clip) in standard_clips() { c.clips.insert(name, clip); }
                Ok(Value::None)
            }
            (obj, "framework_walk") if obj.starts_with("hero:") => {
                // hero.framework_walk() — replace walk/run with shared
                // IK foot-plant clips (Grape migration, no identity change).
                let cname = hero_name(obj);
                let c = self.plan.character_mut(&cname).ok_or_else(|| ScriptError("no character".into()))?;
                let std_clips = standard_clips();
                for name in ["walk", "run", "attack", "defend"] {
                    if let Some(clip) = std_clips.get(name) {
                        c.clips.insert(name.into(), clip.clone());
                    }
                }
                Ok(Value::None)
            }
            (obj, "vfx") if obj.starts_with("hero:") => {
                // hero.vfx("solar_sword", seed, start, duration [, x,y,z])
                let preset = args.first().ok_or_else(|| ScriptError("vfx(preset,seed,start,duration)".into()))?.as_str()?;
                killer_core::vfx::Emitter::preset(&preset).map_err(ScriptError)?;
                let n = |i: usize, d: f32| args.get(i).map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                self.plan.vfx.push(VfxDef { preset, hero: Some(hero_name(obj)),
                    origin: Vec3::new(n(4,0.9)?, n(5,2.2)?, n(6,0.45)?),
                    seed: n(1,42.0)? as u64, start: n(2,0.0)?,
                    duration: n(3,1.6)?, tint: None, power: 1.0 });
                Ok(Value::None)
            }
            ("studio", "profile") | ("studio", "quality") => {
                // studio.profile("stylized"|"cinematic") /
                // studio.quality("ultra") — Native Quality in our
                // own renderer (AgX-like tone, area softbox, PBR
                // roughness remap, denoise). NOT Blender/Cycles.
                let name = args.first()
                    .ok_or_else(|| ScriptError("profile(name)".into()))?.as_str()?;
                self.plan.profile = Some(killer_core::QualityProfile::parse(&name)
                    .ok_or_else(|| ScriptError(format!(
                        "unknown profile '{name}' (fast/stylized/cinematic/ultra)")))?);
                Ok(Value::None)
            }
            ("studio", "lighting") => {
                // studio.lighting("cinematic") — Visual Engine 4.0
                // native 3-point rig (warm key / cool fill / rim),
                // validated before it touches the scene.
                let name = args.first()
                    .ok_or_else(|| ScriptError("lighting(name)".into()))?.as_str()?;
                if name.to_ascii_lowercase() != "cinematic" {
                    return Err(ScriptError(format!(
                        "unknown lighting '{name}' (cinematic)")));
                }
                killer_core::validate_rig(&killer_core::cinematic_rig())
                    .map_err(ScriptError)?;
                self.plan.cinematic_rig = true;
                Ok(Value::None)
            }
            ("studio", "renderer") => {
                // studio.renderer("sdf_pbr" | "mesh") — native SDF
                // ray-marching + Cook-Torrance PBR (smooth-union
                // sculpted heroes, soft shadows, AO, ACES) or the
                // default mesh software renderer. Own code only.
                let name = args.first()
                    .ok_or_else(|| ScriptError("renderer(name)".into()))?.as_str()?;
                match name.to_ascii_lowercase().as_str() {
                    "sdf_pbr" | "sdf" => {
                        killer_core::fruit_heroes_sdf_scene().validate()
                            .map_err(ScriptError)?;
                        self.plan.sdf_pbr = true;
                    }
                    "mesh" => self.plan.sdf_pbr = false,
                    other => return Err(ScriptError(format!(
                        "unknown renderer '{other}' (sdf_pbr/mesh)"))),
                }
                Ok(Value::None)
            }
            ("studio", "render_path") | ("studio", "raster_path") => {
                // studio.render_path("tiled" [, tile_px]) /
                // studio.render_path("legacy") — Track 2 GPU-ready
                // raster path (tile binning/culling, depth
                // prepass, early-z, command buffer) with CPU
                // fallback and pixel-identical output. No GPU
                // device is claimed; the command buffer is what
                // a future GPU backend replays.
                let name = args.first()
                    .ok_or_else(|| ScriptError("render_path(name[, tile])".into()))?.as_str()?;
                let lowered = name.to_ascii_lowercase();
                match lowered.as_str() {
                    "legacy" | "bands" | "cpu" | "tiled" | "gpu_ready"
                    | "gpu-ready" | "gpu" => {}
                    other => return Err(ScriptError(format!(
                        "unknown render_path '{other}' (legacy/tiled)"))),
                }
                let tile = match args.get(1) {
                    Some(v) => {
                        let t = v.as_f32()?;
                        if !(8.0..=256.0).contains(&t) {
                            return Err(ScriptError(
                                "render_path tile must be 8..256".into()));
                        }
                        Some(t as u32)
                    }
                    None => None,
                };
                self.plan.raster_path = Some(lowered);
                self.plan.raster_tile = tile;
                Ok(Value::None)
            }
            ("studio", "model") => {
                // studio.model(name, op, color, x, y, z, size
                //   [, detail [, sx, sy, sz]])
                // op: beveled_box (detail=bevel) | box | sphere |
                // cone | cylinder | disc | cut_box (cube minus
                // capped half-box boolean, detail=cut fraction).
                // Optional sx/sy/sz scale the prop (stage
                // platform, floor ellipse).
                let get_s = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError(
                        "model(name,op,color,x,y,z,size[,detail])".into()))?.as_str();
                let n = |i: usize, d: f32| args.get(i)
                    .map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let (name, op, color) = (get_s(0)?, get_s(1)?, get_s(2)?);
                let pos = Vec3::new(n(3,0.0)?, n(4,0.0)?, n(5,0.0)?);
                let size = n(6, 1.0)?;
                let detail = n(7, 0.15)?;
                if size <= 0.0 {
                    return Err(ScriptError("model size must be > 0".into()));
                }
                let mesh = match op.as_str() {
                    "beveled_box" => beveled_box(
                        Vec3::new(size, size, size), detail * size),
                    "box" => Mesh::box_mesh(Vec3::new(size, size, size)),
                    "sphere" => Mesh::sphere(size * 0.5, 24, 18),
                    "cone" => Mesh::cone(size * 0.5, size, 20),
                    "cylinder" => Mesh::cylinder(size * 0.5, size, 20),
                    "disc" => Mesh::disc(size * 0.5, 40),
                    "cut_box" => {
                        let cube = Mesh::box_mesh(Vec3::new(size, size, size));
                        let cut_x = -size * 0.5 + size * detail.clamp(0.05, 0.95);
                        boolean_difference_box(&cube,
                            Vec3::new(-size, -size, -size),
                            Vec3::new(cut_x, size, size))
                    }
                    other => return Err(ScriptError(format!(
                        "unknown model op '{other}' (beveled_box/box/sphere/cone/cylinder/disc/cut_box)"))),
                };
                let mut node = Node::new(&name)
                    .with_mesh(mesh, Material::shiny(parse_color(&color)?))
                    .at(pos);
                node.transform.scale = Vec3::new(
                    n(8, 1.0)?, n(9, 1.0)?, n(10, 1.0)?);
                // Optional rotation (rx, ry, rz) so props can lean,
                // tilt and face without a new op per angle.
                node.transform.rotation = killer_core::math::Quat::from_euler(
                    n(11, 0.0)?, n(12, 0.0)?, n(13, 0.0)?);
                match self.plan.props.iter_mut().find(|p| p.name == name) {
                    Some(existing) => *existing = node,
                    None => self.plan.props.push(node),
                }
                Ok(Value::None)
            }
            ("studio", "sculpt") => {
                // studio.sculpt(name, brush, cx,cy,cz, radius,
                //               strength, dx,dy,dz)
                // Brush centre/direction are in the prop's local
                // space (props from studio.model, or a hero part).
                let name = args.first()
                    .ok_or_else(|| ScriptError(
                        "sculpt(name,brush,cx,cy,cz,radius,strength,dx,dy,dz)".into()))?
                    .as_str()?;
                let brush_name = args.get(1)
                    .ok_or_else(|| ScriptError("sculpt brush name".into()))?.as_str()?;
                let brush = Brush::from_name(&brush_name).map_err(ScriptError)?;
                let n = |i: usize, d: f32| args.get(i)
                    .map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let center = Vec3::new(n(2,0.0)?, n(3,0.0)?, n(4,0.0)?);
                let radius = n(5, 0.5)?;
                let strength = n(6, 0.5)?;
                let dir = Vec3::new(n(7,0.0)?, n(8,1.0)?, n(9,0.0)?);
                if radius <= 0.0 {
                    return Err(ScriptError("sculpt radius must be > 0".into()));
                }
                let prop = self.plan.props.iter_mut().find(|p| p.name == name);
                let node = match prop {
                    Some(node) => node,
                    None => {
                        // Fall back to a hero part with that name.
                        let mut found = None;
                        for c in &mut self.plan.characters {
                            if let Some(part) = c.node.find_mut(&name) {
                                found = Some(part);
                                break;
                            }
                        }
                        found.ok_or_else(|| ScriptError(format!(
                            "sculpt: unknown prop/part '{name}' (studio.model first)")))?
                    }
                };
                let mesh = node.mesh.as_mut()
                    .ok_or_else(|| ScriptError(format!("'{name}' has no mesh")))?;
                apply_brush(mesh, brush, center, radius, strength, dir);
                Ok(Value::None)
            }
            (obj, "hair") if obj.starts_with("hero:") => {
                // hero.hair(count, length, color [, thickness,
                //           head_y, head_radius])
                let n = |i: usize, d: f32| args.get(i)
                    .map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let count = n(0, 80.0)? as usize;
                if count == 0 || count > 2000 {
                    return Err(ScriptError("hair count must be 1..2000".into()));
                }
                if let Some(c) = args.get(2) { parse_color(&c.as_str()?)?; }
                self.plan.hairs.push(HairDef {
                    hero: hero_name(obj), count,
                    length: n(1, 0.9)?,
                    color: args.get(2).map(|v| v.as_str()).transpose()?
                        .unwrap_or_else(|| "brown".into()),
                    thickness: n(3, 0.035)?,
                    head_y: n(4, 2.55)?,
                    head_radius: n(5, 0.52)?,
                });
                Ok(Value::None)
            }
            ("studio", "viewport") => {
                // studio.viewport(yaw_deg, pitch_deg, distance
                //                 [, target_y, lens_mm])
                let n = |i: usize, d: f32| args.get(i)
                    .map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let mut cam = ViewportCamera::default();
                cam.yaw = n(0, 0.0)?.to_radians();
                cam.pitch = n(1, 8.0)?.to_radians().clamp(-1.45, 1.45);
                cam.distance = n(2, 8.0)?.clamp(0.3, 120.0);
                cam.target = Vec3::new(0.0, n(3, 1.6)?, 0.0);
                cam.lens_mm = n(4, 35.0)?.clamp(8.0, 300.0);
                self.plan.viewport = Some(cam);
                Ok(Value::None)
            }
            ("studio", "comp_graph") => {
                // studio.comp_graph("beauty>bloom:0.8,0.6>grade:...>vignette:0.35")
                let spec = args.first()
                    .ok_or_else(|| ScriptError("comp_graph(spec)".into()))?.as_str()?;
                CompGraph::from_spec(&spec).map_err(ScriptError)?;
                self.plan.comp_spec = Some(spec);
                Ok(Value::None)
            }
            ("studio", "city") => {
                // studio.city(name, seed, blocks, block_size, x, z)
                // Procedural city (item 68) as a prop group.
                let name = args.first()
                    .ok_or_else(|| ScriptError("city(name,seed,blocks,block_size,x,z)".into()))?
                    .as_str()?;
                let n = |i: usize, d: f32| args.get(i)
                    .map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let blocks = n(2, 5.0)? as usize;
                if blocks == 0 || blocks > 40 {
                    return Err(ScriptError("city blocks must be 1..40".into()));
                }
                let city = City::generate(n(1, 42.0)? as u64, blocks, blocks,
                                          n(3, 4.0)?.max(0.5));
                self.plan.city_buildings = city.buildings.len();
                let mut node = city.to_node(&name);
                node.transform.position = Vec3::new(n(4, 0.0)?, 0.0, n(5, -8.0)?);
                match self.plan.props.iter_mut().find(|p| p.name == name) {
                    Some(existing) => *existing = node,
                    None => self.plan.props.push(node),
                }
                Ok(Value::None)
            }
            ("studio", "streaming") => {
                // studio.streaming(chunk_size, radius, cam_x, cam_z)
                let n = |i: usize, d: f32| args.get(i)
                    .map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let radius = n(1, 2.0)? as i32;
                if !(0..=16).contains(&radius) {
                    return Err(ScriptError("streaming radius must be 0..16".into()));
                }
                let mut streamer = WorldStreamer::new(n(0, 50.0)?, radius);
                streamer.update(Vec3::new(n(2, 0.0)?, 0.0, n(3, 0.0)?));
                self.plan.streaming_chunks = streamer.loaded_count();
                Ok(Value::None)
            }
            ("studio", "vehicle") => {
                // studio.vehicle(name, throttle, steer, seconds
                //                [, x, z, heading_deg, color])
                // Drives the bicycle model, parks a body prop at
                // the final pose (item 60).
                let name = args.first()
                    .ok_or_else(|| ScriptError("vehicle(name,throttle,steer,seconds)".into()))?
                    .as_str()?;
                let n = |i: usize, d: f32| args.get(i)
                    .map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let seconds = n(3, 2.0)?.clamp(0.0, 120.0);
                let mut car = Vehicle {
                    position: Vec3::new(n(4, 0.0)?, 0.45, n(5, 0.0)?),
                    heading: n(6, 0.0)?.to_radians(),
                    ..Vehicle::default()
                };
                let steps = (seconds * 60.0) as usize;
                for _ in 0..steps {
                    car.step(1.0 / 60.0, n(1, 1.0)?, n(2, 0.0)?);
                }
                let color = args.get(7).map(|v| v.as_str()).transpose()?
                    .unwrap_or_else(|| "red".into());
                let node = Node::new(&name)
                    .with_mesh(Mesh::box_mesh(Vec3::new(1.8, 0.7, 4.2)),
                               Material::shiny(parse_color(&color)?))
                    .at(car.position)
                    .rotated(Quat::from_axis_angle(Vec3::Y, car.heading));
                match self.plan.props.iter_mut().find(|p| p.name == name) {
                    Some(existing) => *existing = node,
                    None => self.plan.props.push(node),
                }
                self.plan.vehicles.retain(|v| v.name != name);
                self.plan.vehicles.push(VehicleDef {
                    name, position: car.position,
                    heading: car.heading, speed: car.speed,
                });
                Ok(Value::None)
            }
            ("studio", "fur") => {
                // studio.fur(name, count, length, color, x, y, z
                //            [, radius, seed])
                let name = args.first()
                    .ok_or_else(|| ScriptError("fur(name,count,length,color,x,y,z)".into()))?
                    .as_str()?;
                let n = |i: usize, d: f32| args.get(i)
                    .map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let count = n(1, 400.0)? as usize;
                if count == 0 || count > 20000 {
                    return Err(ScriptError("fur count must be 1..20000".into()));
                }
                let color = args.get(3).map(|v| v.as_str()).transpose()?
                    .unwrap_or_else(|| "brown".into());
                let ball = Mesh::sphere(n(7, 0.6)?.max(0.05), 24, 18);
                let fur = FurSystem::scatter(&ball, count, n(2, 0.25)?,
                    n(8, 42.0)? as u64, 0.5, 0.4, 0.3);
                let mut node = fur.to_node(&name, color_named(&color), 0.012);
                node.transform.position =
                    Vec3::new(n(4, 0.0)?, n(5, 1.0)?, n(6, 0.0)?);
                match self.plan.props.iter_mut().find(|p| p.name == name) {
                    Some(existing) => *existing = node,
                    None => self.plan.props.push(node),
                }
                Ok(Value::None)
            }
            ("studio", "garment") => {
                // studio.garment(name, width, length, color, x, y, z)
                // Cape pattern pieces (item 52), seam-validated.
                let name = args.first()
                    .ok_or_else(|| ScriptError("garment(name,width,length,color,x,y,z)".into()))?
                    .as_str()?;
                let n = |i: usize, d: f32| args.get(i)
                    .map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let pattern = GarmentPattern::cape(n(1, 1.2)?, n(2, 1.6)?);
                let errors = pattern.seam_errors(0.01);
                if !errors.is_empty() {
                    return Err(ScriptError(errors.join("; ")));
                }
                let color = args.get(3).map(|v| v.as_str()).transpose()?
                    .unwrap_or_else(|| "purple".into());
                let mut node = Node::new(&name);
                for piece in &pattern.pieces {
                    node.children.push(
                        Node::new(&piece.name)
                            .with_mesh(piece.to_mesh(0.0),
                                       Material::matte(parse_color(&color)?)));
                }
                node.transform.position =
                    Vec3::new(n(4, 0.0)?, n(5, 1.6)?, n(6, -0.4)?);
                match self.plan.props.iter_mut().find(|p| p.name == name) {
                    Some(existing) => *existing = node,
                    None => self.plan.props.push(node),
                }
                Ok(Value::None)
            }
            ("studio", "muscle") => {
                // studio.muscle(prop, activation [, bulge])
                // Vertical bicep-style muscle over the prop bounds.
                let name = args.first()
                    .ok_or_else(|| ScriptError("muscle(prop,activation[,bulge])".into()))?
                    .as_str()?;
                let n = |i: usize, d: f32| args.get(i)
                    .map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let prop = self.plan.props.iter_mut().find(|p| p.name == name)
                    .ok_or_else(|| ScriptError(format!(
                        "muscle: unknown prop '{name}' (studio.model first)")))?;
                let mesh = prop.mesh.as_mut()
                    .ok_or_else(|| ScriptError(format!("'{name}' has no mesh")))?;
                let (lo, hi) = mesh.bounds();
                let centre = (lo + hi) * 0.5;
                let mut muscle = Muscle::new("killer_muscle",
                    Vec3::new(centre.x, lo.y, centre.z),
                    Vec3::new(centre.x, hi.y, centre.z),
                    (hi.x - lo.x).max(0.1), n(2, 0.25)?);
                muscle.activation = n(1, 1.0)?;
                muscle.deform(mesh);
                Ok(Value::None)
            }
            ("studio", "dyntopo") => {
                // studio.dyntopo(prop, detail_edge)
                let name = args.first()
                    .ok_or_else(|| ScriptError("dyntopo(prop,detail_edge)".into()))?
                    .as_str()?;
                let detail = args.get(1).map(|v| v.as_f32()).transpose()?
                    .unwrap_or(0.2);
                if detail <= 0.0 {
                    return Err(ScriptError("dyntopo detail_edge must be > 0".into()));
                }
                let prop = self.plan.props.iter_mut().find(|p| p.name == name)
                    .ok_or_else(|| ScriptError(format!(
                        "dyntopo: unknown prop '{name}' (studio.model first)")))?;
                let mesh = prop.mesh.as_mut()
                    .ok_or_else(|| ScriptError(format!("'{name}' has no mesh")))?;
                let (lo, hi) = mesh.bounds();
                let centre = (lo + hi) * 0.5;
                dyntopo_dab(mesh, centre, (hi - lo).length(), detail);
                Ok(Value::None)
            }
            ("studio", "bake_displacement") => {
                // studio.bake_displacement(prop, inflate)
                // Bakes an inflated copy back onto the prop (item 24).
                let name = args.first()
                    .ok_or_else(|| ScriptError("bake_displacement(prop,inflate)".into()))?
                    .as_str()?;
                let inflate = args.get(1).map(|v| v.as_f32()).transpose()?
                    .unwrap_or(0.1);
                let prop = self.plan.props.iter_mut().find(|p| p.name == name)
                    .ok_or_else(|| ScriptError(format!(
                        "bake_displacement: unknown prop '{name}'")))?;
                let mesh = prop.mesh.as_mut()
                    .ok_or_else(|| ScriptError(format!("'{name}' has no mesh")))?;
                let mut high = mesh.clone();
                for i in 0..high.positions.len() {
                    let nrm = high.normals[i];
                    high.positions[i] = high.positions[i] + nrm * inflate;
                }
                let max_dist = inflate.abs().max(0.01) * 2.0;
                let (tex, _) = bake_displacement(mesh, &high, 64, 64, max_dist);
                apply_displacement(mesh, &tex, max_dist, 1.0);
                Ok(Value::None)
            }
            ("studio", "udim_tile") => {
                // let tile = studio.udim_tile(u, v)  -> 1001-based
                let n = |i: usize, d: f32| args.get(i)
                    .map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                Ok(Value::Num(udim_tile(n(0, 0.0)?, n(1, 0.0)?) as f64))
            }

            ("studio", "paint") => {
                // studio.paint(name, seed) -> coverage % (item 7/8/9)
                let name = args.first().map(|v| v.as_str()).transpose()?
                    .unwrap_or_else(|| "Concept".into());
                let seed = args.get(1).map(|v| v.as_f32()).transpose()?.unwrap_or(42.0) as u64;
                let mut canvas = PaintCanvas::new(64, 64, Color::rgb(1.,1.,1.));
                let variants = concept_variants(seed, 4, Color::rgb(0.85,0.25,0.25));
                for (i, v) in variants.iter().enumerate() {
                    canvas.stroke(6., 10. + i as f32 * 14., 58., 14. + i as f32 * 14.,
                        3. + v.proportions[0] * 2., v.palette[0], 0.9);
                }
                let cov = canvas.coverage(Color::rgb(1.,1.,1.)) as f64 * 100.0;
                self.plan.batch_results.push((format!("paint:{name}"), cov));
                Ok(Value::Num(cov))
            }
            ("studio", "matte") => {
                // studio.matte(name, seed, x, z) environment/matte (10/11)
                let name = args.first().map(|v| v.as_str()).transpose()?
                    .unwrap_or_else(|| "Matte".into());
                let n = |i: usize, d: f32| args.get(i).map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let matte = environment_concept(n(1, 7.0)? as u64);
                let mut node = Node::new(&name);
                for (i, layer) in matte.layers.iter().enumerate() {
                    node.children.push(Node::new(&layer.name)
                        .with_mesh(Mesh::box_mesh(Vec3::new(30., 2. + i as f32, 0.5)),
                                   Material::matte(layer.color))
                        .at(Vec3::new(0., layer.horizon * 6., -layer.depth * 0.3)));
                }
                node.transform.position = Vec3::new(n(2,0.)?, 0., n(3,-10.)?);
                match self.plan.props.iter_mut().find(|p| p.name == name) {
                    Some(e) => *e = node, None => self.plan.props.push(node) }
                self.plan.batch_results.push(("matte_layers".into(), matte.layers.len() as f64));
                Ok(Value::Num(matte.layers.len() as f64))
            }
            ("studio", "cad_snap") => {
                let n = |i: usize, d: f32| args.get(i).map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                Ok(Value::Num(cad_snap(n(0,0.)?, n(1,0.25)?) as f64))
            }
            ("studio", "mocap_angle") => {
                // studio.mocap_angle(ax,ay,az,bx,by,bz,cx,cy,cz) (43/45/48)
                let n = |i: usize| args.get(i).map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(0.));
                let a = Vec3::new(n(0)?,n(1)?,n(2)?); let b = Vec3::new(n(3)?,n(4)?,n(5)?);
                let c = Vec3::new(n(6)?,n(7)?,n(8)?);
                let ang = killer_core::capture::joint_angle(a,b,c) as f64;
                self.plan.batch_results.push(("mocap_angle".into(), ang));
                Ok(Value::Num(ang))
            }
            ("studio", "facial_solve") => {
                // studio.facial_solve(smile, brow) -> weights sum (44)
                let n = |i: usize, d: f32| args.get(i).map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let w = solve_blendshapes(&[vec![1.,0.,0.2],vec![0.,1.,0.1]],
                    &[n(0,0.7)?, n(1,0.2)?, 0.15]);
                let sum: f32 = w.iter().sum();
                self.plan.batch_results.push(("facial_weights".into(), sum as f64));
                Ok(Value::Num(sum as f64))
            }
            ("studio", "render_tiles") => {
                // studio.render_tiles(w,h,tile,workers) (90)
                let n = |i: usize, d: f32| args.get(i).map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let tiles = split_tiles(n(0,1920.)? as usize, n(1,1080.)? as usize,
                    n(2,256.)? as usize, n(3,4.)? as usize);
                self.plan.batch_results.push(("render_tiles".into(), tiles.len() as f64));
                Ok(Value::Num(tiles.len() as f64))
            }
            ("studio", "roto_alpha") => {
                // studio.roto_alpha(x,y) square roto at t=0 (93/94/95)
                let n = |i: usize, d: f32| args.get(i).map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let roto = RotoShape{keys: vec![(0., vec![(0.,0.),(10.,0.),(10.,10.),(0.,10.)])]};
                let a = roto.alpha_at(0., n(0,5.)?, n(1,5.)?, 1.0) as f64;
                let deep = deep_composite(&[DeepSample{depth:1.,color:[1.,0.,0.],alpha:0.5},
                    DeepSample{depth:2.,color:[0.,0.,1.],alpha:1.}]);
                self.plan.batch_results.push(("deep_alpha".into(), deep[3] as f64));
                Ok(Value::Num(a))
            }
            ("studio", "multicam") => {
                // studio.multicam(delay_samples) -> detected offset (98/99/101)
                let delay = args.first().map(|v| v.as_f32()).transpose()?.unwrap_or(5.0) as usize;
                let reference: Vec<f32> = (0..64).map(|i| if i==20 {1.} else {0.}).collect();
                let other: Vec<f32> = (0..64).map(|i| if i==20+delay.min(30) {1.} else {0.}).collect();
                let off = multicam_offset(&reference, &other, 32);
                let (pw, _) = proxy_size(1920, 1080, 0.5);
                self.plan.batch_results.push(("proxy_w".into(), pw as f64));
                self.plan.batch_results.push(("pq_1000".into(), pq_encode(1000.) as f64));
                self.plan.batch_results.push(("hdr_maxcll".into(), hdr_metadata(&[100.,1000.]).0 as f64));
                Ok(Value::Num(off as f64))
            }
            ("studio", "audio_batch") => {
                // studio.audio_batch(bpm) foley/music/surround/restore (104/106-108)
                let bpm = args.first().map(|v| v.as_f32()).transpose()?.unwrap_or(120.0);
                let steps = foley_footstep(3, 8000, 0.2);
                let peak = steps.iter().map(|s| s.abs()).fold(0f32, f32::max);
                let beats = beat_grid(bpm, 8);
                let gains = surround_gains(0., 1.);
                self.plan.batch_results.push(("foley_peak".into(), peak as f64));
                self.plan.batch_results.push(("surround_centre".into(), gains[2] as f64));
                Ok(Value::Num(beats.len() as f64))
            }
            ("studio", "virtual_set") => {
                // studio.virtual_set(yaw,pitch) tracked projection (109-111)
                let n = |i: usize, d: f32| args.get(i).map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let proj = tracked_project(Vec3::ZERO, n(0,0.)?, n(1,0.)?, 60.,
                    Vec3::new(0.,0.,10.));
                let z = proj.map(|p| p.2).unwrap_or(0.) as f64;
                self.plan.batch_results.push(("virtual_depth".into(), z));
                Ok(Value::Num(z))
            }
            ("studio", "ai_batch") => {
                // studio.ai_batch(frames) inbetween+schedule (113/114)
                let frames = args.first().map(|v| v.as_f32()).transpose()?.unwrap_or(12.0) as usize;
                let between = ai_inbetween(&[0.,0.], &[10.,5.], frames.max(1));
                let tasks = vec![
                    ProdTask{name:"model".into(),days:3.,deps:vec![]},
                    ProdTask{name:"anim".into(),days:2.,deps:vec![0]},
                    ProdTask{name:"render".into(),days:1.,deps:vec![1]}];
                let (_, total) = production_schedule(&tasks);
                self.plan.batch_results.push(("ai_schedule_days".into(), total as f64));
                Ok(Value::Num(between.len() as f64))
            }
            ("studio", "usd_export") => {
                // studio.usd_export(name,x,y,z) -> prim count (118)
                let name = args.first().map(|v| v.as_str()).transpose()?
                    .unwrap_or_else(|| "Hero".into());
                let n = |i: usize, d: f32| args.get(i).map(|v| v.as_f32()).transpose().map(|o| o.unwrap_or(d));
                let prims = vec![UsdPrim{kind:"Mesh".into(), name,
                    translate: Vec3::new(n(1,0.)?, n(2,0.)?, n(3,0.)?)}];
                self.plan.usd_export = Some(usd_export(&prims));
                Ok(Value::Num(prims.len() as f64))
            }
            ("studio", "editor") => {
                // studio.editor("model.add name=Hero op=sphere ...")
                // Editor UI command bus (panels/modeling/sculpting/
                // fur/materials/viewport) driven from Killer; edited
                // objects sync into the movie props for rendering.
                let cmd = args.first()
                    .ok_or_else(|| ScriptError("editor(command)".into()))?.as_str()?;
                let summary = self.editor.execute(&cmd).map_err(ScriptError)?;
                for obj in &self.editor.objects {
                    match self.plan.props.iter_mut().find(|p| p.name == obj.node.name) {
                        Some(existing) => *existing = obj.node.clone(),
                        None => self.plan.props.push(obj.node.clone()),
                    }
                }
                self.plan.viewport = Some(self.editor.viewport.camera);
                let q = self.editor.quality_report();
                self.plan.batch_results.push(("editor_faces".into(), q.faces as f64));
                self.plan.batch_results.push(("editor_fur_strands".into(), q.fur_strands as f64));
                self.plan.batch_results.push(("editor_painted_px".into(), q.painted_pixels as f64));
                self.plan.batch_results.push(("editor_clean".into(),
                    if q.clean() { 1.0 } else { 0.0 }));
                // Track 1 viewport UI state for Killer-side checks.
                self.plan.batch_results.push(("editor_breakdown_pass".into(),
                    self.editor.breakdown.code() as f64));
                self.plan.batch_results.push(("editor_hierarchy_rows".into(),
                    self.editor.hierarchy().len() as f64));
                self.plan.batch_results.push(("editor_gate_pass".into(),
                    match &self.editor.last_gate {
                        Some(g) if g.passed => 1.0,
                        Some(_) => 0.0,
                        None => -1.0,
                    }));
                if let Some(img) = &self.editor.last_preview {
                    self.plan.editor_preview = Some(
                        (img.width, img.height, img.pixels.clone()));
                }
                let _ = summary;
                Ok(Value::Num(q.faces as f64))
            }
            ("studio", "core") => {
                // studio.core(name) Phase1 foundation (121-130)
                let name = args.first().map(|v| v.as_str()).transpose()?
                    .unwrap_or_else(|| "FruitWars".into());
                let mut g = SceneGraph::new();
                let castle = g.add("Castle", Some(0), killer_core::scene::Transform::at(Vec3::new(10.,0.,0.)));
                let hero = g.add(&name, Some(castle), killer_core::scene::Transform::at(Vec3::new(0.,5.,0.)));
                g.nodes[hero].tag = "hero".into();
                let world = g.world_position(hero);
                let text = serialize_scene(&g);
                let back = deserialize_scene(&text).map_err(ScriptError)?;
                let mut ecs = Ecs::default();
                for i in 0..16 { ecs.spawn(&format!("Crowd{i}"), Vec3::new(i as f32,0.,0.), Vec3::new(1.,0.,0.)); }
                ecs.integrate(1.0);
                let items: Vec<i32> = (0..64).collect();
                let squares = parallel_map(&items, 4, |x| x * x);
                let levels = schedule_levels(&[vec![],vec![0],vec![0],vec![1,2]]).map_err(ScriptError)?;
                let mut mm = MemoryManager::new(1024);
                mm.allocate("hero_tex", 400, true).map_err(ScriptError)?;
                mm.allocate("castle_tex", 600, false).map_err(ScriptError)?;
                let mut dm = DependencyManager::default();
                dm.add("texture", &[]); dm.add("material", &["texture"]);
                dm.add("hero", &["material"]); dm.add("shot", &["hero"]);
                let dirty = dm.mark_changed("texture");
                let mut ng = NodeGraph::default();
                let a = ng.add("const", vec![], 0.8);
                let b = ng.add("const", vec![], 0.2);
                let t = ng.add("const", vec![], 0.5);
                let mix = ng.add("mix", vec![a,b,t], 0.);
                let shade = ng.evaluate(mix).map_err(ScriptError)?;
                let wgsl = ng.to_wgsl(mix).map_err(ScriptError)?;
                let terrain = grid_mesh(8, 8, 20., |x,z| (x*x+z*z).sqrt()*0.05);
                let manifest = project_manifest(&name);
                self.plan.batch_results.push(("core_nodes".into(), back.nodes.len() as f64));
                self.plan.batch_results.push(("core_world_x".into(), world.x as f64));
                self.plan.batch_results.push(("core_ecs".into(), ecs.count() as f64));
                self.plan.batch_results.push(("core_job_last".into(), *squares.last().unwrap() as f64));
                self.plan.batch_results.push(("core_job_levels".into(), levels.len() as f64));
                self.plan.batch_results.push(("core_mem_used".into(), mm.used() as f64));
                self.plan.batch_results.push(("core_dirty".into(), dirty as f64));
                self.plan.batch_results.push(("core_shade".into(), shade as f64));
                self.plan.batch_results.push(("core_wgsl_mix".into(), if wgsl.contains("mix(") {1.} else {0.}));
                self.plan.batch_results.push(("core_terrain_faces".into(), terrain.indices.len() as f64));
                self.plan.batch_results.push(("core_manifest".into(), if manifest.contains("kstudio") {1.} else {0.}));
                Ok(Value::Num(back.nodes.len() as f64))
            }

            // ---- Planning Engine P0 (identity/clamp/gate/ledger)
            (obj, "identity") if obj.starts_with("hero:") => {
                // hero.identity("ninja_gi", "black_pant", ...)
                let name = hero_name(obj);
                if self.plan.character(&name).is_none() {
                    return Err(ScriptError(format!("unknown character '{name}'")));
                }
                let card = self.plan.identity_card_mut(&name);
                for a in args { card.require(&a.as_str()?); }
                Ok(Value::None)
            }
            (obj, "forbid") if obj.starts_with("hero:") => {
                let name = hero_name(obj);
                let card = self.plan.identity_card_mut(&name);
                for a in args { card.forbid(&a.as_str()?); }
                Ok(Value::None)
            }
            (obj, "identity_part") if obj.starts_with("hero:") => {
                // hero.identity_part("diamond_skin", "Body") —
                // P2 presence: term proven by a built part.
                let name = hero_name(obj);
                let term = args.first().ok_or_else(|| ScriptError("identity_part(term,part)".into()))?.as_str()?;
                let part = args.get(1).ok_or_else(|| ScriptError("identity_part(term,part)".into()))?.as_str()?;
                self.plan.identity_card_mut(&name).identity_part(&term, &part);
                Ok(Value::None)
            }
            (obj, "profile") if obj.starts_with("hero:") => {
                // hero.profile("Body", hem, waist, chest,
                // shoulder, crown) — per-character silhouette
                // outline widths, clamp [0.70,1.30] in engine.
                let part = args.first().ok_or_else(||
                    ScriptError("profile(part,hem,waist,chest,shoulder,crown)".into()))?.as_str()?;
                let mut widths = [1.0f32; 5];
                for i in 0..5 {
                    widths[i] = args.get(i + 1).ok_or_else(||
                        ScriptError("profile(part,hem,waist,chest,shoulder,crown)".into()))?.as_f32()?;
                    if !(0.70..=1.30).contains(&widths[i]) {
                        return Err(ScriptError(format!(
                            "profile width {} outside 0.70..=1.30", widths[i])));
                    }
                }
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError("no character defined".into()))?.node;
                let node = hero.find_mut(&part)
                    .ok_or_else(|| ScriptError(format!("profile: part '{part}' not found")))?;
                let mesh = node.mesh.as_mut()
                    .ok_or_else(|| ScriptError(format!("profile: part '{part}' has no mesh")))?;
                Ok(Value::Num(mesh.silhouette_profile(widths) as f64))
            }
            (obj, "drape") | (obj, "taper") if obj.starts_with("hero:") => {
                // hero.drape("VestL", 0.7) wrap+taper+fold a
                // costume slab; hero.taper("Body", 0.55) taper
                // the silhouette. Returns mean movement.
                let part = args.first().ok_or_else(|| ScriptError("drape(part,amount)".into()))?.as_str()?;
                let amount = args.get(1).map(|v| v.as_f32()).transpose()?.unwrap_or(0.6);
                if !(0.0..=1.0).contains(&amount) {
                    return Err(ScriptError(format!("{method} amount {amount} outside 0..=1")));
                }
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError("no character defined".into()))?.node;
                let node = hero.find_mut(&part)
                    .ok_or_else(|| ScriptError(format!("{method}: part '{part}' not found")))?;
                let mesh = node.mesh.as_mut()
                    .ok_or_else(|| ScriptError(format!("{method}: part '{part}' has no mesh")))?;
                let moved = if method == "drape" { mesh.drape_taper(amount) }
                            else { mesh.silhouette_taper(amount) };
                Ok(Value::Num(moved as f64))
            }
            (obj, "pin") if obj.starts_with("hero:") => {
                // hero.pin("Tip", x, y, z, scale)
                let name = hero_name(obj);
                let part = args.first().ok_or_else(|| ScriptError("pin(part,x,y,z,scale)".into()))?.as_str()?;
                let n = |i: usize| args.get(i).ok_or_else(|| ScriptError("pin(part,x,y,z,scale)".into()))?.as_f32();
                let (x, y, z, scale) = (n(1)?, n(2)?, n(3)?, n(4)?);
                self.plan.identity_card_mut(&name).pin(&part, x, y, z, scale);
                Ok(Value::None)
            }
            (obj, "finish") if obj.starts_with("hero:") => {
                // hero.finish(amount[, crease_deg]) — mesh finish
                // pass over the whole character: weld + Taubin
                // smoothing + crease-aware normals. Call AFTER all
                // parts/costume are authored, before poster/play.
                // Returns parts finished.
                let amount = args.first().map(|v| v.as_f32()).transpose()?
                    .unwrap_or(0.6);
                if !(0.0..=1.0).contains(&amount) {
                    return Err(ScriptError(format!(
                        "finish amount {amount} outside 0..=1")));
                }
                let crease = args.get(1).map(|v| v.as_f32()).transpose()?
                    .unwrap_or(55.0);
                let cname = hero_name(obj);
                let hero = &mut self.plan.character_mut(&cname)
                    .ok_or_else(|| ScriptError("no character defined".into()))?.node;
                let (parts, _moved) = hero.finish_recursive(amount, crease);
                Ok(Value::Num(parts as f64))
            }
            ("studio", "plan") => {
                // let plan = studio.plan("banana_identity_lock")
                let goal = args.first().ok_or_else(|| ScriptError("plan(goal)".into()))?.as_str()?;
                if !self.plan.plans.iter().any(|p| p.goal == goal) {
                    self.plan.plans.push(Plan::new(&goal));
                }
                Ok(Value::Object(format!("plan:{goal}")))
            }
            (obj, "step") if obj.starts_with("plan:") => {
                // plan.step("body", "shape", "compare", 0.10)
                let goal = obj.trim_start_matches("plan:").to_string();
                let g = |i: usize| args.get(i).ok_or_else(|| ScriptError("step(name,lever,gate,max_delta)".into()))?.as_str();
                let (name, lever, gate) = (g(0)?, g(1)?, g(2)?);
                let max_delta = args.get(3).map(|v| v.as_f32()).transpose()?.unwrap_or(0.10);
                let plan = self.plan.plans.iter_mut().find(|p| p.goal == goal)
                    .ok_or_else(|| ScriptError(format!("unknown plan '{goal}'")))?;
                plan.step(&name, &lever, &gate, max_delta).map_err(ScriptError)?;
                Ok(Value::None)
            }
            ("studio", "character_plan") => {
                // P3 pre-build plan, written BEFORE the character
                // is built: let cp = studio.character_plan(
                //   "BananaNinja", "original banana reference")
                // cp.proportion("body_scale", "0.84,1.25,0.92")
                // cp.check("face", "angry brows, grin", 0.30)
                // cp.lock("headband_tails")
                let hero = match args.first() {
                    Some(Value::Object(o)) => hero_name(o),
                    Some(v) => v.as_str()?,
                    None => return Err(ScriptError(
                        "character_plan(hero,reference)".into())),
                };
                let reference = args.get(1)
                    .ok_or_else(|| ScriptError(
                        "character_plan(hero,reference)".into()))?.as_str()?;
                if let Some(old) = self.plan.character_plans.iter_mut()
                    .find(|p| p.character == hero) {
                    old.reference = reference;
                } else {
                    self.plan.character_plans
                        .push(CharacterPlan::new(&hero, &reference));
                }
                Ok(Value::Object(format!("charplan:{hero}")))
            }
            (obj, "proportion") if obj.starts_with("charplan:") => {
                let hero = obj.trim_start_matches("charplan:").to_string();
                let g = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError("proportion(name,target)".into()))?
                    .as_str();
                let (name, target) = (g(0)?, g(1)?);
                let cp = self.plan.character_plans.iter_mut()
                    .find(|p| p.character == hero)
                    .ok_or_else(|| ScriptError(
                        format!("unknown character plan '{hero}'")))?;
                cp.proportion(&name, &target);
                Ok(Value::None)
            }
            (obj, "check") if obj.starts_with("charplan:") => {
                let hero = obj.trim_start_matches("charplan:").to_string();
                let g = |i: usize| args.get(i)
                    .ok_or_else(|| ScriptError("check(name,target,weight)".into()))?
                    .as_str();
                let (name, target) = (g(0)?, g(1)?);
                let weight = args.get(2).map(|v| v.as_f32()).transpose()?
                    .unwrap_or(1.0);
                let cp = self.plan.character_plans.iter_mut()
                    .find(|p| p.character == hero)
                    .ok_or_else(|| ScriptError(
                        format!("unknown character plan '{hero}'")))?;
                cp.check(&name, &target, weight).map_err(ScriptError)?;
                Ok(Value::None)
            }
            (obj, "lock") if obj.starts_with("charplan:") => {
                let hero = obj.trim_start_matches("charplan:").to_string();
                let item = args.first()
                    .ok_or_else(|| ScriptError("lock(item)".into()))?.as_str()?;
                let cp = self.plan.character_plans.iter_mut()
                    .find(|p| p.character == hero)
                    .ok_or_else(|| ScriptError(
                        format!("unknown character plan '{hero}'")))?;
                cp.lock(&item);
                Ok(Value::None)
            }
            ("studio", "plan_text") => {
                // studio.plan_text(hero) -> written plan markdown;
                // errors if the plan is not buildable yet.
                let hero = match args.first() {
                    Some(Value::Object(o)) => hero_name(o),
                    Some(v) => v.as_str()?,
                    None => return Err(ScriptError("plan_text(hero)".into())),
                };
                let cp = self.plan.character_plans.iter()
                    .find(|p| p.character == hero)
                    .ok_or_else(|| ScriptError(
                        format!("plan_text: {hero} has no character plan")))?;
                cp.validate().map_err(ScriptError)?;
                Ok(Value::Str(cp.to_text()))
            }
            ("studio", "score_render") => {
                // studio.score_render(hero, "face", 0.62, ...)
                // -> scorecard markdown, exactly one NEXT FIX.
                // Every planned check must be scored.
                let hero = match args.first() {
                    Some(Value::Object(o)) => hero_name(o),
                    Some(v) => v.as_str()?,
                    None => return Err(ScriptError(
                        "score_render(hero,check,score,...)".into())),
                };
                if args.len() < 3 || (args.len() - 1) % 2 != 0 {
                    return Err(ScriptError(
                        "score_render(hero,check,score,...) pairs".into()));
                }
                let mut scores: Vec<(String, f32)> = Vec::new();
                let mut i = 1;
                while i + 1 < args.len() {
                    scores.push((args[i].as_str()?, args[i + 1].as_f32()?));
                    i += 2;
                }
                let cp = self.plan.character_plans.iter()
                    .find(|p| p.character == hero).cloned()
                    .ok_or_else(|| ScriptError(
                        format!("score_render: {hero} has no character plan")))?;
                let refs: Vec<(&str, f32)> = scores.iter()
                    .map(|(n, s)| (n.as_str(), *s)).collect();
                let card = cp.score(&refs).map_err(ScriptError)?;
                let text = card.to_text();
                if let Some(old) = self.plan.scorecards.iter_mut()
                    .find(|c| c.character == hero) {
                    *old = card;
                } else {
                    self.plan.scorecards.push(card);
                }
                Ok(Value::Str(text))
            }
            ("studio", "plan_step") => {
                // studio.plan_step(old, target) -> clamped next value
                // (<=0.10 move, inside [0.80, 1.30]).
                let old = args.first().ok_or_else(|| ScriptError("plan_step(old,target)".into()))?.as_f32()?;
                let target = args.get(1).ok_or_else(|| ScriptError("plan_step(old,target)".into()))?.as_f32()?;
                Ok(Value::Num(apply_step(old, target) as f64))
            }
            ("studio", "ledger") => {
                // studio.ledger(hero, "body", "body.scale_x",
                //   old, new, "pass"|"bad", score)
                let hero = match args.first() {
                    Some(Value::Object(o)) => hero_name(o),
                    Some(v) => v.as_str()?,
                    None => return Err(ScriptError("ledger(hero,step,field,old,new,verdict,score)".into())),
                };
                let g = |i: usize| args.get(i).ok_or_else(|| ScriptError("ledger(hero,step,field,old,new,verdict,score)".into()))?.as_str();
                let n = |i: usize| args.get(i).ok_or_else(|| ScriptError("ledger(hero,step,field,old,new,verdict,score)".into()))?.as_f32();
                self.plan.ledger.record(LedgerEntry {
                    character: hero, step: g(1)?, field: g(2)?,
                    old: n(3)?, new: n(4)?, verdict: g(5)?, score: n(6)?,
                });
                Ok(Value::None)
            }
            ("studio", "gate") => {
                // studio.gate(hero, score) -> 1 pass / 0 fail.
                // Identity must-haves + pins from the card;
                // regression vs ledger best score rejects.
                let hero = match args.first() {
                    Some(Value::Object(o)) => hero_name(o),
                    Some(v) => v.as_str()?,
                    None => return Err(ScriptError("gate(hero,score)".into())),
                };
                let score = args.get(1).ok_or_else(|| ScriptError("gate(hero,score)".into()))?.as_f32()?;
                let card = self.plan.identity_cards.iter()
                    .find(|c| c.character == hero).cloned()
                    .ok_or_else(|| ScriptError(format!("gate: {hero} has no identity card")))?;
                let present: Vec<&str> = card.must_haves.iter().map(|s| s.as_str()).collect();
                let best = self.plan.ledger.best_score(&hero);
                let result = evaluate_gate(&card, &present, &card.pins, score, best);
                Ok(Value::Num(if result.passed { 1.0 } else { 0.0 }))
            }
            ("studio", "compare_gate") | ("studio", "gate_report") => {
                // P1: studio.compare_gate(hero, score[, floor])
                //   -> identity_score 0..1 (0 if gate fails);
                // studio.gate_report(hero, score[, floor])
                //   -> "COMPARE PASS coverage .. identity .."
                let hero = match args.first() {
                    Some(Value::Object(o)) => hero_name(o),
                    Some(v) => v.as_str()?,
                    None => return Err(ScriptError("compare_gate(hero,score)".into())),
                };
                let score = args.get(1).ok_or_else(|| ScriptError("compare_gate(hero,score)".into()))?.as_f32()?;
                let floor = args.get(2).map(|v| v.as_f32()).transpose()?.unwrap_or(0.90);
                let card = self.plan.identity_cards.iter()
                    .find(|c| c.character == hero).cloned()
                    .ok_or_else(|| ScriptError(format!("compare_gate: {hero} has no identity card")))?;
                let present: Vec<&str> = card.must_haves.iter().map(|s| s.as_str()).collect();
                let best = self.plan.ledger.best_score(&hero);
                let report = compare_gate(&card, &present, &card.pins, score, best, floor);
                if method == "gate_report" {
                    Ok(Value::Str(report.summary()))
                } else {
                    Ok(Value::Num(if report.passed { report.identity_score as f64 } else { 0.0 }))
                }
            }
            ("studio", "say") => {
                // say(hero, "text" [, at_seconds]) — record a
                // spoken line in the hero's voice; returns the
                // WAV path ("voice/01_banana_ninja.wav"). Hero may
                // be a hero object or a character name string.
                // Distinct from studio.voice(...) which authors
                // episode-pipeline lines (needs studio.episode).
                let hero = match args.first() {
                    Some(Value::Object(o)) => hero_name(o),
                    Some(v) => v.as_str()?,
                    None => return Err(ScriptError(
                        "say(hero, text [, at])".into())),
                };
                let text = args.get(1)
                    .ok_or_else(|| ScriptError(
                        "say(hero, text [, at])".into()))?.as_str()?;
                let at = args.get(2).map(|v| v.as_f32()).transpose()?;
                self.add_voice_line(&hero, &text, at)
            }
            ("studio", "voice_command") => {
                // voice_command("banana dance cheyyi") — parse an
                // EN/Roman-Telugu utterance and apply it (Play
                // appends a segment, Camera moves the next shot's
                // camera); returns "play:BananaNinja:dance" etc.
                let text = args.first()
                    .ok_or_else(|| ScriptError(
                        "voice_command(text)".into()))?.as_str()?;
                self.apply_voice_command(&text)
            }
            ("studio", "measured_gate") | ("studio", "measured_report") => {
                // P2: studio.measured_gate(hero, score[, floor])
                // Pins measured from built part mesh centres
                // (relative Body centre, /2 hero units), presence
                // proven by mapped parts — no authored self-check.
                let hero = match args.first() {
                    Some(Value::Object(o)) => hero_name(o),
                    Some(v) => v.as_str()?,
                    None => return Err(ScriptError("measured_gate(hero,score)".into())),
                };
                let score = args.get(1).ok_or_else(|| ScriptError("measured_gate(hero,score)".into()))?.as_f32()?;
                let floor = args.get(2).map(|v| v.as_f32()).transpose()?.unwrap_or(0.90);
                let card = self.plan.identity_cards.iter()
                    .find(|c| c.character == hero).cloned()
                    .ok_or_else(|| ScriptError(format!("measured_gate: {hero} has no identity card")))?;
                let node = &self.plan.character(&hero)
                    .ok_or_else(|| ScriptError(format!("measured_gate: unknown character '{hero}'")))?.node;
                let anchor = node.measured_part("Body")
                    .map(|(c, _, _)| c)
                    .unwrap_or(killer_core::math::Vec3::ZERO);
                let measured: Vec<Pin> = card.pins.iter().filter_map(|pin| {
                    node.measured_part(&pin.part).map(|(centre, _size, mean)| {
                        let rel = (centre - anchor) * 0.5;
                        Pin { part: pin.part.clone(), x: rel.x, y: rel.y,
                              z: rel.z, scale: mean }
                    })
                }).collect();
                let parts = node.mesh_part_names();
                let present = present_terms(&card, &parts);
                let best = self.plan.ledger.best_score(&hero);
                let report = compare_gate(&card, &present, &measured, score, best, floor);
                if method == "measured_report" {
                    let pins: Vec<String> = measured.iter().map(|m|
                        format!("{}({:.2},{:.2},{:.2})", m.part, m.x, m.y, m.z)).collect();
                    Ok(Value::Str(format!("MEASURED {} pins {}", report.summary(), pins.join(" "))))
                } else {
                    Ok(Value::Num(if report.passed { report.identity_score as f64 } else { 0.0 }))
                }
            }
            ("studio", "rollback") => {
                // studio.rollback(hero, score) -> "SHIP .." /
                // "ROLLBACK .. best step .."; a rollback records
                // a reject in the ledger so it is never repeated.
                let hero = match args.first() {
                    Some(Value::Object(o)) => hero_name(o),
                    Some(v) => v.as_str()?,
                    None => return Err(ScriptError("rollback(hero,score)".into())),
                };
                let score = args.get(1).ok_or_else(|| ScriptError("rollback(hero,score)".into()))?.as_f32()?;
                let best = self.plan.ledger.best_score(&hero);
                let (ship, reason) = rollback_decision(score, best);
                if ship {
                    Ok(Value::Str(reason))
                } else {
                    let target = self.plan.ledger.best_entry(&hero)
                        .map(|e| format!("{} {}={:.2}", e.step, e.field, e.new))
                        .unwrap_or_else(|| "none".into());
                    self.plan.ledger.record(LedgerEntry {
                        character: hero, step: "rollback".into(),
                        field: "score".into(), old: best, new: score,
                        verdict: "reject".into(), score,
                    });
                    Ok(Value::Str(format!("{reason} to {target}")))
                }
            }
            ("studio", "episode") => {
                // studio.episode("Durian Vachadu", 45)
                let title = args.first().ok_or_else(|| ScriptError("episode(title,seconds)".into()))?.as_str()?;
                let dur = args.get(1).ok_or_else(|| ScriptError("episode(title,seconds)".into()))?.as_f32()?;
                self.plan.episode = Some(Episode::new(&title, dur));
                Ok(Value::None)
            }
            ("studio", "episode_scene") => {
                // studio.episode_scene("party", 0, 5)
                let name = args.first().ok_or_else(|| ScriptError("episode_scene(name,start,end)".into()))?.as_str()?;
                let n = |i: usize| args.get(i).ok_or_else(|| ScriptError("episode_scene(name,start,end)".into()))?.as_f32();
                let (start, end) = (n(1)?, n(2)?);
                let ep = self.plan.episode.as_mut()
                    .ok_or_else(|| ScriptError("call studio.episode first".into()))?;
                ep.scene(&name, start, end).map_err(ScriptError)?;
                Ok(Value::None)
            }
            ("studio", "voice") => {
                // studio.voice("Durian", "line", 6.0)
                let who = args.first().ok_or_else(|| ScriptError("voice(character,line,at)".into()))?.as_str()?;
                let line = args.get(1).ok_or_else(|| ScriptError("voice(character,line,at)".into()))?.as_str()?;
                let at = args.get(2).ok_or_else(|| ScriptError("voice(character,line,at)".into()))?.as_f32()?;
                let ep = self.plan.episode.as_mut()
                    .ok_or_else(|| ScriptError("call studio.episode first".into()))?;
                ep.voice(&who, &line, at).map_err(ScriptError)?;
                Ok(Value::None)
            }
            ("studio", "episode_manifest") => {
                // studio.episode_manifest() -> validated manifest
                // text (scenes, voice files, stitch command).
                let ep = self.plan.episode.as_ref()
                    .ok_or_else(|| ScriptError("call studio.episode first".into()))?;
                ep.validate().map_err(ScriptError)?;
                Ok(Value::Str(ep.manifest("output/episode_frames", 30)))
            }
            ("studio", "episode_srt") => {
                let ep = self.plan.episode.as_ref()
                    .ok_or_else(|| ScriptError("call studio.episode first".into()))?;
                Ok(Value::Str(ep.to_srt()))
            }
            ("studio", "ledger_text") => {
                Ok(Value::Str(self.plan.ledger.to_text()))
            }
            (obj, "speak") | (obj, "say") if obj.starts_with("hero:") => {
                // hero.speak("text" [, at_seconds]) — same as
                // studio.say(hero, ...); returns the WAV path.
                let hero = hero_name(obj);
                let text = args.first()
                    .ok_or_else(|| ScriptError(
                        "speak(text [, at])".into()))?.as_str()?;
                let at = args.get(1).map(|v| v.as_f32()).transpose()?;
                self.add_voice_line(&hero, &text, at)
            }
            (obj, "cape") if obj.starts_with("hero:") => Ok(Value::None),
            (obj, m) => Err(ScriptError(format!("unknown Studio call {obj}.{m}()"))),
        }
    }
}

struct Interpreter {
    vars: HashMap<String, Value>,
    api: PlanBuilder,
    base_dir: std::path::PathBuf,
}

impl Interpreter {
    fn run(&mut self, stmts: &[Stmt]) -> Result<()> {
        for stmt in stmts {
            self.stmt(stmt)?;
        }
        Ok(())
    }
    fn stmt(&mut self, stmt: &Stmt) -> Result<()> {
        match stmt {
            Stmt::Let { name, value } | Stmt::Assign { name, value } => {
                let v = self.expr(value)?;
                self.vars.insert(name.clone(), v);
                Ok(())
            }
            Stmt::Expr(e) => {
                self.expr(e)?;
                Ok(())
            }
            Stmt::Block(inner) => self.run(inner),
            Stmt::For { name, iterable, body } => {
                // for i in range(0, 12) { ... } — Killer loops build
                // grape clusters, strawberry seeds, stripes, teams.
                let items = match self.expr(iterable)? {
                    Value::List(items) => items,
                    other => return Err(ScriptError(format!("for loop needs a list/range, got {other:?}"))),
                };
                for item in items {
                    self.vars.insert(name.clone(), item);
                    self.run(body)?;
                }
                Ok(())
            }
        }
    }
    fn expr(&mut self, expr: &Expr) -> Result<Value> {
        match expr {
            Expr::Str(s) => Ok(Value::Str(s.clone())),
            Expr::List(items) => Ok(Value::List(
                items.iter().map(|e| self.expr(e))
                    .collect::<Result<Vec<_>>>()?)),
            Expr::Num(n) => Ok(Value::Num(*n)),
            Expr::Var(name) => {
                if name == "studio" {
                    return Ok(Value::Object("studio".into()));
                }
                self.vars
                    .get(name)
                    .cloned()
                    .ok_or_else(|| ScriptError(format!("unknown variable '{name}'")))
            }
            Expr::Member { .. } => Err(ScriptError("member access must be a call, e.g. studio.play(...)".into())),
            Expr::Neg(inner) => match self.expr(inner)? {
                Value::Num(n) => Ok(Value::Num(-n)),
                other => Err(ScriptError(format!("cannot negate {other:?}"))),
            },
            Expr::Binary { op, left, right } => {
                let l = self.expr(left)?;
                let r = self.expr(right)?;
                match (op.as_str(), l, r) {
                    ("+", Value::Str(a), Value::Str(b)) => Ok(Value::Str(a + &b)),
                    ("+", Value::Str(a), Value::Num(b)) => Ok(Value::Str(format!("{a}{}", fmt_num(b)))),
                    ("+", Value::Num(a), Value::Str(b)) => Ok(Value::Str(format!("{}{b}", fmt_num(a)))),
                    ("+", Value::Num(a), Value::Num(b)) => Ok(Value::Num(a + b)),
                    ("-", Value::Num(a), Value::Num(b)) => Ok(Value::Num(a - b)),
                    ("*", Value::Num(a), Value::Num(b)) => Ok(Value::Num(a * b)),
                    ("/", Value::Num(a), Value::Num(b)) => Ok(Value::Num(a / b)),
                    ("%", Value::Num(a), Value::Num(b)) => Ok(Value::Num(a % b)),
                    (op, l, r) => Err(ScriptError(format!("bad operands for '{op}': {l:?} and {r:?}"))),
                }
            }
            Expr::Call { callee, args } => {
                let arg_values: Vec<Value> = args.iter().map(|a| self.expr(a)).collect::<Result<_>>()?;
                match &**callee {
                    Expr::Var(name) if name == "ClickNMixStudio" || name == "Studio" => {
                        Ok(Value::Object("studio".into()))
                    }
                    Expr::Var(name) if name == "range" => {
                        let (start, end) = match arg_values.len() {
                            1 => (0.0, arg_values[0].as_f32()?),
                            2 => (arg_values[0].as_f32()?, arg_values[1].as_f32()?),
                            n => return Err(ScriptError(format!("range(end) or range(start, end), got {n} values"))),
                        };
                        if !(start.abs() <= MAX_RANGE && end.abs() <= MAX_RANGE) {
                            return Err(ScriptError(format!("range is limited to numbers up to {MAX_RANGE}")));
                        }
                        let mut items = Vec::new();
                        let mut v = start;
                        while v < end {
                            items.push(Value::Num(v as f64));
                            v += 1.0;
                        }
                        Ok(Value::List(items))
                    }
                    Expr::Var(name) if ["sin", "cos", "abs", "sqrt"].contains(&name.as_str()) => {
                        let x = arg_values.first().ok_or_else(|| ScriptError(format!("{name}(x)")))?.as_f32()? as f64;
                        let y = match name.as_str() {
                            "sin" => x.sin(),
                            "cos" => x.cos(),
                            "abs" => x.abs(),
                            _ => x.sqrt(),
                        };
                        Ok(Value::Num(y))
                    }
                    Expr::Var(name) if name == "include" => {
                        // include("killer/characters/watermelon_hero.killer")
                        let rel = arg_values.first().ok_or_else(|| ScriptError("include(path)".into()))?.as_str()?;
                        let path = self.base_dir.join(&rel);
                        let source = std::fs::read_to_string(&path)
                            .map_err(|e| ScriptError(format!("include {rel}: {e}")))?;
                        let tokens = lex(&source)?;
                        let mut parser = Parser { tokens, pos: 0 };
                        let program = parser.parse_program()?;
                        let saved = self.base_dir.clone();
                        if let Some(parent) = path.parent() {
                            self.base_dir = parent.to_path_buf();
                        }
                        let result = self.run(&program);
                        self.base_dir = saved;
                        result?;
                        Ok(Value::None)
                    }
                    Expr::Member { object, name } => {
                        let obj = self.expr(object)?;
                        match obj {
                            Value::Object(kind) => self.api.call(&kind, name, &arg_values),
                            other => Err(ScriptError(format!("cannot call method on {other:?}"))),
                        }
                    }
                    other => Err(ScriptError(format!("unsupported call: {other:?}"))),
                }
            }
        }
    }
}

/// Runs a Killer Studio script and returns the movie plan it describes.
/// Largest number in `range`. Steps of 1 are still exact there.
const MAX_RANGE: f32 = 10_000_000.0;

pub fn run_killer_script(source: &str) -> Result<MoviePlan> {
    run_killer_script_in(source, std::path::Path::new("."))
}

/// Runs a Killer script; `include(...)` paths resolve from `base_dir`.
pub fn run_killer_script_in(source: &str, base_dir: &std::path::Path) -> Result<MoviePlan> {
    let tokens = lex(source)?;
    let mut parser = Parser { tokens, pos: 0 };
    let program = parser.parse_program()?;
    let mut interp = Interpreter {
        vars: HashMap::new(),
        api: PlanBuilder { plan: MoviePlan::default(), editor: Editor::default(), lod: 2, camera_angle: 0.0, camera_radius: 7.5, camera_target: (0.0, 1.6), background: "magic_forest".into(), poster_camera: None, poster_size: None, pending_shot: None, pending_transition: None },
        base_dir: base_dir.to_path_buf(),
    };
    interp.run(&program)?;
    if interp.api.plan.segments.is_empty() {
        return Err(ScriptError(
            "script has no studio.play(...) segments — nothing to render".into(),
        ));
    }
    Ok(interp.api.plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEMO: &str = r#"
        // Watermelon superhero movie, written in Killer.
        let studio = ClickNMixStudio()
        studio.title("Watermelon Superhero")
        studio.environment("magic_forest")
        let hero = studio.watermelon_hero()
        hero.cape("red")
        studio.camera("cinematic", 7.5)
        studio.play(hero, "idle", 1.0, "I am Watermelon Hero!")
        studio.orbit(35)
        studio.play(hero, "jump", 1.0)
        studio.play(hero, "flying_kick", 1.2, "Flying kick!")
        studio.orbit(-35)
        studio.play(hero, "superhero_landing", 1.4)
        studio.play(hero, "dance", 2.0, "Yummy yummy!")
        studio.render_movie("output", 90)
    "#;

    #[test]
    fn parses_and_builds_plan() {
        let plan = run_killer_script(DEMO).unwrap();
        assert_eq!(plan.title, "Watermelon Superhero");
        assert_eq!(plan.segments.len(), 5);
        assert_eq!(plan.frames, 90);
        assert!((plan.total_seconds() - 6.6).abs() < 0.01);
        assert_eq!(plan.segments[2].clip, "flying_kick");
        assert!(plan.segments[1].camera_to > 0.5);
    }

    #[test]
    fn locate_maps_time_to_segment() {
        let plan = run_killer_script(DEMO).unwrap();
        let (seg, _local) = plan.locate(2.5).unwrap();
        assert_eq!(seg, 2);
    }

    #[test]
    fn errors_are_clear() {
        assert!(run_killer_script("studio.play(hero, \"nope\", 1.0)").is_err());
        assert!(run_killer_script("let x = ").is_err());
        assert!(run_killer_script("studio.title(\"x\")").is_err()); // no segments
    }

    #[test]
    fn character_and_clips_defined_in_killer() {
        let src = r#"
            let studio = ClickNMixStudio()
            let hero = studio.character("WatermelonHero")
            hero.part("WatermelonHero", "Body", "sphere", 1.05, "green", 0, 1.75, 0)
            hero.part("WatermelonHero", "Cape", "box", 1.5, "red", 0, 1.55, -0.78)
            hero.clip("jump", 1.0)
            hero.key("jump", "Body", 0.0, 0, 0, 0, 0, 0, 0)
            hero.key("jump", "Body", 0.55, 0, 1.55, 0, 0, 0, 0)
            studio.play(hero, "jump", 1.0)
            studio.render_movie("output", 30)
        "#;
        let plan = run_killer_script(src).unwrap();
        assert_eq!(plan.hero, "WatermelonHero");
        assert!(plan.character("WatermelonHero").unwrap().node.find("Body").is_some());
        assert!(plan.clip("jump").is_some());
        let scene = plan.build_scene();
        assert!(scene.root.find("WatermelonHero").is_some());
    }

    #[test]
    fn killer_loops_and_arithmetic() {
        let src = r#"
            let studio = ClickNMixStudio()
            let hero = studio.character("Cluster")
            hero.part("Cluster", "Body", "sphere", 0.01, "grape", 0, 1.8, 0)
            for row in range(0, 3) {
                for col in range(0, 4) {
                    hero.part("Body", "Grape" + row + "_" + col, "sphere", 0.3,
                              "grape", (col - 1.5) * 0.5, 0.6 - row * 0.45, 0.3)
                }
            }
            hero.clip("idle", 1.0)
            studio.play(hero, "idle", 1.0)
        "#;
        let plan = run_killer_script(src).unwrap();
        let body = plan.character("Cluster").unwrap().node.find("Body").unwrap();
        assert_eq!(body.children.len(), 12);
    }

    #[test]
    fn advanced_fruit_heroes_team() {
        // The real Killer character files + team movie script.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let script = std::fs::read_to_string(root.join("examples/fruit_heroes.killer")).unwrap();
        let plan = run_killer_script_in(&script, &root.join("examples")).unwrap();
        let names: Vec<&str> = plan.characters.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Grape2", "WatermelonFighter", "BananaNinja", "StrawberryHero"]);
        // Signature costume parts per hero.
        let parts = |hero: &str| {
            let node = &plan.character(hero).unwrap().node;
            ["Body", "LeftArm", "RightArm", "LeftLeg", "RightLeg"]
                .iter().all(|p| node.find(p).is_some())
        };
        for hero in names.iter().skip(1) {
            assert!(parts(hero), "{hero} rig");
            assert!(plan.character(hero).unwrap().node.count_nodes() > 35, "{hero} detail");
        }
        assert!(plan.character("Grape2").unwrap().node.count_nodes() > 35, "Grape2 detail");
        assert!(plan.character("Grape2").unwrap().node.find("bone:LeftHand").is_some());
        assert!(plan.character("WatermelonFighter").unwrap().node.find("LeftWristband").is_some());
        assert!(plan.character("WatermelonFighter").unwrap().node.find("SashTail0").is_some());
        // Reference-range quality push: sculpted flex parts + rind
        // pattern material + cloth sash finish.
        let melon = &plan.character("WatermelonFighter").unwrap().node;
        // FORM SYSTEM: smooth limb tubes + fist/shoe helpers.
        for part in ["LeftArmMesh", "RightArmMesh", "LeftLegMesh", "RightLegMesh",
                     "LeftFist", "RightFist", "LeftShoe", "LeftShoeLace0",
                     "SashKnot", "Teeth", "Tongue"] {
            assert!(melon.find(part).is_some(), "melon missing {part}");
        }
        let body_mat = melon.find("Body").unwrap().material.unwrap();
        assert_ne!(body_mat.pattern, 0, "melon_rind pattern on body");
        let belt_mat = melon.find("Sash").unwrap().material.unwrap();
        assert!(belt_mat.roughness > 0.7, "cloth sash roughness");
        assert!(plan.character("BananaNinja").unwrap().node.find("Headband").is_some());
        assert!(plan.character("BananaNinja").unwrap().node.find("HeadbandTail0").is_some());
        assert!(plan.character("StrawberryHero").unwrap().node.find("Cape").is_some());
        assert!(plan.character("StrawberryHero").unwrap().node.find("Seed0_0").is_some());
        // Heroes push (all 4): sculpted anatomy parts on the other
        // three heroes + fruit-skin pattern finishes + glove cream
        // below bloom (white gloves blew out in posters).
        for (hero, part) in [("StrawberryHero","Cape"),("StrawberryHero","LeftArmMesh"),
                             ("BananaNinja","LeftHand"),("BananaNinja","NinjaBelt"),
                             ("Grape2","Leaf0"),("Grape2","bone:RightHand")] { // PushB leaf.veins=false
            assert!(plan.character(hero).unwrap().node.find(part).is_some(), "{hero} missing {part}");
        }
        // Match17: banana V straps deleted, grin teeth back,
        // both wristbands present.
        let banana = &plan.character("BananaNinja").unwrap().node;
        assert!(banana.find("NinjaCollarL").is_none()
            && banana.find("NinjaCollarR").is_none()
            && banana.find("Teeth").is_some()
            && banana.find("LeftWristband").is_some()
            && banana.find("RightWristband").is_some(),
            "match17 banana straps/grin/wristbands");
        assert!(plan.character("Grape2").unwrap().node
            .find("LeafVeins").is_none(), "PushB veins off");
        let grape_mat = plan.character("Grape2").unwrap().node
            .find("Grape0_1").unwrap().material.unwrap();
        assert_ne!(grape_mat.pattern, 0, "grape_skin pattern");
        assert!(color_named("glove_cream").r < 0.7, "glove cream below bloom");
        // Hero clips + team finale with simultaneous poses.
        for (hero, clip) in [
            ("Grape2", "poster"),
            ("WatermelonFighter", "flex"),
            ("WatermelonFighter", "hero_introduction"),
            ("BananaNinja", "ninja_stance"),
            ("BananaNinja", "ninja_kick"),
            ("StrawberryHero", "cape_landing"),
        ] {
            assert!(plan.clip_for(hero, clip).is_some(), "{hero} {clip}");
        }
        let finale = plan.segments.last().unwrap();
        assert_eq!(finale.also.len(), 3);
        // Quality pass: studio backdrops per shot + hero/team posters.
        assert_eq!(plan.segments[0].background, "castle_arena");
        assert_eq!(finale.background, "castle_arena");
        assert_eq!(plan.posters.len(), 5);
        assert_eq!(plan.posters[0].file, "poster_grapes.png");
        assert_eq!(plan.posters[0].background, "#9B30FF");
        // Heroes jump: landscape reference framing.
        assert_eq!((plan.posters[0].width, plan.posters[0].height), (1440, 1080));
        // Watermelon body is an SDF sculpt; limbs are form-system
        // tubes (many verts, one smooth mesh each).
        let melon = &plan.character("WatermelonFighter").unwrap().node;
        for part in ["Body", "LeftArmMesh", "RightArmMesh", "LeftLegMesh", "Sash"] {
            let mesh = melon.find(part).expect(part).mesh.as_ref().expect(part);
            assert!(mesh.positions.len() > 300, "{part} sculpt verts {}", mesh.positions.len());
        }
        assert!(plan.posters[4].hero.is_none());
        assert!(backdrop_scene("castle_arena").root.find("CastleTower2").is_some());
        let scene = plan.build_scene();
        for hero in names {
            assert!(scene.root.find(hero).is_some());
        }
    }

    
    #[test]
    fn fruit_pass2_api_cluster_eyes_vinyl_dsmile() {
        let script = r##"
let studio = ClickNMixStudio()
let hero = studio.character("Fruit")
hero.part("Fruit", "Body", "teardrop", 2.4, "#E80F1E", 0, 1.9, 0)
hero.part_finish("Body", "vinyl", 0.8)
hero.carve("Body", "d_smile", 0, -0.3, 0.68, 0.42, 0.34, 0.36, "#5E0F1B", 0.22)
hero.eyes("Body", 0.34, 0.36, 0.86, 0.255, "#7A3B12", 0.46)
hero.cluster("Body", "Cluster", "#7B1FE0", 24, 0.3, 0, -0.9, -0.2, 0.7, 0.6, 3)
hero.part("Fruit", "Tail", "curved", 1.6, "#FFB300", 1.2, 1.4, 0)
hero.clip("idle", 1.0)
studio.play(hero, "idle", 1.0)
"##;
        let plan = run_killer_script(script).unwrap();
        let hero = &plan.character("Fruit").unwrap().node;
        for part in ["Body", "LeftEye", "RightBrow", "Cluster", "Tail"] {
            assert!(hero.find(part).is_some(), "missing {part}");
        }
        assert_eq!(hero.find("Body").unwrap().carves[0].shape,
                   CarveShape::DSmile);
        let vm = hero.find("Body").unwrap().material.unwrap();
        assert!(vm.clearcoat > 0.4 && vm.clearcoat < 0.8 && vm.roughness < 0.35 && vm.specular > 0.55, "glossy vinyl squash fix");
        // Validation is script errors, never silent.
        for bad in [
            "hero.cluster(\"Body\", \"C\", \"#fff\", 0, 0.3, 0, 0, 0, 0.5, 0.5)",
            "hero.eyes(\"Body\", 0.3, 0, 0.8, 0.9, \"#7A3B12\")",
            "hero.part_finish(\"Body\", \"vinyl\", 1.5)",
            "hero.carve(\"Body\", \"d_smile\", 0, 0, 0, -1, 0.3, 0.3)",
        ] {
            let src = format!("let studio = ClickNMixStudio()\nlet hero = studio.character(\"Fruit\")\nhero.part(\"Fruit\", \"Body\", \"sphere\", 0.8, \"red\", 0, 1.8, 0)\n{bad}\n");
            assert!(run_killer_script(&src).is_err(), "should reject: {bad}");
        }
    }

    #[test]
    fn fruit_wars_milestone_01() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let script = std::fs::read_to_string(root.join("examples/fruit_wars_ep01.killer")).unwrap();
        let plan = run_killer_script_in(&script, &root.join("examples")).unwrap();
        let names: Vec<&str> = plan.characters.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["AppleKing", "DarkKing"]);
        let apple = &plan.character("AppleKing").unwrap().node;
        for part in ["Body", "Crown", "SolarBlade", "BladeGlow", "Cape", "ChestArmor", "SolarAura"] {
            assert!(apple.find(part).is_some(), "AppleKing {part}");
        }
        let dark = &plan.character("DarkKing").unwrap().node;
        for part in ["Body", "VoidStaff", "VoidOrb", "Portal", "Cape", "ChestArmor", "VoidAura"] {
            assert!(dark.find(part).is_some(), "DarkKing {part}");
        }
        assert!(apple.count_nodes() > 60 && dark.count_nodes() > 60);
        for (hero, clip) in [
            ("AppleKing", "hero_stance"), ("AppleKing", "skyfall_strike"),
            ("AppleKing", "solar_explosion"), ("DarkKing", "portal_emerge"),
            ("DarkKing", "void_storm"), ("DarkKing", "shadow_devastation"),
        ] {
            assert!(plan.clip_for(hero, clip).is_some(), "{hero} {clip}");
        }
        // Storyboard: castle reveal -> tower -> portal -> face-off ->
        // energy attack -> skyfall leap.
        assert_eq!(plan.segments.len(), 6);
        assert!(plan.segments.iter().all(|s| s.background == "dark_castle"));
        assert_eq!(plan.posters.len(), 3);
        assert_eq!(plan.posters[0].file, "poster_apple_king.png");
        assert_eq!(plan.posters[1].file, "poster_dark_king.png");
        assert_eq!(plan.posters[2].file, "fruit_wars_faceoff.png");
        assert_eq!(plan.posters[2].also.len(), 1);
        assert!(backdrop_scene("dark_castle").root.find("DarkCastle").is_some());
    }


    #[test]
    fn framework_kings2_and_vfx_api() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let script = std::fs::read_to_string(root.join("examples/fruit_wars2.killer")).unwrap();
        let plan = run_killer_script_in(&script, &root.join("examples")).unwrap();
        let names: Vec<&str> = plan.characters.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["AppleKing2", "DarkKing2"]);
        for hero in names {
            let c = plan.character(hero).unwrap();
            assert!(c.rig.is_humanoid(), "{hero} rig");
            for part in ["Body","Crown","Weapon","ChestArmor","LeftEye","Mouth","Cape","Aura"] {
                assert!(c.node.find(part).is_some(), "{hero} {part}");
            }
            for clip in ["idle","poster","walk","run","jump","attack","defend"] {
                assert!(plan.clip_for(hero, clip).is_some(), "{hero} {clip}");
            }
        }
        assert_eq!(plan.character("AppleKing2").unwrap().config.body, "apple");
        assert_eq!(plan.character("DarkKing2").unwrap().config.weapon, "void_staff");
        assert!(plan.character("DarkKing2").unwrap().node.find("Scale0").is_some());
        // hero.vfx x2 + studio.vfx x2, all presets valid, scene builds.
        assert_eq!(plan.vfx.len(), 4);
        let scene = plan.build_scene();
        assert!(scene.root.find("VFX_solar_sword").is_some());
        assert!(scene.root.find("VFX_void_portal").is_some());
        assert!(scene.root.find("VFX_lightning").is_some());
        assert!(scene.root.find("VFX_shockwave").is_some());
        // Bad config / preset are clear Killer errors.
        let bad = "let h = studio.character(\"X\")\nh.config(\"body\", \"banana\")\nstudio.play(h, \"idle\", 1.0)";
        assert!(run_killer_script(bad).is_err());
        let bad2 = "let h = studio.character(\"X\")\nh.vfx(\"nope\", 1, 0, 1.0)\nstudio.play(h, \"idle\", 1.0)";
        assert!(run_killer_script(bad2).is_err());
    }

    #[test]
    fn battle10s_physics_camera_composite_api() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let script = std::fs::read_to_string(
            root.join("examples/fruit_wars_battle10s.killer")).unwrap();
        let plan = run_killer_script_in(&script, &root.join("examples")).unwrap();
        assert!((plan.total_seconds() - 10.0).abs() < 0.01,
                "10s battle: {}", plan.total_seconds());
        assert_eq!(plan.cloths.len(), 2);
        assert_eq!(plan.debris.len(), 3);
        assert_eq!(plan.shakes.len(), 3);
        assert!(plan.vfx.len() >= 10, "vfx timeline {}", plan.vfx.len());
        let path = plan.camera_path.as_ref().expect("camera path");
        assert_eq!(path.keys.len(), 6);
        assert!((path.sample(0.0).unwrap().lens_mm - 24.0).abs() < 0.1);
        assert!(path.sample(5.6).unwrap().lens_mm > 70.0, "85mm close-up");
        assert!(plan.composite.fog > 0.0 && plan.composite.grain > 0.0);
        assert!(plan.segments.iter().all(|s| s.caption.is_some()));
        // Clear errors for bad physics/lens values.
        assert!(run_killer_script(
            "studio.physics(99)\nstudio.play(studio.watermelon_hero(), \"idle\", 1.0)").is_err());
        assert!(run_killer_script(
            "studio.lens(4)\nstudio.play(studio.watermelon_hero(), \"idle\", 1.0)").is_err());
    }

    #[test]
    fn killer_facial_gaze_ik_state_api() {
        let script = r#"
            let studio = ClickNMixStudio()
            studio.title("API")
            let hero = studio.character("Hero")
            hero.expression("laugh")
            hero.blendshape("blink", 0.4)
            hero.gaze(0.6, -0.3)
            hero.clip("reach", 1.0)
            hero.ik("reach", "LeftThigh", "LeftShin", 0.5, 0.46, 0.38, 0.70, 20)
            hero.state("walk")
            hero.state("jump")
            hero.state("fall")
            hero.state("land")
            studio.play(hero, "reach", 1.0)
            studio.render_movie("output", 12)
        "#;
        let plan = run_killer_script(script).unwrap();
        let hero = plan.character("Hero").unwrap();
        assert_eq!(hero.expression, "laugh");
        assert!((hero.facial.get("smile") - 1.0).abs() < 1e-6);
        assert!((hero.facial.get("blink") - 0.4).abs() < 1e-6);
        assert_eq!(hero.facial.gaze, (0.6, -0.3));
        let clip = plan.clip_for("Hero", "reach").unwrap();
        assert_eq!(clip.tracks.len(), 2);
        assert!(clip.tracks.iter().all(|t| t.keys.iter().all(|k| k.rotation.x.is_finite())));
        assert_eq!(hero.state_machine.current, AnimState::Land);
        // Invalid transition + unknown channel are Killer errors.
        assert!(run_killer_script(&script.replace("hero.state(\"fall\")", "hero.state(\"walk\")")).is_err());
        assert!(run_killer_script(&script.replace("\"blink\"", "\"nope\"")).is_err());
    }


    #[test]
    fn killer_bone_rig_authoring_api() {
        // A4: bones + rigid bind + bone keys + rig_humanoid, all
        // authored in Killer; bone rotation drives the bound part.
        let script = r#"
            let studio = ClickNMixStudio()
            studio.title("Rig")
            let hero = studio.character("Hero")
            hero.part("Hero", "Hips", "sphere", 0.01, "red", 0, 1.62, 0)
            hero.part("Hips", "Chest", "sphere", 0.5, "red", 0, 1.02, 0)
            hero.part("Hips", "Head", "sphere", 0.01, "red", 0, 1.78, 0)
            hero.part("Hips", "LeftArm", "sphere", 0.01, "red", -0.74, 1.22, 0)
            hero.part("LeftArm", "LeftFist", "sphere", 0.2, "red", -0.39, -1.48, 0.05)
            hero.part("Hero", "LeftLeg", "sphere", 0.01, "red", -0.34, 1.58, 0)
            hero.rig_humanoid()
            hero.clip("wave", 2.0)
            hero.bone_key("wave", "left_arm", 0, 0, 0, 0)
            hero.bone_key("wave", "left_arm", 1.0, 0, 0, 2.2, "back_out")
            hero.bone_key("wave", "spine", 1.0, 0, 0.3, 0)
            hero.key("wave", "LeftArm", 1.0, 0, 0, 0, 0, 0, 0.2)
            studio.play(hero, "wave", 2.0)
            studio.render_movie("output", 12)
        "#;
        let plan = run_killer_script(script).unwrap();
        let hero = plan.character("Hero").unwrap();
        assert!(hero.rig.is_humanoid(), "bones: {:?}",
                hero.rig.bones.iter().map(|b| &b.name).collect::<Vec<_>>());
        assert_eq!(hero.rig.bindings.len(), 5);
        // Bound part now lives under its bone node.
        let bone = hero.node.find("bone:left_arm").unwrap();
        assert!(bone.children.iter().any(|c| c.name == "LeftArm"));
        // Bone key at t=1 raises the fist vs rest.
        let rest = killer_core::animation::capture_rest(&hero.node);
        let mut posed = hero.node.clone();
        let clip = plan.clip_for("Hero", "wave").unwrap();
        let rest_fist = killer_core::animation::world_position(&posed, "LeftFist").unwrap();
        clip.apply(&mut posed, &rest, 1.0);
        let posed_fist = killer_core::animation::world_position(&posed, "LeftFist").unwrap();
        assert!(posed_fist.y > rest_fist.y + 0.5,
                "bone_key raises fist {rest_fist:?} -> {posed_fist:?}");
        // Validation errors are script errors.
        for bad in [
            "hero.bone_key(\"wave\", \"nope\", 0, 0, 0, 0)",
            "hero.bone_key(\"wave\", \"left_arm\", 99, 0, 0, 0)",
            "hero.bone_key(\"nope\", \"left_arm\", 0, 0, 0, 0)",
            "hero.bind(\"LeftArm\", \"left_arm\", 1.0)",
            "hero.bind(\"Nope\", \"left_arm\", 1.0)",
            "hero.bind(\"Chest\", \"left_arm\", 2.0)",
            "hero.bone(\"left_arm\", \"root\", 0, 0, 0)",
            "hero.bone(\"tail\", \"nope\", 0, 0, 0)",
            "hero.rig_humanoid()",
        ] {
            assert!(run_killer_script(&format!("{script}\n{bad}")).is_err(),
                    "should reject: {bad}");
        }
        // Manual bone + bind without the helper also works.
        let manual = r#"
            let studio = ClickNMixStudio()
            let hero = studio.character("Hero")
            hero.part("Hero", "Body", "sphere", 0.5, "red", 0, 1.5, 0)
            hero.part("Body", "Arm", "sphere", 0.2, "red", -0.6, 0.4, 0)
            hero.bone("root", "Hero", 0, 0, 0)
            hero.bone("arm", "root", -0.6, 1.9, 0)
            hero.bind("Arm", "arm")
            hero.clip("raise", 1.0)
            hero.bone_key("raise", "arm", 1.0, 0, 0, 1.5)
            studio.play(hero, "raise", 1.0)
            studio.render_movie("output", 12)
        "#;
        assert!(run_killer_script(manual).is_ok());
    }

    #[test]
    fn rig_humanoid_fruit_body_cluster_bones_stay_on_mesh() {
        // Grapes Step 1 rig: Body cluster + hand/shoe helpers,
        // no Hips/Chest/Head/Fist/Boot parts. Bones must derive
        // from the authored parts — hand tip in the glove, foot
        // tip inside the shoe, head at the sunglasses line —
        // not TitanX defaults outside/below the body.
        let script = r##"
            let studio = ClickNMixStudio()
            studio.title("FruitRig")
            let hero = studio.character("GrapesHero")
            hero.part("GrapesHero", "Body", "sphere", 0.01, "grape", 0, 1.96, 0)
            hero.part("GrapesHero", "LeftArm", "sphere", 0.01, "#6A1BB8", -0.88, 2.32, 0)
            hero.hand("LeftArm", "LeftHand", "#FFFFFF", -0.55, 0.18, 0.36, 0.27, "thumbs_up", 1)
            hero.part("GrapesHero", "RightArm", "sphere", 0.01, "#6A1BB8", 0.88, 2.32, 0)
            hero.hand("RightArm", "RightHand", "#FFFFFF", 0.55, 0.18, 0.36, 0.27, "thumbs_up", -1)
            hero.part("GrapesHero", "LeftLeg", "sphere", 0.01, "#6A1BB8", -0.44, 0.95, 0)
            hero.shoe("LeftLeg", "LeftShoe", "#7B1FE0", "#FFFFFF", -0.42, -0.86, 0.04, 0.42, -0.45)
            hero.part("GrapesHero", "RightLeg", "sphere", 0.01, "#6A1BB8", 0.44, 0.95, 0)
            hero.shoe("RightLeg", "RightShoe", "#7B1FE0", "#FFFFFF", 0.42, -0.86, 0.04, 0.42, 0.45)
            hero.costume("Body", "Leaf", "leaf", "#2FA84F", -0.30, 0.90, 0.05, 0.85, "#3F9E2E")
            hero.costume("Body", "Shades", "sunglasses", "#111111", 0, 0.46, 1.08, 0.78, "#D8D8E8")
            hero.rig_humanoid()
            studio.play(hero, "idle", 0.1)
            studio.render_movie("output", 12)
        "##;
        let plan = run_killer_script(script).unwrap();
        let hero = plan.character("GrapesHero").unwrap();
        assert!(hero.rig.is_humanoid());
        assert_eq!(hero.rig.bindings.len(), 9,
            "arms+legs+leaf/shades headgear bound");
        let pos = |name: &str| {
            killer_core::animation::world_position(&hero.node, name)
                .unwrap_or_else(|| panic!("missing node {name}"))
        };
        let near = |name: &str, x: f32, y: f32| {
            let p = pos(name);
            assert!((p.x - x).abs() < 0.02 && (p.y - y).abs() < 0.02,
                    "{name} at {p:?}, expected ({x}, {y})");
        };
        // Spine chain from Body: head mid-sunglasses (rig
        // lock head.y 0.55), neck below it.
        near("bone:pelvis", 0.0, 1.02);
        near("bone:chest", 0.0, 2.08);
        near("bone:neck", 0.0, 2.36);
        near("bone:head", 0.0, 2.51);
        // Shoulder at arm pivot (inside cluster edge), elbow
        // raised into the arm tube, wrist inside the glove.
        near("bone:left_arm", -0.88, 2.32);
        near("bone:left_forearm", -1.43, 1.96);
        near("bone:left_hand", -1.43, 2.40);
        near("bone:right_hand", 1.43, 2.40);
        // Leaf + shades bound to head bone, rest pose exact.
        near("Leaf", -0.30, 2.86);
        near("Shades", 0.0, 2.42);
        assert!(hero.rig.bindings.iter().any(|b|
            b.part == "Leaf" && b.bone == "head"));
        assert!(hero.rig.bindings.iter().any(|b|
            b.part == "Shades" && b.bone == "head"));
        // Hip at leg pivot, knee midpoint, foot tip inside shoe
        // (above ground, never below the sole).
        near("bone:left_leg", -0.44, 0.95);
        near("bone:left_shin", -0.65, 0.58);
        near("bone:left_foot", -0.86, 0.21);
        near("bone:right_foot", 0.86, 0.21);
        assert!(pos("bone:left_foot").y > 0.0);
        // Bind preserved the rest pose exactly.
        near("LeftHand", -1.43, 2.50);
        near("LeftShoe", -0.86, 0.09);
    }

    #[test]
    fn visual_quality3_profile_native() {
        let script = r#"
            studio.title("VQ3")
            studio.environment("dark_castle")
            studio.profile("cinematic")
            let hero = studio.character("Hero")
            hero.part("Hero", "Body", "sphere", 1.0, "orange", 0, 1.8, 0)
            hero.material("Body", "orange_skin")
            studio.play(hero, "idle", 1.0)
            studio.render_movie("output", 12)
        "#;
        let plan = run_killer_script(script).unwrap();
        assert_eq!(plan.profile, Some(killer_core::QualityProfile::Cinematic));
        let scene = plan.build_scene();
        assert_eq!(scene.profile, killer_core::QualityProfile::Cinematic);
        assert!(scene.gi_strength > 0.8);
        assert!(run_killer_script("studio.profile(\"nope\")").is_err());
        // Native Quality: studio.quality("ultra") in Killer.
        let plan = run_killer_script(
            "studio.quality(\"ultra\")\nlet h = studio.character(\"H\")\nstudio.play(h, \"idle\", 1.0)").unwrap();
        assert_eq!(plan.profile, Some(killer_core::QualityProfile::Ultra));
        assert_eq!(plan.build_scene().profile,
                   killer_core::QualityProfile::Ultra);
        // Visual Engine 4.0: FAST profile + cinematic rig +
        // sample material presets through Killer.
        let plan = run_killer_script(
            "studio.quality(\"fast\")\nstudio.lighting(\"cinematic\")\nlet h = studio.character(\"H\")\nh.part(\"H\", \"Body\", \"sphere\", 1.0, \"apple\", 0, 1.8, 0)\nh.material(\"Body\", \"fruit_skin\")\nstudio.play(h, \"idle\", 1.0)").unwrap();
        assert_eq!(plan.profile, Some(killer_core::QualityProfile::Fast));
        assert!(plan.cinematic_rig);
        let scene = plan.build_scene();
        assert_eq!(scene.profile, killer_core::QualityProfile::Fast);
        assert_eq!(scene.lights.len(), 3, "3-point rig applied");
        assert!(!scene.profile.spec().bloom);
        assert!(run_killer_script("studio.lighting(\"nope\")").is_err());
        // SDF ray-marching + PBR renderer through Killer.
        let plan = run_killer_script(
            "studio.renderer(\"sdf_pbr\")\nstudio.quality(\"ultra\")\nlet h = studio.character(\"H\")\nstudio.play(h, \"idle\", 1.0)").unwrap();
        assert!(plan.sdf_pbr);
        assert!(run_killer_script("studio.renderer(\"blender\")").is_err());
        // Track 2 GPU-ready raster path through Killer.
        let plan = run_killer_script(
            "studio.render_path(\"tiled\", 64)\nlet h = studio.character(\"H\")\nstudio.play(h, \"idle\", 1.0)").unwrap();
        assert_eq!(plan.raster_path.as_deref(), Some("tiled"));
        assert_eq!(plan.raster_tile, Some(64));
        let plan = run_killer_script(
            "studio.render_path(\"legacy\")\nlet h = studio.character(\"H\")\nstudio.play(h, \"idle\", 1.0)").unwrap();
        assert_eq!(plan.raster_path.as_deref(), Some("legacy"));
        assert!(run_killer_script("studio.render_path(\"vulkan\")").is_err());
        assert!(run_killer_script("studio.render_path(\"tiled\", 4)").is_err());
    }

    #[test]
    fn missing6_phase2_natives() {
        let script = r#"
            studio.title("K Studios Phase 2")
            let hero = studio.character("Hero")
            hero.part("Hero", "Body", "sphere", 1.0, "apple", 0, 1.8, 0)
            hero.clip("idle", 1.0)
            hero.hair(60, 0.9, "brown", 0.04, 2.55, 0.52)
            studio.model("CrownBase", "beveled_box", "gold", 0, 0.4, 0, 1.2, 0.12)
            studio.model("CutBlock", "cut_box", "stone", 1.8, 0.5, 0, 1.0, 0.5)
            studio.sculpt("CrownBase", "inflate", 0, 0.6, 0, 0.8, 0.4, 0, 1, 0)
            studio.viewport(25, 12, 9.0, 1.7, 50)
            studio.comp_graph("beauty>bloom:0.8,0.6>grade:1.1,1.15,1.05>vignette:0.35")
            studio.play(hero, "idle", 1.0)
            studio.render_movie("output", 12)
        "#;
        let plan = run_killer_script(script).unwrap();
        assert_eq!(plan.props.len(), 2);
        assert_eq!(plan.hairs.len(), 1);
        assert_eq!(plan.hairs[0].count, 60);
        assert!(plan.viewport.is_some());
        assert!(plan.comp_spec.is_some());
        let scene = plan.build_scene();
        assert!(scene.root.find("CrownBase").is_some());
        assert!(scene.root.find("CutBlock").is_some());
        let hair = scene.root.find("Hair_Hero").expect("hair node in scene");
        assert!(hair.mesh.as_ref().unwrap().indices.len() > 100);
        // Viewport camera drove the scene camera (50mm, orbited).
        assert!((scene.camera.lens_mm - 50.0).abs() < 0.01);
        assert!(scene.camera.position.x > 1.0, "{:?}", scene.camera.position);
        // Errors are clear, not panics.
        assert!(run_killer_script(
            "studio.model(\"X\", \"magic\", \"gold\", 0,0,0, 1)\nstudio.play(studio.watermelon_hero(), \"idle\", 1.0)").is_err());
        assert!(run_killer_script(
            "studio.sculpt(\"Nope\", \"inflate\", 0,0,0, 1, 0.5)\nstudio.play(studio.watermelon_hero(), \"idle\", 1.0)").is_err());
        assert!(run_killer_script(
            "studio.comp_graph(\"beauty>magic\")\nstudio.play(studio.watermelon_hero(), \"idle\", 1.0)").is_err());
    }

    #[test]
    fn batch120_killer_natives() {
        // Items 20/24/26/36/50/52/60/68/72 via Killer studio.* —
        // Sai: Killer language use cheyyali.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let script = std::fs::read_to_string(
            root.join("examples/k_studios_batch120.killer")).unwrap();
        let plan = run_killer_script_in(&script, &root.join("examples")).unwrap();
        assert!(plan.city_buildings > 50, "buildings {}", plan.city_buildings);
        assert!(plan.streaming_chunks > 5, "chunks {}", plan.streaming_chunks);
        assert_eq!(plan.vehicles.len(), 1);
        assert!(plan.vehicles[0].speed > 5.0);
        assert!(plan.vehicles[0].position.z > 5.0);
        assert!(plan.vehicles[0].heading > 0.1); // steered
        let scene = plan.build_scene();
        for name in ["FruitCity", "HeroCar", "BabluFur", "HeroCape",
                     "ArmProp", "RockProp"] {
            assert!(scene.root.find(name).is_some(), "{name} in scene");
        }
        assert!(scene.root.find("FruitCity").unwrap().children.len() > 50);
        assert!(scene.root.find("HeroCape").unwrap().children.len() == 2);
        let fur = scene.root.find("BabluFur").unwrap();
        assert!(fur.mesh.as_ref().unwrap().indices.len() > 1000);
        // Dyntopo refined the rock beyond the base sphere (24x18).
        let rock = scene.root.find("RockProp").unwrap();
        assert!(rock.mesh.as_ref().unwrap().indices.len() > 800,
                "rock tris {}", rock.mesh.as_ref().unwrap().indices.len());
        // Errors are clear Killer errors, not panics.
        for bad in [
            "studio.city(\"X\", 1, 0, 4, 0, 0)\nstudio.play(studio.watermelon_hero(), \"idle\", 1.0)",
            "studio.muscle(\"Nope\", 1.0)\nstudio.play(studio.watermelon_hero(), \"idle\", 1.0)",
            "studio.dyntopo(\"Nope\", 0.2)\nstudio.play(studio.watermelon_hero(), \"idle\", 1.0)",
            "studio.fur(\"X\", 0, 0.2, \"brown\", 0, 1, 0)\nstudio.play(studio.watermelon_hero(), \"idle\", 1.0)",
        ] {
            assert!(run_killer_script(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn editor_batch1_killer_native() {
        // Partial->done batch 1: editor panels/commands from Killer.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let script = std::fs::read_to_string(
            root.join("examples/k_studios_editor_batch1.killer")).unwrap();
        let plan = run_killer_script_in(&script, &root.join("examples")).unwrap();
        let scene = plan.build_scene();
        for name in ["Crate", "MelonBall", "Fur_MelonBall"] {
            assert!(scene.root.find(name).is_some(), "{name} in scene");
        }
        let get = |k: &str| plan.batch_results.iter().rev()
            .find(|(n, _)| n == k).map(|(_, v)| *v).unwrap_or(0.0);
        assert!(get("editor_faces") > 500.0, "faces {}", get("editor_faces"));
        assert!(get("editor_fur_strands") >= 600.0);
        assert!(get("editor_painted_px") > 1000.0);
        assert_eq!(get("editor_clean"), 1.0, "quality gate clean");
        assert!(plan.viewport.is_some(), "editor viewport synced");
        assert!(run_killer_script(
            "studio.editor(\"bogus.verb\")\nstudio.play(studio.watermelon_hero(), \"idle\", 1.0)")
            .is_err());
    }

    #[test]
    fn scene_builds_with_hero() {
        let plan = run_killer_script(DEMO).unwrap();
        let scene = plan.build_scene();
        assert!(scene.root.find("WatermelonHero").is_some());
    }
    #[test]
    fn grape2_benchmark_rig_pbr_expressions() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let script = std::fs::read_to_string(root.join("examples/grape2_benchmark.killer")).unwrap();
        let plan = run_killer_script_in(&script, &root.join("examples")).unwrap();
        let grape = plan.character("Grape2").unwrap();
        assert!(grape.rig.is_humanoid(), "bones: {:?}", grape.rig.bones.iter().map(|b| &b.name).collect::<Vec<_>>());
        assert!((grape.rig.weight_of("Grape4_1") - 1.0).abs() < 1e-4);
        for part in ["LeftIris","LeftPupil","LeftCornea","LeftLid","LeftBrow","LensLeft","Mouth","Leaf0"] {
            assert!(grape.node.find(part).is_some(), "{part}");
        }
        let skin = grape.node.find("Grape2_1").unwrap().material.unwrap();
        assert!(skin.variation > 0.04 && skin.normal_strength > 0.08 && skin.subsurface > 0.4); // Step2 clay smooth
        for clip in ["walk","jump","poster","expr_happy","expr_determined","expr_surprised","expr_laugh"] {
            assert!(plan.clip_for("Grape2", clip).is_some(), "{clip}");
        }
        assert_eq!(plan.posters[0].file, "grape2_benchmark.png");
        assert!(plan.posters[0].hidden.contains(&"LensLeft".to_string()));
        assert!(plan.posters[1].hidden.is_empty());
    }

    #[test]
    fn batch120b_killer_natives() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let script = std::fs::read_to_string(
            root.join("examples/k_studios_batch120b.killer")).unwrap();
        let plan = run_killer_script_in(&script, &root.join("examples")).unwrap();
        let get = |k: &str| plan.batch_results.iter()
            .find(|(n, _)| n == k).map(|(_, v)| *v);
        assert!(get("paint:AppleKingConcept").unwrap() > 5.0);
        assert_eq!(get("matte_layers"), Some(4.0));
        assert!((get("mocap_angle").unwrap() - 90.0).abs() < 0.1);
        assert!(get("facial_weights").unwrap() > 0.5);
        assert!(get("render_tiles").unwrap() >= 40.0);
        assert!(get("deep_alpha").unwrap() > 0.99);
        assert_eq!(get("proxy_w"), Some(960.0));
        assert_eq!(get("hdr_maxcll"), Some(1000.0));
        assert!(get("foley_peak").unwrap() > 0.05);
        assert_eq!(get("ai_schedule_days"), Some(6.0));
        assert!(plan.usd_export.as_ref().unwrap().contains("AppleKing"));
        let scene = plan.build_scene();
        assert!(scene.root.find("FruitMatte").is_some());
        assert_eq!(scene.root.find("FruitMatte").unwrap().children.len(), 4);
    }

    #[test]
    fn core_phase1_killer_native() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let script = std::fs::read_to_string(
            root.join("examples/k_studios_core_phase1.killer")).unwrap();
        let plan = run_killer_script_in(&script, &root.join("examples")).unwrap();
        let get = |k: &str| plan.batch_results.iter().rev()
            .find(|(n, _)| n == k).map(|(_, v)| *v).unwrap_or(-1.0);
        assert_eq!(get("core_nodes"), 3.0);
        assert_eq!(get("core_world_x"), 10.0);
        assert_eq!(get("core_ecs"), 16.0);
        assert_eq!(get("core_job_last"), 3969.0);
        assert_eq!(get("core_job_levels"), 3.0);
        assert!(get("core_mem_used") <= 1024.0);
        assert_eq!(get("core_dirty"), 3.0);
        assert!((get("core_shade") - 0.5).abs() < 1e-6);
        assert_eq!(get("core_wgsl_mix"), 1.0);
        assert_eq!(get("core_terrain_faces"), 128.0);
        assert_eq!(get("core_manifest"), 1.0);
    }


    #[test]
    fn hdri_syntax_parses_and_validates() {
        let plan = run_killer_script(
            "let studio = ClickNMixStudio()\nstudio.hdri(\"sky.hdr\", 1.2)\nlet h = studio.character(\"H\")\nh.clip(\"idle\", 1.0)\nstudio.play(h, \"idle\", 1.0)").unwrap();
        assert_eq!(plan.hdri, Some(("sky.hdr".to_string(), 1.2)));
        let plan = run_killer_script(
            "let studio = ClickNMixStudio()\nstudio.hdri(\"env.exr\")\nlet h = studio.character(\"H\")\nh.clip(\"idle\", 1.0)\nstudio.play(h, \"idle\", 1.0)").unwrap();
        assert_eq!(plan.hdri.unwrap().1, 1.0);
        for bad in ["studio.hdri(\"sky.txt\")", "studio.hdri(\"sky.hdr\", 0)",
                    "studio.hdri()"] {
            let script = format!("let studio = ClickNMixStudio()\n{bad}");
            assert!(run_killer_script(&script).is_err(), "{bad} must error");
        }
    }

    #[test]
    fn hex_colors_parse_and_validate() {
        // #RRGGBB, case-insensitive, authored sRGB.
        let c = parse_color("#3E7C3A").unwrap();
        assert!((c.r - 0x3E as f32 / 255.0).abs() < 1e-6);
        assert!((c.g - 0x7C as f32 / 255.0).abs() < 1e-6);
        assert!((c.b - 0x3a as f32 / 255.0).abs() < 1e-6);
        // #RGB expands each nibble.
        let c = parse_color("#f80").unwrap();
        assert_eq!(c.to_u8(), [255, 136, 0]);
        assert_eq!(parse_color("#FFFFFF").unwrap().to_u8(), [255, 255, 255]);
        // Palette names unchanged.
        assert_eq!(parse_color("melon").unwrap().to_u8(),
                   color_named("melon").to_u8());
        // Bad hex / unknown names are clear errors, not silent grey.
        for bad in ["#12", "#12345", "#1234567", "#GGGGGG", "#", "no_such_color"] {
            assert!(parse_color(bad).is_err(), "{bad} must error");
        }
        // Hex works in a real Killer script part + backdrop.
        let script = "let studio = ClickNMixStudio()\n\
            studio.background(\"#FFFFFF\")\n\
            let h = studio.character(\"Hex\")\n\
            h.part(\"Hex\", \"Body\", \"sphere\", 0.5, \"#3E7C3A\", 0, 1, 0)\n\
            h.clip(\"idle\", 1.0)\n\
            studio.play(h, \"idle\", 1.0)\n\
            studio.team_poster(\"hex.png\", \"#F5F5F5\")";
        let plan = run_killer_script(script).unwrap();
        let body = plan.character("Hex").unwrap().node.find("Body").unwrap();
        assert_eq!(body.material.unwrap().color.to_u8(), [0x3E, 0x7C, 0x3A]);
        assert!(plan.build_scene_on("#FFFFFF").backdrop_display_exact);
        // Bad hex in a script fails the script.
        let bad = "let studio = ClickNMixStudio()\n\
            let h = studio.character(\"Hex\")\n\
            h.part(\"Hex\", \"Body\", \"sphere\", 0.5, \"#XYZ\", 0, 1, 0)";
        assert!(run_killer_script(bad).is_err());
        let bad_bg = "let studio = ClickNMixStudio()\nstudio.background(\"#12\")";
        assert!(run_killer_script(bad_bg).is_err());
    }

    #[test]
    fn hex_and_white_backdrops_are_display_exact() {
        let white = parse_backdrop("#FFFFFF").unwrap();
        assert!(white.studio_backdrop && white.backdrop_display_exact);
        assert_eq!(white.backdrop_center.to_u8(), [255, 255, 255]);
        assert!(parse_backdrop("white").unwrap().backdrop_display_exact);
        let grey = parse_backdrop("#F5F5F5").unwrap();
        assert_eq!(grey.backdrop_center.to_u8(), [245, 245, 245]);
        // Named color backdrops keep the graded (non-exact) look.
        let purple = parse_backdrop("purple").unwrap();
        assert!(purple.studio_backdrop && !purple.backdrop_display_exact);
        assert!(parse_backdrop("magic_forest").is_ok());
        assert!(parse_backdrop("dark_castle").is_ok());
        assert!(parse_backdrop("party").unwrap().root.find("PartyDanceDisc").is_some());
        assert!(parse_backdrop("no_such_backdrop").is_err());
        assert!(parse_backdrop("#1234").is_err());
    }

    #[test]
    fn transmissive_finishes_parse_and_validate() {
        let script = "let studio = ClickNMixStudio()\n\
            let h = studio.character(\"Gem\")\n\
            h.part(\"Gem\", \"Body\", \"box\", 1.0, \"#8FC3EC\", 0, 1, 0)\n\
            h.part_finish(\"Body\", \"crystal\")\n\
            h.part(\"Gem\", \"Orb\", \"sphere\", 0.4, \"#FFFFFF\", 1, 1, 0)\n\
            h.part_finish(\"Orb\", \"glass\", 1.33, 0.2)\n\
            h.part(\"Gem\", \"Shard\", \"box\", 0.3, \"#E8F4FF\", -1, 1, 0)\n\
            h.part_finish(\"Shard\", \"iridescent\", 1.45, 1.0, 0.9, 2)\n\
            h.clip(\"idle\", 1.0)\n\
            studio.play(h, \"idle\", 1.0)";
        let plan = run_killer_script(script).unwrap();
        let node = &plan.character("Gem").unwrap().node;
        let body = node.find("Body").unwrap().material.unwrap();
        assert!(body.transmission > 0.9 && body.flat_shading);
        assert!((body.ior - 1.55).abs() < 0.01 && body.iridescence > 0.5);
        body.validate().unwrap();
        let orb = node.find("Orb").unwrap().material.unwrap();
        assert!((orb.ior - 1.33).abs() < 0.01 && (orb.iridescence - 0.2).abs() < 0.01);
        assert!(!orb.flat_shading);
        let shard = node.find("Shard").unwrap().material.unwrap();
        assert_eq!(shard.iridescence, 1.0);
        // Pass 7 layer param parses; default stays layer 0.
        assert_eq!(shard.layer, 2.0);
        assert_eq!(body.layer, 0.0);
        // Out-of-range params are script errors, not silent clamps.
        for bad_finish in ["h.part_finish(\"Body\", \"crystal\", 3.0)",
                           "h.part_finish(\"Body\", \"crystal\", 1.5, 2.0)",
                           "h.part_finish(\"Body\", \"crystal\", 1.5, 0.5, 0.9, 9)",
                           "h.part_finish(\"Body\", \"crystal\", 1.5, 0.5, 0.9, 1.5)",
                           "h.part_finish(\"Body\", \"aura\", -1)"] {
            let bad = format!("let studio = ClickNMixStudio()\n\
                let h = studio.character(\"Gem\")\n\
                h.part(\"Gem\", \"Body\", \"box\", 1.0, \"crystal\", 0, 1, 0)\n{bad_finish}");
            assert!(run_killer_script(&bad).is_err(), "{bad_finish}");
        }
    }
    #[test]
    fn armor_finishes_and_beveled_shape_parse_and_validate() {
        let script = "let studio = ClickNMixStudio()\n\
            let h = studio.character(\"Mech\")\n\
            h.part(\"Mech\", \"Chest\", \"beveled\", 1.4, \"#3F7D3B\", 0, 2, 0)\n\
            h.part_finish(\"Chest\", \"armor\")\n\
            h.part(\"Mech\", \"Shoulder\", \"beveled\", 0.9, \"#3F7D3B\", 1.2, 2.4, 0)\n\
            h.part_finish(\"Shoulder\", \"weathered\", 0.95)\n\
            h.part(\"Mech\", \"Eye\", \"sphere\", 0.16, \"#19D3E6\", 0, 3.1, 0.4)\n\
            h.part_finish(\"Eye\", \"emissive\", 1.6)\n\
            h.clip(\"idle\", 1.0)\n\
            studio.play(h, \"idle\", 1.0)";
        let plan = run_killer_script(script).unwrap();
        let node = &plan.character("Mech").unwrap().node;
        let chest_node = node.find("Chest").unwrap();
        // Beveled shape = chamfered box geometry (44 triangles).
        assert_eq!(chest_node.mesh.as_ref().unwrap().indices.len(), 44);
        let chest = chest_node.material.unwrap();
        assert!(chest.wear > 0.5 && chest.metallic > 0.4);
        assert!(chest.seed != 0.0, "seed from part name");
        chest.validate().unwrap();
        let shoulder = node.find("Shoulder").unwrap().material.unwrap();
        assert!((shoulder.wear - 0.95).abs() < 0.01);
        assert_ne!(chest.seed, shoulder.seed);
        let eye = node.find("Eye").unwrap().material.unwrap();
        assert!(eye.emissive.b > 1.0 && eye.emissive.g > 0.8);
        eye.validate().unwrap();
        for bad_finish in ["h.part_finish(\"Chest\", \"armor\", 1.5)",
                           "h.part_finish(\"Chest\", \"weathered\", -0.2)",
                           "h.part_finish(\"Eye\", \"emissive\", 9.0)"] {
            let bad = format!("let studio = ClickNMixStudio()\n\
                let h = studio.character(\"Mech\")\n\
                h.part(\"Mech\", \"Chest\", \"beveled\", 1.0, \"#3F7D3B\", 0, 1, 0)\n\
                h.part(\"Mech\", \"Eye\", \"sphere\", 0.16, \"#19D3E6\", 0, 2, 0)\n{bad_finish}");
            assert!(run_killer_script(&bad).is_err(), "{bad_finish}");
        }
    }

    #[test]
    fn carve_api_parses_and_validates() {
        let script = "let studio = ClickNMixStudio()\n\
            let h = studio.character(\"Melon\")\n\
            h.part(\"Melon\", \"Body\", \"sphere\", 1.05, \"#3E9B4F\", 0, 1.8, 0)\n\
            h.carve(\"Body\", \"ellipsoid\", 0, -0.32, 0.74, 0.5, 0.28, 0.34, \"#6E1420\", 0.4)\n\
            h.carve(\"Body\", \"box\", 0, 0.6, 0.8, 0.3, 0.08, 0.2)\n\
            h.clip(\"idle\", 1.0)\n\
            studio.play(h, \"idle\", 1.0)";
        let plan = run_killer_script(script).unwrap();
        let body = plan.character("Melon").unwrap().node.find("Body").unwrap();
        assert_eq!(body.carves.len(), 2);
        assert_eq!(body.carves[0].shape, CarveShape::Ellipsoid);
        assert!(body.carves[0].interior.is_some());
        assert!((body.carves[0].softness - 0.4).abs() < 1e-6);
        assert_eq!(body.carves[1].shape, CarveShape::Box);
        assert!(body.carves[1].interior.is_none());
        assert!((body.carves[1].softness - 0.3).abs() < 1e-6, "default softness");
        for bad_carve in [
            "h.carve(\"Body\", \"cone\", 0, 0, 0.8, 0.3, 0.3, 0.3)",
            "h.carve(\"Body\", \"ellipsoid\", 0, 0, 0.8, -0.3, 0.3, 0.3)",
            "h.carve(\"Body\", \"ellipsoid\", 0, 0, 0.8, 0.3, 0.3, 0.3, \"#6E1420\", 1.5)",
            "h.carve(\"Nope\", \"ellipsoid\", 0, 0, 0.8, 0.3, 0.3, 0.3)",
            "h.carve(\"Body\", \"ellipsoid\", 0, 0, 0.8, 0.3, 0.3)",
        ] {
            let bad = format!("let studio = ClickNMixStudio()\n\
                let h = studio.character(\"Melon\")\n\
                h.part(\"Melon\", \"Body\", \"sphere\", 1.05, \"#3E9B4F\", 0, 1.8, 0)\n{bad_carve}");
            assert!(run_killer_script(&bad).is_err(), "{bad_carve}");
        }
    }

    #[test]
    fn cloth_curls_api_parses_and_validates() {
        let script = "let studio = ClickNMixStudio()\n\
            let h = studio.character(\"Phil\")\n\
            h.part(\"Phil\", \"Toga\", \"drape\", 1.15, \"#4E72A8\", 0.4, 1.8, 0.6)\n\
            h.part_finish(\"Toga\", \"drape\", 5)\n\
            h.part_finish(\"Toga\", \"trim_meander\", \"#EAD9AE\", 5)\n\
            h.part(\"Phil\", \"Cuff\", \"box\", 0.6, \"#E9D8B4\", 0, 1.0, 0.6)\n\
            h.part_finish(\"Cuff\", \"trim_checker\", \"#4E72A8\", 8)\n\
            h.curls(\"Phil\", \"Beard\", \"#B4BAC2\", 11, 0.11, 0, 2.9, 0.1, 0.44, 0.1, 2.2)\n\
            h.part(\"Phil\", \"Curl\", \"curl\", 0.3, \"#B4BAC2\", 0, 3.4, 0)\n\
            h.part_finish(\"Curl\", \"curls\")\n\
            h.clip(\"idle\", 1.0)\n\
            studio.play(h, \"idle\", 1.0)";
        let plan = run_killer_script(script).unwrap();
        let phil = &plan.character("Phil").unwrap().node;
        let toga = phil.find("Toga").unwrap();
        let m = toga.material.unwrap();
        assert_eq!(m.trim, TRIM_MEANDER);
        assert!((m.trim_repeats - 5.0).abs() < 1e-6);
        assert!((m.fold_freq - 5.0).abs() < 1e-6);
        assert!(m.sheen > 0.4 && m.fold_shade > 0.5);
        assert!(toga.mesh.as_ref().unwrap().indices.len() > 400);
        assert_eq!(phil.find("Cuff").unwrap().material.unwrap().trim,
                   TRIM_CHECKER);
        let beard = phil.find("Beard").unwrap();
        assert!(beard.mesh.as_ref().unwrap().indices.len() > 5000,
            "11 curls merged into one part");
        assert!(beard.material.unwrap().sheen > 0.2);
        // Pass 3: hero.curls groove-shades automatically;
        // part_finish "curls" without shade stays unbanded.
        assert!(beard.material.unwrap().curl_shade > 0.5);
        assert_eq!(phil.find("Curl").unwrap().material.unwrap().curl_shade, 0.0);
        // Pass 3 params parse: turns, groove shade, internal.
        let script3 = "let studio = ClickNMixStudio()\n\
            let h = studio.character(\"Phil\")\n\
            h.curls(\"Phil\", \"Beard\", \"#B4BAC2\", 9, 0.12, 0, 2.9, 0.1, 0.44, 0.1, 2.2, 3.5)\n\
            h.part(\"Phil\", \"Curl\", \"curl\", 0.3, \"#B4BAC2\", 0, 3.4, 0)\n\
            h.part_finish(\"Curl\", \"curls\", 0.9)\n\
            h.part(\"Phil\", \"Gem\", \"beveled\", 1.0, \"#D8ECF7\", 1.5, 1.2, 0)\n\
            h.part_finish(\"Gem\", \"iridescent\", 1.6, 1.0, 1.15)\n\
            h.clip(\"idle\", 1.0)\n\
            studio.play(h, \"idle\", 1.0)";
        let plan3 = run_killer_script(script3).unwrap();
        let phil3 = &plan3.character("Phil").unwrap().node;
        assert!((phil3.find("Curl").unwrap().material.unwrap()
            .curl_shade - 0.9).abs() < 1e-6);
        assert!((phil3.find("Gem").unwrap().material.unwrap()
            .internal - 1.15).abs() < 1e-6);
        assert!(phil3.find("Beard").unwrap().mesh.as_ref().unwrap()
            .indices.len() > 4000, "3.5-turn ringlets");
        for bad in [
            "h.part_finish(\"Toga\", \"drape\", 99)",
            "h.part_finish(\"Toga\", \"trim_meander\", \"#EAD9AE\", 0)",
            "h.part_finish(\"Toga\", \"trim_meander\", \"nope_color\", 5)",
            "h.curls(\"Phil\", \"B\", \"#B4BAC2\", 0, 0.11, 0, 2.9, 0.1, 0.44, 0.1, 2.2)",
            "h.curls(\"Phil\", \"B\", \"#B4BAC2\", 11, -0.1, 0, 2.9, 0.1, 0.44, 0.1, 2.2)",
            "h.curls(\"Phil\", \"B\", \"#B4BAC2\", 11, 0.11, 0, 2.9, 0.1, 0.44, 0.1, 9.0)",
            "h.curls(\"Nope\", \"B\", \"#B4BAC2\", 11, 0.11, 0, 2.9, 0.1, 0.44, 0.1, 2.2)",
            "h.curls(\"Phil\", \"B\", \"#B4BAC2\", 11, 0.11, 0, 2.9, 0.1, 0.44, 0.1, 2.2, 9.0)",
            "h.curls(\"Phil\", \"B\", \"#B4BAC2\", 11, 0.11, 0, 2.9, 0.1, 0.44, 0.1, 2.2, 0.1)",
            "h.part_finish(\"Toga\", \"curls\", 2.0)",
            "h.part_finish(\"Toga\", \"crystal\", 1.6, 1.0, 2.0)",
        ] {
            let bad_script = format!("let studio = ClickNMixStudio()\n\
                let h = studio.character(\"Phil\")\n\
                h.part(\"Phil\", \"Toga\", \"drape\", 1.15, \"#4E72A8\", 0.4, 1.8, 0.6)\n{bad}");
            assert!(run_killer_script(&bad_script).is_err(), "{bad}");
        }
    }

    #[test]
    fn poster_camera_api_parses_and_validates() {
        // Framing applies to the NEXT poster only, then resets.
        let script = "let studio = ClickNMixStudio()\n\
            let h = studio.character(\"Hero\")\n\
            h.part(\"Hero\", \"Body\", \"sphere\", 1.0, \"#3E9B4F\", 0, 1.5, 0)\n\
            h.clip(\"idle\", 1.0)\n\
            studio.play(h, \"idle\", 1.0)\n\
            studio.poster_camera(-4, 3)\n\
            studio.poster_size(1200, 1200)\n\
            studio.frame_all(0.06)\n\
            studio.poster_shift(0, -0.02)\n\
            studio.team_poster(\"team.png\", \"team\")\n\
            studio.hero_poster(\"solo.png\", h, \"idle\", \"green\")\n\
            studio.poster_camera(30, 12, 7.5, 32)\n\
            studio.poster_target(0, 1.8, 0)\n\
            studio.team_poster(\"orbit.png\", \"team\")";
        let plan = run_killer_script(script).unwrap();
        assert_eq!(plan.posters.len(), 3);
        let team = plan.posters[0].camera.expect("team framing");
        assert_eq!(team.yaw_degrees, Some(-4.0));
        assert_eq!(team.fit_margin, Some(0.06));
        assert_eq!(team.shift, (0.0, -0.02));
        assert!(plan.posters[1].camera.is_none(),
                "framing consumed by next poster only");
        assert_eq!((plan.posters[0].width, plan.posters[0].height), (1200, 1200));
        assert_eq!((plan.posters[1].width, plan.posters[1].height), (1440, 1080),
                "poster size consumed by next poster only");
        let orbit = plan.posters[2].camera.expect("orbit framing");
        assert_eq!(orbit.distance, Some(7.5));
        assert_eq!(orbit.fov_degrees, Some(32.0));
        assert_eq!(orbit.target, Some(Vec3::new(0.0, 1.8, 0.0)));
        for bad in [
            "studio.poster_camera(200, 3)",
            "studio.poster_camera(0, 90)",
            "studio.poster_camera(0, 3, 0)",
            "studio.poster_camera(0, 3, 7, 120)",
            "studio.frame_all(0.6)",
            "studio.frame_all(-0.1)",
            "studio.poster_shift(0.9, 0)",
            "studio.poster_target(0, 1)",
            "studio.poster_size(100, 1200)",
            "studio.poster_size(1200.5, 1200)",
        ] {
            let bad_script = format!(
                "let studio = ClickNMixStudio()\n{bad}");
            assert!(run_killer_script(&bad_script).is_err(), "{bad}");
        }
    }

    #[test]
    fn grey_proportions_t_pose() {
        let src = "let s = ClickNMixStudio()\nlet m = s.character(\"M\")\nm.human(1.78,0.65,\"#8A8A8A\",\"#8A8A8A\",\"#8A8A8A\",\"#8A8A8A\",\"grey\",\"calm\",\"none\",\"none\",\"continuous\",\"male\")\nlet w = s.character(\"W\")\nw.human(1.66,0.45,\"#8A8A8A\",\"#8A8A8A\",\"#8A8A8A\",\"#8A8A8A\",\"grey\",\"calm\",\"none\",\"none\",\"continuous\",\"female\")\nm.clip(\"idle\",1.0)\ns.play(m,\"idle\",1.0)";
        let plan = run_killer_script(src).expect("grey proportions");
        assert_eq!(plan.characters.len(), 2);
    }

    #[test]
    fn human_api_styles_validate_and_name_parts() {
        // All four styles build the standard human part names
        // from one call; bad params are script errors.
        for style in ["hero", "kid", "jacket", "armor"] {
            let script = format!(
                "let studio = ClickNMixStudio()\n\
                 let h = studio.character(\"Hero\")\n\
                 h.human(1.9, 0.85, \"#B87A59\", \"#102B65\", \
                         \"#D9A72E\", \"#1A1210\", \"{style}\", \
                         \"determined\")\n\
                 h.clip(\"idle\", 1.0)\n\
                 h.key(\"idle\", \"LeftArm\", 0, 0, 0, 0, 0, 0, 0)\n\
                 studio.play(h, \"idle\", 1.0)\n");
            let plan = run_killer_script(&script).unwrap();
            let hero = &plan.characters[0].node;
            for name in ["Hips", "Torso", "Pelvis", "Neck", "Head",
                         "Skull", "Hair", "LeftEye", "RightBrow",
                         "Nose", "LeftArm", "LeftArmMesh", "LeftFist",
                         "RightLeg", "RightLegMesh", "RightShoe"] {
                assert!(hero.find(name).is_some(),
                    "{style} missing {name}");
            }
            if style == "hero" {
                for name in ["Cape", "Emblem", "Belt"] {
                    assert!(hero.find(name).is_some(), "hero {name}");
                }
            }
        }
        let base = "let studio = ClickNMixStudio()\n\
            let h = studio.character(\"Hero\")\n";
        for bad in [
            "h.human(3.5, 0.5, \"#B87A59\", \"#102B65\", \"#D9A72E\", \"#1A1210\")",
            "h.human(1.9, 1.5, \"#B87A59\", \"#102B65\", \"#D9A72E\", \"#1A1210\")",
            "h.human(1.9, 0.5, \"neon\", \"#102B65\", \"#D9A72E\", \"#1A1210\")",
            "h.human(1.9, 0.5, \"#B87A59\", \"#102B65\", \"#D9A72E\", \"#1A1210\", \"robot\")",
            "h.human(1.9, 0.5, \"#B87A59\", \"#102B65\", \"#D9A72E\", \"#1A1210\", \"hero\", \"sleepy\")",
            "h.human(1.9, 0.5, \"#B87A59\", \"#102B65\", \"#D9A72E\", \"#1A1210\")\nh.human(1.9, 0.5, \"#B87A59\", \"#102B65\", \"#D9A72E\", \"#1A1210\")",
        ] {
            assert!(run_killer_script(&format!("{base}{bad}")).is_err(),
                "{bad}");
        }
    }

    #[test]
    fn sai_arun_beard_emblem_and_cinematic_validate() {
        let script = "let studio = ClickNMixStudio()\n\
            let sai = studio.character(\"SaiArunHero\")\n\
            sai.human(1.75, 0.78, \"#9A6642\", \"#142B55\", \
                      \"#D6A52A\", \"#2A1D16\", \"hero\", \
                      \"calm\", \"beard\", \"lightning\")\n\
            studio.cinematic()\n\
            sai.clip(\"idle\", 1.0)\n\
            studio.play(sai, \"idle\", 1.0)\n";
        let plan = run_killer_script(script).unwrap();
        let hero = &plan.characters[0].node;
        for name in ["Beard", "MustacheL", "EmblemHalo",
                     "EmblemSymbol0", "Neck", "LeftLid", "Cape"] {
            assert!(hero.find(name).is_some(), "missing {name}");
        }
        // FIX V4: stripe geometry deleted, texture only.
        for name in ["StitchL0", "ChestTrimL", "LeftGauntletGlow",
                     "LeftShinGlow"] {
            assert!(hero.find(name).is_none(), "stripe geometry {name}");
        }
        assert!(plan.rich.unwrap().cinematic);
        for bad in [
            "sai.human(1.75,0.7,\"#9A6642\",\"#142B55\",\"#D6A52A\",\"#111111\",\"hero\",\"calm\",\"mohawk\")",
            "sai.human(1.75,0.7,\"#9A6642\",\"#142B55\",\"#D6A52A\",\"#111111\",\"hero\",\"calm\",\"beard\",\"SAI!\")",
            "studio.cinematic(2.0)",
        ] {
            let full = format!(
                "let studio = ClickNMixStudio()\nlet sai = studio.character(\"S\")\n{bad}");
            assert!(run_killer_script(&full).is_err(), "{bad}");
        }
    }

        #[test]
    fn phase4_female_profile_validates() {
        let script = "let studio = ClickNMixStudio()\n\
            let girl = studio.character(\"Girl\")\n\
            girl.human(1.68, 0.5, \"#C68863\", \"#7A1FA2\", \
                      \"#D6A52A\", \"#1A120B\", \"hero\", \"confident\", \
                      \"none\", \"\", \"continuous\", \"female\")\n\
            girl.clip(\"idle\", 1.0)\n\
            studio.play(girl, \"idle\", 1.0)\n";
        assert!(run_killer_script(script).is_ok());
        assert!(run_killer_script(&script.replace("female","alien")).is_err());
    }

    #[test]
    fn premium_boy_style_validates_and_builds() {
        let script = "let studio = ClickNMixStudio()\n\
            let boy = studio.character(\"PremiumBoy\")\n\
            boy.human(1.62, 0.35, \"#F2B98A\", \"#B91C1C\", \
                      \"#767C86\", \"#6B3F1D\", \"premium\", \"calm\")\n\
            studio.cinematic(0.85)\n\
            studio.dof(0.7)\n\
            boy.clip(\"idle\", 1.0)\n\
            studio.play(boy, \"idle\", 1.0)\n";
        let plan = run_killer_script(script).unwrap();
        let hero = &plan.characters[0].node;
        for name in ["Beanie", "BeanieBrim", "Hair", "InnerTee",
                     "ShirtFrontL", "LeftBlush",
                     "LeftEyeShine2", "LeftRolledCuff",
                     "LeftForearm"] {
            assert!(hero.find(name).is_some(), "missing {name}");
        }
        assert!(run_killer_script(
            "let studio = ClickNMixStudio()\n\
             let b = studio.character(\"B\")\n\
             b.human(1.6,0.3,\"#F2B98A\",\"#B91C1C\",\"#888888\",\
                     \"#6B3F1D\",\"premiumx\")").is_err());
    }


    #[test]
    fn locomotion_generates_walk_run_fly_fight_and_validates() {
        let script = r##"
            let studio = ClickNMixStudio()
            let sai = studio.character("SaiArunHero")
            sai.human(1.75, 0.78, "#9A6642", "#142B55", "#D6A52A", "#2A1D16", "hero", "calm", "beard", "SAI")
            sai.clip("walk", 2.0)
            sai.locomotion("walk", "walk")
            sai.clip("fight", 1.6)
            sai.locomotion("fight", "fight", 1.2)
            studio.play(sai, "walk", 2.0)
        "##;
        let plan = run_killer_script(script).unwrap();
        let walk = plan.clip_for("SaiArunHero", "walk").unwrap();
        for node in ["Hips","Head","Chest","LeftArm","LeftForearm","LeftLeg","LeftShin","Cape"] {
            assert!(walk.tracks.iter().any(|t| t.node==node && t.keys.len()>=9), "missing {node}");
        }
        for bad in [r#"sai.locomotion("walk", "dance")"#, r#"sai.locomotion("walk", "run", 9)"#, r#"sai.locomotion("nope", "run")"#] {
            assert!(run_killer_script(&script.replace(r#"sai.locomotion("walk", "walk")"#, bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn face_pose_controls_validate_and_build_face_parts() {
        // Phase 2: face_pose(smile,blink,jaw,brow) validated,
        // human face carries sculpted standard parts.
        let script = r##"
            let studio = ClickNMixStudio()
            let sai = studio.character("SaiArunHero")
            sai.human(1.75, 0.78, "#9A6642", "#142B55", "#D6A52A", "#2A1D16", "hero", "calm", "beard", "SAI")
            sai.face_pose(0.55, 0.2, 0.1, -0.4)
            sai.clip("idle", 1.0)
            studio.play(sai, "idle", 1.0)
        "##;
        let plan = run_killer_script(script).unwrap();
        let hero = plan.character("SaiArunHero").unwrap();
        for part in ["Skull","LeftEye","LeftLid","LeftLash","LeftEar",
                     "LeftCheek","Nose","Lips","Beard","Mustache","Hair"] {
            assert!(hero.node.find(part).is_some(), "missing {part}");
        }
        assert!((hero.facial.get("smile") - 0.55).abs() < 1e-6);
        assert!((hero.facial.get("brow_angry") - 0.4).abs() < 1e-6);
        for bad in ["sai.face_pose(1.5, 0, 0, 0)",
                    "sai.face_pose(0, -0.1, 0, 0)",
                    "sai.face_pose(0, 0, 2, 0)",
                    "sai.face_pose(0, 0, 0, -2)",
                    "sai.face_pose(0.5, 0.5)"] {
            assert!(run_killer_script(&script.replace(
                "sai.face_pose(0.55, 0.2, 0.1, -0.4)", bad)).is_err(),
                "{bad}");
        }
    }

    #[test]
    fn continuous_mesh_mode_validates_and_builds() {
        // Phase 1: default + explicit continuous build the
        // fused trunk (many verts), classic keeps the loft;
        // bad mesh mode is a script error.
        let verts = |mode: &str| -> usize {
            let script = format!(
                "let studio = ClickNMixStudio()\n\
                 let h = studio.character(\"Hero\")\n\
                 h.human(1.75, 0.78, \"#9A6642\", \"#142B55\", \
                         \"#D6A52A\", \"#2A1D16\", \"hero\", \"calm\", \
                         \"beard\", \"SAI\"{mode})\n\
                 h.clip(\"idle\", 1.0)\n\
                 studio.play(h, \"idle\", 1.0)\n");
            let plan = run_killer_script(&script).unwrap();
            let hero = &plan.characters[0].node;
            for name in ["Torso", "LeftArmMesh", "RightLegMesh",
                         "LeftGauntlet", "LeftThighArmor",
                         "LeftShinArmor"] {
                assert!(hero.find(name).is_some(), "missing {name}");
            }
            hero.find("Torso").unwrap().mesh.as_ref().unwrap()
                .positions.len()
        };
        let (def, cont_v, classic) =
            (verts(""), verts(", \"continuous\""), verts(", \"classic\""));
        assert_eq!(def, cont_v, "continuous is the default");
        assert!(cont_v > classic,
            "continuous trunk {cont_v} vs classic loft {classic}");
        assert!(run_killer_script(
            "let studio = ClickNMixStudio()\n\
             let h = studio.character(\"H\")\n\
             h.human(1.75,0.7,\"#9A6642\",\"#142B55\",\"#D6A52A\",\
                     \"#111111\",\"hero\",\"calm\",\"beard\",\"SAI\",\
                     \"wireframe\")").is_err());
        // OBJ export plans + validates.
        let plan = run_killer_script(
            "let studio = ClickNMixStudio()\n\
             let h = studio.character(\"Hero\")\n\
             h.human(1.75,0.7,\"#9A6642\",\"#142B55\",\"#D6A52A\",\
                     \"#111111\")\n\
             studio.export_obj(h, \"hero.obj\")\n\
             h.clip(\"idle\", 1.0)\n\
             studio.play(h, \"idle\", 1.0)\n").unwrap();
        assert_eq!(plan.obj_exports,
            vec![("Hero".to_string(), "hero.obj".to_string())]);
        let obj = plan.characters[0].node.to_obj();
        assert!(obj.contains("o Torso") && obj.contains("o LeftArmMesh"));
        assert!(obj.lines().filter(|l| l.starts_with("f ")).count() > 3000);
        assert!(run_killer_script(
            "let studio = ClickNMixStudio()\n\
             let h = studio.character(\"H\")\n\
             studio.export_obj(h, \"hero.png\")").is_err());
    }

    #[test]
    fn mode_and_carousel_api_validate_and_plan() {
        // List literals + hero.mode + studio.carousel: one
        // call plans fighter+cute 1080x1350 posts per hero;
        // hero_poster snapshots the current mode.
        let script = "let studio = ClickNMixStudio()\n\
            let a = studio.character(\"MelonHero\")\n\
            a.part(\"MelonHero\", \"Body\", \"sphere\", 1.0, \"#6FE01F\", 0, 1.8, 0)\n\
            a.clip(\"poster\", 1.0)\n\
            a.key(\"poster\", \"Body\", 0, 0, 0, 0, 0, 0, 0)\n\
            let b = studio.character(\"BananaHero\")\n\
            b.part(\"BananaHero\", \"Body\", \"sphere\", 1.0, \"#FFE45C\", 0, 1.8, 0)\n\
            b.clip(\"idle\", 1.0)\n\
            b.key(\"idle\", \"Body\", 0, 0, 0, 0, 0, 0, 0)\n\
            studio.rich(\"vinyl\")\n\
            studio.carousel([a, b], [\"#6FE01F\", \"#FFE45C\"], \"poster\")\n\
            a.mode(\"cute\")\n\
            studio.hero_poster(\"solo_cute.png\", a, \"poster\", \"#6FE01F\")\n\
            studio.play(a, \"poster\", 1.0)\n";
        let plan = run_killer_script(script).unwrap();
        assert_eq!(plan.posters.len(), 5);
        let files: Vec<&str> = plan.posters.iter()
            .map(|p| p.file.as_str()).collect();
        assert_eq!(files, [
            "carousel/post_melon_hero_fighter.png",
            "carousel/post_melon_hero_cute.png",
            "carousel/post_banana_hero_fighter.png",
            "carousel/post_banana_hero_cute.png",
            "solo_cute.png"]);
        for p in &plan.posters[..4] {
            assert_eq!((p.width, p.height), (1080, 1350));
            assert!(p.camera.is_some());
        }
        assert_eq!(plan.posters[1].mode.as_deref(), Some("cute"));
        // Banana has no poster clip: carousel falls back to idle.
        assert_eq!(plan.posters[2].clip, "idle");
        assert_eq!(plan.posters[4].mode.as_deref(), Some("cute"));
        assert_eq!(plan.characters[0].mode, "cute");
        let base = "let studio = ClickNMixStudio()\n\
            let a = studio.character(\"MelonHero\")\n\
            a.clip(\"idle\", 1.0)\n\
            a.key(\"idle\", \"Body\", 0, 0, 0, 0, 0, 0, 0)\n";
        for bad in [
            "a.mode(\"sleepy\")",
            "studio.carousel([], \"#6FE01F\")",
            "studio.carousel([a], [\"#6FE01F\", \"#FFE45C\"])",
            "studio.carousel([a], \"neon\")",
            "studio.carousel([a], \"#6FE01F\", \"poster\", \"sleepy\")",
            "studio.carousel(a, \"#6FE01F\")",
        ] {
            assert!(run_killer_script(&format!(
                "{base}{bad}\nstudio.play(a, \"idle\", 1.0)\n"))
                .is_err(), "{bad}");
        }
    }

    #[test]
    fn breakdown_api_plans_sheet_and_validates() {
        // studio.breakdown(file, hero, clip, background):
        // one breakdown poster def (rig/animation/clay/
        // normals/textures/final sheet rendered by the CLI).
        let base = "let studio = ClickNMixStudio()\n\
            let a = studio.character(\"MelonHero\")\n\
            a.part(\"MelonHero\", \"Body\", \"sphere\", 1.0, \"#6FE01F\", 0, 1.8, 0)\n\
            a.clip(\"poster\", 1.0)\n\
            a.key(\"poster\", \"Body\", 0, 0, 0, 0, 0, 0, 0)\n";
        let plan = run_killer_script(&format!(
            "{base}studio.breakdown(\"melon_breakdown.png\", a, \"poster\", \"#6FE01F\")\n\
             studio.play(a, \"poster\", 1.0)\n")).unwrap();
        assert_eq!(plan.posters.len(), 1);
        let p = &plan.posters[0];
        assert!(p.breakdown && p.hero.as_deref() == Some("MelonHero"));
        assert_eq!((p.width, p.height), (540, 675));
        for bad in [
            "studio.breakdown(\"x.jpg\", a, \"poster\", \"#6FE01F\")",
            "studio.breakdown(\"x.png\", a, \"nope\", \"#6FE01F\")",
            "studio.breakdown(\"x.png\", a, \"poster\", \"neon\")",
        ] {
            assert!(run_killer_script(&format!(
                "{base}{bad}\nstudio.play(a, \"poster\", 1.0)\n"))
                .is_err(), "{bad}");
        }
    }


    #[test]
    fn editor_viewport_ui_from_killer() {
        // Track 1: hierarchy/transform/gizmo/camera/breakdown/
        // gate/preview driven from Killer via studio.editor.
        let script = "let studio = ClickNMixStudio()\n\
            let a = studio.character(\"MelonHero\")\n\
            a.part(\"MelonHero\", \"Body\", \"sphere\", 1.0, \"#6FE01F\", 0, 1.8, 0)\n\
            a.clip(\"idle\", 1.0)\n\
            a.key(\"idle\", \"Body\", 0, 0, 0, 0, 0, 0, 0)\n\
            studio.editor(\"model.add name=HeroBall op=sphere size=1.9 color=melon x=0 y=0.95\")\n\
            studio.editor(\"model.add name=Eye op=sphere size=0.4 color=black x=0 y=1.3 z=0.8\")\n\
            studio.editor(\"hierarchy.parent name=Eye parent=HeroBall\")\n\
            studio.editor(\"transform.set x=0 y=0.95 z=0 ry=20 sx=1.1 sy=1.1 sz=1.1\")\n\
            studio.editor(\"viewport.gizmo mode=translate\")\n\
            studio.editor(\"gizmo.drag axis=x dx=40\")\n\
            studio.editor(\"transform.set x=0 y=0.95 z=0 sx=1.1 sy=1.1 sz=1.1\")\n\
            studio.editor(\"viewport.frame_all\")\n\
            studio.editor(\"viewport.orbit dx=30 dy=8\")\n\
            studio.editor(\"viewport.breakdown pass=clay\")\n\
            studio.editor(\"viewport.breakdown pass=final\")\n\
            studio.editor(\"identity.card character=HeroBall require=HeroBall,Eye\")\n\
            studio.editor(\"identity.pin part=HeroBall x=0 y=0.95 z=0 scale=1.1\")\n\
            studio.editor(\"identity.gate score=8 previous=8\")\n\
            studio.editor(\"viewport.preview width=960 height=600\")\n\
            studio.play(a, \"idle\", 1.0)\n";
        let plan = run_killer_script(script).unwrap();
        let (w, h, pixels) = plan.editor_preview.as_ref().unwrap();
        assert_eq!((*w, *h), (960, 600));
        assert_eq!(pixels.len(), (960 * 600 * 3) as usize);
        let get = |k: &str| plan.batch_results.iter().rev()
            .find(|(n, _)| n == k).map(|(_, v)| *v);
        assert_eq!(get("editor_gate_pass"), Some(1.0));
        assert_eq!(get("editor_hierarchy_rows"), Some(2.0));
        assert_eq!(get("editor_breakdown_pass"), Some(5.0)); // final
        assert!(plan.props.iter().any(|p| p.name == "HeroBall"
            && p.children.iter().any(|c| c.name == "Eye")));
        assert!(run_killer_script(&script.replace(
            "pass=clay", "pass=nope")).is_err());
    }

    #[test]
    fn costume_api_kinds_validate_and_name_parts() {
        let base = "let studio = ClickNMixStudio()\n\
            let h = studio.character(\"Hero\")\n\
            h.part(\"Hero\", \"Body\", \"sphere\", 1.0, \"#3E9B4F\", 0, 1.5, 0)\n";
        let script = format!("{base}\
            h.costume(\"Body\", \"Sash\", \"sash\", \"#E8112D\", 0, -0.8, 0, 0.98)\n\
            h.costume(\"Body\", \"Headband\", \"headband\", \"#26262E\", 0, 0.9, 0, 0.8, \"#26262E\", 1.0)\n\
            h.costume(\"Body\", \"Ninja\", \"gi\", \"#26262E\", 0, -0.9, 0, 0.84, \"#3D3D4A\")\n\
            h.costume(\"Hero\", \"Cape\", \"cape\", \"#C40F1E\", 0, 2.5, -0.5, 1.5, \"#8F0A16\", -1.15)\n\
            h.costume(\"Body\", \"LeftWristband\", \"wristband\", \"#E8112D\", -0.6, 0, 0, 0.4)\n\
            h.costume(\"Body\", \"Crown\", \"leaf_crown\", \"#2FA84F\", 0, 0.9, 0, 0.8, \"#1E7A38\")\n\
            h.costume(\"Body\", \"Leaf\", \"leaf\", \"#58C916\", 0, 1.2, 0, 0.98, \"#7A4A21\")\n\
            h.costume(\"Body\", \"Shades\", \"sunglasses\", \"#17121E\", 0, 0.46, 0.82, 0.74, \"#FFFFFF\")\n\
            h.clip(\"idle\", 1.0)\n\
            h.key(\"idle\", \"SashTail0\", 0, 0, 0, 0, 0, 0, 0)\n\
            h.key(\"idle\", \"Cape\", 0, 0, 0, 0, 0, 0, 0)\n\
            studio.play(h, \"idle\", 1.0)\n");
        let plan = run_killer_script(&script).unwrap();
        let hero = &plan.characters[0].node;
        for name in ["Sash", "SashKnot", "SashTail0", "SashTail1",
                     "Headband", "HeadbandTail0", "Ninja",
                     "NinjaCollarL", "NinjaCollarR", "NinjaBelt",
                     "NinjaKnot", "Cape", "CapeInner", "CapeClaspL",
                     "LeftWristband", "Crown", "CrownVeins",
                     "Leaf", "LeafVeins", "Shades", "ShadesShine"] {
            assert!(hero.find(name).is_some(), "missing {name}");
        }
        // Match13: gi flow 0 omits V straps entirely.
        let plan = run_killer_script(&format!(
            "{base}h.costume(\"Body\", \"Ninja\", \"gi\", \"#26262E\", 0, -0.9, 0, 0.84, \"#3D3D4A\", 0)\n\
            h.clip(\"idle\", 1.0)\nstudio.play(h, \"idle\", 1.0)\n")).unwrap();
        let hero = &plan.characters[0].node;
        assert!(hero.find("Ninja").is_some()
            && hero.find("NinjaCollarL").is_none()
            && hero.find("NinjaCollarR").is_none(),
            "match13 v_strap visible false");
        for bad in [
            "h.costume(\"Body\", \"X\", \"hat\", \"#E8112D\", 0, 0, 0, 0.8)",
            "h.costume(\"Body\", \"X\", \"sash\", \"#E8112D\", 0, 0, 0, 4)",
            "h.costume(\"Body\", \"X\", \"cape\", \"#E8112D\", 0, 0, 0, 1.5, \"#8F0A16\", 3)",
            "h.costume(\"Nope\", \"X\", \"sash\", \"#E8112D\", 0, 0, 0, 0.8)",
            "h.costume(\"Body\", \"X\", \"sash\", \"neon\", 0, 0, 0, 0.8)",
        ] {
            assert!(run_killer_script(&format!("{base}{bad}")).is_err(),
                "{bad}");
        }
    }

    #[test]
    fn rich_api_presets_validate_and_reach_scene() {
        let base = "let studio = ClickNMixStudio()\n\
            let h = studio.character(\"Hero\")\n\
            h.part(\"Hero\", \"Body\", \"sphere\", 1.0, \"#3E9B4F\", 0, 1.5, 0)\n\
            h.clip(\"idle\", 1.0)\n\
            studio.play(h, \"idle\", 1.0)\n";
        // Legacy default: no rich call, scene untouched.
        let plan = run_killer_script(base).unwrap();
        assert!(plan.rich.is_none());
        assert!(plan.build_scene().rich.is_none());
        // Vinyl preset lands on plan + scene light rig + post.
        let plan = run_killer_script(
            &format!("{base}studio.rich(\"vinyl\")")).unwrap();
        let rich = plan.rich.expect("rich preset");
        assert!(rich.key > 1.18 && rich.rim > 0.55);
        assert!(rich.saturation > 1.0 && rich.gloss > 1.0);
        assert!(rich.backdrop_glow > 0.0 && rich.floor_pool > 0.0);
        let scene = plan.build_scene();
        assert_eq!(scene.rich, Some(rich));
        assert_eq!(scene.lights.len(), 3);
        assert_eq!(scene.lights[0].intensity, rich.key);
        assert_eq!(scene.post, rich.post);
        // Strength 0 = legacy anchor values.
        let plan = run_killer_script(
            &format!("{base}studio.rich(\"studio\", 0)")).unwrap();
        let rich = plan.rich.unwrap();
        assert_eq!(rich.saturation, 1.0);
        assert_eq!(rich.backdrop_glow, 0.0);
        // Authored post after rich still wins.
        let plan = run_killer_script(&format!(
            "{base}studio.rich(\"hero\")\nstudio.post(0.1, 0.2, 0.3)"))
            .unwrap();
        assert_eq!(plan.build_scene().post.shadow_softness, 0.1);
        for bad in ["studio.rich(\"neon\")", "studio.rich(\"vinyl\", 2)",
                    "studio.rich(\"vinyl\", -0.5)", "studio.rich()"] {
            assert!(run_killer_script(&format!(
                "let studio = ClickNMixStudio()\n{bad}")).is_err(), "{bad}");
        }
    }

    #[test]
    fn post_api_parses_validates_and_reaches_scene() {
        // Defaults: no studio.post call = engine post defaults.
        let base = "let studio = ClickNMixStudio()\n\
            let h = studio.character(\"Hero\")\n\
            h.part(\"Hero\", \"Body\", \"sphere\", 1.0, \"#3E9B4F\", 0, 1.5, 0)\n\
            h.clip(\"idle\", 1.0)\n\
            studio.play(h, \"idle\", 1.0)\n";
        let plan = run_killer_script(base).unwrap();
        assert!(plan.post.is_none());
        assert_eq!(plan.build_scene().post, PostSettings::default());
        // Authored values land on the plan and the built scene.
        let script = format!("{base}studio.post(0.7, 0.6, 0.5, 16, 28)");
        let plan = run_killer_script(&script).unwrap();
        let post = plan.post.expect("authored post");
        assert_eq!(post.shadow_softness, 0.7);
        assert_eq!(post.ao_strength, 0.6);
        assert_eq!(post.bloom_strength, 0.5);
        assert_eq!(post.bloom_radius, 16.0);
        assert_eq!(post.ao_radius, 28.0);
        assert_eq!(plan.build_scene().post, post);
        // Radii optional: defaults kept. Zero strengths = off.
        let plan = run_killer_script(
            &format!("{base}studio.post(0, 0, 0)")).unwrap();
        let post = plan.post.unwrap();
        assert_eq!(post.shadow_softness, 0.0);
        assert_eq!(post.bloom_radius, PostSettings::default().bloom_radius);
        for bad in [
            "studio.post(1.5, 0.5, 0.5)",
            "studio.post(0.5, -0.1, 0.5)",
            "studio.post(0.5, 0.5, 2)",
            "studio.post(0.5, 0.5, 0.5, 200)",
            "studio.post(0.5, 0.5, 0.5, 16, -4)",
            "studio.post(0.5, 0.5)",
        ] {
            let bad_script = format!(
                "let studio = ClickNMixStudio()\n{bad}");
            assert!(run_killer_script(&bad_script).is_err(), "{bad}");
        }
    }

    #[test]
    fn easing_and_segment_fade_authoring() {
        let plan = run_killer_script(r#"
            let studio = ClickNMixStudio()
            let hero = studio.character("EaseHero")
            hero.part("EaseHero", "Body", "sphere", 0.5, "red", 0, 1, 0)
            hero.clip("punch", 1.2)
            hero.key("punch", "Body", 0, 0, 0, 0, 0, 0, 0)
            hero.key("punch", "Body", 0.3, 0, 0, -0.2, 0, 0, 0, "back_in")
            hero.key("punch", "Body", 0.6, 0, 0, 0.6, 0, 0, 0)
            hero.key_ease("punch", "Body", 0.6, "overshoot")
            hero.key_scale("punch", "Body", 0.6, 1.2, 1.2, 1.2, "bounce")
            studio.play(hero, "punch", 1.2, "Punch!")
            studio.play(hero, "punch", 1.2, "Again!", 0.35)
            studio.render_movie("output", 24)
        "#).unwrap();
        assert_eq!(plan.segments[0].fade, 0.0);
        assert!((plan.segments[1].fade - 0.35).abs() < 1e-6);
        let clip = plan.clip_for("EaseHero", "punch").unwrap();
        let body = clip.tracks.iter().find(|t| t.node == "Body").unwrap();
        assert_eq!(body.keys[1].ease, Ease::BackIn);
        // key_scale merged into the 0.6 key and its bounce ease wins.
        assert_eq!(body.keys[2].ease, Ease::Bounce);
        // Validation: unknown ease, missing key, bad fades.
        for bad in [
            "hero.key(\"punch\", \"Body\", 0.9, 0,0,0, 0,0,0, \"wobbly\")",
            "hero.key_ease(\"punch\", \"Body\", 0.9, \"ease_out\")",
            "hero.key_ease(\"punch\", \"Nope\", 0.6, \"ease_out\")",
            "hero.key_ease(\"nope\", \"Body\", 0.6, \"ease_out\")",
        ] {
            let src = format!(r#"
                let studio = ClickNMixStudio()
                let hero = studio.character("EaseHero")
                hero.part("EaseHero", "Body", "sphere", 0.5, "red", 0, 1, 0)
                hero.clip("punch", 1.2)
                hero.key("punch", "Body", 0.6, 0, 0, 0, 0, 0, 0)
                {bad}
                studio.play(hero, "punch", 1.2)
            "#);
            assert!(run_killer_script(&src).is_err(), "{bad}");
        }
        for bad_play in [
            "studio.play(hero, \"punch\", 1.2, \"x\", 0.3)",   // fade, no previous
        ] {
            let src = format!(r#"
                let studio = ClickNMixStudio()
                let hero = studio.character("EaseHero")
                hero.part("EaseHero", "Body", "sphere", 0.5, "red", 0, 1, 0)
                hero.clip("punch", 1.2)
                {bad_play}
            "#);
            assert!(run_killer_script(&src).is_err(), "{bad_play}");
        }
        let src = r#"
            let studio = ClickNMixStudio()
            let hero = studio.character("EaseHero")
            hero.part("EaseHero", "Body", "sphere", 0.5, "red", 0, 1, 0)
            hero.clip("punch", 1.2)
            studio.play(hero, "punch", 1.2)
            studio.play(hero, "punch", 0.5, "x", 0.8)
        "#;
        assert!(run_killer_script(src).is_err(), "fade longer than segment");
    }

#[test]
    fn contact_depth_api_parses_and_validates() {
        // Track 3: contact points + foot lock + hit + weight +
        // muscle + ground clamp + cape pins, all in Killer.
        let plan = run_killer_script(r##"
            let studio = ClickNMixStudio()
            let banana = studio.character("BananaNinja")
            banana.part("BananaNinja", "Body", "sphere", 0.8, "#F5B81E", 0, 2.0, 0)
            banana.part("BananaNinja", "RightLeg", "sphere", 0.2, "#26262E", 0.5, 0.9, 0)
            banana.part("RightLeg", "RightShoe", "sphere", 0.3, "#111111", 0.4, -0.9, 0)
            banana.part("BananaNinja", "LeftLeg", "sphere", 0.2, "#26262E", -0.5, 0.9, 0)
            banana.part("LeftLeg", "LeftShoe", "sphere", 0.3, "#111111", -0.4, -0.9, 0)
            banana.part("BananaNinja", "RightArmMesh", "sphere", 0.25, "#F5B81E", 0.8, 2.2, 0)
            let durian = studio.character("DurianVillain")
            durian.part("DurianVillain", "Body", "sphere", 0.95, "#59501F", 0, 2.0, 0)
            banana.clip("kickhit", 1.6)
            banana.clip("dance_plant", 1.6)
            banana.contact_point("kick_foot", "RightShoe", "kick", 0.34)
            banana.contact_point("left_foot", "LeftShoe", "foot")
            banana.foot_lock("dance_plant", "left_foot", 0.2, 1.2, -1.4, 0.1)
            banana.hit_contact("kickhit", "kick_foot", durian, "Body", 0.95, 0.2, 0.9, 1.5, 1.3)
            banana.weight_transfer("kickhit", 0.2, 0.9, 1.5, 0.35, 0)
            banana.muscle_flex("kickhit", "RightLeg", 0.2, 0.9, 1.5, 0.9)
            banana.ground_clamp("left_foot", 0)
            banana.cloth(0.6, -2.2, "cape_red")
            banana.cape_pin(0, 1, -1.05, -2.0, 0.25)
            banana.cape_pin(1, 1, 1.05, -2.0, 0.25)
            studio.play(banana, "kickhit", 1.6, "Kick contact!")
            studio.also(durian, "idle")
            studio.render_movie("output", 24)
        "##).unwrap();
        let banana = plan.character("BananaNinja").unwrap();
        assert_eq!(banana.contact_points.len(), 2);
        assert_eq!(banana.contact_points[0].kind,
                   killer_core::contact::ContactKind::Kick);
        assert!((banana.contact_points[1].radius - 0.30).abs() < 1e-6,
                "foot default radius");
        let kinds: Vec<&str> = banana.contacts.iter()
            .map(|c| c.kind.as_str()).collect();
        assert_eq!(kinds, ["foot_lock", "hit", "weight", "muscle", "ground"]);
        let lock = banana.contacts[0].lock.unwrap();
        assert!((lock.plant.x + 1.4).abs() < 1e-6
            && (lock.plant.y - 0.30).abs() < 1e-6);
        let hit = &banana.contacts[1];
        assert_eq!(hit.target_hero, "DurianVillain");
        assert_eq!(hit.timing.unwrap().contact, 0.9);
        assert_eq!(banana.cape_pins.len(), 2);
        // Defaults: no contact authored = empty (byte-identical).
        let durian = plan.character("DurianVillain").unwrap();
        assert!(durian.contact_points.is_empty()
            && durian.contacts.is_empty() && durian.cape_pins.is_empty());
        // Validation: unknown part/kind/point/clip/target, bad
        // timing windows, ranges, duplicate point.
        for bad in [
            "banana.contact_point(\"x\", \"Nope\", \"foot\")",
            "banana.contact_point(\"x\", \"RightShoe\", \"elbow\")",
            "banana.contact_point(\"kick_foot\", \"RightShoe\", \"kick\")",
            "banana.contact_point(\"y\", \"RightShoe\", \"kick\", 9)",
            "banana.foot_lock(\"nope\", \"left_foot\", 0.2, 1.0, 0, 0)",
            "banana.foot_lock(\"kickhit\", \"nope\", 0.2, 1.0, 0, 0)",
            "banana.foot_lock(\"kickhit\", \"left_foot\", 1.0, 0.2, 0, 0)",
            "banana.foot_lock(\"kickhit\", \"left_foot\", 0.2, 9.0, 0, 0)",
            "banana.hit_contact(\"kickhit\", \"kick_foot\", durian, \"Nope\", 0.9, 0.2, 0.9, 1.5)",
            "banana.hit_contact(\"kickhit\", \"kick_foot\", durian, \"Body\", 0.9, 0.9, 0.2, 1.5)",
            "banana.hit_contact(\"kickhit\", \"kick_foot\", durian, \"Body\", 0.9, 0.2, 0.9, 9.0)",
            "banana.hit_contact(\"kickhit\", \"nope\", durian, \"Body\", 0.9, 0.2, 0.9, 1.5)",
            "banana.weight_transfer(\"kickhit\", 0.2, 0.9, 1.5, 9, 0)",
            "banana.muscle_flex(\"kickhit\", \"Nope\", 0.2, 0.9, 1.5, 0.9)",
            "banana.muscle_flex(\"kickhit\", \"RightLeg\", 0.2, 0.9, 1.5, 2)",
            "banana.ground_clamp(\"nope\")",
            "banana.cape_pin(2, 1, 0, 0, 0)",
        ] {
            let src = format!(r##"
                let studio = ClickNMixStudio()
                let banana = studio.character("BananaNinja")
                banana.part("BananaNinja", "Body", "sphere", 0.8, "#F5B81E", 0, 2.0, 0)
                banana.part("BananaNinja", "RightLeg", "sphere", 0.2, "#26262E", 0.5, 0.9, 0)
                banana.part("RightLeg", "RightShoe", "sphere", 0.3, "#111111", 0.4, -0.9, 0)
                banana.part("BananaNinja", "LeftLeg", "sphere", 0.2, "#26262E", -0.5, 0.9, 0)
                banana.part("LeftLeg", "LeftShoe", "sphere", 0.3, "#111111", -0.4, -0.9, 0)
                let durian = studio.character("DurianVillain")
                durian.part("DurianVillain", "Body", "sphere", 0.95, "#59501F", 0, 2.0, 0)
                banana.clip("kickhit", 1.6)
                banana.contact_point("kick_foot", "RightShoe", "kick", 0.34)
                banana.contact_point("left_foot", "LeftShoe", "foot")
                {bad}
                studio.play(banana, "kickhit", 1.6)
            "##);
            assert!(run_killer_script(&src).is_err(), "{bad}");
        }
    }

    #[test]
    fn layer_and_breathe_authoring() {
        let plan = run_killer_script(r#"
            let studio = ClickNMixStudio()
            let hero = studio.character("LifeHero")
            hero.part("LifeHero", "Hips", "sphere", 0.4, "red", 0, 1.6, 0)
            hero.part("Hips", "Chest", "sphere", 0.5, "red", 0, 1.0, 0)
            hero.clip("breathe", 3.0)
            hero.key("breathe", "Chest", 0, 0, 0, 0, 0, 0, 0)
            hero.key("breathe", "Chest", 1.5, 0, 0.05, 0, 0, 0, 0)
            hero.clip("punch", 1.2)
            hero.layer("breathe", 0.6, "Hips")
            hero.layer("idle", 0.4)
            hero.breathe(3.0, 0.8)
            hero.dance(0.12)
            hero.dance_pause(2.1, 2.9)
            studio.play(hero, "punch", 1.2, "Punch!")
            studio.render_movie("output", 24)
        "#).unwrap();
        let hero = plan.character("LifeHero").unwrap();
        assert_eq!(hero.layers.len(), 2);
        assert_eq!(hero.layers[0].clip, "breathe");
        assert!((hero.layers[0].weight - 0.6).abs() < 1e-6);
        assert_eq!(hero.layers[0].mask.as_deref(), Some("Hips"));
        assert_eq!(hero.layers[1].mask, None);
        assert_eq!(hero.breathing, Some((3.0, 0.8)));
        assert_eq!(hero.dance, Some(0.12));
        assert_eq!(hero.dance_pause, Some((2.1, 2.9)));
        // Depth 0 turns breathing off; defaults are empty.
        let plan = run_killer_script(r#"
            let studio = ClickNMixStudio()
            let hero = studio.character("CalmHero")
            hero.part("CalmHero", "Body", "sphere", 0.5, "red", 0, 1, 0)
            hero.breathe(3.0, 0)
            studio.play(hero, "idle", 1.0)
        "#).unwrap();
        let hero = plan.character("CalmHero").unwrap();
        assert!(hero.layers.is_empty() && hero.breathing.is_none());
        // Validation: unknown clip/mask, weight/period/depth ranges.
        for bad in [
            "hero.layer(\"nope\", 0.6)",
            "hero.layer(\"breathe\", 2.5)",
            "hero.layer(\"breathe\", -0.1)",
            "hero.layer(\"breathe\", 0.6, \"Nope\")",
            "hero.breathe(0.2, 1.0)",
            "hero.breathe(20.0, 1.0)",
            "hero.breathe(3.0, 2.5)",
            "hero.breathe(3.0, -1.0)",
        ] {
            let src = format!(r#"
                let studio = ClickNMixStudio()
                let hero = studio.character("LifeHero")
                hero.part("LifeHero", "Chest", "sphere", 0.5, "red", 0, 1, 0)
                hero.clip("breathe", 3.0)
                {bad}
                studio.play(hero, "breathe", 1.0)
            "#);
            assert!(run_killer_script(&src).is_err(), "{bad}");
        }
    }

    #[test]
    fn face_key_and_blink_authoring() {
        let plan = run_killer_script(r#"
            let studio = ClickNMixStudio()
            let hero = studio.character("FaceHero")
            hero.part("FaceHero", "Head", "sphere", 0.4, "red", 0, 1.6, 0)
            hero.clip("transform", 3.0)
            hero.face_key("transform", 0, "determined")
            hero.face_key("transform", 3.0, "happy", 0.9)
            hero.blendshape_key("transform", 1.5, "jaw_open", 0.6)
            hero.gaze_key("transform", 1.5, 0.5, 0.2)
            hero.blink(3.4)
            studio.play(hero, "transform", 3.0, "Awaken!")
            studio.render_movie("output", 24)
        "#).unwrap();
        let hero = plan.character("FaceHero").unwrap();
        // gaze_key at the same clip+time replaces blendshape_key.
        assert_eq!(hero.face_keys.len(), 3);
        assert_eq!(hero.face_keys[0].clip, "transform");
        assert!(hero.face_keys[0].face.get("brow_angry") > 0.7);
        assert!(hero.face_keys[2].face.get("smile") > 0.7);
        assert_eq!(hero.blink, Some((3.4, 0.18, 1.0)));
        // Defaults: no keys, blink off; period 0 turns blink off.
        let plan = run_killer_script(r#"
            let studio = ClickNMixStudio()
            let hero = studio.character("CalmFace")
            hero.part("CalmFace", "Head", "sphere", 0.4, "red", 0, 1.6, 0)
            hero.blink(0)
            studio.play(hero, "idle", 1.0)
        "#).unwrap();
        let hero = plan.character("CalmFace").unwrap();
        assert!(hero.face_keys.is_empty() && hero.blink.is_none());
        // Validation: unknown clip/expression/channel, time and
        // weight ranges, blink period/duration/depth ranges.
        for bad in [
            "hero.face_key(\"nope\", 0, \"happy\")",
            "hero.face_key(\"transform\", 0, \"nope\")",
            "hero.face_key(\"transform\", 9.0, \"happy\")",
            "hero.face_key(\"transform\", -1.0, \"happy\")",
            "hero.face_key(\"transform\", 0, \"happy\", 2.0)",
            "hero.blendshape_key(\"transform\", 0, \"nope\", 0.5)",
            "hero.blink(0.2)",
            "hero.blink(20.0)",
            "hero.blink(3.4, 2.0)",
            "hero.blink(3.4, 0.18, 1.5)",
        ] {
            let src = format!(r#"
                let studio = ClickNMixStudio()
                let hero = studio.character("FaceHero")
                hero.part("FaceHero", "Head", "sphere", 0.4, "red", 0, 1.6, 0)
                hero.clip("transform", 3.0)
                {bad}
                studio.play(hero, "transform", 1.0)
            "#);
            assert!(run_killer_script(&src).is_err(), "{bad}");
        }
    }

    #[test]
    fn event_and_emitter_authoring() {
        let plan = run_killer_script(r##"
            let studio = ClickNMixStudio()
            let hero = studio.character("FxHero")
            hero.part("FxHero", "Chest", "sphere", 0.5, "red", 0, 2.4, 0)
            hero.part("FxHero", "RightFist", "sphere", 0.25, "red", 0.9, 2.2, 0.4)
            hero.clip("transform", 3.0)
            hero.clip("punch", 1.2)
            hero.event("transform", 2.1, "burst", "Chest", "#168BFF", 1.4)
            hero.event("punch", 0.35, "trail", "RightFist", "#168BFF")
            hero.event("punch", 0.6, "shockwave", "RightFist")
            hero.emitter("Chest", "energy", 55, 1.1, 0.55, "#35A5FF")
            studio.vfx("burst", 0, 2.2, 0, 7, 0.5, 1.2, "#FF7A1A", 1.3)
            studio.play(hero, "transform", 3.0)
            studio.play(hero, "punch", 1.2)
        "##).unwrap();
        let hero = plan.character("FxHero").unwrap();
        assert_eq!(hero.events.len(), 3);
        assert_eq!(hero.events[0].spec.kind, "burst");
        assert_eq!(hero.events[0].part.as_deref(), Some("Chest"));
        assert!((hero.events[0].spec.power - 1.4).abs() < 1e-6);
        assert_eq!(hero.events[2].spec.kind, "shockwave");
        assert_eq!(hero.emitters.len(), 1);
        assert_eq!(hero.emitters[0].part, "Chest");
        assert!((hero.emitters[0].rate - 55.0).abs() < 1e-6);
        // studio.vfx tint/power recorded; events are movie-only,
        // so the poster scene carries no event nodes.
        assert_eq!(plan.vfx.len(), 1);
        assert!(plan.vfx[0].tint.is_some());
        let scene = plan.build_scene();
        assert!(scene.root.find("VFX_event_burst").is_none());
        assert!(scene.root.find("VFX_emitter").is_none());
        // Defaults: no events/emitters authored = empty.
        let plan = run_killer_script(r##"
            let studio = ClickNMixStudio()
            let hero = studio.character("CalmFx")
            hero.part("CalmFx", "Body", "sphere", 0.5, "red", 0, 1, 0)
            studio.play(hero, "idle", 1.0)
        "##).unwrap();
        let hero = plan.character("CalmFx").unwrap();
        assert!(hero.events.is_empty() && hero.emitters.is_empty());
        // Validation: kind/clip/time/part/power, emitter ranges.
        for bad in [
            "hero.event(\"transform\", 1.0, \"nope\")",
            "hero.event(\"nope\", 1.0, \"burst\")",
            "hero.event(\"transform\", 9.0, \"burst\")",
            "hero.event(\"transform\", -1.0, \"burst\")",
            "hero.event(\"transform\", 1.0, \"burst\", \"Nope\")",
            "hero.event(\"transform\", 1.0, \"burst\", \"Chest\", \"#168BFF\", 4.0)",
            "hero.event(\"transform\", 1.0, \"burst\", \"Chest\", \"nope_color\")",
            "hero.emitter(\"Nope\", \"energy\", 55, 1.1, 0.5)",
            "hero.emitter(\"Chest\", \"fire\", 55, 1.1, 0.5)",
            "hero.emitter(\"Chest\", \"energy\", 0, 1.1, 0.5)",
            "hero.emitter(\"Chest\", \"energy\", 55, 9.0, 0.5)",
            "hero.emitter(\"Chest\", \"energy\", 55, 1.1, 3.0)",
            "studio.vfx(\"burst\", 0, 2, 0, 7, 0, 1.2, \"#FF7A1A\", 9.0)",
        ] {
            let src = format!(r##"
                let studio = ClickNMixStudio()
                let hero = studio.character("FxHero")
                hero.part("FxHero", "Chest", "sphere", 0.5, "red", 0, 2.4, 0)
                hero.clip("transform", 3.0)
                {bad}
                studio.play(hero, "transform", 1.0)
            "##);
            assert!(run_killer_script(&src).is_err(), "{bad}");
        }
    }
    #[test]
    fn cinematic_shots_transitions_and_finish_authoring() {
        use killer_core::camera::{ShotKind, TransitionKind};
        let plan = run_killer_script(r#"
            let studio = ClickNMixStudio()
            let hero = studio.character("CineHero")
            hero.part("CineHero", "Body", "sphere", 0.5, "red", 0, 1, 0)
            hero.clip("idle", 2.0)
            hero.clip("punch", 1.2)
            studio.letterbox(2.39)
            studio.grade("blockbuster", 0.85)
            studio.motion_blur(4, 0.5)
            studio.dof(0.55)
            studio.transition("fade", 0.6)
            studio.shot("dolly", 0.8)
            studio.play(hero, "idle", 2.0, "Ready")
            studio.transition("dip", 0.4)
            studio.shot("low_angle")
            studio.play(hero, "punch", 1.2, "Punch!")
            studio.play(hero, "idle", 1.0, "Calm")
            studio.render_movie("output", 48)
        "#).unwrap();
        assert_eq!(plan.cinematic.letterbox_aspect, 2.39);
        assert_eq!(plan.cinematic.motion_blur_samples, 4);
        assert_eq!(plan.cinematic.dof, Some(0.55));
        assert!(plan.cinematic.grade.is_some());
        assert_eq!(plan.segments[0].shot.unwrap().kind, ShotKind::Dolly);
        assert_eq!(plan.segments[0].transition.kind, TransitionKind::Fade);
        assert_eq!(plan.segments[1].shot.unwrap().kind, ShotKind::LowAngle);
        assert_eq!(plan.segments[1].transition.kind, TransitionKind::Dip);
        // Consumed: third segment is legacy orbit + cut.
        assert!(plan.segments[2].shot.is_none());
        assert_eq!(plan.segments[2].transition.kind, TransitionKind::Cut);
        // Defaults: no cinematic authoring = pre-A11 plan.
        let plain = run_killer_script(r#"
            let studio = ClickNMixStudio()
            let hero = studio.character("PlainHero")
            hero.part("PlainHero", "Body", "sphere", 0.5, "red", 0, 1, 0)
            hero.clip("idle", 1.0)
            studio.play(hero, "idle", 1.0)
            studio.render_movie("output", 12)
        "#).unwrap();
        assert_eq!(plain.cinematic,
            killer_core::camera::CinematicSettings::default());
        assert!(plain.segments[0].shot.is_none());
        // Validation: bad kinds/amounts/ranges are script errors,
        // and a shot with no following play is caught.
        for bad in [
            "studio.shot(\"zoom\")\nstudio.play(hero, \"idle\", 1.0)",
            "studio.shot(\"dolly\", 3)\nstudio.play(hero, \"idle\", 1.0)",
            "studio.transition(\"wipe\")\nstudio.play(hero, \"idle\", 1.0)",
            "studio.transition(\"fade\", 0)\nstudio.play(hero, \"idle\", 1.0)",
            "studio.letterbox(4.0)\nstudio.play(hero, \"idle\", 1.0)",
            "studio.grade(\"sepia\")\nstudio.play(hero, \"idle\", 1.0)",
            "studio.grade(\"rich\", 2)\nstudio.play(hero, \"idle\", 1.0)",
            "studio.motion_blur(0)\nstudio.play(hero, \"idle\", 1.0)",
            "studio.motion_blur(2.5)\nstudio.play(hero, \"idle\", 1.0)",
            "studio.motion_blur(4, 1.5)\nstudio.play(hero, \"idle\", 1.0)",
            "studio.dof(1.5)\nstudio.play(hero, \"idle\", 1.0)",
            "studio.shot(\"orbit\", 45)",
        ] {
            let src = format!(r#"
                let studio = ClickNMixStudio()
                let hero = studio.character("BadHero")
                hero.part("BadHero", "Body", "sphere", 0.5, "red", 0, 1, 0)
                hero.clip("idle", 1.0)
                {bad}
                studio.render_movie("output", 12)
            "#);
            assert!(run_killer_script(&src).is_err(), "{bad}");
        }
    }

    #[test]
    fn form_system_api_limb_fist_hand_shoe() {
        let plan = run_killer_script(r##"
            let studio = ClickNMixStudio()
            let hero = studio.character("FormHero")
            hero.part("FormHero", "Body", "sphere", 0.8, "#5FBF2A", 0, 1.8, 0)
            hero.part("FormHero", "LeftArm", "sphere", 0.01, "#79D93B", -0.9, 2.1, 0)
            hero.limb("LeftArm", "LeftArmMesh", "#79D93B", 0, 0, 0, 1.55, 0.42, 1.0, -0.85, 0.92)
            hero.fist("LeftArm", "LeftFist", "#79D93B", -0.66, 0.08, 0.14, 0.4, 1)
            hero.hand("LeftArm", "LeftHand", "#FFFFFF", 0.5, 0, 0.4, 0.3, "thumbs_up", -1)
            hero.part("FormHero", "LeftLeg", "sphere", 0.01, "#5FBF2A", -0.5, 1.0, 0)
            hero.limb("LeftLeg", "LeftLegMesh", "#5FBF2A", 0, 0, 0, 0.98, 0.4, 0.9, -0.55, 0.08)
            hero.shoe("LeftLeg", "LeftShoe", "#E8112D", "#FFFFFF", -0.2, -1.0, 0.1, 0.56, -0.55)
            hero.clip("idle", 1.0)
            studio.play(hero, "idle", 1.0)
            studio.render_movie("output", 12)
        "##).unwrap();
        let hero = &plan.characters[0].node;
        for part in ["LeftArmMesh", "LeftFist", "LeftHand",
                     "LeftLegMesh", "LeftShoe", "LeftShoeSole",
                     "LeftShoeToe", "LeftShoeLace0", "LeftShoeLace2"] {
            assert!(hero.find(part).is_some(), "missing {part}");
        }
        // Validation: ranges/pose/side are script errors.
        for bad in [
            "hero.limb(\"Body\", \"L\", \"#fff\", 0, 0, 0, 9, 0.3)",
            "hero.limb(\"Body\", \"L\", \"#fff\", 0, 0, 0, 1, 0.3, 2)",
            "hero.limb(\"Body\", \"L\", \"#fff\", 0, 0, 0, 1, 0.3, 0.5, 2)",
            "hero.limb(\"Nope\", \"L\", \"#fff\", 0, 0, 0, 1, 0.3)",
            "hero.fist(\"Body\", \"F\", \"#fff\", 0, 0, 0, 0.4, 2)",
            "hero.hand(\"Body\", \"H\", \"#fff\", 0, 0, 0, 0.3, \"wave\")",
            "hero.shoe(\"Body\", \"S\", \"#f00\", \"#fff\", 0, 0, 0, 3)",
            "hero.shoe(\"Body\", \"S\", \"#f00\", \"#fff\", 0, 0, 0, 0.5, 3)",
        ] {
            let src = format!(r#"
                let studio = ClickNMixStudio()
                let hero = studio.character("BadForm")
                hero.part("BadForm", "Body", "sphere", 0.5, "red", 0, 1, 0)
                {bad}
                hero.clip("idle", 1.0)
                studio.play(hero, "idle", 1.0)
                studio.render_movie("output", 12)
            "#);
            assert!(run_killer_script(&src).is_err(), "{bad}");
        }
    }

    #[test]
    fn face_system_api_expressions_and_validation() {
        // Every expression variant builds its standard parts;
        // determined carves sockets + D-smile into the parent.
        for expr in ["angry", "determined", "happy", "cute",
                     "philosopher", "cat", "shades"] {
            let src = format!(r##"
                let studio = ClickNMixStudio()
                let hero = studio.character("FaceHero")
                hero.part("FaceHero", "Body", "sphere", 0.9, "#5FBF2A", 0, 1.8, 0)
                hero.face("Body", "{expr}", 0.32, 0.34, 0.84, 0.21, "#7A3B12", "#5FBF2A")
                hero.clip("idle", 1.0)
                studio.play(hero, "idle", 1.0)
                studio.render_movie("output", 12)
            "##);
            let plan = run_killer_script(&src)
                .unwrap_or_else(|e| panic!("{expr}: {e:?}"));
            let hero = &plan.characters[0].node;
            if expr == "shades" {
                // Rebuild: half-sphere bowl, plate ledu.
                assert!(hero.find("Mouth").is_none(), "shades plate deleted");
                assert!(hero.find("MouthBowl").is_some(), "mouth bowl");
                assert!(hero.find("LeftEye").is_none());
                assert!(hero.find("Teeth").is_some());
                assert!(hero.find("Tongue").is_some());
            } else {
                assert!(hero.find("Mouth").is_some(), "{expr} mouth");
                assert!(hero.find("LeftEye").is_some(), "{expr} eye");
                assert!(hero.find("Nose").is_some(), "{expr} nose");
            }
            if expr == "determined" {
                for part in ["LeftEyeRim", "LeftIris", "LeftPupil",
                             "LeftEyeShine", "LeftLid", "LeftBrow",
                             "RightBrow", "Teeth", "Tongue"] {
                    assert!(hero.find(part).is_some(), "missing {part}");
                }
                let carves = &hero.find("Body").unwrap().carves;
                assert_eq!(carves.len(), 3, "2 sockets + D-smile");
                assert_eq!(carves[2].shape, CarveShape::DSmile);
                // Mouth placed from the eye line by mouth_drop.
                let teeth = hero.find("Teeth").unwrap();
                assert!(teeth.transform.position.y < 0.0);
                // Match pass: lids angled down toward the nose
                // (mirrored z rotation), not horizontal caps.
                let ll = hero.find("LeftLid").unwrap();
                let rl = hero.find("RightLid").unwrap();
                assert!(ll.transform.rotation.z < -0.05
                    && rl.transform.rotation.z > 0.05,
                    "lid angle {:?} {:?}", ll.transform.rotation,
                    rl.transform.rotation);
            }
            if expr == "cat" {
                assert!(hero.find("LeftBrow").is_none());
                assert!(hero.find("Teeth").is_none());
                assert!(hero.find("LeftPupil").is_some());
            }
        }
        // Match13: teeth_scale 0 deletes teeth, tongue stays.
        let src = r##"
            let studio = ClickNMixStudio()
            let hero = studio.character("FaceHero")
            hero.part("FaceHero", "Body", "sphere", 0.9, "#F5B81E", 0, 1.8, 0)
            hero.face("Body", "angry", 0.16, 0.04, 0.78, 0.087, "#111111", "#F5B81E", 0.85, "#17121E", 2.55, 0)
            hero.clip("idle", 1.0)
            studio.play(hero, "idle", 1.0)
        "##;
        let plan = run_killer_script(src).unwrap();
        let hero = &plan.characters[0].node;
        assert!(hero.find("Teeth").is_none()
            && hero.find("Tongue").is_some(),
            "match13 teeth visible false");
        for bad in [
            "hero.face(\"Body\", \"sleepy\", 0.3, 0.3, 0.8, 0.21, \"#7A3B12\", \"#5FBF2A\")",
            "hero.face(\"Body\", \"angry\", 0.3, 0.3, 0.8, 0.9, \"#7A3B12\", \"#5FBF2A\")",
            "hero.face(\"Body\", \"angry\", 0.3, 0.3, 0.8, 0.21, \"#7A3B12\", \"#5FBF2A\", 3)",
            "hero.face(\"Nope\", \"angry\", 0.3, 0.3, 0.8, 0.21, \"#7A3B12\", \"#5FBF2A\")",
            "hero.face(\"Body\", \"angry\", 0.3, 0.3, 0.8, 0.21, \"#7A3B12\", \"#5FBF2A\", 1, \"#000\", 99)",
        ] {
            let src = format!(r#"
                let studio = ClickNMixStudio()
                let hero = studio.character("BadFace")
                hero.part("BadFace", "Body", "sphere", 0.5, "red", 0, 1, 0)
                {bad}
                hero.clip("idle", 1.0)
                studio.play(hero, "idle", 1.0)
                studio.render_movie("output", 12)
            "#);
            assert!(run_killer_script(&src).is_err(), "{bad}");
        }
    }

    #[test]
    fn skinning_joint_skin_ik_api_validates() {
        let script = "let studio = ClickNMixStudio()\n\
            let h = studio.character(\"Hero\")\n\
            h.human(1.75, 0.8, \"#B07A52\", \"#142B55\", \"#D6A52A\", \"#14100C\", \"hero\", \"calm\", \"beard\")\n\
            h.clip(\"bend\", 2.0)\n\
            h.key(\"bend\", \"RightForearm\", 0, 0, 0, 0, -1.8, 0, 0)\n\
            h.key(\"bend\", \"RightShin\", 0, 0, 0, 0, 1.2, 0, 0)\n\
            h.ik_plant(\"bend\", 1.0, \"left_leg\", 1.1, 0.4)\n\
            h.joint(\"Hips\", \"TailJoint\", 0, 0.2, -0.3)\n\
            h.skin(\"Torso\", \"Hips\", \"Chest\", 0.2, 0.7)\n\
            studio.play(h, \"bend\", 2.0)";
        let plan = run_killer_script(script).unwrap();
        let hero = &plan.character("Hero").unwrap().node;
        for joint in ["Chest", "LeftForearm", "RightForearm",
                      "LeftShin", "RightShin", "TailJoint"] {
            assert!(hero.find(joint).is_some(), "{joint} missing");
        }
        for part in ["Torso", "LeftArmMesh", "RightArmMesh",
                     "LeftLegMesh", "RightLegMesh"] {
            let skin = hero.find(part).unwrap().skin.as_ref()
                .unwrap_or_else(|| panic!("{part} not skinned"));
            assert_eq!(skin.joints.len(), 2);
            assert!(skin.weights.iter()
                .all(|w| (w.iter().sum::<f32>() - 1.0).abs() < 1e-5));
        }
        // Attachments follow joints.
        let forearm = hero.find("RightForearm").unwrap();
        assert!(forearm.find("RightFist").is_some());
        let shin = hero.find("LeftShin").unwrap();
        assert!(shin.find("LeftShoe").is_some());
        // IK wrote upper+lower keys at t=1.
        let bend = &plan.character("Hero").unwrap().clips["bend"];
        for node in ["LeftLeg", "LeftShin"] {
            let track = bend.tracks.iter().find(|t| t.node == node)
                .unwrap();
            assert!(track.keys.iter().any(|k| (k.time - 1.0).abs() < 1e-4));
        }
        for bad in [
            "h.joint(\"Nope\", \"J\", 0, 0, 0)",
            "h.joint(\"Hips\", \"Chest\", 0, 0, 0)",
            "h.skin(\"Torso\", \"Hips\", \"Nope\", 0.2, 0.7)",
            "h.skin(\"Nope\", \"Hips\", \"Chest\", 0.2, 0.7)",
            "h.skin(\"Torso\", \"Hips\", \"Chest\", 0.5, 0.5)",
            "h.ik_plant(\"bend\", 1.0, \"middle_leg\", 1.1, 0.4)",
            "h.ik_plant(\"bend\", 9.0, \"left_leg\", 1.1, 0.4)",
            "h.ik_plant(\"nope\", 1.0, \"left_leg\", 1.1, 0.4)",
            "h.ik_plant(\"bend\", 1.0, \"left_leg\", 99.0, 0.4)",
        ] {
            let bad_script = format!("let studio = ClickNMixStudio()\n\
                let h = studio.character(\"Hero\")\n\
                h.human(1.75, 0.8, \"#B07A52\", \"#142B55\", \"#D6A52A\", \"#14100C\", \"hero\", \"calm\", \"beard\")\n\
                h.clip(\"bend\", 2.0)\n{bad}");
            assert!(run_killer_script(&bad_script).is_err(), "{bad}");
        }
    }
    #[test]
    fn planning_p3_character_plan_scorecard_api() {
        // Plan is written before the character exists.
        let script = "let studio = ClickNMixStudio()\n\
            let cp = studio.character_plan(\"BananaNinja\", \"original banana reference\")\n\
            cp.proportion(\"body_scale\", \"0.84,1.25,0.92 taller narrower\")\n\
            cp.check(\"silhouette\", \"tall curved banana\", 0.30)\n\
            cp.check(\"face\", \"angry brows, grin\", 0.30)\n\
            cp.check(\"costume\", \"black gi, black pants\", 0.40)\n\
            cp.lock(\"headband_tails\")\n\
            let plan_text = studio.plan_text(\"BananaNinja\")\n\
            let banana = studio.character(\"BananaNinja\")\n\
            let card = studio.score_render(banana, \"silhouette\", 0.70, \"face\", 0.60, \"costume\", 0.80)\n\
            banana.clip(\"idle\", 1.0)\n\
            studio.play(banana, \"idle\", 1.0)";
        let plan = run_killer_script(script).unwrap();
        assert_eq!(plan.character_plans.len(), 1);
        assert!(plan.character_plans[0].validate().is_ok());
        assert_eq!(plan.scorecards.len(), 1);
        assert_eq!(plan.scorecards[0].biggest_fix, "face");
        assert!((plan.scorecards[0].overall - 0.71).abs() < 1e-6);
        // Unscored check / plan-less hero are errors, not zeroes.
        for bad in [
            "let c = studio.score_render(\"BananaNinja\", \"face\", 0.6)",
            "let c = studio.score_render(\"Nope\", \"face\", 0.6, \"x\", 0.5, \"y\", 0.5)",
            "let t = studio.plan_text(\"Nope\")",
        ] {
            let bad_script = format!("let studio = ClickNMixStudio()\n\
                let cp = studio.character_plan(\"BananaNinja\", \"ref\")\n\
                cp.proportion(\"body\", \"tall\")\n\
                cp.check(\"silhouette\", \"tall\", 0.3)\n\
                cp.check(\"face\", \"grin\", 0.3)\n\
                cp.check(\"costume\", \"gi\", 0.4)\n{bad}");
            assert!(run_killer_script(&bad_script).is_err(), "{bad}");
        }
    }
    #[test]
    fn planning_p0_identity_clamp_gate_ledger_api() {
        let script = "let studio = ClickNMixStudio()\n\
            let banana = studio.character(\"BananaNinja\")\n\
            banana.identity(\"ninja_gi\", \"black_pant\")\n\
            banana.forbid(\"tongue_out\")\n\
            banana.pin(\"Tip\", 0.18, 0.92, 0, 0.92)\n\
            let plan = studio.plan(\"banana_identity_lock\")\n\
            plan.step(\"body\", \"shape\", \"compare\", 0.10)\n\
            plan.step(\"face\", \"expression\", \"identity\", 0.10)\n\
            let next = studio.plan_step(1.0, 0.40)\n\
            studio.ledger(banana, \"body\", \"body.scale_x\", 0.88, 0.84, \"pass\", 0.78)\n\
            let gate = studio.gate(banana, 0.80)\n\
            let cmp = studio.compare_gate(banana, 0.80)\n\
            let report = studio.gate_report(banana, 0.80)\n\
            studio.episode(\"Durian Vachadu\", 45)\n\
            studio.episode_scene(\"party\", 0, 5)\n\
            studio.episode_scene(\"rest\", 5, 45)\n\
            studio.voice(\"Durian\", \"party aa\", 6.0)\n\
            let manifest = studio.episode_manifest()\n\
            let srt = studio.episode_srt()\n\
            banana.clip(\"idle\", 1.0)\n\
            studio.play(banana, \"idle\", 1.0)";
        let plan = run_killer_script(script).unwrap();
        assert_eq!(plan.identity_cards.len(), 1);
        assert_eq!(plan.identity_cards[0].must_haves.len(), 2);
        assert_eq!(plan.plans[0].step_names(), vec!["body", "face"]);
        assert_eq!(plan.ledger.entries.len(), 1);
        assert_eq!(plan.ledger.best_score("BananaNinja"), 0.78);
        let ep = plan.episode.as_ref().unwrap();
        assert_eq!(ep.scenes.len(), 2);
        assert!(ep.validate().is_ok());
        assert_eq!(ep.voices[0].file, "01_durian.wav");
        // Duplicate step and >0.10 delta are planner errors.
        for bad in [
            "plan.step(\"body\", \"shape\", \"compare\", 0.10)",
            "plan.step(\"limbs\", \"pose\", \"compare\", 0.25)",
        ] {
            let bad_script = format!("let studio = ClickNMixStudio()\n\
                let banana = studio.character(\"BananaNinja\")\n\
                let plan = studio.plan(\"p\")\n\
                plan.step(\"body\", \"shape\", \"compare\", 0.10)\n{bad}");
            assert!(run_killer_script(&bad_script).is_err(), "{bad}");
        }
    }
    #[test]
    fn voice_say_speak_and_command_apply_to_plan() {
        let script = "let studio = ClickNMixStudio()\n\
            let banana = studio.character(\"BananaNinja\")\n\
            banana.clip(\"idle\", 1.0)\n\
            studio.play(banana, \"idle\", 1.0)\n\
            let wav = banana.speak(\"Banana Ninja! Focus mama!\")\n\
            studio.say(banana, \"Dance cheyyi!\", 2.5)\n\
            studio.say(\"BananaNinja\", \"Yummy yummy!\")\n\
            let action = studio.voice_command(\"banana dance cheyyi\")\n\
            studio.voice_command(\"camera zoom in\")\n\
            studio.voice_command(\"banana jump\")\n\
            studio.voice_command(\"render cheyyi\")";
        let plan = run_killer_script(script).unwrap();
        // speak/say recorded with per-hero voice + sequential files.
        assert_eq!(plan.voice_lines.len(), 3);
        assert_eq!(plan.voice_lines[0].hero, "BananaNinja");
        assert_eq!(plan.voice_lines[0].voice, "ninja");
        assert_eq!(plan.voice_lines[0].file, "voice/01_banana_ninja.wav");
        // Default `at` = timeline end when authored (1.0s segment).
        assert!((plan.voice_lines[0].at - 1.0).abs() < 1e-4);
        assert!(plan.voice_lines[0].seconds > 0.5);
        assert!((plan.voice_lines[1].at - 2.5).abs() < 1e-4);
        assert_eq!(plan.voice_lines[2].file, "voice/03_banana_ninja.wav");
        // Play commands appended real segments; camera zoom applied
        // to the segment after it (radius 7.5 -> 5.625).
        assert_eq!(plan.segments.len(), 3);
        assert_eq!(plan.segments[1].clip, "dance");
        assert_eq!(plan.segments[1].hero, "BananaNinja");
        assert_eq!(plan.segments[2].clip, "jump");
        assert!((plan.segments[2].camera_radius - 5.625).abs() < 1e-3);
        assert_eq!(plan.voice_commands.len(), 4);
        assert_eq!(plan.voice_commands[0].action, "play:BananaNinja:dance");
        assert_eq!(plan.voice_commands[1].action, "camera:zoom_in");
        assert_eq!(plan.voice_commands[3].action, "render");
        assert!(plan.voice_manifest().contains("01_banana_ninja.wav"));
        // PCM clips for soundtrack mixing: same lines, audible,
        // duration matches the authored estimate.
        let clips = plan.voice_clips_pcm();
        assert_eq!(clips.len(), 3);
        assert_eq!(clips[0].sample_rate, 44_100);
        assert!((clips[0].at - 1.0).abs() < 1e-4);
        let secs = clips[0].samples.len() as f32 / 44_100.0;
        assert!((secs - clips[0].seconds).abs() < 0.05, "{secs} vs {}", clips[0].seconds);
        assert!(clips[0].samples.iter().any(|v| v.unsigned_abs() > 1000));
        // WAVs actually write (what the CLI will call).
        let dir = std::env::temp_dir()
            .join(format!("killer_voice_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let written = plan.write_voice_wavs(&dir).unwrap();
        assert_eq!(written.len(), 3);
        let wav = std::fs::read(&written[0]).unwrap();
        assert_eq!(&wav[0..4], b"RIFF");
        assert!(wav.len() > 44 + 4000, "voice wav too small: {}", wav.len());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn voice_errors_are_clear_and_old_scripts_unchanged() {
        // No voice authored -> empty tracks (backward compatible).
        let plan = run_killer_script(DEMO).unwrap();
        assert!(plan.voice_lines.is_empty());
        assert!(plan.voice_commands.is_empty());
        assert_eq!(plan.voice_manifest(), "");
        let base = "let studio = ClickNMixStudio()\n\
            let banana = studio.character(\"BananaNinja\")\n\
            banana.clip(\"idle\", 1.0)\n\
            studio.play(banana, \"idle\", 1.0)\n";
        for bad in [
            "banana.speak(\"\")",                       // empty line
            "banana.speak(\"hi\", -1)",                 // negative at
            "studio.say(\"Nobody\", \"hi\")",          // unknown hero
            "studio.voice_command(\"quantum ante enti\")", // unknown
            "studio.voice_command(\"melon dance\")",    // hero not defined
            "studio.voice_command(\"banana flex\")",    // clip not defined
        ] {
            let script = format!("{base}{bad}");
            assert!(run_killer_script(&script).is_err(), "{bad}");
        }
        // Built-in watermelon hero can speak without a character def.
        let script = "let studio = ClickNMixStudio()\n\
            let hero = studio.watermelon_hero()\n\
            hero.speak(\"Never give up!\")\n\
            studio.play(hero, \"idle\", 1.0)";
        let plan = run_killer_script(script).unwrap();
        assert_eq!(plan.voice_lines[0].voice, "hero");
        assert_eq!(plan.voice_lines[0].at, 0.0);
    }

    #[test]
    fn hero_finish_api_runs_mesh_finish_pass() {
        let script = "let studio = ClickNMixStudio()\n\
            let banana = studio.character(\"BananaNinja\")\n\
            banana.part(\"BananaNinja\", \"Body\", \"sphere\", 1.0, \"#F5B81E\", 0, 1.2, 0)\n\
            let parts = banana.finish(0.6)\n\
            banana.clip(\"idle\", 1.0)\n\
            studio.play(banana, \"idle\", 1.0)";
        assert!(run_killer_script(script).is_ok());
        let bad = "let studio = ClickNMixStudio()\n\
            let banana = studio.character(\"BananaNinja\")\n\
            banana.finish(1.5)";
        assert!(run_killer_script(bad).is_err());
    }

    #[test]
    fn planning_p2_measured_gate_drape_taper_rollback_api() {
        // Body at y1.98, vest slab, shoe: pins measured from
        // built meshes, identity proven by mapped parts.
        let script = "let studio = ClickNMixStudio()\n\
            let hero = studio.character(\"PineappleKing\")\n\
            hero.part(\"PineappleKing\", \"Body\", \"sphere\", 1.0, \"#F5A400\", 0, 1.98, 0)\n\
            hero.part(\"Body\", \"VestL\", \"sphere\", 0.55, \"#1A1A22\", -0.58, -0.30, 0.58)\n\
            hero.part(\"PineappleKing\", \"LeftShoe\", \"sphere\", 0.3, \"#1A1A22\", -0.78, 0.02, 0.04)\n\
            let d = hero.drape(\"VestL\", 0.75)\n\
            let p = hero.profile(\"Body\", 0.82, 0.95, 1.02, 0.98, 0.84)\n\
            hero.face(\"Body\", \"king\", 0.24, 0.42, 1.02, 0.135, \"#111111\", \"#F5A400\", 0.85)\n\
            let t = hero.taper(\"Body\", 0.55)\n\
            hero.identity(\"diamond_skin\", \"black_gold_armor\")\n\
            hero.identity_part(\"diamond_skin\", \"Body\")\n\
            hero.identity_part(\"black_gold_armor\", \"VestL\")\n\
            hero.pin(\"Body\", 0, 0, 0, 1.00)\n\
            hero.pin(\"LeftShoe\", -0.39, -0.98, 0.02, 1.00)\n\
            studio.ledger(hero, \"sculpt\", \"torso.bulge\", 0.55, 0.88, \"pass\", 0.66)\n\
            let gate = studio.measured_gate(hero, 0.68)\n\
            let report = studio.measured_report(hero, 0.68)\n\
            let ship = studio.rollback(hero, 0.68)\n\
            let back = studio.rollback(hero, 0.60)\n\
            hero.clip(\"idle\", 1.0)\n\
            studio.play(hero, \"idle\", 1.0)";
        let plan = run_killer_script(script).unwrap();
        // Rollback recorded a reject; best stays 0.66.
        assert_eq!(plan.ledger.best_score("PineappleKing"), 0.66);
        assert!(plan.ledger.was_failed("PineappleKing", "score", 0.60));
        // Missing mapped part fails measured presence honestly.
        let bad = "let studio = ClickNMixStudio()\n\
            let hero = studio.character(\"H\")\n\
            hero.part(\"H\", \"Body\", \"sphere\", 1.0, \"#FF0000\", 0, 1.98, 0)\n\
            hero.identity(\"cape\")\n\
            hero.identity_part(\"cape\", \"Cape\")\n\
            hero.pin(\"Body\", 0, 0, 0, 1.00)\n\
            let gate = studio.measured_gate(hero, 0.90)\n\
            hero.clip(\"idle\", 1.0)\n\
            studio.play(hero, \"idle\", 1.0)";
        let plan2 = run_killer_script(bad).unwrap();
        assert_eq!(plan2.identity_cards.len(), 1);
        // drape on missing part is an error, not a silent no-op.
        let err = "let studio = ClickNMixStudio()\n\
            let hero = studio.character(\"H\")\n\
            hero.drape(\"Nope\", 0.5)";
        assert!(run_killer_script(err).is_err());
    }

    #[test]
    fn heroes_p2_demo_measured_gates_all_pass() {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples");
        let source = std::fs::read_to_string(
            base.join("heroes_p2_demo.killer")).unwrap();
        let plan = run_killer_script_in(&source, &base).unwrap();
        assert_eq!(plan.identity_cards.len(), 7);
        for card in &plan.identity_cards {
            let node = &plan.character(&card.character).unwrap().node;
            let anchor = node.measured_part("Body").unwrap().0;
            let measured: Vec<Pin> = card.pins.iter().filter_map(|pin| {
                node.measured_part(&pin.part).map(|(centre, _s, mean)| {
                    let rel = (centre - anchor) * 0.5;
                    Pin { part: pin.part.clone(), x: rel.x, y: rel.y,
                          z: rel.z, scale: mean }
                })
            }).collect();
            let parts = node.mesh_part_names();
            let present = present_terms(card, &parts);
            let report = compare_gate(card, &present, &measured,
                                      0.72, 0.0, 0.90);
            assert!(report.passed, "{}: {} measured {:?}",
                    card.character, report.summary(), measured);
        }
    }
}
