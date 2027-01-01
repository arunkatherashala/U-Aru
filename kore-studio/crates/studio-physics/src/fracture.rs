//! A box broken into convex pieces (Voronoi cells of random points).

use crate::hull::{ring, Hull};
use glam::Vec3;

/// The middle points of the pieces, spread over the box.
fn sites(size: Vec3, pieces: u32, seed: u32) -> Vec<Vec3> {
    let mut x = u64::from(seed).wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut random = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 40) as f32 / (1u64 << 24) as f32 - 0.5
    };
    // Pieces of a wall go through its whole thickness; slanted cuts would let
    // them slide off each other.
    let mut spread = size;
    let thin = size.min_position();
    let next = (0..3).filter(|i| *i != thin).map(|i| size[i]).fold(f32::MAX, f32::min);
    if size[thin] < 0.35 * next {
        spread[thin] *= 0.02;
    }
    let mut out: Vec<Vec3> = Vec::new();
    for _ in 0..pieces {
        // The best of a few tries keeps pieces of similar size.
        let mut best = (f32::MIN, Vec3::ZERO);
        for _ in 0..12 {
            let p = Vec3::new(random(), random(), random()) * spread;
            let gap = out.iter().map(|o| o.distance_squared(p)).fold(f32::MAX, f32::min);
            if gap > best.0 {
                best = (gap, p);
            }
        }
        out.push(best.1);
    }
    out
}

/// Piece number `piece` of a box of `size` around the origin, in the place it
/// has in the box. `None` when there is no such piece.
pub fn piece(size: Vec3, pieces: u32, seed: u32, piece: u32) -> Option<Hull> {
    cell(size, &sites(size, pieces, seed), piece as usize)
}

/// All pieces; the same as [`piece`] for each number.
pub fn pieces(size: Vec3, count: u32, seed: u32) -> Vec<Hull> {
    let sites = sites(size, count, seed);
    (0..sites.len()).filter_map(|i| cell(size, &sites, i)).collect()
}

fn cell(size: Vec3, sites: &[Vec3], i: usize) -> Option<Hull> {
    let own = *sites.get(i)?;
    let whole = Hull::cuboid(size * 0.5);
    let mut faces: Vec<Vec<Vec3>> =
        whole.faces.iter().map(|f| f.corners.iter().map(|c| whole.vertices[*c as usize]).collect()).collect();
    let mut others: Vec<(f32, Vec3)> =
        sites.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, s)| (s.distance(own), *s)).collect();
    others.sort_by(|a, b| a.0.total_cmp(&b.0));
    let eps = size.max_element() * 1e-5;
    for (distance, other) in others {
        let reach = faces.iter().flatten().map(|p| p.distance(own)).fold(0.0, f32::max);
        if distance * 0.5 > reach {
            break; // no plane further away can cut this piece
        }
        let n = (other - own).try_normalize()?;
        cut(&mut faces, n, n.dot((own + other) * 0.5), eps);
    }
    Hull::from_loops(&faces)
}

/// Keeps the part of a convex solid with `n . p <= d`.
fn cut(faces: &mut Vec<Vec<Vec3>>, n: Vec3, d: f32, eps: f32) {
    let mut rim: Vec<Vec3> = Vec::new();
    let mut out = Vec::with_capacity(faces.len() + 1);
    for f in faces.iter() {
        let mut kept = Vec::with_capacity(f.len() + 1);
        for (i, a) in f.iter().enumerate() {
            let b = f[(i + 1) % f.len()];
            let (sa, sb) = (n.dot(*a) - d, n.dot(b) - d);
            if sa <= eps {
                kept.push(*a);
                if sa >= -eps {
                    rim.push(*a);
                }
            }
            if (sa > eps && sb < -eps) || (sa < -eps && sb > eps) {
                // From the same end on both faces, so that both get the same bits.
                let (p, q, sp, sq) = if sa < sb { (*a, b, sa, sb) } else { (b, *a, sb, sa) };
                let x = p + (q - p) * (sp / (sp - sq));
                kept.push(x);
                rim.push(x);
            }
        }
        // A face that only touches the plane is replaced by the new face.
        let inside = kept.iter().any(|p| n.dot(*p) - d < -eps);
        if kept.len() >= 3 && inside {
            out.push(kept);
        }
    }
    let rim = ring(&rim, n, eps * 2.0);
    if rim.len() >= 3 {
        out.push(rim);
    }
    *faces = out;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn w11_pieces_fill_the_box_and_are_closed_and_convex() {
        for (size, count, seed) in
            [(Vec3::new(4.0, 3.0, 0.4), 40, 5), (Vec3::new(1.0, 1.0, 1.0), 12, 1), (Vec3::new(8.0, 3.0, 0.5), 150, 9)]
        {
            let all = pieces(size, count, seed);
            assert_eq!(all.len(), count as usize, "every piece closes");
            let sum: f64 = all.iter().map(|h| f64::from(h.volume)).sum();
            let want = f64::from(size.x) * f64::from(size.y) * f64::from(size.z);
            assert!((sum / want - 1.0).abs() < 1e-3, "{sum} of {want}");
            for (i, h) in all.iter().enumerate() {
                for f in &h.faces {
                    let out = h.vertices.iter().map(|v| f.normal.dot(*v) - f.offset).fold(f32::MIN, f32::max);
                    assert!(out < 1e-3, "piece {i} is convex: {out}");
                }
                // Euler: corners - edges + faces = 2.
                assert_eq!(h.vertices.len() + h.faces.len(), h.edges.len() + 2);
                assert_eq!(piece(size, count, seed, i as u32).as_ref(), Some(h));
            }
        }
        assert!(piece(Vec3::ONE, 3, 1, 3).is_none());
    }
}
