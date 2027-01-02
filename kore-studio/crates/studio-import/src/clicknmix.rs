//! Films in the language of ClickNMix Studio (`clicknmix-studio/crates/killer-vm`).
//!
//! It has words that the language here lacks (`hero.human`, `hero.face`,
//! `hero.curls`, `part_finish` with many finishes, ...). Both build their
//! characters from the same `killer-core` nodes and clips, so the finished plan
//! of such a film becomes a plan of this studio. What this studio cannot show
//! yet is listed in `notes`.

use crate::killer::{Finish, KillerScene, Move};
use crate::posters::Poster;
use crate::{linear_to_srgb, ImportError, Result};
use clicknmix_vm as click;
use killer_core::animation::{find_clip, Clip, Ease, Key, Track};
use killer_core::camera::TransitionKind;
use killer_core::carve::cut_carves;
use killer_core::rig::bone_node_name;
use killer_core::scene::{Color, Material, Node, RichSettings, PATTERN_STUDIO_FLOOR};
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
    if let Some(r) = plan.rich {
        plan.characters.iter_mut().for_each(|c| enrich(&mut c.node, &r));
    }
    if plan.segments.is_empty() {
        return Err(fail("the film has no studio.play(...) lines".into()));
    }
    let mut notes = Notes::default();
    notes.film(&plan);

    let mut sets = HashMap::new();
    let places = plan.segments.iter().map(|s| &s.background).chain(plan.posters.iter().map(|p| &p.background));
    for name in places {
        if !sets.contains_key(name) {
            sets.insert(name.clone(), set(&plan, name));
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
    let posters = plan.posters.iter().map(|p| poster(&plan, p)).collect();
    let fades = |i: usize| {
        let black = |s: &click::Segment| s.transition.seconds;
        let next = plan.segments.get(i + 1).filter(|n| n.transition.kind == TransitionKind::Dip);
        let (now, long) = (black(&plan.segments[i]), plan.segments[i].seconds);
        [now.min(long), next.map_or(0.0, black).min(long)]
    };
    let moves = plan.segments.iter().enumerate().map(|(i, s)| Move { shot: s.shot, fades: fades(i) }).collect();
    let moment = plan.poster.as_ref().map(|(_, t)| *t);
    out.title = plan.title;
    out.environment = plan.environment;
    out.hero = plan.hero;
    out.output_dir = plan.output_dir;
    out.frames = plan.frames;
    out.gravity = plan.gravity;
    out.camera_path = plan.camera_path;
    out.lens_mm = plan.lens_mm;
    out.aperture = plan.aperture;
    Ok(KillerScene {
        plan: out,
        sets,
        notes: notes.0.into_iter().collect(),
        performance,
        finish,
        posters,
        poster: moment,
        moves,
    })
}

/// The picture settings of `studio.composite`, `post`, `rich` and `aperture` in
/// the terms of this studio.
fn finish(plan: &click::MoviePlan) -> Finish {
    let scene = plan.build_scene_on(plan.segments.first().map_or(&plan.environment, |s| &s.background));
    let (c, post) = (&plan.composite, &scene.post);
    let (vignette, exposure) = lens_for(&scene);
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
    let cine = &plan.cinematic;
    let (tint, rich, contrast, dark, grain) = cine.grade.map_or((0.0, 1.0, 1.0, 0.0, 0.0), |g| {
        let to = |v: f32| 1.0 + (v - 1.0) * g.strength;
        (g.temperature * g.strength, to(g.saturation), to(g.contrast), g.vignette * g.strength, g.grain * g.strength)
    });
    let blurred = cine.motion_blur_samples > 1 && cine.motion_blur_shutter > 0.0;
    let aperture = cine.dof.unwrap_or(plan.aperture);
    let bloom = if c.bloom > 0.001 { post.bloom_strength * (c.bloom / 0.22).sqrt().min(1.5) } else { 0.0 };
    Finish {
        look: FilmLook {
            bloom: (bloom * 0.3).clamp(0.0, 1.0),
            threshold: 1.5,
            fine_light: true,
            corners: (post.ao_strength * 1.6).clamp(0.0, 1.0),
            softness: post.shadow_softness.clamp(0.0, 1.0),
            temperature: if exact { tint } else { c.temperature + tint }.clamp(-1.0, 1.0),
            saturation: (c.saturation * rich).clamp(0.0, 3.0),
            grain: (c.grain + grain).clamp(0.0, 1.0),
            contrast: contrast.clamp(0.0, 3.0),
            letterbox: cine.letterbox_aspect,
            blur_steps: if blurred { cine.motion_blur_samples.clamp(2, 16) } else { 1 },
            glare: c.glare.clamp(0.0, 1.0),
            fog: (fog * 0.055).clamp(0.0, 1.0),
            fog_start: 6.0,
            fog_color: fog_color.map(|v: f32| v.clamp(0.0, 1.0)),
            ..FilmLook::default()
        },
        f_stop: if aperture > 0.0 { (1.4 / aperture).clamp(1.0, 64.0) } else { 0.0 },
        vignette: (vignette + dark * 0.5).min(1.0),
        exposure,
        shutter: if blurred { cine.motion_blur_shutter * 360.0 } else { 0.0 },
    }
}

/// Dark corners and stops of a camera in this set.
pub(crate) fn lens_for(set: &killer_core::scene::Scene) -> (f32, f32) {
    let vignette = if set.backdrop_display_exact { 0.0 } else { 0.5 };
    // Open sets are lit by all lights at once: a little less, or sand and grass burn out.
    (vignette, if set.studio_backdrop { 0.0 } else { -0.45 })
}

fn poster(plan: &click::MoviePlan, p: &click::PosterDef) -> Poster {
    let mut modes: HashMap<String, String> = plan.characters.iter().map(|c| (c.name.clone(), c.mode.clone())).collect();
    if let (Some(hero), Some(mode)) = (&p.hero, &p.mode) {
        modes.insert(hero.clone(), mode.clone());
    }
    Poster {
        file: p.file.clone(),
        hero: p.hero.clone(),
        clip: p.clip.clone(),
        rival: p.also.first().cloned(),
        background: p.background.clone(),
        hidden: p.hidden.clone(),
        size: (p.width, p.height),
        camera: p.camera,
        modes,
    }
}

/// Everything in the picture that is not a character or a particle: the set,
/// its light, props, and hair made of strands.
fn set(plan: &click::MoviePlan, background: &str) -> killer_core::scene::Scene {
    let mut scene = plan.build_scene_on(background);
    let cast = |n: &Node| plan.characters.iter().any(|c| c.name == n.name);
    scene.root.children.retain(|n| !cast(n) && !n.name.starts_with("VFX_"));
    cut_carves(&mut scene.root);
    if let Some(r) = scene.rich {
        // Stronger colours are for the cast: grass and sand would glare.
        enrich(&mut scene.root, &RichSettings { saturation: 1.0, ..r });
        // Brighter behind the cast, in its own hue, and a little deeper at the border.
        scene.backdrop_center = lift(scene.backdrop_center, r.backdrop_glow * 0.42);
        scene.backdrop_edge = scene.backdrop_edge.scaled(1.0 - r.backdrop_glow * 0.10);
    }
    if scene.studio_backdrop {
        let pool = scene.rich.map_or(0.0, |r| r.floor_pool);
        for m in scene.root.children.iter_mut().filter(|n| n.name == "StudioFloor").filter_map(|n| n.material.as_mut())
        {
            (m.pattern, m.detail) = (PATTERN_STUDIO_FLOOR, pool);
        }
    }
    scene
}

fn srgb_to_linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn lift(c: Color, part: f32) -> Color {
    let up = |v: f32| v + (1.0 - v) * part.clamp(0.0, 1.0);
    Color::rgb(up(c.r), up(c.g), up(c.b))
}

/// `studio.rich` on the surfaces: stronger colours, a coat of lacquer on fruit,
/// tighter highlights on what is coated, and more light through soft skin.
fn enrich(node: &mut Node, r: &RichSettings) {
    if let Some(m) = &mut node.material {
        let [red, green, blue] = [m.color.r, m.color.g, m.color.b].map(srgb_to_linear);
        let luma = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
        let strong = |c: f32| linear_to_srgb((luma + (c - luma) * r.saturation).clamp(0.0, 1.0));
        if r.saturation != 1.0 {
            m.color = Color::rgb(strong(red), strong(green), strong(blue));
        }
        if r.gloss > 1.001 {
            if m.metallic <= 0.05 && m.subsurface >= 0.35 {
                m.clearcoat = (m.clearcoat + (r.gloss - 1.0) * 0.35).clamp(0.0, 0.85);
            }
            if m.clearcoat > 0.15 {
                m.roughness = (m.roughness / r.gloss).clamp(0.06, 1.0);
            }
        }
        m.subsurface = (m.subsurface * r.sss).clamp(0.0, 1.0);
    }
    node.children.iter_mut().for_each(|n| enrich(n, r));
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
    let posters = plan.posters.iter().flat_map(|p| {
        let also = p.also.iter().filter(|(h, _)| *h == c.name).map(|(_, clip)| clip);
        also.chain((p.hero.as_ref() == Some(&c.name)).then_some(&p.clip))
    });
    for name in played.chain(posters).map(String::as_str).chain(["idle", "poster"]) {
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
            (p.hdri.is_some(), "HDRI light"),
            (p.sdf_pbr, "sculpted heroes of the sdf_pbr renderer"),
            (!p.voice_lines.is_empty(), "spoken lines"),
            (!p.vehicles.is_empty(), "vehicles that drive"),
            (p.posters.iter().any(|p| p.breakdown), "steps of a breakdown sheet: only its final picture"),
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
        for (lost, what) in
            [(!n.carves.is_empty(), "carved holes in skin or glass"), (n.texture.is_some(), "painted textures")]
        {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Fruit gets a coat and stronger colours; metal and cloth keep their surface.
    #[test]
    fn rich_makes_fruit_glossy_and_leaves_cloth_alone() {
        let r = RichSettings::preset("vinyl", None).unwrap();
        let on = |m: Material| {
            let mut n = Node { material: Some(m), ..Node::new("N") };
            enrich(&mut n, &r);
            n.material.unwrap()
        };
        let base = Material {
            color: Color::rgb(0.8, 0.3, 0.2),
            roughness: 0.5,
            clearcoat: 0.1,
            metallic: 0.0,
            ..Material::matte(Color::rgb(1.0, 1.0, 1.0))
        };
        let fruit = on(Material { subsurface: 0.5, ..base });
        assert!(fruit.clearcoat > 0.2 && fruit.roughness < 0.4 && fruit.subsurface > 0.5, "{fruit:?}");
        assert!(fruit.color.r > 0.8 && fruit.color.b < 0.2, "{:?}", fruit.color);
        for plain in [Material { subsurface: 0.0, ..base }, Material { metallic: 1.0, subsurface: 0.5, ..base }] {
            let m = on(plain);
            assert_eq!((m.clearcoat, m.roughness), (0.1, 0.5));
        }
        let grey = on(Material::matte(Color::rgb(0.5, 0.5, 0.5))).color;
        assert!((grey.r - 0.5).abs() < 1e-3 && (grey.b - 0.5).abs() < 1e-3, "{grey:?}");
        assert!(RichSettings::preset("vinyl", Some(0.0)).unwrap().backdrop_glow == 0.0);
    }
}
