// Lamps in physical units, their shadows, cascades and light from the sky.
// Formulas are tested against separate 64-bit versions in tests/light.rs.

const MAX_LAMPS: u32 = 8u;
const LOCAL_SIZE: f32 = 1024.0;
const TILE: f32 = 2048.0;

struct Lamp {
    /// xyz place, w kind: 0 sun, 1 point, 2 spot, 3 area.
    place: vec4<f32>,
    /// rgb strength (see `Lamp::strength`), w size of the source in metres.
    color: vec4<f32>,
    /// xyz direction the light travels, w range or 0.
    aim: vec4<f32>,
    /// Cosines of the inner and outer cone, first shadow layer or -1, highlights.
    cone: vec4<f32>,
    /// Half axes of an area light; w of `right`: near limit of the shadow maps,
    /// w of `up`: (far - near) / far.
    right: vec4<f32>,
    up: vec4<f32>,
};

struct Film {
    lamps: array<Lamp, MAX_LAMPS>,
    local_proj: array<mat4x4<f32>, 16>,
    cascade_proj: array<mat4x4<f32>, 4>,
    /// Up to which distance each cascade is used, and its texel in metres.
    cascade_far: vec4<f32>,
    cascade_texel: vec4<f32>,
    /// View and projection when the shutter opened.
    before: mat4x4<f32>,
    /// Ray through a pixel: ahead + right x + up y; w: width, height, 0.
    ray_right: vec4<f32>,
    ray_up: vec4<f32>,
    ray_ahead: vec4<f32>,
    /// Lamps, cascades, light from the sky, sun depth per metre.
    counts: vec4<f32>,
    /// Exposure, bloom, threshold, vignette.
    tone: vec4<f32>,
    /// Blur radius: scale in pixels, 1 / focus, largest needed, 1 with motion blur.
    blur: vec4<f32>,
    /// Fine light: strength of the corner shadows, softness of the sun's shadow,
    /// then temperature and saturation of the finished picture.
    fine: vec4<f32>,
    /// x grain, y number of the frame, z light streaks, w distance where the fog of the film starts.
    grain: vec4<f32>,
    /// Colour of that fog in the picture, and how much per metre.
    fog: vec4<f32>,
    /// Dimensional breach: x strength, y number of the frame, z size, w dimensions (3, 4 or 5).
    breach: vec4<f32>,
    breach_color: vec4<f32>,
    /// ASCII code art: x strength, y character cell in pixels,
    /// z soundtrack level 0 to 1, w number of the frame.
    ascii: vec4<f32>,
    ascii_color: vec4<f32>,
    /// Sound pulse: x strength, y soundtrack level, z bass, w high;
    /// the mid band rides in pulse_color.w.
    pulse: vec4<f32>,
    pulse_color: vec4<f32>,
    /// x contrast, y width by height between black bars (0: none), z part that is faded to black.
    shape: vec4<f32>,
};

@group(1) @binding(2) var local_maps: texture_depth_2d_array;
@group(1) @binding(3) var<uniform> f: Film;

/// What the lamps need to know about a place on a surface.
struct Place {
    world: vec3<f32>,
    /// Shading normal, and the normal of the triangle, both towards the eye.
    n: vec3<f32>,
    flat_n: vec3<f32>,
    view: vec3<f32>,
    base: vec3<f32>,
    f0: vec3<f32>,
    metallic: f32,
    alpha: f32,
    coat: f32,
    subsurface: f32,
    /// Turn of the sample pattern.
    turn: f32,
};

/// Points spread evenly over a disc.
fn disc_point(i: u32, count: f32, turn: f32) -> vec2<f32> {
    let a = f32(i) * 2.39996323 + turn;
    return vec2(cos(a), sin(a)) * sqrt((f32(i) + 0.5) / count);
}

