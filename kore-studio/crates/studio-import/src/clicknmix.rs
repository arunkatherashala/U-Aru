//! Films in the language of ClickNMix Studio (`clicknmix-studio/crates/killer-vm`).
//!
//! It has words that the language here lacks (`hero.human`, `hero.face`,
//! `hero.curls`, `part_finish` with many finishes, ...). Both build their
//! characters from the same `killer-core` nodes and clips, so the finished plan
//! of such a film becomes a plan of this studio. What this studio cannot show
//! yet is listed in `notes`.

use crate::killer::{Finish, KillerScene};
use crate::{ImportError, Result};
use clicknmix_vm as click;
use killer_core::animation::{find_clip, Clip, Ease, Key, Track};
use killer_core::carve::cut_carves;
use killer_core::rig::bone_node_name;
use killer_core::scene::{Material, Node, PATTERN_STUDIO_FLOOR};
use killer_vm as here;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use studio_core::FilmLook;

/// Straight pieces for an easing curve that the timeline has no name for.
const CURVE_STEPS: u32 = 12;

pub(crate) fn run(source: &str, base: &Path) -> Result<KillerScene> {
    let fail = |e: String| ImportError::Parse(e);
    let mut plan = click::run_killer_script_in(source, base).map_err(|e| fail(e.to_string()))?;
    plan.characters.iter_mut().for_each(|c| cut_carves(&mut c.node));
    if plan.segments.is_empty() {
        return Err(fail("the film has no studio.play(...) lines".into()));
    }
    let mut notes = Notes::default();
    notes.film(&plan);

    let mut sets = HashMap::new();
    for s in &plan.segments {
        if !sets.contains_key(&s.background) {
            sets.insert(s.background.clone(), set(&plan, &s.background));
        }
    }
    sets.values().for_each(|s| notes.surfaces(&s.root));

    let mut out = here::content::film().map_err(|e| fail(e.0))?;
    out.segments = plan.segments.iter().map(segment).collect();
    out.characters = plan.characters.iter().map(|c| character(&plan, c)).collect();
    plan.characters.iter().for_each(|c| notes.character(c));
    for v in &plan.vfx {
        if here::content::emitter(&v.preset).is_err() {
            notes.add(format!("effect {:?}", v.preset));
            continue;
        }
        if v.tint.is_some() || v.power != 1.0 {
            notes.add("own colour and power of effects");
        }
        out.vfx.push(here::VfxDef {
            preset: v.preset.clone(),
            hero: v.hero.clone(),
            origin: v.origin,
            seed: v.seed,
            start: v.start,
            duration: v.duration,
        });
    }
    let colour = |name: &str| click::color_named(name) == here::color_named(name);
    for d in &plan.debris {
        if !colour(&d.color) {
            notes.add(format!("colour {:?} of debris", d.color));
        }
        out.debris.push(here::DebrisDef {
            origin: d.origin,
            count: d.count,
            seed: d.seed,
            power: d.power,
            start: d.start,
            color: d.color.clone(),
        });
    }
    for c in &plan.cloths {
        if !colour(&c.color) {
            notes.add(format!("colour {:?} of a cape", c.color));
        }
        out.cloths.push(here::ClothDef { hero: c.hero.clone(), wind: c.wind, color: c.color.clone() });
    }
    out.shakes =
        plan.shakes.iter().map(|s| here::ShakeDef { time: s.time, amplitude: s.amplitude, seed: s.seed }).collect();
    let c = &plan.composite;
    out.composite = here::CompositeDef {
        bloom: c.bloom,
        glare: c.glare,
        fog: c.fog,
        grain: c.grain,
        temperature: c.temperature,
        saturation: c.saturation,
    };
    let finish = Some(finish(&plan));
    let performance = plan.has_performance().then(|| Box::new(plan.clone()));
    out.title = plan.title;
    out.environment = plan.environment;
    out.hero = plan.hero;
    out.output_dir = plan.output_dir;
    out.frames = plan.frames;
    out.gravity = plan.gravity;
    out.camera_path = plan.camera_path;
    out.lens_mm = plan.lens_mm;
    out.aperture = plan.aperture;
    Ok(KillerScene { plan: out, sets, notes: notes.0.into_iter().collect(), performance, finish })
}

