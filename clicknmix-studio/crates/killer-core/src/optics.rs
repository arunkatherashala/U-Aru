//! Lamps, lenses and the film look: plain data, limits and formulas.
//!
//! Units: a scene value of 1.0 is a luminance of 100 cd/m2. Lamps are given in
//! lumens, the sun in lux, exposure in stops.

use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LightKind {
    /// Parallel light along the node's -Z axis.
    #[default]
    Directional,
    /// Light from the node's position in all directions.
    Point,
    /// A cone along the node's -Z axis.
    Spot,
    /// A glowing rectangle that faces along the node's -Z axis.
    Area,
}

/// Names in Killer text.
pub const LIGHT_KINDS: [(&str, LightKind); 4] = [
    ("sun", LightKind::Directional),
    ("point", LightKind::Point),
    ("spot", LightKind::Spot),
    ("area", LightKind::Area),
];

/// Settings of a light that only the physical units and shapes need.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    /// `intensity` is in lumens (sun: lux), and light fades with the square of
    /// the distance. Spot and area lights are always physical.
    pub physical: bool,
    /// Colour temperature in kelvin, times the light's colour; 0 = colour alone.
    pub kelvin: f32,
    /// Distance at which the light has faded out; 0 = no limit.
    pub range: f32,
    /// Full angle of a spot in degrees.
    pub cone: f32,
    /// Part of the cone that is a soft edge.
    pub soft: f32,
    /// Width and height of an area light.
    pub size: [f32; 2],
    /// Shadow maps of a sun: 1 for the whole scene, up to 4 by distance.
    pub cascades: u32,
}

pub const LAMP: Lamp =
    Lamp { physical: false, kelvin: 0.0, range: 0.0, cone: 40.0, soft: 0.3, size: [1.0, 1.0], cascades: 1 };

pub const KELVIN: (f32, f32) = (1700.0, 25000.0);
pub const CONE: (f32, f32) = (1.0, 170.0);

impl Default for Lamp {
    fn default() -> Self {
        LAMP
    }
}

impl Lamp {
    pub fn check(&self, kind: LightKind) -> Result<(), String> {
        let within = |v: f32, (lo, hi): (f32, f32)| (lo..=hi).contains(&v);
        if self.kelvin != 0.0 && !within(self.kelvin, KELVIN) {
            return Err("kelvin must be 1700 to 25000 (or 0 for the colour alone)".into());
        }
        if !within(self.cone, CONE) || !within(self.soft, (0.0, 1.0)) {
            return Err("cone must be 1 to 170 degrees, soft 0 to 1".into());
        }
        if !(self.range >= 0.0 && self.range.is_finite()) {
            return Err("range must be 0 or more".into());
        }
        if !self.size.iter().all(|s| within(*s, (1e-3, 1e4))) {
            return Err("size must be two lengths of 0.001 to 10000".into());
        }
        if !(1..=4).contains(&self.cascades) {
            return Err("cascades must be 1 to 4".into());
        }
        if matches!(kind, LightKind::Spot | LightKind::Area) && !self.physical {
            return Err("spot and area lights are given in lumens".into());
        }
        Ok(())
    }

    /// Cosines of half the inner and the outer cone.
    pub fn cone_cosines(&self) -> (f32, f32) {
        let outer = self.cone.to_radians() * 0.5;
        ((outer * (1.0 - self.soft)).cos(), outer.cos())
    }

    /// Colour with the temperature applied.
    pub fn tint(&self, color: [f32; 3]) -> [f32; 3] {
        if self.kelvin == 0.0 {
            return color;
        }
        let k = kelvin_rgb(self.kelvin);
        std::array::from_fn(|i| color[i] * k[i])
    }

    /// Strength for the shader: candela (point, spot), cd/m2 (area) or lux
    /// (sun), in units of 100.
    pub fn strength(&self, kind: LightKind, intensity: f32) -> f32 {
        let v = match kind {
            LightKind::Directional => intensity,
            LightKind::Point => intensity / (4.0 * PI),
            // As if the lamp had a reflector: a narrower cone is not brighter.
            LightKind::Spot => intensity / PI,
            LightKind::Area => intensity / (PI * self.size[0] * self.size[1]),
        };
        v / 100.0
    }
}

