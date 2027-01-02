//! Which lights a picture uses, and the numbers the shader needs for lamps in
//! physical units, their shadows, the lens and the film look (`lights.wgsl`,
//! `film.wgsl`).

use crate::shadows::{self, Local, LOCAL_LAYERS, LOCAL_NEAR};
use std::collections::BTreeSet;
use studio_core::glam::{Mat4, Vec3, Vec4};
use studio_core::view::View;
use studio_core::{Light, LightKind, NodeId, NodeKind, Project};

pub const MAX_LIGHTS: usize = 8;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuLamp {
    place: [f32; 4],
    color: [f32; 4],
    aim: [f32; 4],
    cone: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
}

/// `Film` in `lights.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Film {
    lamps: [GpuLamp; MAX_LIGHTS],
    local_proj: [[[f32; 4]; 4]; LOCAL_LAYERS],
    pub cascade_proj: [[[f32; 4]; 4]; 4],
    cascade_far: [f32; 4],
    cascade_texel: [f32; 4],
    before: [[f32; 4]; 4],
    ray_right: [f32; 4],
    ray_up: [f32; 4],
    ray_ahead: [f32; 4],
    counts: [f32; 4],
    tone: [f32; 4],
    blur: [f32; 4],
    fine: [f32; 4],
    grain: [f32; 4],
    fog: [f32; 4],
    breach: [f32; 4],
    breach_color: [f32; 4],
    ascii: [f32; 4],
    ascii_color: [f32; 4],
    pulse: [f32; 4],
    pulse_color: [f32; 4],
    shape: [f32; 4],
}

/// A visible light of the scene.
#[derive(Clone, Copy, Debug)]
pub struct Lit {
    pub id: NodeId,
    pub world: Mat4,
    pub light: Light,
}

impl Lit {
    pub fn travel(&self) -> Vec3 {
        -self.world.z_axis.truncate().try_normalize().unwrap_or(Vec3::Y)
    }
    fn place(&self) -> Vec3 {
        self.world.w_axis.truncate()
    }

    /// Scene value of a white surface at `at` that faces the light.
    fn strength_at(&self, at: Vec3) -> f32 {
        let l = &self.light;
        let c = l.lamp.tint(l.color);
        let luma = c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
        let d2 = self.place().distance_squared(at);
        let strength = match (l.lamp.physical, l.kind) {
            (false, LightKind::Directional) => l.intensity,
            (false, _) => l.intensity / (1.0 + 0.06 * d2),
            (true, kind) => {
                let v = l.lamp.strength(kind, l.intensity) / std::f32::consts::PI;
                match kind {
                    LightKind::Directional => v,
                    LightKind::Area => v * l.lamp.size[0] * l.lamp.size[1] / d2.max(0.25),
                    _ => v / d2.max(0.25),
                }
            }
        };
        (strength * luma).abs()
    }
}

/// The lights of one picture, in scene order.
pub struct Chosen {
    pub all: Vec<Lit>,
    /// The sun that casts the shadow.
    pub sun: Option<Lit>,
    pub dropped: usize,
}

/// Keeps the strongest [`MAX_LIGHTS`] lights, measured at the middle of the
/// scene, so that a moving camera never switches a light.
pub fn choose(project: &Project) -> Chosen {
    let scene = project.scene();
    let mut all: Vec<Lit> = scene
        .walk()
        .into_iter()
        .filter(|v| v.visible)
        .filter_map(|v| match scene.get(v.id)?.kind {
            NodeKind::Light(light) => Some(Lit { id: v.id, world: v.world, light }),
            _ => None,
        })
        .collect();
    let sun = all.iter().find(|l| l.light.casts_shadow && l.light.kind == LightKind::Directional).copied();
    let dropped = all.len().saturating_sub(MAX_LIGHTS);
    if dropped > 0 {
        let bounds = project.bounds(&[]);
        let middle = if bounds.is_empty() { Vec3::ZERO } else { bounds.center() };
        let is_sun = |l: &Lit| sun.is_some_and(|s| s.id == l.id);
        let mut order: Vec<(bool, f32, NodeId)> =
            all.iter().map(|l| (is_sun(l), l.strength_at(middle), l.id)).collect();
        // Strongest first; equal ones in scene order.
        order.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)));
        let keep: BTreeSet<NodeId> = order.iter().take(MAX_LIGHTS).map(|o| o.2).collect();
        all.retain(|l| keep.contains(&l.id));
    }
    Chosen { all, sun, dropped }
}

