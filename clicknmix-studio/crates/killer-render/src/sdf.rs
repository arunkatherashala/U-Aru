//! K Studios SDF ray-marching renderer with Cook-Torrance PBR.
//!
//! Original native implementation (no external shader/repo code):
//! sphere-tracing over the smooth-union field from
//! `killer_core::sdf`, gradient normals, GGX/Smith/Schlick PBR,
//! cone-traced penumbra soft shadows, 5-tap ambient occlusion,
//! one-bounce reflections for glossy floor/metal, subsurface wrap
//! for fruit skin, ACES filmic tone mapping + sRGB encode.
//! CPU + row threads today; the same field/BRDF port to GPU later.

use killer_core::math::Vec3;
use killer_core::sdf::{SdfMaterial, SdfPattern, SdfScene};

use crate::Frame;

fn v(x: f32, y: f32, z: f32) -> Vec3 { Vec3::new(x, y, z) }
fn clamp01(x: f32) -> f32 { x.clamp(0.0, 1.0) }
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = clamp01((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}
fn mul(a: Vec3, b: Vec3) -> Vec3 { v(a.x * b.x, a.y * b.y, a.z * b.z) }
fn lc(r: f32, g: f32, b: f32) -> Vec3 { v(r.powf(2.2), g.powf(2.2), b.powf(2.2)) }

// ---------- Cook-Torrance PBR (standard BRDF, own code) ----------

/// GGX/Trowbridge-Reitz normal distribution.
pub fn ggx_distribution(n_dot_h: f32, roughness: f32) -> f32 {
    let a = (roughness * roughness).max(1e-4);
    let a2 = a * a;
    let d = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    a2 / (std::f32::consts::PI * d * d)
}

/// Schlick-GGX geometry term for one direction.
pub fn geometry_schlick_ggx(n_dot_x: f32, roughness: f32) -> f32 {
    let r = roughness + 1.0;
    let k = r * r / 8.0;
    n_dot_x / (n_dot_x * (1.0 - k) + k).max(1e-6)
}

/// Smith geometry (view + light masking/shadowing).
pub fn geometry_smith(n_dot_v: f32, n_dot_l: f32, roughness: f32) -> f32 {
    geometry_schlick_ggx(n_dot_v, roughness)
        * geometry_schlick_ggx(n_dot_l, roughness)
}

/// Schlick Fresnel with material F0.
pub fn fresnel_schlick(cos_theta: f32, f0: Vec3) -> Vec3 {
    let m = (1.0 - clamp01(cos_theta)).powi(5);
    f0 + (v(1.0, 1.0, 1.0) - f0) * m
}

/// Full Cook-Torrance specular + Lambert diffuse for one light.
/// `radiance` already includes light color/intensity; the caller
/// multiplies by NdotL and shadow.
pub fn cook_torrance(albedo: Vec3, roughness: f32, metallic: f32,
                     n: Vec3, view: Vec3, light_dir: Vec3) -> Vec3 {
    let h = (view + light_dir).normalize();
    let n_dot_v = n.dot(view).max(0.0);
    let n_dot_l = n.dot(light_dir).max(0.0);
    let n_dot_h = n.dot(h).max(0.0);
    let h_dot_v = h.dot(view).max(0.0);
    let f0 = v(0.04, 0.04, 0.04).lerp(albedo, metallic);
    let d = ggx_distribution(n_dot_h, roughness);
    let g = geometry_smith(n_dot_v, n_dot_l, roughness);
    let f = fresnel_schlick(h_dot_v, f0);
    let denom = (4.0 * n_dot_v * n_dot_l).max(1e-4);
    let specular = f * (d * g / denom);
    let kd = (v(1.0, 1.0, 1.0) - f) * (1.0 - metallic);
    mul(kd, albedo) * (1.0 / std::f32::consts::PI) + specular
}

/// ACES filmic approximation (Narkowicz fit, standard curve).
pub fn aces_film(x: Vec3) -> Vec3 {
    let f = |c: f32| clamp01((c * (2.51 * c + 0.03))
                              / (c * (2.43 * c + 0.59) + 0.14));
    v(f(x.x), f(x.y), f(x.z))
}

// ---------- procedural fruit-skin patterns ----------

fn hash3(p: Vec3) -> f32 {
    let n = (p.x * 127.1 + p.y * 311.7 + p.z * 74.7).sin() * 43758.5453;
    n - n.floor()
}
fn value_noise(p: Vec3) -> f32 {
    let i = v(p.x.floor(), p.y.floor(), p.z.floor());
    let f = v(p.x - i.x, p.y - i.y, p.z - i.z);
    let u = v(f.x * f.x * (3.0 - 2.0 * f.x),
              f.y * f.y * (3.0 - 2.0 * f.y),
              f.z * f.z * (3.0 - 2.0 * f.z));
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    lerp(
        lerp(lerp(hash3(i), hash3(i + v(1.0, 0.0, 0.0)), u.x),
             lerp(hash3(i + v(0.0, 1.0, 0.0)), hash3(i + v(1.0, 1.0, 0.0)), u.x), u.y),
        lerp(lerp(hash3(i + v(0.0, 0.0, 1.0)), hash3(i + v(1.0, 0.0, 1.0)), u.x),
             lerp(hash3(i + v(0.0, 1.0, 1.0)), hash3(i + v(1.0, 1.0, 1.0)), u.x), u.y),
        u.z)
}

/// Returns (albedo, roughness) after pattern detail.
fn pattern_shade(m: &SdfMaterial, p: Vec3) -> (Vec3, f32) {
    let q = (p - m.pattern_origin) * m.pattern_scale;
    match m.pattern {
        SdfPattern::None => (m.albedo, m.roughness),
        SdfPattern::MelonRind => {
            // Bold wavy dark rind bands around the melon.
            let ang = q.x.atan2(q.z);
            let wave = (ang * 7.0 + (q.y * 2.2).sin() * 0.55).sin();
            let stripe = smoothstep(0.05, 0.55, wave);
            let pale = lc(0.42, 0.78, 0.34);
            let dark = lc(0.05, 0.34, 0.12);
            let grain = 0.94 + value_noise(p * 26.0) * 0.12;
            (dark.lerp(pale, stripe) * grain, m.roughness + stripe * 0.06)
        }
        SdfPattern::StrawberrySeeds => {
            // Seed pits in offset rows on the berry surface.
            let u = q.x * 9.0 + (q.y * 6.0).floor() * 0.5;
            let w = q.y * 8.0;
            let cell = v(u - u.floor() - 0.5, w - w.floor() - 0.5, 0.0);
            let seed = smoothstep(0.24, 0.10, cell.length());
            let blush = 0.92 + value_noise(p * 14.0) * 0.16;
            let base = m.albedo * blush;
            (base.lerp(lc(0.98, 0.82, 0.45), seed * 0.55),
             m.roughness + seed * 0.18)
        }
        SdfPattern::BananaRidges => {
            let ang = q.x.atan2(q.z);
            let ridge = 0.90 + 0.10 * (ang * 5.0).sin();
            let speckle = smoothstep(0.86, 0.97, value_noise(p * 18.0)) * 0.35;
            let base = m.albedo * ridge;
            (base.lerp(lc(0.55, 0.36, 0.12), speckle), m.roughness + speckle * 0.2)
        }
        SdfPattern::GrapeBloom => {
            // Powdery bloom: pale dusty patches over deep purple.
            let bloom = smoothstep(0.45, 0.85, value_noise(p * 6.0)) * 0.45;
            let base = m.albedo * (0.92 + value_noise(p * 30.0) * 0.16);
            (base.lerp(lc(0.78, 0.70, 0.95), bloom), m.roughness + bloom * 0.25)
        }
        SdfPattern::StudioFloor => {
            let checker = ((p.x * 1.1).floor() + (p.z * 1.1).floor()) as i32;
            let tone = if checker.rem_euclid(2) == 0 { 1.0 } else { 0.82 };
            let radial = 1.0 - smoothstep(2.0, 7.5, (p.x * p.x + p.z * p.z).sqrt()) * 0.45;
            (m.albedo * tone * radial, m.roughness)
        }
        SdfPattern::StudioWall => {
            // Soft radial studio glow behind the heroes.
            let d = ((p.x * 0.55).powi(2) + (p.y - 2.0).powi(2)).sqrt();
            let glow = 1.25 - smoothstep(0.5, 4.2, d) * 0.75;
            (m.albedo * glow, m.roughness)
        }
    }
}

// ---------- ray marching ----------

#[derive(Clone, Copy, Debug)]
pub struct SdfRenderSettings {
    pub max_steps: usize,
    pub max_dist: f32,
    pub epsilon: f32,
    pub exposure: f32,
    /// Sub-pixel samples per axis (1 = single, 2 = 2x2 jitter AA).
    pub samples: u32,
    pub reflections: bool,
}

impl Default for SdfRenderSettings {
    fn default() -> Self {
        Self { max_steps: 76, max_dist: 40.0, epsilon: 0.0030,
               exposure: 1.0, samples: 1, reflections: true }
    }
}

struct MarchHit { t: f32, material: SdfMaterial }

fn ray_march(scene: &SdfScene, ro: Vec3, rd: Vec3,
             settings: &SdfRenderSettings) -> Option<MarchHit> {
    let mut t = 0.02f32;
    for step in 0..settings.max_steps {
        let p = ro + rd * t;
        let hit = scene.eval(p);
        if hit.distance < settings.epsilon * (1.0 + t * 0.35) {
            let _ = step;
            return Some(MarchHit { t, material: hit.material });
        }
        // 0.92 safety factor: smooth-union fields slightly
        // overestimate distance near seams.
        t += (hit.distance * 0.92).max(0.004);
        if t > settings.max_dist { return None; }
    }
    None
}

/// Penumbra soft shadow: cone-trace toward the light; the closest
/// approach ratio gives a smooth penumbra that widens with distance.
pub fn soft_shadow(scene: &SdfScene, ro: Vec3, rd: Vec3,
                   max_dist: f32, softness: f32) -> f32 {
    let mut res = 1.0f32;
    let mut t = 0.03f32;
    for _ in 0..20 {
        let h = scene.distance(ro + rd * t);
        if h < 0.001 { return 0.0; }
        res = res.min(softness * h / t);
        t += h.clamp(0.06, 0.70);
        if t > max_dist { break; }
    }
    clamp01(res)
}

/// 5-tap SDF ambient occlusion along the normal.
pub fn ambient_occlusion(scene: &SdfScene, p: Vec3, n: Vec3) -> f32 {
    let mut occ = 0.0f32;
    let mut weight = 1.0f32;
    for i in 0..3 {
        let h = 0.03 + 0.18 * i as f32;
        let d = scene.distance(p + n * h);
        occ += (h - d).max(0.0) * weight;
        weight *= 0.72;
    }
    clamp01(1.0 - 2.4 * occ)
}

struct Light { dir: Vec3, color: Vec3, shadow: bool }

fn shade(scene: &SdfScene, p: Vec3, n: Vec3, view: Vec3,
         material: &SdfMaterial, settings: &SdfRenderSettings,
         depth: usize) -> Vec3 {
    let (albedo, roughness) = pattern_shade(material, p);
    let lights = [
        Light { dir: v(0.55, 0.85, 0.65).normalize(),
                color: v(3.4, 3.05, 2.65), shadow: true },   // warm key
        Light { dir: v(-0.75, 0.35, 0.55).normalize(),
                color: v(0.85, 1.0, 1.35), shadow: false },  // cool fill
        Light { dir: v(-0.25, 0.75, -0.85).normalize(),
                color: v(2.2, 1.9, 1.55), shadow: false },   // rim
    ];
    let ao = if depth == 0 { ambient_occlusion(scene, p, n) } else { 0.85 };
    // Hemisphere ambient: sky tint up, floor bounce down.
    let hemi = v(0.16, 0.18, 0.26).lerp(v(0.38, 0.42, 0.58), n.y * 0.5 + 0.5);
    let mut col = mul(hemi, albedo) * ao * (1.0 - material.metallic * 0.75);
    for light in &lights {
        let n_dot_l = n.dot(light.dir).max(0.0);
        let shadow = if light.shadow && depth == 0 {
            soft_shadow(scene, p + n * 0.012, light.dir, 9.0, 14.0)
        } else { 1.0 };
        let brdf = cook_torrance(albedo, roughness, material.metallic,
                                 n, view, light.dir);
        col = col + mul(brdf, light.color) * (n_dot_l * shadow);
        // Subsurface wrap + backlight transmission for fruit skin.
        if material.subsurface > 0.01 {
            let wrap = 0.55 * material.subsurface;
            let wrapped = clamp01((n.dot(light.dir) + wrap) / (1.0 + wrap));
            let back = view.dot(light.dir * -1.0).max(0.0).powi(3);
            let sss = mul(albedo, light.color)
                * (wrapped * wrapped * 0.16 + back * 0.22)
                * material.subsurface * shadow;
            col = col + sss;
        }
    }
    // One-bounce reflection for glossy floor / metal / lenses.
    if settings.reflections && depth == 0 && roughness < 0.40
        && (material.metallic > 0.4 || material.pattern == SdfPattern::StudioFloor) {
        let refl = view * -1.0 + n * (2.0 * n.dot(view));
        let f0 = v(0.04, 0.04, 0.04).lerp(albedo, material.metallic);
        let fres = fresnel_schlick(n.dot(view).max(0.0), f0);
        let strength = (1.0 - roughness) * (0.25 + material.metallic * 0.75);
        let reflected = match ray_march(scene, p + n * 0.015, refl.normalize(),
                                        settings) {
            Some(hit) => {
                let rp = p + n * 0.015 + refl.normalize() * hit.t;
                let rn = scene.normal(rp);
                shade(scene, rp, rn, refl.normalize() * -1.0,
                      &hit.material, settings, depth + 1)
            }
            None => sky(refl),
        };
        col = col + mul(reflected, fres) * strength;
    }
    col + material.emissive
}

fn sky(rd: Vec3) -> Vec3 {
    let t = clamp01(rd.y * 0.5 + 0.5);
    v(0.10, 0.09, 0.18).lerp(v(0.42, 0.46, 0.68), t)
}

fn render_pixel(scene: &SdfScene, ro: Vec3, rd: Vec3,
                settings: &SdfRenderSettings) -> Vec3 {
    match ray_march(scene, ro, rd, settings) {
        Some(hit) => {
            let p = ro + rd * hit.t;
            let n = scene.normal(p);
            let mut col = shade(scene, p, n, rd * -1.0, &hit.material,
                                settings, 0);
            // Gentle distance fog toward the backdrop tone.
            let fog = 1.0 - (-0.0035 * hit.t * hit.t).exp();
            col = col.lerp(v(0.20, 0.18, 0.32), fog.clamp(0.0, 0.55));
            col
        }
        None => sky(rd),
    }
}

/// Render the SDF scene. Camera looks from `eye` toward `target`
/// with vertical FOV `fov_degrees`. Rows render on std threads.
pub fn render_sdf(scene: &SdfScene, width: u32, height: u32,
                  eye: Vec3, target: Vec3, fov_degrees: f32,
                  settings: &SdfRenderSettings) -> Frame {
    let forward = (target - eye).normalize();
    let right = forward.cross(Vec3::Y).normalize();
    let up = right.cross(forward);
    let tan_half = (fov_degrees.to_radians() * 0.5).tan();
    let aspect = width as f32 / height as f32;
    let samples = settings.samples.max(1);
    let threads = std::thread::available_parallelism()
        .map(|n| n.get()).unwrap_or(4).min(4);
    let rows_per = (height as usize).div_ceil(threads);
    let mut pixels = vec![0u8; (width * height * 3) as usize];
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for chunk in 0..threads {
            let y0 = chunk * rows_per;
            if y0 >= height as usize { break; }
            let y1 = ((chunk + 1) * rows_per).min(height as usize);
            let settings = *settings;
            handles.push(scope.spawn(move || {
                let mut out = Vec::with_capacity((y1 - y0) * width as usize * 3);
                for y in y0..y1 {
                    for x in 0..width {
                        let mut acc = Vec3::ZERO;
                        for sy in 0..samples {
                            for sx in 0..samples {
                                let jx = (sx as f32 + 0.5) / samples as f32;
                                let jy = (sy as f32 + 0.5) / samples as f32;
                                let u = ((x as f32 + jx) / width as f32 * 2.0 - 1.0)
                                    * aspect * tan_half;
                                let w = (1.0 - (y as f32 + jy) / height as f32 * 2.0)
                                    * tan_half;
                                let rd = (forward + right * u + up * w).normalize();
                                acc = acc + render_pixel(scene, eye, rd, &settings);
                            }
                        }
                        let n = (samples * samples) as f32;
                        let col = aces_film(acc * (settings.exposure / n));
                        // sRGB encode.
                        let enc = |c: f32| (clamp01(c).powf(1.0 / 2.2) * 255.0 + 0.5) as u8;
                        out.extend_from_slice(&[enc(col.x), enc(col.y), enc(col.z)]);
                    }
                }
                (y0, out)
            }));
        }
        for handle in handles {
            let (y0, data) = handle.join().expect("sdf render thread");
            let start = y0 * width as usize * 3;
            pixels[start..start + data.len()].copy_from_slice(&data);
        }
    });
    Frame { width, height, pixels }
}