/// Linear RGB of a black body with luminance 1 (Kim et al. 2002, cubic fit of
/// the Planckian locus).
pub fn kelvin_rgb(kelvin: f32) -> [f32; 3] {
    let t = f64::from(kelvin.clamp(KELVIN.0, KELVIN.1));
    let poly = |c: [f64; 4], v: f64| ((c[0] * v + c[1]) * v + c[2]) * v + c[3];
    let u = 1000.0 / t;
    let x = if t <= 4000.0 {
        poly([-0.2661239, -0.2343589, 0.8776956, 0.179910], u)
    } else {
        poly([-3.0258469, 2.1070379, 0.2226347, 0.240390], u)
    };
    let y = if t <= 2222.0 {
        poly([-1.1063814, -1.34811020, 2.18555832, -0.20219683], x)
    } else if t <= 4000.0 {
        poly([-0.9549476, -1.37418593, 2.09137015, -0.16748867], x)
    } else {
        poly([3.0817580, -5.87338670, 3.75112997, -0.37001483], x)
    };
    let (big_x, big_z) = (x / y, (1.0 - x - y) / y);
    let rgb = [
        3.2404542 * big_x - 1.5371385 - 0.4985314 * big_z,
        -0.9692660 * big_x + 1.8760108 + 0.0415560 * big_z,
        0.0556434 * big_x - 0.2040259 + 1.0572252 * big_z,
    ]
    .map(|v: f64| v.max(0.0));
    let luminance = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
    rgb.map(|v| (v / luminance) as f32)
}

/// What a camera has besides its view angle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    /// Height of the sensor in mm.
    pub sensor: f32,
    /// Aperture; 0 = everything is sharp.
    pub f_stop: f32,
    /// Distance of the sharp plane in metres.
    pub focus: f32,
    /// Opening of the shutter in degrees of a frame; 0 = no motion blur.
    pub shutter: f32,
    /// 1 = the natural cos4 fall-off towards the corners.
    pub vignette: f32,
    /// In stops.
    pub exposure: f32,
}

pub const LENS: Lens = Lens { sensor: 24.0, f_stop: 0.0, focus: 5.0, shutter: 0.0, vignette: 0.0, exposure: 0.0 };

pub const SENSOR: (f32, f32) = (1.0, 200.0);
pub const F_STOP: (f32, f32) = (0.5, 128.0);
pub const FOCUS: (f32, f32) = (0.02, 1e6);
pub const EXPOSURE: (f32, f32) = (-20.0, 20.0);

impl Default for Lens {
    fn default() -> Self {
        LENS
    }
}

impl Lens {
    pub fn check(&self) -> Result<(), String> {
        let within = |v: f32, (lo, hi): (f32, f32)| (lo..=hi).contains(&v);
        let rules = [
            (within(self.sensor, SENSOR), "sensor must be 1 to 200 mm"),
            (self.f_stop == 0.0 || within(self.f_stop, F_STOP), "fstop must be 0.5 to 128 (or 0 for all sharp)"),
            (within(self.focus, FOCUS), "focus must be a distance of 0.02 or more"),
            (within(self.shutter, (0.0, 360.0)), "shutter must be 0 to 360 degrees"),
            (within(self.vignette, (0.0, 1.0)), "vignette must be 0 to 1"),
            (within(self.exposure, EXPOSURE), "exposure must be -20 to 20 stops"),
        ];
        rules.iter().find(|(ok, _)| !ok).map_or(Ok(()), |(_, m)| Err(m.to_string()))
    }

    /// Focal length in mm that gives this vertical view angle.
    pub fn focal(&self, fov_degrees: f32) -> f32 {
        self.sensor * 0.5 / (fov_degrees.to_radians() * 0.5).tan()
    }

    /// Vertical view angle in degrees of a focal length in mm.
    pub fn fov(&self, focal: f32) -> f32 {
        2.0 * (self.sensor * 0.5 / focal).atan().to_degrees()
    }

    /// The circle of confusion at distance d is `scale x |1/focus - 1/d|`,
    /// a diameter in heights of the picture.
    pub fn blur_scale(&self, fov_degrees: f32) -> f32 {
        if self.f_stop <= 0.0 {
            return 0.0;
        }
        let f = self.focal(fov_degrees) / 1000.0;
        // f2 / (N (s - f)) x |d - s| / d, with |d - s| / d = s |1/s - 1/d|.
        let s = self.focus.max(f * 1.01);
        f * f * s / (self.f_stop * (s - f)) / (self.sensor / 1000.0)
    }

