//! How the cast of a film stands at a moment: clips, changes from one clip to
//! the next, layers, breathing, dance and faces. Used by the ClickNMix
//! renderer and by KORE Studio, so both show the same performance.

use crate::{CharacterDef, MoviePlan};
use killer_core::animation::{additive_apply, blend_apply, breathing_apply, capture_rest,
    crossfade_weight, dance_sample};
use killer_core::facial::{blink_weight, sample_face_keys, FacialController};
use killer_core::math::{Quat, Vec3};
use killer_core::scene::{apply_hero_mode, Node};
use std::collections::HashMap;

/// Rest pose of every part, by character.
pub type RestMap = HashMap<String, Vec<(String, Vec3, Quat, Vec3)>>;

/// Who plays what at a moment.
pub struct Moment {
    pub segment: usize,
    /// Hero and clip: the lead and those who play along. All others idle.
    pub performing: Vec<(String, String)>,
    pub segment_start: f32,
    /// Time in the clip of the lead.
    local: f32,
    /// While one clip turns into the next: who played what before, and how
    /// much of the new clip shows.
    fade: Option<(Vec<(String, String)>, f32)>,
}

fn cast_of(list: &[(String, String)], hero: &str) -> Option<String> {
    list.iter().find(|(h, _)| h == hero).map(|(_, clip)| clip.clone())
}

/// The last moment of a clip that plays over and over for `seconds`.
fn end_of(seconds: f32, duration: f32) -> f32 {
    let duration = duration.max(0.01);
    let m = seconds % duration;
    if m < 1e-4 { duration } else { m }
}

impl MoviePlan {
    pub fn moment(&self, t: f32) -> Option<Moment> {
        let (segment, local) = self.locate(t)?;
        let who = |i: usize| {
            let s = &self.segments[i];
            let mut v = vec![(s.hero.clone(), s.clip.clone())];
            v.extend(s.also.iter().cloned());
            v
        };
        let segment_start: f32 = self.segments[..segment].iter().map(|s| s.seconds).sum();
        let (elapsed, fade) = (t - segment_start, self.segments[segment].fade);
        let fading = fade > 0.0 && segment > 0 && elapsed < fade;
        Some(Moment {
            segment,
            performing: who(segment),
            segment_start,
            local,
            fade: fading.then(|| (who(segment - 1), crossfade_weight(elapsed, fade))),
        })
    }

    /// Everything about the cast that `hero.key` alone does not say: true if
    /// the film uses any of it.
    pub fn has_performance(&self) -> bool {
        self.segments.iter().any(|s| s.fade > 0.0)
            || self.characters.iter().any(|c| {
                !c.layers.is_empty() || c.breathing.is_some() || c.dance.is_some()
                    || !c.face_keys.is_empty() || c.blink.is_some() || c.mode != "fighter"
            })
    }

    /// Rest poses of all characters that are in the tree.
    pub fn rest_poses(&self, root: &Node) -> RestMap {
        self.characters.iter()
            .filter_map(|c| Some((c.name.clone(), capture_rest(root.find(&c.name)?))))
            .collect()
    }

    /// Poses the whole cast below `root`.
    pub fn pose_cast(&self, root: &mut Node, rest: &RestMap, t: f32) {
        let Some(now) = self.moment(t) else { return };
        self.pose_bodies(root, rest, &now, t);
        for c in &self.characters {
            dance(c, root, t);
        }
        for c in &self.characters {
            let face = self.face_at(c, &now, t);
            show_face(&face, root, &c.name, rest);
        }
        // Cute switch: re-proportioning per hero (fighter = exact no-op).
        // After posing, so that clip rest poses cannot overwrite it.
        for c in self.characters.iter().filter(|c| c.mode != "fighter") {
            if let Some(node) = root.find_mut(&c.name) {
                let _ = apply_hero_mode(node, &c.mode);
            }
        }
    }

    /// The faces of a picture outside the film: the set expression only.
    pub fn still_faces(&self, root: &mut Node, rest: &RestMap) {
        for c in &self.characters {
            show_face(&c.facial, root, &c.name, rest);
        }
    }

    fn pose_bodies(&self, root: &mut Node, rest: &RestMap, now: &Moment, t: f32) {
        let cast: Vec<String> = if self.characters.is_empty() {
            vec![self.hero.clone()]
        } else {
            self.characters.iter().map(|c| c.name.clone()).collect()
        };
        for name in &cast {
            let playing = cast_of(&now.performing, name);
            let Some(clip) = self.clip_for(name, playing.as_deref().unwrap_or("idle")) else { continue };
            let local = if playing.is_some() { now.local } else { t % clip.duration.max(0.01) };
            let (Some(node), Some(rest)) = (root.find_mut(name), rest.get(name)) else { continue };
            // During a change the pose before is the last one of its segment.
            let before = now.fade.as_ref().and_then(|(previous, w)| {
                let played = cast_of(previous, name);
                let clip = self.clip_for(name, played.as_deref().unwrap_or("idle"))?;
                let at = match played {
                    Some(_) => end_of(self.segments[now.segment - 1].seconds, clip.duration),
                    None => now.segment_start % clip.duration.max(0.01),
                };
                Some((clip, at, *w))
            });
            match before {
                Some((old, at, w)) => blend_apply(&old, &clip, node, rest, at, local, w),
                None => clip.apply(node, rest, local),
            }
            // Layers and breathing run on the time of the film, so that they
            // go on across segments.
            if let Some(def) = self.character(name) {
                for layer in &def.layers {
                    if let Some(clip) = self.clip_for(name, &layer.clip) {
                        additive_apply(&clip, node, t, layer.weight, layer.mask.as_deref());
                    }
                }
                if let Some((period, depth)) = def.breathing {
                    breathing_apply(node, t, period, depth);
                }
            }
        }
    }