/// Everything besides the scene itself that one picture needs.
pub struct Plan {
    pub film: Film,
    /// Shadow maps to draw for lamps, by layer.
    pub locals: Vec<Mat4>,
    pub cascades: usize,
    pub shadows_dropped: usize,
    /// Which steps between the linear picture and the finished one are needed.
    pub linear: bool,
    pub focus: bool,
    pub motion: bool,
    pub glow: bool,
    pub glare: bool,
    /// Corner shadows are worked out first, and the finer shaders are used.
    pub fine: bool,
}

pub fn plan(project: &Project, view: &View, (width, height): (u32, u32), chosen: &Chosen) -> Plan {
    let mut film: Film = bytemuck::Zeroable::zeroed();
    let bounds = project.bounds(&[]);
    let corners = shadows::corners(&bounds);
    let mut locals: Vec<Mat4> = Vec::new();
    let mut shadows_dropped = 0;
    let mut lamps = 0;
    for l in chosen.all.iter().filter(|l| l.light.lamp.physical) {
        let (kind, lamp) = (l.light.kind, l.light.lamp);
        let strength = lamp.strength(kind, l.light.intensity);
        let color = lamp.tint(l.light.color).map(|c| c * strength);
        let (inner, outer) = lamp.cone_cosines();
        let unit = |v: Vec4| v.truncate().try_normalize().unwrap_or(Vec3::X);
        let (x, y) = (unit(l.world.x_axis), unit(l.world.y_axis));
        let source = if kind == LightKind::Area { 0.5 * (lamp.size[0] * lamp.size[1]).sqrt() } else { l.light.radius };
        let mut first = -1.0;
        let mut depth = (LOCAL_NEAR, 1.0);
        if kind == LightKind::Directional {
            first = if chosen.sun.is_some_and(|s| s.id == l.id) { 0.0 } else { -1.0 };
        } else if l.light.casts_shadow && !bounds.is_empty() {
            let local = Local { place: l.place(), aim: l.travel(), up: y, kind, cone: lamp.cone, corners: &corners };
            let maps = local.maps(if kind == LightKind::Area { LOCAL_NEAR } else { source.clamp(LOCAL_NEAR, 1.0) });
            if locals.len() + maps.maps.len() <= LOCAL_LAYERS {
                first = locals.len() as f32;
                depth = (maps.near, (maps.far - maps.near) / maps.far);
                locals.extend(maps.maps);
            } else {
                shadows_dropped += 1;
            }
        }
        let code = match kind {
            LightKind::Directional => 0.0,
            LightKind::Point => 1.0,
            LightKind::Spot => 2.0,
            LightKind::Area => 3.0,
        };
        film.lamps[lamps] = GpuLamp {
            place: l.place().extend(code).to_array(),
            color: [color[0], color[1], color[2], source.max(0.0)],
            aim: l.travel().extend(lamp.range).to_array(),
            cone: [inner, outer, first, l.light.specular as u8 as f32],
            right: (x * lamp.size[0] * 0.5).extend(depth.0).to_array(),
            up: (y * lamp.size[1] * 0.5).extend(depth.1).to_array(),
        };
        lamps += 1;
    }
    for (to, m) in film.local_proj.iter_mut().zip(&locals) {
        *to = m.to_cols_array_2d();
    }

    let ahead = view.forward();
    let mut cascades = 0;
    let mut sun_depth = 0.0;
    let look = project.settings().look;
    let maps = |s: &Lit| if look.fine_light { 4 } else { s.light.lamp.cascades as usize };
    if let Some(sun) = chosen.sun.filter(|s| maps(s) > 1 && !bounds.is_empty()) {
        cascades = maps(&sun);
        let c = shadows::cascades(sun.travel(), view, &bounds, cascades);
        for i in 0..cascades {
            film.cascade_proj[i] = c.maps[i].to_cols_array_2d();
        }
        (film.cascade_far, film.cascade_texel, sun_depth) = (c.far, c.texel, c.depth_per_metre);
    }

    let lens = view.lens;
    let (tan_x, tan_y) = (1.0 / view.proj.x_axis.x, 1.0 / view.proj.y_axis.y);
    let side = |v: usize, tan: f32, w: f32| (view.view.row(v).truncate() * tan).extend(w).to_array();
    film.ray_right = side(0, tan_x, width as f32);
    film.ray_up = side(1, tan_y, height as f32);
    film.ray_ahead = ahead.extend(view.proj.w_axis.z).to_array();
    film.counts = [lamps as f32, cascades as f32, look.sky_light as u8 as f32, sun_depth];
    film.tone = [lens.exposure.exp2(), look.bloom, look.threshold, lens.vignette];

    film.fine = [look.corners, look.softness, look.temperature, look.saturation];
    film.grain = [look.grain, project.shown.frame as f32, look.glare, look.fog_start];
    let [r, g, b] = look.fog_color;
    film.fog = [r, g, b, look.fog];
    film.breach = [look.breach, project.shown.frame as f32, look.breach_size, look.breach_dims as f32];
    let [r, g, b] = look.breach_color;
    film.breach_color = [r, g, b, 1.0];
    // The soundtrack at this frame drives the pulse, and thickens the
    // ASCII characters when both are on.
    let fps = project.settings().fps.max(1) as f32;
    let levels = project.timeline().audio_levels(project.shown.frame as f32 / fps);
    film.ascii = [look.ascii, look.ascii_cell, levels[0], project.shown.frame as f32];
    let [r, g, b] = look.ascii_color;
    film.ascii_color = [r, g, b, 1.0];
    film.pulse = [look.pulse, levels[0], levels[1], levels[3]];
    let [r, g, b] = look.pulse_color;
    film.pulse_color = [r, g, b, levels[2]];
    film.shape = [look.contrast, look.letterbox, project.shown.black, 0.0];

    // Radius in pixels; 3% of the height at most.
    let scale = lens.blur_scale(view.fov_y_degrees) * height as f32 * 0.5;
    let sharp = 1.0 / lens.focus.max(lens.focal(view.fov_y_degrees) / 1000.0 * 1.01);
    let nearest = corners.iter().map(|c| (*c - view.eye).dot(ahead)).fold(f32::INFINITY, f32::min);
    let nearest = if project.shown.sprites.is_empty() { nearest } else { nearest.min(view.proj.w_axis.z) };
    let widest = (scale * sharp).max(scale * (1.0 / nearest.max(view.proj.w_axis.z) - sharp).abs());
    let reach = widest.min(height as f32 * MAX_BLUR);
    let motion = project.shown.camera_before.is_some() && lens.shutter > 0.0;
    film.blur = [scale, sharp, reach, motion as u8 as f32];

    let before = project.shown.camera_before.filter(|_| lens.shutter > 0.0);
    if let Some((world, camera)) = before {
        let old = View::new(world, camera, view.proj.y_axis.y / view.proj.x_axis.x);
        film.before = old.view_proj().to_cols_array_2d();
    }
    let focus = scale > 0.0 && reach >= 0.5;
    let glow = look.bloom > 0.0;
    // The same way for the whole film, or its look would jump where a fade starts.
    let fades = project.timeline().shots.values().any(|s| s.fade_in > 0.0 || s.fade_out > 0.0);
    let linear = focus
        || fades
        || motion
        || glow
        || lamps > 0
        || look.glare > 0.0
        || look.fog > 0.0
        || look.breach > 0.0
        || look.ascii > 0.0
        || look.pulse > 0.0
        || look.contrast != 1.0
        || look.letterbox > 0.0
        || look.sky_light
        || look.fine_light
        || lens.exposure != 0.0
        || lens.vignette != 0.0
        || !project.shown.sprites.is_empty();
    Plan {
        film,
        locals,
        cascades,
        shadows_dropped,
        linear,
        focus,
        motion,
        glow,
        glare: look.glare > 0.0,
        fine: look.fine_light,
    }
}

/// Largest radius of an unsharp point, in heights of the picture.
pub const MAX_BLUR: f32 = 0.03;

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::testkit::sample_project;
    use studio_core::{Command, Node, Subtree, Transform};

    #[test]
    fn l11_the_strongest_lights_are_used() {
        let mut p = sample_project("many");
        for i in 0..12 {
            let mut light = Light { kind: LightKind::Point, intensity: 100.0 * (i + 1) as f32, ..Light::default() };
            light.lamp.physical = true;
            let node = Node::new(format!("L{i}"), NodeKind::Light(light)).with_transform(Transform::at(Vec3::Y * 3.0));
            let tree = Subtree::single(p.scene().next_id(), node);
            Command::Insert { parent: None, index: 0, tree }.apply(&mut p).unwrap();
        }
        let c = choose(&p);
        assert_eq!((c.all.len(), c.dropped), (8, 5));
        let mut lumens: Vec<f32> = c.all.iter().filter(|l| l.light.lamp.physical).map(|l| l.light.intensity).collect();
        lumens.sort_by(f32::total_cmp);
        assert_eq!(lumens, [600.0, 700.0, 800.0, 900.0, 1000.0, 1100.0, 1200.0]);
        assert!(c.sun.is_some());
    }
}
