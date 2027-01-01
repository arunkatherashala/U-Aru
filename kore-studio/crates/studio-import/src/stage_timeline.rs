//! The timeline of a scene script, moved over to the ids and names of a project.

use crate::killer::Ids;
use crate::Builder;
use std::collections::BTreeMap;
use studio_core::animation::free_name;
use studio_core::timeline::{Effect, EffectKind, Shot, Target, Timeline, TrackId};
use studio_core::{AssetId, Command, Project};

/// Clips, shots and effects of the script; its film goes after the project's. Returns the new name of each clip.
pub(crate) fn add(b: &mut Builder, t: &Timeline, project: &Project, ids: &Ids) -> BTreeMap<String, String> {
    if t.is_empty() {
        return BTreeMap::new();
    }
    let old = project.timeline();
    // The script was checked: everything it names is in the maps.
    let node = |n: u64| ids.nodes.get(&n).map_or(n, |n| n.0);
    let effect = |e: &Effect, start: f32| {
        let mut e = Effect { start: e.start + start, follow: e.follow.map(node), ..e.clone() };
        if let EffectKind::Cape { hides: Some(h), .. } = &mut e.kind {
            *h = node(*h);
        }
        e
    };

    let mut clip_names: BTreeMap<&str, String> = BTreeMap::new();
    for (name, clip) in &t.clips {
        let new = free_name(|n| old.clips.contains_key(n) || clip_names.values().any(|v| v == n), name);
        let mut clip = clip.clone();
        clip.tracks = std::mem::take(&mut clip.tracks)
            .into_iter()
            .map(|(id, keys)| {
                let target = match id.target {
                    Target::Node(n) => Target::Node(node(n)),
                    Target::Material(m) => Target::Material(ids.assets.get(&AssetId(m)).map_or(m, |a| a.0)),
                };
                (TrackId { target, ..id }, keys)
            })
            .collect();
        b.report.clips += 1;
        b.report.tracks += clip.tracks.len();
        b.report.keys += clip.tracks.values().map(Vec::len).sum::<usize>();
        b.after.push(Command::PutClip { name: new.clone(), to: Some(Box::new(clip)) });
        clip_names.insert(name, new);
    }
    let mut shot_names: BTreeMap<&str, String> = BTreeMap::new();
    for (name, shot) in &t.shots {
        let new = free_name(|n| old.shots.contains_key(n) || shot_names.values().any(|v| v == n), name);
        let mut shot = Shot {
            camera: shot.camera.map(node),
            effects: shot.effects.iter().map(|e| effect(e, 0.0)).collect(),
            ..shot.clone()
        };
        shot.plays.iter_mut().for_each(|p| p.clip = clip_names[p.clip.as_str()].clone());
        b.report.shots += 1;
        b.after.push(Command::PutShot { name: new.clone(), to: Some(Box::new(shot)) });
        shot_names.insert(name, new);
    }
    let mut cuts = old.cuts.clone();
    cuts.extend(t.cuts.iter().map(|c| {
        let mut c = c.clone();
        c.shot = shot_names[c.shot.as_str()].clone();
        c
    }));
    b.after.push(Command::SetCuts(cuts));
    if !t.effects.is_empty() {
        let mut effects = old.effects.clone();
        effects.extend(t.effects.iter().map(|e| effect(e, old.seconds())));
        b.after.push(Command::SetEffects(effects));
    }
    clip_names.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}