    fn face_at(&self, c: &CharacterDef, now: &Moment, t: f32) -> FacialController {
        let keyed = |clip: &str, at: f32| {
            let key = clip.to_lowercase().replace([' ', '-'], "_");
            let keys: Vec<(f32, FacialController)> = c.face_keys.iter()
                .filter(|k| k.clip == key)
                .map(|k| (k.time, k.face.clone()))
                .collect();
            sample_face_keys(&keys, &c.facial, at)
        };
        let duration = |clip: &str| self.clip_for(&c.name, clip).map_or(1.0, |c| c.duration).max(0.01);
        let playing = cast_of(&now.performing, &c.name);
        let mut face = match &playing {
            Some(clip) => keyed(clip, now.local),
            None => keyed("idle", t % duration("idle")),
        };
        if let Some((previous, w)) = &now.fade {
            let before = match cast_of(previous, &c.name) {
                Some(clip) => keyed(&clip, end_of(self.segments[now.segment - 1].seconds, duration(&clip))),
                None => keyed("idle", now.segment_start % duration("idle")),
            };
            face = before.lerp(&face, *w);
        }
        // Blinking goes over whatever expression is playing.
        if let Some((period, duration, depth)) = c.blink {
            let b = blink_weight(t, period, duration, depth);
            if b > face.get("blink") {
                face.weights.insert("blink".into(), b);
            }
        }
        face
    }
}

fn show_face(face: &FacialController, root: &mut Node, hero: &str, rest: &RestMap) {
    if face.weights.values().all(|w| *w <= 0.001) && face.gaze == (0.0, 0.0) {
        return;
    }
    if let (Some(node), Some(rest)) = (root.find_mut(hero), rest.get(hero)) {
        face.apply(node, rest);
    }
}

/// How high a dancer is, and how squashed. Nothing for those who do not dance.
pub fn dance_step(c: &CharacterDef, t: f32) -> Option<(f32, f32)> {
    let phase = c.dance?;
    let paused = c.dance_pause.is_some_and(|(a, b)| t >= a && t < b);
    Some(if paused { (0.0, 1.0) } else { dance_sample(t, phase) })
}

/// Bounce and squash of the whole body, arms in turn, cloth in the wind.
fn dance(c: &CharacterDef, root: &mut Node, t: f32) {
    let (Some(phase), Some((bounce, squash))) = (c.dance, dance_step(c, t)) else { return };
    let paused = c.dance_pause.is_some_and(|(a, b)| t >= a && t < b);
    let Some(node) = root.find_mut(&c.name) else { return };
    node.transform.position.y += bounce;
    node.transform.scale.x *= 2.0 - squash;
    node.transform.scale.y *= squash;
    node.transform.scale.z *= 2.0 - squash;
    let beat = t * 2.2 + phase * std::f32::consts::TAU;
    let swing = if paused { 0.0 } else { 0.45 };
    for (arm, off) in [("LeftArm", 0.0f32), ("RightArm", std::f32::consts::PI)] {
        if let Some(part) = node.find_mut(arm) {
            part.transform.rotation =
                Quat::from_euler(0.0, 0.0, (beat + off).sin() * swing) * part.transform.rotation;
        }
    }
    let wind = (t * 6.0 + phase * 10.0).sin() * 0.18;
    for name in ["Cape", "Headband", "Sash"] {
        if let Some(part) = node.find_mut(name) {
            part.transform.rotation = Quat::from_euler(wind, 0.0, wind * 0.5) * part.transform.rotation;
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::run_killer_script;

    const FILM: &str = r#"
        let studio = ClickNMixStudio()
        let hero = studio.character("Hero")
        hero.part("Hero", "Body", "sphere", 1.0, "green", 0, 1.5, 0)
        hero.part("Body", "LeftArm", "sphere", 0.3, "green", 1, 0, 0)
        hero.clip("low", 1.0)
        hero.key("low", "Body", 0.0, 0, 0, 0, 0, 0, 0)
        hero.clip("high", 1.0)
        hero.key("high", "Body", 0.0, 0, 1, 0, 0, 0, 0)
    "#;

    fn body_at(more: &str, t: f32) -> f32 {
        let plan = run_killer_script(&format!("{FILM}\n{more}")).unwrap();
        let mut root = plan.build_scene().root;
        let rest = plan.rest_poses(&root);
        plan.pose_cast(&mut root, &rest, t);
        root.find("Body").unwrap().transform.position.y
    }

    #[test]
    fn a_plain_film_needs_no_performance() {
        let plan = run_killer_script(&format!("{FILM}\nstudio.play(hero, \"low\", 1.0)")).unwrap();
        assert!(!plan.has_performance());
        assert!(plan.moment(0.5).is_some());
    }

    #[test]
    fn breathing_moves_the_body_and_goes_on_across_segments() {
        let film = "hero.breathe(2.0, 1.0)\nstudio.play(hero, \"low\", 1.0)\nstudio.play(hero, \"low\", 1.0)";
        let (rest, full) = (body_at(film, 0.0), body_at(film, 1.0));
        assert!(full > rest + 0.02, "{rest} {full}");
        assert!((body_at(film, 0.999) - full).abs() < 1e-3, "no jump at the cut");
    }
}
