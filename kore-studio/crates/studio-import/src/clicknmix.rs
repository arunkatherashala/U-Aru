//! Films in the language of ClickNMix Studio (`clicknmix-studio/crates/killer-vm`).
//!
//! It has words that the language here lacks (`hero.human`, `hero.face`,
//! `hero.curls`, `part_finish` with many finishes, ...). Both build their
//! characters from the same `killer-core` nodes and clips, so the finished plan
//! of such a film becomes a plan of this studio. What this studio cannot show
//! yet is listed in `notes`.

use crate::killer::KillerScene;
use crate::{ImportError, Result};
use clicknmix_vm as click;
use killer_core::animation::{find_clip, Clip, Ease, Key, Track};
use killer_core::rig::bone_node_name;
use killer_core::scene::{Material, Node};
use killer_vm as here;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

/// Straight pieces for an easing curve that the timeline has no name for.
const CURVE_STEPS: u32 = 12;

pub(crate) fn run(source: &str, base: &Path) -> Result<KillerScene> {
    let fail = |e: String| ImportError::Parse(e);
    let plan = click::run_killer_script_in(source, base).map_err(|e| fail(e.to_string()))?;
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
    out.title = plan.title;
    out.environment = plan.environment;
    out.hero = plan.hero;
    out.output_dir = plan.output_dir;
    out.frames = plan.frames;
    out.gravity = plan.gravity;
    out.camera_path = plan.camera_path;
    out.lens_mm = plan.lens_mm;
    out.aperture = plan.aperture;
    Ok(KillerScene { plan: out, sets, notes: notes.0.into_iter().collect() })
}

/// Everything in the picture that is not a character or a particle: the set,
/// its light, props, and hair made of strands.
fn set(plan: &click::MoviePlan, background: &str) -> killer_core::scene::Scene {
    let mut scene = plan.build_scene_on(background);
    let cast = |n: &Node| plan.characters.iter().any(|c| c.name == n.name);
    scene.root.children.retain(|n| !cast(n) && !n.name.starts_with("VFX_"));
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
            (p.segments.iter().any(|s| s.fade > 0.0), "soft change from one clip to the next"),
            (p.segments.iter().any(|s| s.shot.is_some()), "camera moves of studio.shot"),
            (p.segments.iter().any(|s| s.transition != Default::default()), "transitions between shots"),
            (p.cinematic != Default::default(), "letterbox, grade and motion blur"),
            (p.post.is_some() || p.rich.is_some(), "picture settings of studio.post and studio.rich"),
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
            (!c.layers.is_empty(), "clips laid over other clips"),
            (c.breathing.is_some(), "breathing"),
            (c.dance.is_some(), "dance bounce"),
            (!c.face_keys.is_empty(), "facial expressions that change during a clip"),
            (c.blink.is_some(), "blinking"),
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
            (!n.carves.is_empty(), "carved holes"),
            (n.texture.is_some(), "painted textures"),
        ] {
            if lost {
                self.add(what);
            }
        }
        n.children.iter().for_each(|c| self.surfaces(c));
    }

    fn surface(&mut self, m: &Material) {
        for (lost, what) in [
            (m.pattern != 0, "surface patterns (peel, knit, denim, ...)"),
            (m.transmission > 0.0, "light bending in glass"),
            (m.wear > 0.0, "worn metal"),
            (m.trim != 0, "woven borders"),
            (m.sheen > 0.0 || m.fold_shade > 0.0 || m.curl_shade > 0.0, "shading of cloth folds and curls"),
        ] {
            if lost {
                self.add(what);
            }
        }
    }
}