/// How depth changes over a plane, per step in the map. `d1`, `d2`: change of
/// (map x, map y, depth) along two directions in the plane.
fn plane_slope(d1: vec3<f32>, d2: vec3<f32>) -> vec2<f32> {
    let det = d1.x * d2.y - d1.y * d2.x;
    if abs(det) < 1e-12 {
        return vec2(0.0);
    }
    return vec2(d1.z * d2.y - d2.z * d1.y, d2.z * d1.x - d1.z * d2.x) / det;
}

fn tangent_of(n: vec3<f32>) -> vec3<f32> {
    return normalize(select(cross(n, vec3(0.0, 1.0, 0.0)), cross(n, vec3(1.0, 0.0, 0.0)), abs(n.y) > 0.9));
}

/// 1 / distance along the lamp's axis, as stored in a perspective map.
fn stored_inverse(layer: i32, at: vec2<f32>, lamp: u32) -> f32 {
    let q = vec2<i32>(clamp(at, vec2(0.0), vec2(LOCAL_SIZE - 1.0)));
    let d = textureLoad(local_maps, q, layer, 0);
    return (1.0 - d * f.lamps[lamp].up.w) / f.lamps[lamp].right.w;
}

fn cube_face(d: vec3<f32>) -> i32 {
    let a = abs(d);
    if a.x >= a.y && a.x >= a.z {
        return select(1, 0, d.x > 0.0);
    }
    if a.y >= a.z {
        return select(3, 2, d.y > 0.0);
    }
    return select(5, 4, d.z > 0.0);
}

/// Part of the lamp that is seen from `p`: 0 to 1. The expected depth of every
/// sample is taken from the plane of the surface, so flat places cannot shade
/// themselves however flat the light falls.
fn lamp_shadow(i: u32, p: Place) -> f32 {
    let first = f.lamps[i].cone.z;
    if first < 0.0 {
        return 1.0;
    }
    var layer = i32(first);
    let point = f.lamps[i].place.w < 1.5;
    if point {
        layer += cube_face(p.world - f.lamps[i].place.xyz);
    }
    let m = f.local_proj[layer];
    let c = m * vec4(p.world, 1.0);
    if c.w <= f.lamps[i].right.w {
        return 1.0;
    }
    let ndc = c.xy / c.w;
    if any(abs(ndc) > vec2(1.0)) {
        return 1.0;
    }
    let t1 = tangent_of(p.flat_n);
    let e1 = m * vec4(t1, 0.0);
    let e2 = m * vec4(cross(p.flat_n, t1), 0.0);
    let inverse = 1.0 / c.w;
    let slope = plane_slope(
        vec3((e1.xy - ndc * e1.w) * inverse, -e1.w * inverse * inverse),
        vec3((e2.xy - ndc * e2.w) * inverse, -e2.w * inverse * inverse));
    let half_map = LOCAL_SIZE * 0.5;
    let at = vec2(ndc.x + 1.0, 1.0 - ndc.y) * half_map;
    // Metres on the lamp's side to pixels of the map, at the distance of `p`.
    let zoom = length(vec3(m[0].x, m[1].x, m[2].x)) * half_map;
    let limit = select(48.0, 22.0, point);
    let source = f.lamps[i].color.w;
    // How far away what covers the lamp is.
    let search = clamp(source * zoom * (inverse * 2.0), 1.5, limit);
    var near = 0.0;
    var found = 0.0;
    for (var k = 0u; k < 8u; k++) {
        let texel = floor(at + disc_point(k, 8.0, p.turn) * search) + 0.5;
        let step = (texel - at) / half_map;
        let plane = inverse + dot(slope, vec2(step.x, -step.y));
        let stored = stored_inverse(layer, texel, i);
        if stored > max(plane, 0.0) + inverse * 0.002 {
            near += stored;
            found += 1.0;
        }
    }
    if found == 0.0 {
        return 1.0;
    }
    let width = clamp(source * max(near / found * c.w - 1.0, 0.0) * zoom * inverse, 1.2, limit);
    if found == 8.0 && width <= search {
        return 0.0;
    }
    var lit = 0.0;
    for (var k = 0u; k < 16u; k++) {
        let texel = floor(at + disc_point(k, 16.0, p.turn) * width) + 0.5;
        let step = (texel - at) / half_map;
        let plane = inverse + dot(slope, vec2(step.x, -step.y));
        lit += select(1.0, 0.0, stored_inverse(layer, texel, i) > max(plane, 0.0) + inverse * 0.002);
    }
    return lit / 16.0;
}