/// Benchmark framing for the four-hero SDF scene.
pub fn render_fruit_heroes_sdf(width: u32, height: u32,
                               settings: &SdfRenderSettings) -> Frame {
    let scene = killer_core::sdf::fruit_heroes_sdf_scene();
    render_sdf(&scene, width, height,
               v(0.0, 1.95, 8.9), v(0.0, 1.48, 0.0), 39.0, settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pbr_terms_behave() {
        // GGX peaks at N=H and falls off; smoother = sharper peak.
        let peak = ggx_distribution(1.0, 0.25);
        let off = ggx_distribution(0.7, 0.25);
        assert!(peak > off * 4.0, "peak {peak} off {off}");
        assert!(ggx_distribution(1.0, 0.1) > ggx_distribution(1.0, 0.6));
        // Fresnel: dielectric F0 at normal incidence, ->1 grazing.
        let f0 = v(0.04, 0.04, 0.04);
        assert!((fresnel_schlick(1.0, f0).x - 0.04).abs() < 1e-6);
        assert!(fresnel_schlick(0.0, f0).x > 0.99);
        // Geometry stays in 0..1 and drops at grazing.
        let g_face = geometry_smith(1.0, 1.0, 0.4);
        let g_graze = geometry_smith(0.05, 1.0, 0.4);
        assert!((0.0..=1.0).contains(&g_face) && g_graze < g_face);
    }

    #[test]
    fn aces_rolls_off_highlights() {
        let mid = aces_film(v(0.5, 0.5, 0.5)).x;
        let hot = aces_film(v(4.0, 4.0, 4.0)).x;
        let hotter = aces_film(v(40.0, 40.0, 40.0)).x;
        assert!(mid > 0.3 && mid < 0.65, "mid {mid}");
        assert!(hot > 0.85 && hot < 1.0 && hotter <= 1.0 && hotter > hot);
        assert!(aces_film(Vec3::ZERO).x.abs() < 1e-6);
    }

    #[test]
    fn soft_shadow_and_ao_ground_heroes() {
        let scene = killer_core::sdf::fruit_heroes_sdf_scene();
        let key = v(0.55, 0.85, 0.65).normalize();
        // Floor point in the watermelon's shadow cone vs open floor.
        let shaded = soft_shadow(&scene, v(-4.1, 0.02, -0.7), key, 14.0, 14.0);
        let open = soft_shadow(&scene, v(0.0, 0.02, 3.2), key, 14.0, 14.0);
        assert!(shaded < open - 0.25, "shaded {shaded} open {open}");
        assert!(open > 0.9, "open {open}");
        // AO darker in the crevice between grapes than on top.
        let crevice = ambient_occlusion(&scene, v(3.45, 1.55, 0.42),
                                        v(0.0, 0.3, 0.95).normalize());
        let top = ambient_occlusion(&scene, v(3.45, 2.75, 0.0), Vec3::Y);
        assert!(crevice < top, "crevice {crevice} top {top}");
    }

    #[test]
    fn sdf_render_produces_lit_frame() {
        let settings = SdfRenderSettings { samples: 1, ..Default::default() };
        let frame = render_fruit_heroes_sdf(160, 90, &settings);
        let m = crate::frame_metrics(&frame);
        assert!(m.mean_luma > 0.12 && m.mean_luma < 0.75, "luma {}", m.mean_luma);
        assert!(m.clipped_white_pct < 2.0, "clip {}", m.clipped_white_pct);
        // Centre pixel is a hero, not backdrop.
        let c = frame.pixel(80, 45);
        assert!(c[0] as i32 + c[1] as i32 + c[2] as i32 > 120, "centre {c:?}");
    }
}