    /// Diameter of the blur of a point `distance` metres away, in heights of
    /// the picture.
    pub fn blur(&self, fov_degrees: f32, distance: f32) -> f32 {
        let s = self.focus.max(self.focal(fov_degrees) / 1000.0 * 1.01);
        self.blur_scale(fov_degrees) * (1.0 / s - 1.0 / distance.max(1e-4)).abs()
    }
}

/// Settings of the finished picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilmLook {
    /// Glow around bright places, 0 to 1.
    pub bloom: f32,
    /// Scene value (after exposure) from which places glow.
    pub threshold: f32,
    /// The world light is taken as a glowing sky that lights by direction and
    /// roughness. Otherwise `ambient` and simple reflections are used.
    pub sky_light: bool,
    /// Fine light: corners, folds and places where things touch are darker, the
    /// sun's shadow is sharp near and soft far away, light goes into skin, and
    /// lacquer shows a light box. The next two belong to it.
    pub fine_light: bool,
    /// Strength of the corner shadows, 0 to 1.
    pub corners: f32,
    /// Softness of the sun's shadow, 0 to 1.
    pub softness: f32,
    /// Colour of the finished picture, -1 cool to 1 warm. This and the next two
    /// need `fine_light` too.
    pub temperature: f32,
    /// 1 as it is, 0 grey.
    pub saturation: f32,
    /// Film grain, 0 to 1.
    pub grain: f32,
    /// Streaks of light to both sides of very bright places, as in a wide film lens, 0 to 1.
    pub glare: f32,
    /// Fog per metre, the distance where it starts, and its colour in the picture.
    pub fog: f32,
    pub fog_start: f32,
    pub fog_color: [f32; 3],
    /// Dimensional breach: a glowing cube of `breach_dims` dimensions tearing
    /// into the picture, 0 to 1; its size as a part of the picture height,
    /// and its colour in the picture. It turns as frames pass.
    pub breach: f32,
    pub breach_size: f32,
    pub breach_color: [f32; 3],
    /// Dimensions of the breach cube: 3 (cube), 4 (tesseract) or 5 (penteract).
    pub breach_dims: u32,
    /// ASCII code art: the finished picture is redrawn character by
    /// character, 0 to 1; the size of one character cell in pixels, and
    /// the colour of the characters in the picture.
    pub ascii: f32,
    pub ascii_cell: f32,
    pub ascii_color: [f32; 3],
    /// Sound-reactive visuals: rings, bars and a glow that follow the
    /// film's own soundtrack, 0 to 1, and their colour in the picture.
    /// With no sound playing they rest.
    pub pulse: f32,
    pub pulse_color: [f32; 3],
    /// Contrast of the finished picture around the middle grey; 1 as it is.
    pub contrast: f32,
    /// Width by height of the part of the picture between black bars, as
    /// 2.39 for cinema; 0 = no bars.
    pub letterbox: f32,
    /// Pictures joined into one while the camera's shutter is open. With 1
    /// only the movement of the camera blurs, with more everything that moves.
    pub blur_steps: u32,
}

pub const LOOK: FilmLook = FilmLook {
    bloom: 0.0,
    threshold: 1.0,
    sky_light: false,
    fine_light: false,
    corners: 0.8,
    softness: 0.6,
    temperature: 0.0,
    saturation: 1.0,
    grain: 0.0,
    glare: 0.0,
    fog: 0.0,
    fog_start: 0.0,
    fog_color: [0.62, 0.68, 0.76],
    breach: 0.0,
    breach_size: 0.42,
    breach_color: [0.45, 0.85, 1.0],
    breach_dims: 4,
    ascii: 0.0,
    ascii_cell: 10.0,
    ascii_color: [0.6, 1.0, 0.8],
    pulse: 0.0,
    pulse_color: [0.4, 0.85, 1.0],
    contrast: 1.0,
    letterbox: 0.0,
    blur_steps: 1,
};

impl Default for FilmLook {
    fn default() -> Self {
        LOOK
    }
}