/// Shadow of a sun with several maps: finer ones near the camera.
fn cascade_shadow(world: vec3<f32>, normal: vec3<f32>, turn: f32, source: f32) -> f32 {
    let distance = dot(world - g.eye.xyz, f.ray_ahead.xyz);
    let count = u32(f.counts.y);
    var c = 0u;
    while c < count - 1u && distance > f.cascade_far[c] {
        c++;
    }
    let m = f.cascade_proj[c];
    let q = m * vec4(world, 1.0);
    if any(abs(q.xy) > vec2(1.0)) || q.z >= 1.0 {
        return 1.0;
    }
    let t1 = tangent_of(normal);
    let slope = plane_slope((m * vec4(t1, 0.0)).xyz, (m * vec4(cross(normal, t1), 0.0)).xyz);
    let at = vec2(q.x + 1.0, 1.0 - q.y) * TILE * 0.5;
    let corner = vec2(f32(c & 1u), f32(c >> 1u)) * TILE;
    let texel_size = f.cascade_texel[c];
    let slack = (texel_size * 0.5 + 0.003) * f.counts.w;
    var width = 1.2;
    let most = select(12.0, 48.0, FINE);
    let looks = select(8u, 20u, FINE);
    let samples = select(16u, 40u, FINE);
    if source > 0.0 {
        var near = 0.0;
        var found = 0.0;
        for (var k = 0u; k < looks; k++) {
            let texel = clamp(floor(at + disc_point(k, f32(looks), turn) * most) + 0.5, vec2(0.5), vec2(TILE - 0.5));
            let step = (texel - at) / (TILE * 0.5);
            let stored = textureLoad(shadow_map, vec2<i32>(corner + texel), 0);
            if stored < q.z + dot(slope, vec2(step.x, -step.y)) - slack {
                near += stored;
                found += 1.0;
            }
        }
        if found > 0.0 {
            width = clamp((q.z - near / found) / f.counts.w * source / texel_size, 1.2, most);
        }
    }
    var lit = 0.0;
    for (var k = 0u; k < samples; k++) {
        let texel = clamp(floor(at + disc_point(k, f32(samples), turn) * width) + 0.5, vec2(0.5), vec2(TILE - 0.5));
        let step = (texel - at) / (TILE * 0.5);
        let stored = textureLoad(shadow_map, vec2<i32>(corner + texel), 0);
        lit += select(1.0, 0.0, stored < q.z + dot(slope, vec2(step.x, -step.y)) - slack);
    }
    return lit / f32(samples);
}

/// Shadow of the key light with fine light: sharp where things touch, soft
/// further away.
fn fine_shadow(world: vec3<f32>, normal: vec3<f32>, turn: f32) -> f32 {
    if g.params.w < 0.5 {
        return 1.0;
    }
    return cascade_shadow(world, normal, turn, 0.02 + f.fine.y * 0.16);
}