/// The picture settings of `studio.composite`, `post`, `rich` and `aperture` in
/// the terms of this studio.
fn finish(plan: &click::MoviePlan) -> Finish {
    let scene = plan.build_scene_on(plan.segments.first().map_or(&plan.environment, |s| &s.background));
    let (c, post) = (&plan.composite, &scene.post);
    // White studio backdrops stay white: no tint, no dark corners.
    let exact = scene.backdrop_display_exact;
    // The set brings its own fog, unless the film asks for more. A studio wall has none.
    let (fog, fog_color) = if scene.studio_backdrop {
        (0.0, killer_core::optics::LOOK.fog_color)
    } else if scene.volumetric_density > c.fog {
        let v = scene.volumetric_color;
        (scene.volumetric_density, [v.r, v.g, v.b])
    } else {
        (c.fog, [90.0, 70.0, 130.0].map(|v| v / 255.0))
    };
    let bloom = if c.bloom > 0.001 { post.bloom_strength * (c.bloom / 0.22).sqrt().min(1.5) } else { 0.0 };
    Finish {
        look: FilmLook {
            bloom: (bloom * 0.3).clamp(0.0, 1.0),
            threshold: 1.5,
            fine_light: true,
            corners: (post.ao_strength * 1.6).clamp(0.0, 1.0),
            softness: post.shadow_softness.clamp(0.0, 1.0),
            temperature: if exact { 0.0 } else { c.temperature.clamp(-1.0, 1.0) },
            saturation: c.saturation.clamp(0.0, 3.0),
            grain: c.grain.clamp(0.0, 1.0),
            glare: c.glare.clamp(0.0, 1.0),
            fog: (fog * 0.055).clamp(0.0, 1.0),
            fog_start: 6.0,
            fog_color: fog_color.map(|v: f32| v.clamp(0.0, 1.0)),
            ..FilmLook::default()
        },
        f_stop: if plan.aperture > 0.0 { (1.4 / plan.aperture).clamp(1.0, 64.0) } else { 0.0 },
        vignette: if exact { 0.0 } else { 0.5 },
        // Open sets are lit by all lights at once: a little less, or sand and grass burn out.
        exposure: if scene.studio_backdrop { 0.0 } else { -0.45 },
    }
}

/// Everything in the picture that is not a character or a particle: the set,
/// its light, props, and hair made of strands.
fn set(plan: &click::MoviePlan, background: &str) -> killer_core::scene::Scene {
    let mut scene = plan.build_scene_on(background);
    let cast = |n: &Node| plan.characters.iter().any(|c| c.name == n.name);
    scene.root.children.retain(|n| !cast(n) && !n.name.starts_with("VFX_"));
    cut_carves(&mut scene.root);
    if scene.studio_backdrop {
        let pool = scene.rich.map_or(0.0, |r| r.floor_pool);
        for m in scene.root.children.iter_mut().filter(|n| n.name == "StudioFloor").filter_map(|n| n.material.as_mut())
        {
            (m.pattern, m.detail) = (PATTERN_STUDIO_FLOOR, pool);
        }
    }
    scene
}

fn segment(s: &click::Segment) -> here::Segment {
    here::Segment {
        hero: s.hero.clone(),
        clip: s.clip.clone(),
        also: s.also.clone(),
        camera_target: s.camera_target,
        seconds: s.seconds,
        camera_from: s.camera_from,
        camera_to: s.camera_to,
        camera_radius: s.camera_radius,
        caption: s.caption.clone(),
        background: s.background.clone(),
    }
}

