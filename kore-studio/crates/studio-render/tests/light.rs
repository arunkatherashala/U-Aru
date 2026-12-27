//! P5: lamps, shadows, sky light, lens and particles against formulas computed
//! here in 64 bit. Ids are those of docs/P5_light.md.

use std::f64::consts::PI;
use studio_core::glam::{DVec3, Vec2, Vec3};
use studio_core::view::View;
use studio_core::Project;
use studio_killer::film::frame_at;
use studio_render::{AdapterChoice, Offscreen, Overlay};

const DARK: &str = "studio.world_light(ambient = 0, intensity = 0)
studio.backdrop(\"vertical\", top = [0, 0, 0], bottom = [0, 0, 0])\n";
const WHITE_FLOOR: &str = "studio.object(\"Floor\", shape = \"plane\", size = 40, color = [1, 1, 1], roughness = 1)\n";

fn offscreen() -> Offscreen {
    Offscreen::new(AdapterChoice::default()).unwrap()
}

fn scene(text: &str) -> Project {
    studio_killer::project_from_script(&format!("{DARK}{text}")).unwrap()
}

/// A linear picture with its view.
struct Shot {
    size: (u32, u32),
    view: View,
    data: Vec<[f32; 4]>,
}

impl Shot {
    fn take(r: &mut Offscreen, p: &Project, size: (u32, u32)) -> Shot {
        let view = film_view(p, size);
        Shot { size, view, data: r.render_linear(p, &view, size).unwrap() }
    }
    fn at(&self, x: u32, y: u32) -> [f32; 4] {
        self.data[(y * self.size.0 + x) as usize]
    }
    fn uv(&self, x: u32, y: u32) -> Vec2 {
        Vec2::new((x as f32 + 0.5) / self.size.0 as f32, (y as f32 + 0.5) / self.size.1 as f32)
    }
    /// Pixels that show the floor, with their place on it.
    fn floor(&self, step: u32) -> Vec<(u32, u32, DVec3)> {
        let mut out = Vec::new();
        for y in (step / 2..self.size.1).step_by(step as usize) {
            for x in (step / 2..self.size.0).step_by(step as usize) {
                let ray = self.view.ray(self.uv(x, y));
                let t = -ray.origin.y / ray.dir.y;
                let at = ray.at(t);
                if t > 0.0 && at.abs().max_element() < 19.0 {
                    let depth = (at - ray.origin).dot(self.view.forward());
                    // Something else may stand in front.
                    if (self.at(x, y)[3] / depth - 1.0).abs() < 0.005 {
                        out.push((x, y, at.as_dvec3()));
                    }
                }
            }
        }
        out
    }
    /// Value of the floor pixel nearest to a place.
    fn near(&self, at: Vec3) -> f32 {
        let q = self.view.project(at).unwrap() * Vec2::new(self.size.0 as f32, self.size.1 as f32);
        self.at(q.x as u32, q.y as u32)[1]
    }
}

fn film_view(p: &Project, size: (u32, u32)) -> View {
    let (id, c) = p.render_camera().unwrap();
    View::new(p.scene().world(id), c, size.0 as f32 / size.1 as f32)
}

fn close(got: f32, want: f64, part: f64, what: &str) {
    let got = f64::from(got);
    assert!((got - want).abs() <= part * want.abs() + 1e-6, "{what}: got {got}, want {want}");
}

const ABOVE: &str = "studio.stage_camera(\"C\", at = [0, 6, 6], look_at = [0, 0, 0], fov = 50)\n";

#[test]
fn l1_point_light_on_a_matte_plane() {
    let mut r = offscreen();
    let lamp = "studio.light(\"L\", kind = \"point\", lumens = 5000, color = [1, 0.5, 0.25], at = [0.5, 2, -0.5], specular = false, shadow = false)";
    let s = Shot::take(&mut r, &scene(&format!("{WHITE_FLOOR}{ABOVE}{lamp}")), (320, 240));
    let places = s.floor(24);
    assert!(places.len() >= 40);
    for (x, y, at) in places {
        let to = DVec3::new(0.5, 2.0, -0.5) - at;
        let e = 5000.0 / (4.0 * PI) * (to.y / to.length()) / to.length_squared();
        for (i, c) in [1.0, 0.5, 0.25].into_iter().enumerate() {
            close(s.at(x, y)[i], c * e / PI / 100.0, 0.02, &format!("{at}"));
        }
    }
}

#[test]
fn l2_highlight_follows_ggx() {
    let mut r = offscreen();
    for rough in [0.3f64, 0.7] {
        let floor =
            format!("studio.object(\"F\", shape = \"plane\", size = 40, color = [0, 0, 0], roughness = {rough})\n");
        let lamp = "studio.light(\"L\", kind = \"point\", lumens = 60000, at = [0, 3, -3], radius = 0, shadow = false, color = [1, 1, 1])";
        let s = Shot::take(&mut r, &scene(&format!("{floor}{ABOVE}{lamp}")), (320, 240));
        let mut tested = 0;
        for (x, y, at) in s.floor(8) {
            let to = DVec3::new(0.0, 3.0, -3.0) - at;
            let (l, v) = (to.normalize(), (DVec3::new(0.0, 6.0, 6.0) - at).normalize());
            let h = (l + v).normalize();
            let a = rough * rough;
            let d = a * a / (PI * (h.y * h.y * (a * a - 1.0) + 1.0).powi(2));
            let g = |c: f64| c / (c * (1.0 - a / 2.0) + a / 2.0);
            let fresnel = 0.04 + 0.96 * (1.0 - v.dot(h)).powi(5);
            let brdf = d * g(l.y) * g(v.y) * fresnel / (4.0 * l.y * v.y);
            let want = brdf * l.y * 60000.0 / (4.0 * PI) / to.length_squared() / 100.0;
            if want > 0.01 {
                close(s.at(x, y)[1], want, 0.03, &format!("roughness {rough} at {at}"));
                tested += 1;
            }
        }
        assert!(tested >= 20, "{tested}");
    }
}

#[test]
fn l3_spot_cone() {
    let mut r = offscreen();
    let lamp = "studio.light(\"L\", kind = \"spot\", lumens = 3000, cone = 60, soft = 0.4, at = [0, 4, 0], look_at = [0, 0, 0], specular = false, shadow = false, color = [1, 1, 1])";
    let s = Shot::take(&mut r, &scene(&format!("{WHITE_FLOOR}{ABOVE}{lamp}")), (320, 240));
    let mut edge = Vec::new();
    let mut counts = [0; 3];
    for (x, y, at) in s.floor(4) {
        let to = DVec3::new(0.0, 4.0, 0.0) - at;
        let angle = (to.y / to.length()).acos().to_degrees();
        let full = 3000.0 / PI * (to.y / to.length()) / to.length_squared() / PI / 100.0;
        let got = s.at(x, y)[1];
        if angle < 17.9 {
            close(got, full, 0.02, "inside");
            counts[0] += 1;
        } else if angle > 30.1 {
            assert_eq!(got, 0.0, "outside, {angle}");
            counts[1] += 1;
        } else {
            edge.push((angle, f64::from(got) / full));
            counts[2] += 1;
        }
    }
    assert!(counts.iter().all(|c| *c > 20), "{counts:?}");
    edge.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert!(edge.windows(2).all(|w| w[1].1 <= w[0].1 + 0.01), "falls towards the edge");
}

#[test]
fn l4_area_light_equals_the_integral() {
    let mut r = offscreen();
    let lamp = "studio.light(\"L\", kind = \"area\", lumens = 8000, size = [2, 1], at = [0.5, 1.5, -1], look_at = [0, 0, 0.5], specular = false, shadow = false, color = [1, 1, 1])";
    let p = scene(&format!("{WHITE_FLOOR}{ABOVE}{lamp}"));
    let s = Shot::take(&mut r, &p, (320, 240));
    let world = p.scene().world(p.scene().find_by_name("L").unwrap()).as_dmat4();
    let normal = -world.z_axis.truncate();
    let radiance = 8000.0 / (PI * 2.0) / 100.0;
    let mut tested = 0;
    for (x, y, at) in s.floor(16) {
        let n = 120;
        let mut e = 0.0;
        for i in 0..n * n {
            let (u, v) = (((i % n) as f64 + 0.5) / n as f64 - 0.5, ((i / n) as f64 + 0.5) / n as f64 - 0.5);
            let q = world.transform_point3(DVec3::new(u * 2.0, v, 0.0));
            let to = q - at;
            let d2 = to.length_squared();
            let l = to / d2.sqrt();
            e += (l.y.max(0.0) * (-l).dot(normal).max(0.0) / d2) * 2.0 / (n * n) as f64;
        }
        let want = radiance * e / PI;
        if want > 0.002 {
            close(s.at(x, y)[1], want, 0.03, &format!("{at}"));
            tested += 1;
        }
    }
    assert!(tested >= 40, "{tested}");
}

fn lamp_text(kind: &str, from: Vec3, more: &str) -> String {
    let settings = match kind {
        "spot" => "kind = \"spot\", lumens = 20000, cone = 70, soft = 0.2",
        "point" => "kind = \"point\", lumens = 40000",
        _ => "lux = 3000, cascades = 4",
    };
    let at = format!("[{}, {}, {}]", from.x, from.y, from.z);
    format!(
        "studio.light(\"L\", {settings}, at = {at}, look_at = [0, 0, 0], specular = false, color = [1, 1, 1]{more})\n"
    )
}

#[test]
fn l6_no_acne_and_no_gap() {
    let mut r = offscreen();
    for kind in ["spot", "point", "sun"] {
        for degrees in [90.0f32, 60.0, 35.0, 15.0] {
            let a = degrees.to_radians();
            let from = Vec3::new(-a.cos(), a.sin(), 0.2 * a.cos()) * 5.0;
            // A second floor far below gives the maps some depth.
            let text = |more: &str| format!("{WHITE_FLOOR}{ABOVE}{}", lamp_text(kind, from, more));
            let on = Shot::take(&mut r, &scene(&text("")), (640, 480));
            let off = Shot::take(&mut r, &scene(&text(", shadow = false")), (640, 480));
            let (mut lit, mut wrong) = (0, 0);
            for (x, y, _) in on.floor(1) {
                let (a, b) = (on.at(x, y)[1], off.at(x, y)[1]);
                if b > 1e-3 {
                    lit += 1;
                    wrong += usize::from((a / b - 1.0).abs() > 0.02);
                }
            }
            assert!(lit > 50_000 && wrong * 1000 <= lit, "{kind} at {degrees}: {wrong} of {lit}");
        }
        let from = Vec3::new(-4.0, 4.0, 0.0);
        let stage = "studio.object(\"Box\", shape = \"cube\", size = 1, at = [0, 0.5, 0], color = [1, 1, 1])
            studio.stage_camera(\"C\", at = [3.5, 3, 0], look_at = [1.2, 0, 0], fov = 45)\n";
        let text = |more: &str| format!("{WHITE_FLOOR}{stage}{}", lamp_text(kind, from, more));
        let on = Shot::take(&mut r, &scene(&text("")), (640, 480));
        let off = Shot::take(&mut r, &scene(&text(", shadow = false")), (640, 480));
        let part = |x: f32| on.near(Vec3::new(x, 0.0, 0.05)) / off.near(Vec3::new(x, 0.0, 0.05));
        let start = (0..60).map(|i| 0.505 + i as f32 * 0.005).find(|x| part(*x) < 0.5).unwrap();
        assert!(start - 0.5 <= 0.04, "{kind}: shadow starts {} m from the box", start - 0.5);
        assert!(part(1.2) < 0.02, "{kind}: dark inside, {}", part(1.2));
        assert!(part(2.2) > 0.98, "{kind}: light behind the shadow, {}", part(2.2));
    }
}

/// Where the shadow of a floating slab falls to 90%, 50% and 10%, along x.
fn shadow_edge(r: &mut Offscreen, lamp: &str, height: f32) -> [f32; 3] {
    let text = |more: &str| {
        format!(
            "{WHITE_FLOOR}studio.object(\"Slab\", shape = \"cube\", size = 1, scale = [4, 0.05, 4], at = [2, {height}, 0])
            studio.stage_camera(\"C\", at = [-1, 0.9, 6], look_at = [0, 0, 0], fov = 40)
            {}",
            lamp.replace("specular = false", &format!("specular = false{more}"))
        )
    };
    let on = Shot::take(r, &scene(&text("")), (960, 540));
    let off = Shot::take(r, &scene(&text(", shadow = false")), (960, 540));
    let steps = 400;
    let mut sums = vec![(0.0f32, 0); steps];
    for (x, y, at) in on.floor(1) {
        let i = ((at.x + 2.0) / 4.0 * steps as f64) as usize;
        if at.z.abs() < 1.0 && at.x > -2.0 && i < steps {
            sums[i].0 += on.at(x, y)[1] / off.at(x, y)[1];
            sums[i].1 += 1;
        }
    }
    let line: Vec<(f32, f32)> = sums
        .iter()
        .enumerate()
        .filter(|(_, s)| s.1 > 0)
        .map(|(i, s)| (i as f32 / steps as f32 * 4.0 - 2.0, s.0 / s.1 as f32))
        .collect();
    [0.9, 0.5, 0.1].map(|v| line.iter().find(|(_, s)| *s < v).map_or(f32::NAN, |(x, _)| *x))
}

#[test]
fn l7_edges_get_softer_with_size_and_distance() {
    let mut r = offscreen();
    let mut width = |radius: f32, height: f32| {
        let lamp = format!("studio.light(\"L\", kind = \"spot\", cone = 90, lumens = 9000, at = [0, 5, 0], look_at = [0, 0, 0.001], specular = false, radius = {radius})");
        let e = shadow_edge(&mut r, &lamp, height);
        e[2] - e[0]
    };
    let by_size = [0.02, 0.15, 0.4].map(|s| width(s, 1.0));
    let by_height = [0.4, 1.0, 1.8].map(|h| width(0.3, h));
    for w in [by_size, by_height] {
        assert!(w[0] < w[1] && w[1] < w[2], "sizes {by_size:?}, heights {by_height:?}");
    }
}

#[test]
fn l8_cascades_are_sharper_at_the_same_place() {
    let mut r = offscreen();
    let mut edge = |cascades: u32| {
        let lamp = format!("studio.light(\"L\", lux = 9000, at = [0, 5, 0], look_at = [0, 0, 0.001], specular = false, radius = 0, cascades = {cascades})
            studio.object(\"Far\", shape = \"cube\", size = 2, at = [0, 1, -200])");
        shadow_edge(&mut r, &lamp, 1.0)
    };
    let (one, four) = (edge(1), edge(4));
    let (w1, w4) = (one[2] - one[0], four[2] - four[0]);
    assert!(w1 >= 2.0 * w4.max(0.01), "one map {w1} m, cascades {w4} m");
    assert!((one[1] - four[1]).abs() <= 0.1, "{one:?} {four:?}");
}

#[test]
fn l9_the_sky_lights_by_direction() {
    let mut r = offscreen();
    let text = "studio.world_light(ambient = 0.3, top = [0.9, 0.5, 0.2], horizon = [0.4, 0.6, 0.7], bottom = [0.1, 0.2, 0.5], intensity = 0.8)
        studio.film_look(sky_light = true)
        studio.object(\"Ball\", shape = \"sphere\", size = 1, segments = 128, rings = 64, color = [1, 1, 1], roughness = 1, specular = 0, ao = 0)
        studio.stage_camera(\"C\", at = [0, 0, 4], fov = 32)\n";
    let s = Shot::take(&mut r, &scene(text), (400, 400));
    let linear = |v: f64| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    let (top, horizon, bottom) =
        ([0.9, 0.5, 0.2].map(linear), [0.4, 0.6, 0.7].map(linear), [0.1, 0.2, 0.5].map(linear));
    let mut tested = 0;
    for y in (20..400).step_by(20) {
        for x in (20..400).step_by(20) {
            let ray = s.view.ray(s.uv(x, y));
            let b = ray.origin.dot(ray.dir);
            let root = b * b - ray.origin.length_squared() + 1.0;
            // The edge pixels hold some backdrop, and mirror light at grazing angles.
            if root < 0.2 {
                continue;
            }
            let n = ray.at(-b - root.sqrt()).as_dvec3();
            let mut e = [0.0; 3];
            let (rings, turns) = (120, 240);
            for i in 0..rings {
                let c = (i as f64 + 0.5) / rings as f64 * 2.0 - 1.0;
                let flat = (1.0 - c * c).sqrt();
                for k in 0..turns {
                    let a = (k as f64 + 0.5) / turns as f64 * 2.0 * PI;
                    let d = DVec3::new(flat * a.cos(), c, flat * a.sin());
                    let w = d.dot(n).max(0.0) * 4.0 * PI / (rings * turns) as f64;
                    let end = if c > 0.0 { top } else { bottom };
                    (0..3).for_each(|j| e[j] += w * (horizon[j] + (end[j] - horizon[j]) * c.abs()));
                }
            }
            for (j, light) in e.into_iter().enumerate() {
                // Without specular a trace of mirror light stays in the fit.
                close(s.at(x, y)[j], light / PI * 0.8, 0.02, &format!("normal {n}, colour {j}"));
            }
            tested += 1;
        }
    }
    assert!(tested >= 100, "{tested}");
}

#[test]
fn l10_one_stop_is_twice_the_light() {
    let mut r = offscreen();
    let mut shot = |lumens: f32, exposure: f32| {
        let text = format!(
            "studio.backdrop(\"vertical\", top = [0.2, 0.3, 0.4], bottom = [0.5, 0.4, 0.35])
            {WHITE_FLOOR}studio.object(\"B\", shape = \"sphere\", at = [0, 0.5, 0], color = \"red\", roughness = 0.3)
            studio.light(\"L\", kind = \"spot\", cone = 60, lumens = {lumens}, at = [2, 3, 1], look_at = [0, 0, 0])
            studio.stage_camera(\"C\", at = [0, 2, 6], look_at = [0, 0.5, 0], exposure = {exposure})"
        );
        let p = scene(&text);
        r.render_camera(&p, (320, 240)).unwrap()
    };
    let (a, b, c) = (shot(4000.0, 0.0), shot(2000.0, 1.0), shot(2000.0, 0.0));
    let worst = |a: &studio_render::Image, b: &studio_render::Image| {
        a.rgb.iter().zip(&b.rgb).map(|(a, b)| a.abs_diff(*b)).max()
    };
    assert!(worst(&a, &b) <= Some(1), "{:?}", worst(&a, &b));
    assert!(worst(&a, &c) > Some(20));
    // The backdrop is shown as picked, whatever the exposure.
    let top = a.pixel(10, 0);
    assert!((0..3).all(|i| top[i].abs_diff([51, 77, 102][i]) <= 2), "{top:?}");
}

/// Pixels brighter than half of the middle of the spot, as a diameter.
fn spot_diameter(s: &Shot) -> f64 {
    let mut values: Vec<f32> = s.data.iter().map(|p| p[1]).filter(|v| *v > 1e-4).collect();
    values.sort_by(f32::total_cmp);
    let half = values[values.len() * 7 / 10] * 0.5;
    let count = values.iter().filter(|v| **v > half).count();
    2.0 * (count as f64 / PI).sqrt()
}

#[test]
fn d2_blur_has_the_predicted_size() {
    let mut r = offscreen();
    for distance in [2.6f64, 9.0, 25.0] {
        let text = format!(
            "studio.object(\"Dot\", shape = \"sphere\", size = {}, at = [0, 0, -{distance}], color = [0, 0, 0], emissive = [9, 9, 9], specular = 0)
            studio.stage_camera(\"C\", lens = 60, fstop = 2, focus = 4)",
            distance * 0.0004
        );
        let s = Shot::take(&mut r, &scene(&text), (1280, 720));
        // Thin lens, 24 mm sensor.
        let (f, sharp) = (0.060, 4.0);
        let coc = f * f / (2.0 * (sharp - f)) * (distance - sharp).abs() / distance / 0.024 * 720.0;
        let got = spot_diameter(&s);
        assert!((got / coc - 1.0).abs() <= 0.15, "{distance} m: {got} pixels, predicted {coc}");
    }
    // A flat picture at the sharp distance.
    let wall = |fstop: f32| {
        let mut t = format!(
            "{ABOVE_WALL}studio.stage_camera(\"C\", at = [0, 0, 5], fstop = {fstop}, focus = 4.95, exposure = 0.001)\n"
        );
        for i in 0..24 {
            let (x, y) = ((i % 6) as f32 * 0.5 - 1.25, (i / 6) as f32 * 0.5 - 0.75);
            t += &format!("studio.object(\"W{i}\", shape = \"cube\", size = 1, scale = [0.3, 0.2, 0.1], at = [{x}, {y}, 0], color = [0.{}, 0.5, 0.{}])\n", i % 9, 9 - i % 9);
        }
        scene(&t)
    };
    let (a, b) = (r.render_camera(&wall(0.0), (640, 360)).unwrap(), r.render_camera(&wall(2.0), (640, 360)).unwrap());
    let worst = a.rgb.iter().zip(&b.rgb).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    assert!(worst <= 2, "{worst}");
}

const ABOVE_WALL: &str = "studio.backdrop(\"vertical\", top = [0.3, 0.3, 0.4], bottom = [0.5, 0.5, 0.5])
studio.light(\"L\", lux = 300, at = [1, 2, 5], look_at = [0, 0, 0], shadow = false)\n";

#[test]
fn d3_a_focus_track_moves_the_sharp_plane() {
    let text = "
        studio.object(\"Near\", shape = \"sphere\", size = 0.01, at = [-0.4, 0, -2.5], emissive = [9, 0, 0], color = [0, 0, 0], specular = 0)
        studio.object(\"Far\", shape = \"sphere\", size = 0.04, at = [1.6, 0, -10], emissive = [0, 0, 9], color = [0, 0, 0], specular = 0)
        let cam = studio.stage_camera(\"C\", lens = 50, fstop = 2)
        clip \"pull\" { track focus of cam { key 0, 2.5  key 2, 10, ease_in_out } }
        movie { shot \"a\" { duration 2  camera cam  play \"pull\" } }";
    let p = scene(text);
    let mut r = offscreen();
    let mut spread = |t: f32| {
        let s = Shot::take(&mut r, &frame_at(&p, t).first, (1280, 720));
        [0, 2].map(|c| s.data.iter().filter(|p| p[c] > 1e-3).count())
    };
    let (start, end) = (spread(0.0), spread(2.0));
    assert!(end[0] > start[0] * 3 && start[1] > end[1] * 3, "near, far at the start {start:?}, at the end {end:?}");
}

#[test]
fn d4_motion_blur_length_and_vignette() {
    let mut r = offscreen();
    // 10 m/s sideways, half a frame of 1/24 s, 8 m away.
    let text = "
        studio.object(\"Dot\", shape = \"sphere\", size = 0.012, at = [5, 0, 0], color = [0, 0, 0], emissive = [9, 9, 9], specular = 0)
        let cam = studio.stage_camera(\"C\", at = [0, 0, 8], fov = 40, shutter = 180)
        clip \"dolly\" { track position of cam { key 0, [0, 0, 8]  key 1, [10, 0, 8] } }
        movie { frame_rate 24  shot \"a\" { duration 1  camera cam  play \"dolly\" } }";
    let s = Shot::take(&mut r, &frame_at(&scene(text), 0.5).first, (1280, 720));
    let columns: Vec<u32> = (0..1280).filter(|x| (355..365).any(|y| s.at(*x, y)[1] > 1e-3)).collect();
    let got = f64::from(columns[columns.len() - 1] - columns[0] + 1);
    let per_metre = 360.0 / (20f64.to_radians().tan() * 8.0);
    let want = 10.0 * 0.5 / 24.0 * per_metre;
    let dot = 0.024 * per_metre;
    assert!(((got - dot) / want - 1.0).abs() <= 0.15, "{got} pixels, dot {dot}, way {want}");

    let mut shot = |more: &str| {
        let text = format!("studio.object(\"Wall\", shape = \"cube\", size = 60, at = [0, 0, -40], color = [0, 0, 0], emissive = [0.6, 0.6, 0.6], specular = 0)
            studio.stage_camera(\"C\", fov = 70, {more})");
        r.render_camera(&scene(&text), (320, 240)).unwrap()
    };
    let dark = shot("vignette = 1");
    for (x, y) in [(159u32, 119u32), (2, 2), (300, 200), (80, 20), (317, 120)] {
        let tan = 35f64.to_radians().tan();
        let (u, v) =
            (((f64::from(x) + 0.5) / 160.0 - 1.0) * tan * 320.0 / 240.0, ((f64::from(y) + 0.5) / 120.0 - 1.0) * tan);
        let cos4 = 1.0 / (1.0 + u * u + v * v).powi(2);
        // The same darkness by exposure, 2% to both sides.
        let mut value = |part: f64| shot(&format!("exposure = {:.6}", (cos4 * part).log2())).pixel(x, y)[1];
        let (lo, hi) = (value(0.98), value(1.02));
        let got = dark.pixel(x, y)[1];
        assert!((lo.saturating_sub(1)..=hi + 1).contains(&got), "{x},{y}: {lo} {got} {hi}");
    }
}

const FIRE: &str = "studio.object(\"Floor\", shape = \"plane\", size = 20, color = \"stone\")
    studio.light(\"L\", kind = \"point\", lumens = 900, kelvin = 1900, at = [0, 0.8, 0])
    studio.stage_camera(\"C\", at = [0, 1.2, 4], look_at = [0, 0.7, 0], fstop = 2.8, focus = 4)
    studio.film_look(bloom = 0.2)\n";

#[test]
fn p1_the_same_seed_gives_the_same_picture() {
    let film = |seed: u32| {
        scene(&format!(
            "{FIRE}studio.effect(\"Fire\", emitter = \"fire\", for = 4, seed = {seed})
            studio.effect(\"Boom\", emitter = \"explosion\", start = 1, for = 1, seed = {seed})"
        ))
    };
    let times = [0.4f32, 1.2, 2.0];
    let hashes = |p: &Project, order: &[f32]| -> Vec<String> {
        let mut r = offscreen();
        order
            .iter()
            .map(|t| studio_render::sha256_hex(&r.render_frame(&frame_at(p, *t), (320, 180)).unwrap().rgb))
            .collect()
    };
    let (a, mut b) = (hashes(&film(1), &times), hashes(&film(1), &[2.0, 1.2, 0.4]));
    b.reverse();
    assert_eq!(a, b);
    let other = hashes(&film(2), &times);
    assert!(a.iter().zip(&other).all(|(a, b)| a != b));
}

#[test]
fn p4_sprites_blend_as_computed_and_fade_into_the_floor() {
    let mut r = offscreen();
    let mut middle = |blend: &str| {
        let text = format!(
            "studio.object(\"Wall\", shape = \"cube\", size = 20, at = [0, 0, -20], color = [0, 0, 0], emissive = [0.5, 0.5, 0.5], specular = 0)
            studio.emitter(\"one\", \"dot\", burst = 1, speed = 0, life = 2, size = 1, vary = 0, color = [0.7, 0.2, 1], alpha = 0.6, glow = 3, blend = \"{blend}\")
            studio.effect(\"E\", emitter = \"one\", for = 1)
            studio.stage_camera(\"C\", at = [0, 0, 6])"
        );
        let s = Shot::take(&mut r, &frame_at(&scene(&text), 0.5).first, (321, 241));
        s.at(160, 120)
    };
    let linear = |v: f64| ((v + 0.055) / 1.055).powf(2.4);
    let (add, alpha) = (middle("add"), middle("alpha"));
    for (i, c) in [0.7, 0.2, 1.0].into_iter().enumerate() {
        let (c, wall) = (linear(c) * 3.0, linear(0.5));
        close(add[i], wall + c * 0.6, 0.02, "added");
        close(alpha[i], wall * 0.4 + c * 0.6, 0.02, "covering");
    }
    // Half of the ball is below the floor.
    let text = format!(
        "{WHITE_FLOOR}studio.emitter(\"one\", \"dot\", burst = 1, speed = 0, life = 2, size = 1, vary = 0, blend = \"add\")
        studio.effect(\"E\", emitter = \"one\", for = 1)
        studio.stage_camera(\"C\", at = [0, 4, 5], look_at = [0, 0, 0])"
    );
    let s = Shot::take(&mut r, &frame_at(&scene(&text), 0.5).first, (320, 240));
    let column: Vec<f32> = (0..240).map(|y| s.at(160, y)[1]).collect();
    let step = column.windows(2).map(|w| (w[0] - w[1]).abs()).fold(0.0, f32::max);
    let top = column.iter().copied().fold(0.0, f32::max);
    assert!(top > 0.3 && step < top * 0.1, "largest step {step} of {top}");
}

#[test]
fn many_lamps_and_odd_places_do_not_fail() {
    let mut r = offscreen();
    let mut text = String::from("studio.object(\"B\", shape = \"cube\")\nstudio.stage_camera(\"C\", at = [0, 1, 4], shutter = 360, fstop = 0.7, focus = 0.05, vignette = 1)\n");
    for i in 0..5 {
        text += &format!("studio.light(\"P{i}\", kind = \"point\", lumens = 100, at = [0, {i}, 0])\n");
    }
    // At the camera, inside the cube, and flat.
    text += "studio.effect(\"E\", emitter = \"smoke\", at = [0, 1, 4], for = 5)
        studio.light(\"A\", kind = \"area\", scale = [1, 0, 1])\n";
    let p = frame_at(&scene(&text), 1.0).first;
    let view = film_view(&p, (64, 48));
    let stats = r.draw(&p, &view, (64, 48), &Overlay { grid: true, selected: Vec::new() }).unwrap();
    // Two point lights fit into 16 maps, with room for the area light.
    assert_eq!((stats.shadows_dropped, stats.lights_dropped), (3, 0));
    assert!(stats.particles > 0);
    let s = Shot::take(&mut r, &p, (64, 48));
    assert!(s.data.iter().flatten().all(|v| v.is_finite()));
}