/// Light of a glowing rectangle on a surface facing `n`, for radiance 1: the
/// exact sum over the edges of the part above the horizon.
fn rectangle_light(world: vec3<f32>, n: vec3<f32>, center: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> f32 {
    var corners = array<vec3<f32>, 4>(
        center - a - b - world, center + a - b - world, center + a + b - world, center - a + b - world);
    var clipped: array<vec3<f32>, 5>;
    var count = 0u;
    for (var i = 0u; i < 4u; i++) {
        let p = corners[i];
        let q = corners[(i + 1u) & 3u];
        let hp = dot(p, n);
        let hq = dot(q, n);
        if hp > 0.0 && count < 5u {
            clipped[count] = p;
            count++;
        }
        if hp * hq < 0.0 && count < 5u {
            clipped[count] = p + (q - p) * (hp / (hp - hq));
            count++;
        }
    }
    if count < 3u {
        return 0.0;
    }
    var sum = 0.0;
    for (var i = 0u; i < count; i++) {
        let p = normalize(clipped[i]);
        let q = normalize(clipped[(i + 1u) % count]);
        let side = cross(p, q);
        let sine = length(side);
        if sine > 1e-6 {
            sum += atan2(sine, dot(p, q)) * dot(side / sine, n);
        }
    }
    return abs(sum) * 0.5;
}

/// Fades to 0 at the range, if there is one.
fn range_window(d: f32, range: f32) -> f32 {
    if range <= 0.0 {
        return 1.0;
    }
    let q = d / range;
    let w = clamp(1.0 - q * q * q * q, 0.0, 1.0);
    return w * w;
}

fn cone_part(i: u32, l: vec3<f32>) -> f32 {
    if f.lamps[i].place.w != 2.0 {
        return 1.0;
    }
    let c = f.lamps[i].cone;
    let x = clamp((dot(-l, f.lamps[i].aim.xyz) - c.y) / max(c.x - c.y, 1e-5), 0.0, 1.0);
    return x * x * (3.0 - 2.0 * x);
}

/// Highlight per unit of light, the cosine included.
fn lamp_highlight(p: Place, l: vec3<f32>, spread: f32) -> vec3<f32> {
    let ndl = dot(p.n, l);
    if ndl <= 0.0 {
        return vec3(0.0);
    }
    let h = normalize(l + p.view);
    let ndh = max(dot(p.n, h), 0.0);
    let ndv = max(dot(p.n, p.view), 0.001);
    let vdh = max(dot(p.view, h), 0.0);
    // A wider source spreads the same light over a wider highlight.
    let wide = min(p.alpha + spread, 1.0);
    var spec = ggx(ndh, max(ndl, 0.001), ndv, vdh, p.alpha, wide, p.f0) * (p.alpha / wide);
    if p.coat > 0.0 {
        let coat = min(0.06 + spread, 1.0);
        spec += ggx(ndh, max(ndl, 0.001), ndv, vdh, 0.06, coat, vec3(0.04)) * (0.06 / coat) * p.coat;
    }
    return spec * ndl;
}

/// Light of all physical lamps from a surface towards the eye.
fn lamp_light(p: Place) -> vec3<f32> {
    var out = vec3(0.0);
    let matte = p.base * (1.0 - p.metallic) / PI;
    let wrap = p.subsurface * 0.55;
    for (var i = 0u; i < u32(f.counts.x); i++) {
        let kind = f.lamps[i].place.w;
        let color = f.lamps[i].color.rgb;
        let shiny = f.lamps[i].cone.w > 0.5;
        if kind == 3.0 {
            let center = f.lamps[i].place.xyz;
            let aim = f.lamps[i].aim.xyz;
            let height = dot(p.world - center, aim);
            if height <= 0.0 {
                continue;
            }
            let a = f.lamps[i].right.xyz;
            let b = f.lamps[i].up.xyz;
            var sum = matte * rectangle_light(p.world, p.n, center, a, b);
            if shiny {
                // The place on the rectangle that the mirrored ray comes nearest to.
                let r = reflect(-p.view, p.n);
                let along = dot(r, aim);
                let to = select(p.world + r * height * 4.0, p.world - r * (height / along), along < -1e-3) - center;
                let q = clamp(vec2(dot(to, a) / dot(a, a), dot(to, b) / dot(b, b)), vec2(-1.0), vec2(1.0));
                let way = center + a * q.x + b * q.y - p.world;
                let d = length(way);
                let area = 4.0 * length(a) * length(b);
                let part = area * (height / d) / (d * d + area / PI);
                sum += lamp_highlight(p, way / d, sqrt(area) * 0.25 / d) * part;
            }
            let window = range_window(length(p.world - center), f.lamps[i].aim.w);
            if window > 0.0 && any(sum > vec3(0.0)) {
                out += sum * color * window * lamp_shadow(i, p);
            }
            continue;
        }
        var l = -f.lamps[i].aim.xyz;
        var strength = 1.0;
        var spread = f.lamps[i].color.w * 0.5;
        if kind > 0.5 {
            let to = f.lamps[i].place.xyz - p.world;
            let d2 = max(dot(to, to), 1e-4);
            let d = sqrt(d2);
            l = to / d;
            strength = range_window(d, f.lamps[i].aim.w) * cone_part(i, l) / d2;
            spread /= d;
        }
        let raw = dot(p.n, l);
        if strength <= 0.0 || raw <= -wrap {
            continue;
        }
        var sum = matte * (raw + wrap) / ((1.0 + wrap) * (1.0 + wrap));
        if shiny {
            sum += lamp_highlight(p, l, spread);
        }
        if kind < 0.5 {
            if f.lamps[i].cone.z >= 0.0 {
                strength *= sun_shadow(p.world, p.flat_n, l, p.turn, f.lamps[i].color.w);
            }
        } else {
            strength *= lamp_shadow(i, p);
        }
        out += sum * color * strength;
    }
    return out;
}

fn sun_shadow(world: vec3<f32>, normal: vec3<f32>, l: vec3<f32>, turn: f32, source: f32) -> f32 {
    if f.counts.y > 1.5 && g.params.w > 0.5 {
        return cascade_shadow(world, normal, turn, source);
    }
    return shadow(world, normal, l);
}

// ------------------------------------------------------------ light from the sky

/// Integral of max(cos a, 0) x max(cos b, 0) over all directions, for two axes
/// with the cosine `c` between them.
fn cosine_overlap(c: f32) -> f32 {
    let x = clamp(c, -1.0, 1.0);
    return 2.0 / 3.0 * (sqrt(max(1.0 - x * x, 0.0)) + (PI - acos(x)) * x);
}

/// Light from the whole sky (top, horizon, ground colours) on a surface.
fn sky_irradiance(n: vec3<f32>) -> vec3<f32> {
    let h = g.env_horizon.rgb;
    return h * PI + (g.env_top.rgb - h) * cosine_overlap(n.y) + (g.env_bottom.rgb - h) * cosine_overlap(-n.y);
}

/// The sky in a direction, blurred as a surface of this roughness does.
fn sky_blurred(dir: vec3<f32>, roughness: f32) -> vec3<f32> {
    // max(y, 0) with a soft corner; wide lobes flatten the gradient.
    let k = 0.65 * roughness * roughness + 1e-3;
    let up = 0.5 * (dir.y + sqrt(dir.y * dir.y + k * k));
    let down = up - dir.y;
    let flat = 1.0 - 0.33 * roughness * roughness;
    let h = g.env_horizon.rgb;
    return h + ((g.env_top.rgb - h) * up + (g.env_bottom.rgb - h) * down) * flat;
}

/// Part of the light around that a surface mirrors (Karis' fit).
fn mirror_part(f0: vec3<f32>, roughness: f32, ndv: f32) -> vec3<f32> {
    let r = roughness * vec4(-1.0, -0.0275, -0.572, 0.022) + vec4(1.0, 0.0425, 1.04, -0.04);
    let a = min(r.x * r.x, exp2(-9.28 * ndv)) * r.x + r.y;
    return max(f0 * (-1.04 * a + r.z) + 1.04 * a + r.w, vec3(0.0));
}

fn sky_light(p: Place, roughness: f32, open: f32) -> vec3<f32> {
    let ndv = max(dot(p.n, p.view), 0.001);
    let mirror = sky_blurred(reflect(-p.view, p.n), roughness);
    var out = p.base * (1.0 - p.metallic) / PI * sky_irradiance(p.n) + mirror * mirror_part(p.f0, roughness, ndv);
    out += mirror * mirror_part(vec3(0.04), 0.25, ndv) * p.coat;
    return out * g.params.y * open;
}
