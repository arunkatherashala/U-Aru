//! Clips, shots, effects and the world of a scene written node by node.

use crate::{Builder, Import, ImportError, Result};
use killer_vm::stage::StageDef;
use std::collections::{BTreeMap, HashMap};
use studio_core::animation::free_name;
use studio_core::timeline::{Clip, EffectKind, Target};
use studio_core::world::WorldDef;
use studio_core::{AssetId, Command, NodeId, Project};

/// Adds them after what the project already has. `assets` and `nodes` lead from
/// the ids of the script to those of the project.
pub(crate) fn add(
    b: &mut Builder,
    stage: &StageDef,
    project: &Project,
    assets: &HashMap<AssetId, AssetId>,
    nodes: &HashMap<u64, NodeId>,
) {
    let node = |id: u64| nodes.get(&id).map_or(id, |n| n.0);
    let (t, own) = (&stage.timeline, project.timeline());
    let mut clips: BTreeMap<&str, String> = BTreeMap::new();
    for (name, c) in &t.clips {
        let taken = |n: &str| own.clips.contains_key(n) || clips.values().any(|v| v == n);
        let new = free_name(taken, name);
        let mut made = Clip { seconds: c.seconds, ..Clip::default() };
        for (id, keys) in &c.tracks {
            let mut id = *id;
            id.target = match id.target {
                Target::Node(n) => Target::Node(node(n)),
                Target::Material(m) => Target::Material(assets.get(&AssetId(m)).map_or(m, |a| a.0)),
            };
            b.report.tracks += 1;
            b.report.keys += keys.len();
            made.tracks.insert(id, keys.clone());
        }
        b.report.clips += 1;
        b.after.push(Command::PutClip { name: new.clone(), to: Some(Box::new(made)) });
        clips.insert(name, new);
    }
    let mut shots: BTreeMap<&str, String> = BTreeMap::new();
    for (name, s) in &t.shots {
        let taken = |n: &str| own.shots.contains_key(n) || shots.values().any(|v| v == n);
        let new = free_name(taken, name);
        let mut s = s.clone();
        s.camera = s.camera.map(node);
        for p in &mut s.plays {
            p.clip = clips.get(p.clip.as_str()).cloned().unwrap_or_default();
        }
        b.report.shots += 1;
        b.after.push(Command::PutShot { name: new.clone(), to: Some(Box::new(s)) });
        shots.insert(name, new);
    }
    if !t.cuts.is_empty() {
        let mut cuts = own.cuts.clone();
        cuts.extend(t.cuts.iter().cloned().map(|mut c| {
            c.shot = shots.get(c.shot.as_str()).cloned().unwrap_or_default();
            c
        }));
        b.after.push(Command::SetCuts(cuts));
    }
    if !t.effects.is_empty() {
        let mut effects = own.effects.clone();
        effects.extend(t.effects.iter().cloned().map(|mut e| {
            e.start += own.seconds();
            e.follow = e.follow.map(node);
            if let EffectKind::Cape { hides, .. } = &mut e.kind {
                *hides = hides.map(node);
            }
            e
        }));
        // A movie script adds its own effects before.
        b.after.push(Command::SetEffects(effects));
    }
    if stage.world.is_empty() {
        return;
    }
    let from = &stage.world;
    let mut w: WorldDef = project.world().clone();
    // There is one ground and one sky: those of the script.
    w.terrain = from.terrain.clone().or(w.terrain);
    w.sky = from.sky.clone().or(w.sky);
    w.scatters.extend(from.scatters.iter().cloned());
    w.props.extend(from.props.iter().cloned());
    w.weather.extend(from.weather.iter().cloned());
    w.bodies.extend(from.bodies.iter().map(|(id, body)| (node(*id), *body)));
    w.constraints.extend(from.constraints.iter().cloned().map(|mut c| {
        (c.first, c.second) = (node(c.first), c.second.map(node));
        c
    }));
    for (name, s) in &from.simulations {
        let clip = |n: &String| clips.get(n.as_str()).cloned().unwrap_or_default();
        let mut s = s.clone();
        s.follow = s.follow.as_ref().map(clip);
        w.simulations.insert(clip(name), s);
    }
    b.after.push(Command::SetWorld(Box::new(w)));
}

/// Runs simulations that have no keys yet and adds their keys to the import.
pub(crate) fn bake(mut import: Import, project: &Project) -> Result<Import> {
    let fail = |e: String| ImportError::Parse(e);
    let mut after = project.clone();
    import.command.clone().apply(&mut after).map_err(|e| fail(e.to_string()))?;
    let baked = studio_world::bake_missing(&after).map_err(fail)?;
    if let (false, Command::Batch(all)) = (baked.is_empty(), &mut import.command) {
        for b in baked {
            import.report.tracks += b.clip.tracks.len();
            import.report.keys += b.keys;
            all.push(b.command());
        }
    }
    Ok(import)
}
