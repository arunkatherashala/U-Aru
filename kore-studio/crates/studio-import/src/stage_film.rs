//! The world of a scene written node by node, and the keys its simulations make.

use crate::killer::Ids;
use crate::{Builder, Import, ImportError, Result};
use killer_vm::stage::StageDef;
use std::collections::BTreeMap;
use studio_core::world::WorldDef;
use studio_core::{Command, Project};

/// Adds the world of the script to the project's. `clips` leads from the clip
/// names of the script to those of the project.
pub(crate) fn add_world(
    b: &mut Builder,
    stage: &StageDef,
    project: &Project,
    ids: &Ids,
    clips: &BTreeMap<String, String>,
) {
    let node = |id: u64| ids.nodes.get(&id).map_or(id, |n| n.0);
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
    // A command that does not apply says why when it is applied, not here.
    if import.command.clone().apply(&mut after).is_err() {
        return Ok(import);
    }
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
