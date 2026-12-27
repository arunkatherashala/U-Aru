//! `world`: what a world consists of, and its physics.

use std::fmt::Write;
use std::time::Instant;
use studio_core::Project;
use studio_world::{bake, scatter, terrain, Baked};

/// A number that is the same for the same keys, bit for bit.
pub fn digest(b: &Baked) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325u64;
    let mut add = |v: u32| h = (h ^ u64::from(v)).wrapping_mul(0x0000_0100_0000_01B3);
    for (id, keys) in &b.clip.tracks {
        format!("{id:?}").bytes().for_each(|b| add(b.into()));
        for k in keys {
            add(k.time.to_bits());
            k.value.iter().for_each(|v| add(v.to_bits()));
        }
    }
    h
}

/// Runs every simulation again. The report has the times only without `hash`,
/// so that two reports of the same project are equal.
pub fn run(p: &mut Project, hash: bool) -> Result<String, Box<dyn std::error::Error>> {
    let mut out = String::new();
    let w = p.shared_world();
    if let Some(t) = &w.terrain {
        let start = Instant::now();
        let g = terrain::Ground::new(t.clone());
        let chunks = g.build_all(|_, _| 1);
        let triangles: usize = chunks.iter().flat_map(|c| c.iter()).map(|(_, m)| m.data.triangle_count()).sum();
        let (points, side) = (g.field.heights.len(), g.chunks_per_side());
        write!(out, "terrain {:?}: {points} points, {side}x{side} chunks, {triangles} triangles", t.name)?;
        if !hash {
            write!(out, ", built in {:.3} s", start.elapsed().as_secs_f64())?;
        }
        writeln!(out, "\n{:016x}  terrain", g.digest(1))?;
    }
    for s in &w.scatters {
        writeln!(out, "scatter {:?}: {} x {}", s.name, scatter::places(w.terrain.as_ref(), s).len(), s.prop)?;
    }
    writeln!(out, "{} props, {} bodies, {} constraints", w.props.len(), w.bodies.len(), w.constraints.len())?;
    let mut order: Vec<&String> = w.simulations.keys().collect();
    order.sort_by_key(|n| w.simulations[*n].follow.as_ref().is_some_and(|f| w.simulations.contains_key(f)));
    for name in order {
        let start = Instant::now();
        let b = bake(p, name)?;
        write!(out, "simulation {name:?}: {:.1} s, {} bodies, {} keys", b.clip.seconds, b.bodies, b.keys)?;
        write!(out, ", overlap at the end {:.1} mm", b.overlap * 1e3)?;
        if !hash {
            write!(out, ", took {:.2} s", start.elapsed().as_secs_f64())?;
        }
        writeln!(out, "\n{:016x}  keys of {name:?}", digest(&b))?;
        b.command().apply(p)?;
    }
    Ok(out)
}