impl FilmLook {
    pub fn check(&self) -> Result<(), String> {
        let unit = |v: f32| (0.0..=1.0).contains(&v);
        let rules = [
            (
                unit(self.bloom) && self.threshold >= 0.0 && self.threshold.is_finite(),
                "bloom must be 0 to 1 and threshold 0 or more",
            ),
            (unit(self.corners), "corners must be 0 to 1"),
            (unit(self.softness), "softness must be 0 to 1"),
            ((-1.0..=1.0).contains(&self.temperature), "temperature must be -1 (cool) to 1 (warm)"),
            ((0.0..=3.0).contains(&self.saturation), "saturation must be 0 to 3"),
            (unit(self.grain), "grain must be 0 to 1"),
            (unit(self.glare), "glare must be 0 to 1"),
            (unit(self.fog), "fog must be 0 to 1 (per metre)"),
            ((0.0..=100_000.0).contains(&self.fog_start), "fog_start must be a distance, 0 or more"),
            (self.fog_color.iter().all(|c| unit(*c)), "the parts of fog_color must be 0 to 1"),
            (unit(self.breach), "breach must be 0 to 1"),
            ((0.05..=1.5).contains(&self.breach_size), "breach_size must be 0.05 to 1.5"),
            (self.breach_color.iter().all(|c| unit(*c)), "the parts of breach_color must be 0 to 1"),
            ((3..=5).contains(&self.breach_dims), "breach_dims must be 3, 4 or 5"),
            (unit(self.ascii), "ascii must be 0 to 1"),
            ((4.0..=32.0).contains(&self.ascii_cell), "ascii_cell must be 4 to 32 (pixels)"),
            (self.ascii_color.iter().all(|c| unit(*c)), "the parts of ascii_color must be 0 to 1"),
            (unit(self.pulse), "pulse must be 0 to 1"),
            (self.pulse_color.iter().all(|c| unit(*c)), "the parts of pulse_color must be 0 to 1"),
            ((0.0..=3.0).contains(&self.contrast), "contrast must be 0 to 3"),
            (
                self.letterbox == 0.0 || (0.25..=4.0).contains(&self.letterbox),
                "letterbox must be 0 (no bars) or width by height, 0.25 to 4",
            ),
            ((1..=16).contains(&self.blur_steps), "blur_steps must be 1 to 16"),
        ];
        rules.iter().find(|(ok, _)| !ok).map_or(Ok(()), |(_, m)| Err(m.to_string()))
    }
}

/// The ASCII code-art engine: nine characters from empty to full,
/// ` .:-=+*#@`, each a 3 by 5 pattern of bits (rows top to bottom,
/// bit 2 is the left column), each denser than the one before.
/// `film.wgsl` holds the same patterns; these are where tests reach them.
pub const ASCII_GLYPHS: [[u8; 5]; 9] = [
    [0b000, 0b000, 0b000, 0b000, 0b000], // space
    [0b000, 0b000, 0b000, 0b000, 0b010], // .
    [0b000, 0b010, 0b000, 0b010, 0b000], // :
    [0b000, 0b000, 0b111, 0b000, 0b000], // -
    [0b000, 0b111, 0b000, 0b111, 0b000], // =
    [0b010, 0b010, 0b111, 0b010, 0b010], // +
    [0b101, 0b010, 0b101, 0b010, 0b101], // *
    [0b101, 0b111, 0b101, 0b111, 0b101], // #
    [0b111, 0b101, 0b111, 0b101, 0b111], // @
];

/// Which character a brightness earns: dark places stay empty, bright
/// places fill up. Anything outside 0 to 1 is held at the ends.
pub fn ascii_glyph(luma: f32) -> usize {
    if !luma.is_finite() || luma <= 0.0 {
        return 0;
    }
    ((luma * 9.0) as usize).min(8)
}

/// Whether one point of a character cell is ink. `x` is 0 to 2 from the
/// left, `y` is 0 to 4 from the top; points outside are paper.
pub fn ascii_ink(glyph: usize, x: usize, y: usize) -> bool {
    ASCII_GLYPHS.get(glyph).and_then(|rows| rows.get(y)).is_some_and(|row| x < 3 && row >> (2 - x) & 1 == 1)
}