fn character(plan: &click::MoviePlan, c: &click::CharacterDef) -> here::CharacterDef {
    let mut clips = c.clips.clone();
    // Clips of the other language's own library, under the names the film uses.
    let played = plan.segments.iter().flat_map(|s| {
        let also = s.also.iter().filter(|(h, _)| *h == c.name).map(|(_, clip)| clip);
        also.chain((s.hero == c.name).then_some(&s.clip))
    });
    for name in played.map(String::as_str).chain(["idle"]) {
        let key = name.to_lowercase().replace([' ', '-'], "_");
        if let (false, Some(clip)) = (clips.contains_key(&key), find_clip(&key)) {
            clips.insert(key, clip);
        }
    }
    clips.values_mut().for_each(|clip| plain(clip, &c.node));
    here::CharacterDef {
        name: c.name.clone(),
        node: c.node.clone(),
        clips,
        rig: c.rig.clone(),
        expression: c.expression.clone(),
        facial: c.facial.clone(),
        state_machine: c.state_machine.clone(),
        config: c.config.clone(),
    }
}

/// Writes out what clips here do not have: easing by name, and bones found by
/// their own name.
fn plain(clip: &mut Clip, body: &Node) {
    for t in &mut clip.tracks {
        if body.find(&t.node).is_none() {
            t.node = bone_node_name(&t.node);
        }
        if t.keys.iter().all(|k| k.ease == Ease::Smooth) {
            continue;
        }
        t.keys = stepped(t);
    }
}

/// The same movement with smooth keys only, close enough together that their own
/// easing does not show.
fn stepped(t: &Track) -> Vec<Key> {
    let mut out: Vec<Key> = t.keys.first().map(|k| Key { ease: Ease::Smooth, ..*k }).into_iter().collect();
    for pair in t.keys.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b.ease != Ease::Smooth {
            for i in 1..CURVE_STEPS {
                let u = i as f32 / CURVE_STEPS as f32;
                let e = b.ease.apply(u);
                out.push(Key {
                    time: a.time + (b.time - a.time) * u,
                    position: a.position.lerp(b.position, e),
                    rotation: a.rotation.lerp(b.rotation, e),
                    scale: a.scale.lerp(b.scale, e),
                    ease: Ease::Smooth,
                });
            }
        }
        out.push(Key { ease: Ease::Smooth, ..b });
    }
    out
}

/// What gets lost on the way, each once.
#[derive(Default)]
struct Notes(BTreeSet<String>);

impl Notes {
    fn add(&mut self, what: impl Into<String>) {
        self.0.insert(what.into());
    }

    fn film(&mut self, p: &click::MoviePlan) {
        for (lost, what) in [
            (p.segments.iter().any(|s| s.shot.is_some()), "camera moves of studio.shot"),
            (p.segments.iter().any(|s| s.transition != Default::default()), "transitions between shots"),
            (p.cinematic != Default::default(), "letterbox, grade and motion blur"),
            (p.rich.is_some(), "gloss and backdrop glow of studio.rich"),
            (p.hdri.is_some(), "HDRI light"),
            (p.sdf_pbr, "sculpted heroes of the sdf_pbr renderer"),
            (!p.voice_lines.is_empty(), "spoken lines"),
            (!p.vehicles.is_empty(), "vehicles that drive"),
        ] {
            if lost {
                self.add(what);
            }
        }
    }

    fn character(&mut self, c: &click::CharacterDef) {
        for (lost, what) in [
            (c.dance.is_some(), "shadow spots and camera beat of a dance"),
            (!c.events.is_empty() || !c.emitters.is_empty(), "sparks and trails on clips"),
            (!c.contacts.is_empty(), "foot locks and hits"),
            (!c.cape_pins.is_empty(), "pinned capes"),
        ] {
            if lost {
                self.add(what);
            }
        }
        self.surfaces(&c.node);
    }

    fn surfaces(&mut self, n: &Node) {
        if let Some(m) = &n.material {
            self.surface(m);
        }
        for (lost, what) in [
            (n.skin.is_some(), "skin that bends between two parts"),
            (!n.carves.is_empty(), "carved holes in skin or glass"),
            (n.texture.is_some(), "painted textures"),
        ] {
            if lost {
                self.add(what);
            }
        }
        n.children.iter().for_each(|c| self.surfaces(c));
    }

    fn surface(&mut self, m: &Material) {
        for (lost, what) in [(m.transmission > 0.0, "light bending in glass"), (m.trim != 0, "woven borders")] {
            if lost {
                self.add(what);
            }
        }
    }
}
