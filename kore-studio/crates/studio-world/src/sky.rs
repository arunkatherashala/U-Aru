//! Colours and light of the sky for the height of the sun.

use killer_core::world::Sky;
use killer_vm::world::SkyKey;
use studio_core::glam::Vec3;

/// What a sky does to the scene. Colours are sRGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub zenith: [f32; 3],
    pub horizon: [f32; 3],
    pub ground: [f32; 3],
    pub light: [f32; 3],
    pub light_power: f32,
    pub ambient: f32,
    pub reflections: f32,
    /// From the scene to the light in the sky.
    pub to_light: Vec3,
    /// The sun is down; the light is the moon.
    pub moon: bool,
}

/// Direction of a place in the sky: degrees above the horizon and around, from -Z over +X.
pub fn direction(height: f32, around: f32) -> Vec3 {
    let ((sh, ch), (sa, ca)) = (height.to_radians().sin_cos(), around.to_radians().sin_cos());
    Vec3::new(sa * ch, sh, -ca * ch)
}

/// Below this height the sun gives no light of its own.
const SUNDOWN: f32 = -2.0;

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// The sky between the two nearest keys.
fn between(keys: &[SkyKey], height: f32) -> SkyKey {
    let i = keys.partition_point(|k| k.sun_height < height);
    let (a, b) = (keys[i.saturating_sub(1)], keys[i.min(keys.len() - 1)]);
    let t = if b.sun_height > a.sun_height { (height - a.sun_height) / (b.sun_height - a.sun_height) } else { 0.0 };
    let t = t.clamp(0.0, 1.0);
    let number = |x: f32, y: f32| x + (y - x) * t;
    SkyKey {
        sun_height: height,
        zenith: mix(a.zenith, b.zenith, t),
        horizon: mix(a.horizon, b.horizon, t),
        ground: mix(a.ground, b.ground, t),
        sun: mix(a.sun, b.sun, t),
        sun_power: number(a.sun_power, b.sun_power),
        ambient: number(a.ambient, b.ambient),
        reflections: number(a.reflections, b.reflections),
    }
}

pub fn look(s: &Sky) -> Look {
    // The file was read when the script ran; without it the scene stays dark.
    let keys = killer_vm::content::world_presets().map_or(&[][..], |p| &p.sky_keys);
    let k = if keys.is_empty() {
        let c = [0.1; 3];
        let sun = [1.0; 3];
        SkyKey {
            sun_height: 0.0,
            zenith: c,
            horizon: c,
            ground: c,
            sun,
            sun_power: 0.5,
            ambient: 0.2,
            reflections: 0.2,
        }
    } else {
        between(keys, s.sun[0])
    };
    let haze = s.haze.clamp(0.0, 1.0);
    let grey = |c: [f32; 3], t: f32| {
        let l = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
        mix(c, [l; 3], t)
    };
    // Haze spreads the light: a pale sky, soft shadows.
    let horizon = grey(k.horizon, haze * haze * 0.6);
    let zenith = mix(k.zenith, horizon, haze * 0.75);
    let moon = s.sun[0] < SUNDOWN;
    Look {
        zenith: zenith.map(|v| v * s.power.min(1.0)),
        horizon: horizon.map(|v| v * s.power.min(1.0)),
        ground: k.ground,
        light: k.sun,
        light_power: k.sun_power * (1.0 - 0.75 * haze * haze) * s.power,
        ambient: (k.ambient + 0.22 * haze * k.ambient) * s.power,
        reflections: k.reflections * s.power,
        to_light: if moon { direction(38.0, s.sun[1] + 150.0) } else { direction(s.sun[0], s.sun[1]) },
        moon,
    }
}