/// The dimension engine of the breach: a cube of 3, 4 or 5 dimensions,
/// turned in planes that mix its highest direction in, then projected down
/// one dimension at a time to the picture. `film.wgsl` does the same sums
/// per pixel; these are the same formulas where tests can reach them.
/// Other dimension counts have no cube here and give nothing.
pub fn hypercube_corners(dims: u32) -> Vec<[f32; 5]> {
    if !(3..=5).contains(&dims) {
        return Vec::new();
    }
    (0..1u32 << dims)
        .map(|i| std::array::from_fn(|b| if i >> b & 1 == 1 { 1.0 } else { -1.0 }))
        .collect()
}

/// Edges of the cube: corners that differ in exactly one sign.
/// 3D has 12, 4D has 32, 5D has 80.
pub fn hypercube_edges(dims: u32) -> Vec<(usize, usize)> {
    if !(3..=5).contains(&dims) {
        return Vec::new();
    }
    let mut edges = Vec::new();
    for i in 0..1usize << dims {
        for bit in 0..dims {
            let j = i ^ (1usize << bit);
            if j > i {
                edges.push((i, j));
            }
        }
    }
    edges
}

/// Where each corner lands in the picture at `turn` radians of turning,
/// in units where the tear ring sits near 1.28. Bounded for every turn:
/// the projection distances stay clear of every corner.
pub fn hypercube_projected(dims: u32, turn: f32) -> Vec<[f32; 2]> {
    fn turn_plane(p: &mut [f32; 5], a: usize, b: usize, angle: f32) {
        let (sin, cos) = angle.sin_cos();
        let (x, y) = (p[a], p[b]);
        p[a] = x * cos - y * sin;
        p[b] = x * sin + y * cos;
    }
    hypercube_corners(dims)
        .into_iter()
        .map(|mut p| {
            let a = turn;
            match dims {
                3 => {
                    turn_plane(&mut p, 0, 2, a);
                    turn_plane(&mut p, 1, 2, a * 0.63);
                    turn_plane(&mut p, 0, 1, a * 0.41);
                    let near = 4.5 / (4.5 - p[2]);
                    [p[0] * near * 0.55, p[1] * near * 0.55]
                }
                5 => {
                    turn_plane(&mut p, 0, 4, a);
                    turn_plane(&mut p, 1, 4, a * 0.63);
                    turn_plane(&mut p, 2, 4, a * 0.41);
                    turn_plane(&mut p, 3, 4, a * 0.29);
                    turn_plane(&mut p, 0, 3, a * 0.53);
                    let near5 = 4.5 / (4.5 - p[4]);
                    let near4 = 4.0 / (4.0 - p[3] * near5);
                    let near3 = 4.5 / (4.5 - p[2] * near5 * near4);
                    let s = near5 * near4 * near3 * 0.28;
                    [p[0] * s, p[1] * s]
                }
                _ => {
                    turn_plane(&mut p, 0, 3, a);
                    turn_plane(&mut p, 1, 3, a * 0.63);
                    turn_plane(&mut p, 2, 3, a * 0.41);
                    let near4 = 4.0 / (4.0 - p[3]);
                    let near3 = 4.5 / (4.5 - p[2] * near4);
                    [p[0] * near4 * near3 * 0.55, p[1] * near4 * near3 * 0.55]
                }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l5_temperature_has_luminance_one_and_gets_bluer() {
        let mut last = f32::INFINITY;
        for i in 0..=233 {
            let [r, g, b] = kelvin_rgb(1700.0 + 100.0 * i as f32);
            assert!((0.2126 * r + 0.7152 * g + 0.0722 * b - 1.0).abs() < 1e-3);
            let ratio = r / b.max(1e-6);
            // Blue is outside the screen's colours below about 1,900 K.
            assert!(ratio < last || b == 0.0, "{i}");
            last = ratio;
        }
        assert!(kelvin_rgb(6500.0).iter().all(|v| (v - 1.0).abs() < 0.05), "{:?}", kelvin_rgb(6500.0));
    }

    #[test]
    fn breach_cubes_have_their_corners_and_edges() {
        for (dims, corners, edges) in [(3, 8, 12), (4, 16, 32), (5, 32, 80)] {
            assert_eq!(hypercube_corners(dims).len(), corners);
            let e = hypercube_edges(dims);
            assert_eq!(e.len(), edges);
            // Every edge joins corners one sign apart, nothing else.
            let c = hypercube_corners(dims);
            for (i, j) in e {
                let apart = (0..dims as usize).filter(|&b| c[i][b] != c[j][b]).count();
                assert_eq!(apart, 1, "{dims}D edge {i}-{j}");
            }
        }
        assert!(hypercube_corners(2).is_empty() && hypercube_edges(6).is_empty());
        assert!(hypercube_projected(6, 1.0).is_empty());
    }

    #[test]
    fn breach_projection_stays_bounded_and_moves() {
        for dims in 3..=5 {
            let mut most = 0.0f32;
            for frame in 0..20_000 {
                for [x, y] in hypercube_projected(dims, frame as f32 * 0.021) {
                    assert!(x.is_finite() && y.is_finite(), "{dims}D frame {frame}");
                    most = most.max(x.abs()).max(y.abs());
                }
            }
            assert!(most < 1.6, "{dims}D corner reached {most}");
            // It really turns: a corner is somewhere else a little later.
            let (now, later) = (hypercube_projected(dims, 0.0), hypercube_projected(dims, 0.5));
            assert!(now.iter().zip(&later).any(|(a, b)| (a[0] - b[0]).abs() > 0.05), "{dims}D still");
        }
        // The look only takes 3, 4 or 5.
        for dims in [0, 2, 6] {
            assert!(FilmLook { breach_dims: dims, ..LOOK }.check().is_err());
        }
        for dims in 3..=5 {
            assert!(FilmLook { breach_dims: dims, ..LOOK }.check().is_ok());
        }
    }

    #[test]
    fn ascii_glyphs_fill_up_with_brightness() {
        // The ramp only ever gets denser, and the ends are space and @.
        let ink = |g: usize| (0..3).flat_map(|x| (0..5).map(move |y| (x, y))).filter(|&(x, y)| ascii_ink(g, x, y)).count();
        assert_eq!(ink(0), 0);
        for g in 1..9 {
            assert!(ink(g) > ink(g - 1), "glyph {g} is not denser than {}", g - 1);
        }
        assert_eq!(ascii_glyph(-1.0), 0);
        assert_eq!(ascii_glyph(0.0), 0);
        assert_eq!(ascii_glyph(0.55), 4);
        assert_eq!(ascii_glyph(1.0), 8);
        assert_eq!(ascii_glyph(9.0), 8);
        assert!(!ascii_ink(8, 3, 0) && !ascii_ink(8, 0, 5) && !ascii_ink(99, 0, 0));
        // The look only takes the ranges it promises.
        assert!(FilmLook { ascii: 2.0, ..LOOK }.check().is_err());
        assert!(FilmLook { ascii_cell: 2.0, ..LOOK }.check().is_err());
        assert!(FilmLook { pulse: 1.0, ascii: 1.0, ..LOOK }.check().is_ok());
    }

    #[test]
    fn d1_blur_and_view_angle_follow_the_thin_lens() {
        let mut x = 7u64;
        let mut unit = || {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (x >> 40) as f64 / (1u64 << 24) as f64
        };
        for _ in 0..1000 {
            let (sensor, focal) = (10.0 + 30.0 * unit(), 15.0 + 185.0 * unit());
            let (n, s, d) = (1.0 + 15.0 * unit(), 0.5 + 40.0 * unit(), 0.3 + 100.0 * unit());
            let lens = Lens { sensor: sensor as f32, f_stop: n as f32, focus: s as f32, ..LENS };
            let fov = lens.fov(focal as f32);
            assert!((f64::from(fov) - 2.0 * (sensor * 0.5 / focal).atan().to_degrees()).abs() / f64::from(fov) < 1e-4);
            assert!((f64::from(lens.focal(fov)) - focal).abs() / focal < 1e-4);
            // Thin lens: image distances of the sharp plane and of the point.
            let f = focal / 1000.0;
            let (vs, vd) = (1.0 / (1.0 / f - 1.0 / s), 1.0 / (1.0 / f - 1.0 / d));
            let want = (f / n) * (vd - vs).abs() / vd / (sensor / 1000.0);
            let got = f64::from(lens.blur(fov, d as f32));
            // Next to the sharp plane both are nearly 0: compare absolutely there.
            assert!((got - want).abs() <= 1e-4 * want + 1e-6, "{got} {want}");
        }
        assert_eq!(LENS.blur(30.0, 2.0), 0.0);
    }
}
