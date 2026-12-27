//! Ground from noise: heights, chunks with levels of detail, material layers.

use crate::Cache;
use killer_core::world::{Layer, Noise, Terrain, CHUNK};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use studio_core::glam::{Vec2, Vec3};
use studio_core::{MeshAsset, MeshData};
use studio_physics::HeightField;

/// The coarsest chunks keep every 16th line.
pub const STEPS: [u32; 5] = [1, 2, 4, 8, 16];

/// One layer of a chunk: number of the layer and its triangles.
pub type Part = (usize, Arc<MeshAsset>);

type Chunks = BTreeMap<(u32, u32, u32), Arc<Vec<Part>>>;

pub struct Ground {
    pub def: Terrain,
    pub field: HeightField,
    chunks: Mutex<Chunks>,
}

/// The ground of a recipe. Made once and kept while it is in use.
pub fn ground(def: &Terrain) -> Arc<Ground> {
    static STORE: Cache<Terrain, Ground> = Cache::new(4);
    STORE.get(def, || Ground::new(def.clone()))
}

fn hash(x: i32, z: i32, seed: u32) -> u32 {
    let mut h =
        (x as u32).wrapping_mul(0x8DA6_B343) ^ (z as u32).wrapping_mul(0xD816_3841) ^ seed.wrapping_mul(0xCB1A_B31F);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

/// Gradient noise from about -1 to 1.
pub fn noise(x: f32, z: f32, seed: u32) -> f32 {
    const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
    const G: [(f32, f32); 8] = [(1.0, 0.0), (D, D), (0.0, 1.0), (-D, D), (-1.0, 0.0), (-D, -D), (0.0, -1.0), (D, -D)];
    let (fx, fz) = (x.floor(), z.floor());
    let (ix, iz, u, v) = (fx as i32, fz as i32, x - fx, z - fz);
    let slope = |i: i32, j: i32| {
        let g = G[(hash(ix.wrapping_add(i), iz.wrapping_add(j), seed) >> 13) as usize & 7];
        g.0 * (u - i as f32) + g.1 * (v - j as f32)
    };
    let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (su, sv) = (ease(u), ease(v));
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    mix(mix(slope(0, 0), slope(1, 0), su), mix(slope(0, 1), slope(1, 1), su), sv) * 1.414
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Height of a recipe at a place.
pub fn height(t: &Terrain, x: f32, z: f32) -> f32 {
    let (mut px, mut pz) = (x / t.scale, z / t.scale);
    let (mut sum, mut whole, mut strength) = (0.0, 0.0, 1.0);
    for octave in 0..t.octaves {
        let n = noise(px, pz, t.seed.wrapping_add(octave.wrapping_mul(7919)));
        sum += strength
            * match t.noise {
                Noise::Fbm => 0.5 + 0.5 * n,
                Noise::Ridged => {
                    let r = 1.0 - n.abs();
                    r * r
                }
            };
        whole += strength;
        strength *= t.gain;
        // Turned a little each time, which hides the grid of the noise.
        (px, pz) = ((px * 0.8 - pz * 0.6) * 2.03 + 11.7, (px * 0.6 + pz * 0.8) * 2.03 + 5.3);
    }
    let mut h = t.base + t.height * sum / whole;
    for hill in &t.hills {
        let d = Vec2::new(x - hill.at[0], z - hill.at[1]).length() / hill.radius;
        h += hill.height * smooth(1.0 - d);
    }
    for f in &t.flats {
        let d = Vec2::new(x - f.at[0], z - f.at[1]).length() - f.radius;
        h += (f.level - h) * smooth(1.0 - d / f.blend);
    }
    h
}

/// Runs `each` for the numbers below `count` on all processors; results in order.
fn in_parallel<T: Send>(count: usize, each: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(count.max(1));
    if threads < 2 {
        return (0..count).map(each).collect();
    }
    let each = &each;
    std::thread::scope(|s| {
        let part = |t: usize| (count * t / threads)..(count * (t + 1) / threads);
        let running: Vec<_> = (0..threads).map(|t| s.spawn(move || part(t).map(each).collect::<Vec<T>>())).collect();
        running.into_iter().flat_map(|r| r.join().expect("terrain threads do not panic")).collect()
    })
}

impl Ground {
    pub fn new(mut def: Terrain) -> Ground {
        if def.layers.is_empty() {
            def.layers.push(Layer::new("ground"));
        }
        let side = def.cells as usize + 1;
        let (cell, start) = (def.size / def.cells as f32, -def.size * 0.5);
        let row = |z: usize| -> Vec<f32> {
            (0..side).map(|x| height(&def, start + x as f32 * cell, start + z as f32 * cell)).collect()
        };
        let heights = in_parallel(side, row).concat();
        let field = HeightField { side, heights: Arc::new(heights), origin: Vec2::splat(start), cell };
        Ground { def, field, chunks: Mutex::default() }
    }

    /// Height and normal at a place; the border goes on outside.
    pub fn at(&self, x: f32, z: f32) -> (f32, Vec3) {
        let half = self.def.size * 0.5;
        self.field.sample(x.clamp(-half, half), z.clamp(-half, half)).unwrap_or((0.0, Vec3::Y))
    }

    pub fn chunks_per_side(&self) -> u32 {
        self.def.cells / CHUNK
    }

    /// Lines to skip in a chunk seen from `eye`.
    pub fn step(&self, cx: u32, cz: u32, eye: Vec3) -> u32 {
        if self.def.lod <= 0.0 {
            return 1;
        }
        let size = self.def.size / self.chunks_per_side() as f32;
        let middle = |c: u32| (c as f32 + 0.5) * size - self.def.size * 0.5;
        let way = Vec2::new(eye.x - middle(cx), eye.z - middle(cz)).length() - size * 0.7;
        let mut level = 0;
        let mut reach = self.def.lod;
        while way > reach && level + 1 < STEPS.len() {
            level += 1;
            reach *= 2.0;
        }
        STEPS[level]
    }

    /// Smooth normal of a grid point, from its neighbours.
    fn normal(&self, x: usize, z: usize) -> Vec3 {
        let last = self.field.side - 1;
        let (x0, x1, z0, z1) = (x.saturating_sub(1), (x + 1).min(last), z.saturating_sub(1), (z + 1).min(last));
        let f = &self.field;
        let dx = (f.at(x1, z) - f.at(x0, z)) / ((x1 - x0) as f32 * f.cell);
        let dz = (f.at(x, z1) - f.at(x, z0)) / ((z1 - z0) as f32 * f.cell);
        Vec3::new(-dx, 1.0, -dz).normalize()
    }

    /// Layer of a place with this slope.
    pub fn layer_at(&self, p: Vec3, slope_degrees: f32) -> usize {
        let mut out = 0;
        for (i, l) in self.def.layers.iter().enumerate().skip(1) {
            let n = if l.wobble > 0.0 {
                let own = self.def.seed.wrapping_add(i as u32 * 131);
                l.wobble * (0.65 * noise(p.x * 0.11, p.z * 0.11, own) + 0.35 * noise(p.x * 0.47, p.z * 0.47, own))
            } else {
                0.0
            };
            let within = |v: f32, r: [f32; 2]| (r[0]..=r[1]).contains(&v);
            // The outer ends of a rule are not moved: nothing is steeper than 90 degrees.
            if within((slope_degrees + n).clamp(0.0, 90.0), l.slope) && within(p.y + n, l.level) {
                out = i;
            }
        }
        out
    }

    /// Triangles of one chunk by layer, in world space, with skirts.
    pub fn build_chunk(&self, cx: u32, cz: u32, step: u32) -> Vec<(usize, MeshData)> {
        let (n, step) = ((CHUNK / step) as usize, step as usize);
        let (x0, z0) = ((cx * CHUNK) as usize, (cz * CHUNK) as usize);
        let f = &self.field;
        let place = |i: usize, j: usize| {
            let (x, z) = (x0 + i * step, z0 + j * step);
            Vec3::new(f.origin.x + x as f32 * f.cell, f.at(x, z), f.origin.y + z as f32 * f.cell)
        };
        let row = n + 1;
        let points: Vec<Vec3> = (0..row * row).map(|k| place(k % row, k / row)).collect();
        let normals: Vec<Vec3> =
            (0..row * row).map(|k| self.normal(x0 + k % row * step, z0 + k / row * step)).collect();
        // For each layer the triangles, as numbers of points; skirt points follow the grid.
        let mut lists: Vec<Vec<u32>> = vec![Vec::new(); self.def.layers.len()];
        let mut layer_of = Vec::with_capacity(n * n * 2);
        for j in 0..n {
            for i in 0..n {
                let a = j * row + i;
                for t in [[a, a + row, a + row + 1], [a, a + row + 1, a + 1]] {
                    let [p, q, r] = t.map(|k| points[k]);
                    let up = (q - p).cross(r - p).normalize().y.clamp(0.0, 1.0);
                    let layer = self.layer_at((p + q + r) / 3.0, up.acos().to_degrees());
                    layer_of.push(layer);
                    lists[layer].extend(t.map(|k| k as u32));
                }
            }
        }
        let drop = self.skirt(cx, cz);
        let first = (row * row) as u32;
        let mut hems: Vec<usize> = Vec::with_capacity(4 * row);
        // Sides in an order that has the outside on the right: the wall then faces out.
        let sides: [&dyn Fn(usize) -> usize; 4] = [&|k| n - k, &|k| k * row, &|k| n * row + k, &|k| (n - k) * row + n];
        for side in sides {
            for k in 0..=n {
                hems.push(side(k));
                if k == n {
                    break;
                }
                let (a, b) = (side(k), side(k + 1));
                let (la, lb) = (first + hems.len() as u32 - 1, first + hems.len() as u32);
                // The layer of the triangle at this edge.
                let (i, j) = (a.min(b) % row, a.min(b) / row);
                let square = j.min(n - 1) * n + i.min(n - 1);
                let layer = layer_of[square * 2 + usize::from(a.abs_diff(b) == 1 && j < n || i == n)];
                lists[layer].extend([a as u32, la, lb, a as u32, lb, b as u32]);
            }
        }
        let mut out = Vec::new();
        let mut renamed = vec![u32::MAX; points.len() + hems.len()];
        for (layer, list) in lists.iter().enumerate().filter(|(_, l)| !l.is_empty()) {
            renamed.fill(u32::MAX);
            let mut m = MeshData { indices: Vec::with_capacity(list.len()), ..MeshData::default() };
            for k in list {
                let k = *k as usize;
                if renamed[k] == u32::MAX {
                    renamed[k] = m.positions.len() as u32;
                    let on_grid = if k < points.len() { k } else { hems[k - points.len()] };
                    let mut p = points[on_grid];
                    if k >= points.len() {
                        p.y -= drop;
                    }
                    m.positions.push(p.to_array());
                    m.normals.push(normals[on_grid].to_array());
                    m.uvs.push([p.x * 0.05, p.z * 0.05]);
                }
                m.indices.push(renamed[k]);
            }
            out.push((layer, m));
        }
        out
    }

    /// Depth of the skirt: more than the largest step between levels of detail
    /// along the border of the chunk.
    pub fn skirt(&self, cx: u32, cz: u32) -> f32 {
        let (x0, z0, n) = ((cx * CHUNK) as usize, (cz * CHUNK) as usize, CHUNK as usize);
        let coarse = STEPS[STEPS.len() - 1] as usize;
        let mut most = 0.0f32;
        let sides: [&dyn Fn(usize) -> f32; 4] = [
            &|k| self.field.at(x0 + k, z0),
            &|k| self.field.at(x0 + k, z0 + n),
            &|k| self.field.at(x0, z0 + k),
            &|k| self.field.at(x0 + n, z0 + k),
        ];
        for side in sides {
            for step in STEPS.iter().map(|s| *s as usize).filter(|s| *s > 1 && *s <= coarse) {
                for k in 0..n {
                    let (a, b) = (k / step * step, k / step * step + step);
                    let u = (k - a) as f32 / step as f32;
                    most = most.max((side(k) - (side(a) + (side(b) - side(a)) * u)).abs());
                }
            }
        }
        // Both neighbours may be off, in opposite directions.
        most * 2.0 + self.field.cell * 0.1
    }

    /// Like [`Ground::build_chunk`], kept for the next picture.
    pub fn chunk(&self, cx: u32, cz: u32, step: u32) -> Arc<Vec<Part>> {
        let lock = || self.chunks.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(c) = lock().get(&(cx, cz, step)) {
            return c.clone();
        }
        let asset = |(layer, m): (usize, MeshData)| {
            let m = MeshAsset::imported("terrain", m).ok()?;
            Some((layer, Arc::new(m)))
        };
        let made: Arc<Vec<Part>> = Arc::new(self.build_chunk(cx, cz, step).into_iter().filter_map(asset).collect());
        lock().insert((cx, cz, step), made.clone());
        made
    }

    /// Makes all chunks at these steps at once.
    pub fn build_all(&self, step: impl Fn(u32, u32) -> u32 + Sync) -> Vec<Arc<Vec<Part>>> {
        let side = self.chunks_per_side();
        let all: Vec<_> = (0..side * side).map(|i| (i % side, i / side, step(i % side, i / side))).collect();
        // Threads only for what is missing: most pictures have every chunk already.
        let known = self.chunks.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let missing: Vec<_> = all.iter().filter(|c| !known.contains_key(c)).collect();
        let mut made = in_parallel(missing.len(), |i| {
            let (cx, cz, step) = *missing[i];
            self.chunk(cx, cz, step)
        })
        .into_iter();
        all.iter().map(|c| known.get(c).cloned().unwrap_or_else(|| made.next().expect("one for each"))).collect()
    }

    /// A number that is the same for the same triangles.
    pub fn digest(&self, step: u32) -> u64 {
        let mut h = 0xCBF2_9CE4_8422_2325u64;
        let mut add = |v: u32| h = (h ^ u64::from(v)).wrapping_mul(0x0000_0100_0000_01B3);
        for (layer, m) in self.build_all(|_, _| step).iter().flat_map(|c| c.iter()) {
            add(*layer as u32);
            m.data.positions.iter().chain(&m.data.normals).flatten().for_each(|v| add(v.to_bits()));
            m.data.indices.iter().for_each(|i| add(*i));
        }
        h
    }
}
