// KORE Studio surface shader.
// GGX, wrap diffuse, procedural detail and the tone curve are ported from
// killer-render (see docs/PROVENANCE.md). Colours arrive linear.

const PI: f32 = 3.14159265358979;
const MAX_LIGHTS: u32 = 8u;

struct Light {
    /// xyz: position (w = 1) or direction of travel (w = 0).
    place: vec4<f32>,
    /// rgb colour, a intensity.
    color: vec4<f32>,
    /// x radius, y adds highlights, z is the shadow-casting key light.
    params: vec4<f32>,
};

struct Globals {
    view_proj: mat4x4<f32>,
    shadow_proj: mat4x4<f32>,
    /// xyz eye, w number of lights.
    eye: vec4<f32>,
    /// x ambient, y probe intensity, z shadow texel in world units, w shadow on.
    params: vec4<f32>,
    env_top: vec4<f32>,
    env_horizon: vec4<f32>,
    env_bottom: vec4<f32>,
    /// a of `back_a`: 1 = radial backdrop.
    back_a: vec4<f32>,
    back_b: vec4<f32>,
    /// xyz grid centre, w grid half size.
    grid: vec4<f32>,
    lights: array<Light, MAX_LIGHTS>,
};

@group(0) @binding(0) var<uniform> g: Globals;
@group(1) @binding(0) var shadow_map: texture_depth_2d;
@group(1) @binding(1) var shadow_sampler: sampler_comparison;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    // Rows of the world matrix.
    @location(3) row0: vec4<f32>,
    @location(4) row1: vec4<f32>,
    @location(5) row2: vec4<f32>,
    @location(6) color_roughness: vec4<f32>,
    @location(7) emissive_metallic: vec4<f32>,
    @location(8) spec_coat_sss_ao: vec4<f32>,
    @location(9) normal_height_var_noise: vec4<f32>,
    @location(10) seed: vec4<f32>,
    @location(11) pattern: vec4<f32>,
    @location(12) cloth: vec4<f32>,
    /// Painted colour and how much it covers.
    @location(13) paint: vec4<f32>,
};

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) color_roughness: vec4<f32>,
    @location(4) @interpolate(flat) emissive_metallic: vec4<f32>,
    @location(5) @interpolate(flat) spec_coat_sss_ao: vec4<f32>,
    @location(6) @interpolate(flat) normal_height_var_noise: vec4<f32>,
    /// x seed, y -1 for a mirrored node, z opacity.
    @location(7) @interpolate(flat) seed_side: vec3<f32>,
    /// x number of the pattern, y detail, z pore, w wear.
    @location(8) @interpolate(flat) pattern: vec4<f32>,
    /// x sheen, y fold shade, z folds, w curl shade.
    @location(9) @interpolate(flat) cloth: vec4<f32>,
    /// Normal before the node is turned.
    @location(10) own_normal: vec3<f32>,
    @location(11) paint: vec4<f32>,
};

fn world_position(v: VertexIn) -> vec3<f32> {
    let p = vec4(v.position, 1.0);
    return vec3(dot(v.row0, p), dot(v.row1, p), dot(v.row2, p));
}

@vertex
fn vs_mesh(v: VertexIn) -> VertexOut {
    var o: VertexOut;
    o.world = world_position(v);
    o.clip = g.view_proj * vec4(o.world, 1.0);
    // Cofactor matrix: right for non-uniform scale, and never divides by zero.
    let c0 = cross(v.row1.xyz, v.row2.xyz);
    let c1 = cross(v.row2.xyz, v.row0.xyz);
    let c2 = cross(v.row0.xyz, v.row1.xyz);
    let side = select(1.0, -1.0, dot(v.row0.xyz, c0) < 0.0);
    o.normal = vec3(dot(c0, v.normal), dot(c1, v.normal), dot(c2, v.normal)) * side;
    o.uv = v.uv;
    o.color_roughness = v.color_roughness;
    o.emissive_metallic = v.emissive_metallic;
    o.spec_coat_sss_ao = v.spec_coat_sss_ao;
    o.normal_height_var_noise = v.normal_height_var_noise;
    o.seed_side = vec3(v.seed.x, side, v.seed.y);
    o.pattern = v.pattern;
    o.cloth = v.cloth;
    o.own_normal = v.normal;
    // A colour counts as much as it covers, also between two vertices.
    o.paint = vec4(v.paint.rgb * v.paint.a, v.paint.a);
    return o;
}

@vertex
fn vs_shadow(v: VertexIn) -> @builtin(position) vec4<f32> {
    return g.shadow_proj * vec4(world_position(v), 1.0);
}

@vertex
fn vs_mask(v: VertexIn) -> @builtin(position) vec4<f32> {
    return g.view_proj * vec4(world_position(v), 1.0);
}

@fragment
fn fs_mask() -> @location(0) vec4<f32> {
    return vec4(1.0);
}

// ------------------------------------------------------------ detail noise

fn hash3(p: vec3<i32>, seed: f32) -> f32 {
    var h = bitcast<u32>((p.x * 374761393) ^ (p.y * 668265263) ^ (p.z * 32872));
    h ^= u32(max(seed, 0.0) * 1000.0);
    h = (h ^ (h >> 13u)) * 1274126177u;
    return f32((h ^ (h >> 16u)) & 0xffffu) / 65535.0;
}

fn value_noise(p: vec3<f32>, seed: f32) -> f32 {
    let base = floor(p);
    let i = vec3<i32>(base);
    let f = p - base;
    let s = f * f * (3.0 - 2.0 * f);
    let x00 = mix(hash3(i, seed), hash3(i + vec3(1, 0, 0), seed), s.x);
    let x10 = mix(hash3(i + vec3(0, 1, 0), seed), hash3(i + vec3(1, 1, 0), seed), s.x);
    let x01 = mix(hash3(i + vec3(0, 0, 1), seed), hash3(i + vec3(1, 0, 1), seed), s.x);
    let x11 = mix(hash3(i + vec3(0, 1, 1), seed), hash3(i + vec3(1, 1, 1), seed), s.x);
    return mix(mix(x00, x10, s.y), mix(x01, x11, s.y), s.z);
}

/// Noise in UV space; U is wrapped on a cylinder so there is no seam.
fn surface_noise(uv: vec2<f32>, scale: f32, seed: f32) -> f32 {
    let a = uv.x * 2.0 * PI;
    let p = vec3(cos(a), sin(a), uv.y * 2.0 - 1.0) * (scale * 0.55) + vec3(seed * 0.37, seed * 0.11, 0.0);
    return value_noise(p, seed) * 0.62 + value_noise(p * 2.7, seed + 7.0) * 0.38;
}

// ------------------------------------------------------------ light

fn shadow(world: vec3<f32>, normal: vec3<f32>, to_light: vec3<f32>) -> f32 {
    if g.params.w < 0.5 {
        return 1.0;
    }
    if f.counts.y > 1.5 {
        return cascade_shadow(world, normal, 0.0, 0.0);
    }
    let slope = 1.0 - clamp(dot(normal, to_light), 0.0, 1.0);
    let p = g.shadow_proj * vec4(world + normal * g.params.z * (1.0 + 2.5 * slope), 1.0);
    let uv = vec2(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    let texel = 1.0 / f32(textureDimensions(shadow_map).x);
    var lit = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let at = uv + vec2(f32(x), f32(y)) * texel;
            lit += textureSampleCompareLevel(shadow_map, shadow_sampler, at, p.z - 0.0002);
        }
    }
    return lit / 9.0;
}

/// Gradient environment by direction; rough surfaces see the horizon colour.
fn environment(dir: vec3<f32>, roughness: f32) -> vec3<f32> {
    let sharp = select(
        mix(g.env_horizon.rgb, g.env_bottom.rgb, clamp(-dir.y, 0.0, 1.0)),
        mix(g.env_horizon.rgb, g.env_top.rgb, clamp(dir.y, 0.0, 1.0)),
        dir.y > 0.0,
    );
    return mix(sharp, g.env_horizon.rgb, roughness * 0.75);
}

fn smith(ndx: f32, alpha: f32) -> f32 {
    let k = alpha * 0.5;
    return ndx / (ndx * (1.0 - k) + k);
}

fn ggx(ndh: f32, ndl: f32, ndv: f32, vdh: f32, alpha: f32, alpha_area: f32, f0: vec3<f32>) -> vec3<f32> {
    let a2 = alpha_area * alpha_area;
    let d = ndh * ndh * (a2 - 1.0) + 1.0;
    let distribution = a2 / (PI * d * d);
    let geometry = smith(ndl, alpha_area) * smith(ndv, alpha_area);
    let fresnel = f0 + (1.0 - f0) * pow(1.0 - vdh, 5.0);
    return fresnel * (distribution * geometry * (alpha / alpha_area) / (4.0 * ndl * ndv));
}

/// ACES-like tone curve, slight saturation, sRGB output.
fn grade(linear: vec3<f32>) -> vec3<f32> {
    let v = max(linear, vec3(0.0)) * 0.95;
    var c = clamp(v * (2.51 * v + 0.03) / (v * (2.43 * v + 0.59) + 0.14), vec3(0.0), vec3(1.0));
    c = clamp(mix(vec3(dot(c, vec3(0.2126, 0.7152, 0.0722))), c, 1.08), vec3(0.0), vec3(1.0));
    return to_srgb(c);
}

fn to_srgb(c: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3(0.0031308));
}

/// Less than one 8-bit step of fixed noise: hides banding in gradients.
fn dither(pixel: vec2<f32>) -> f32 {
    return (hash3(vec3<i32>(vec2<i32>(pixel), 0), 0.0) - 0.5) / 255.0;
}

@fragment
fn fs_mesh(v: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return vec4(haze(grade(surface(v, front)), v.world) + dither(v.clip.xy), v.seed_side.z);
}

/// Linear light from a surface towards the eye.
fn surface(v: VertexOut, front: bool) -> vec3<f32> {
    let color = v.color_roughness.rgb;
    let emissive = v.emissive_metallic.rgb;
    var metallic = v.emissive_metallic.a;
    let specular = v.spec_coat_sss_ao.x;
    let coat = v.spec_coat_sss_ao.y;
    let subsurface = v.spec_coat_sss_ao.z;
    let ao = v.spec_coat_sss_ao.w;
    let detail = v.normal_height_var_noise;

    if FINE && v.pattern.x == 21.0 && g.back_a.a < 1.5 {
        return studio_floor(v);
    }

    let dpx = dpdx(v.world);
    let dpy = dpdy(v.world);
    let dux = dpdx(v.uv);
    let duy = dpdy(v.uv);

    let view = normalize(g.eye.xyz - v.world);
    // Two-sided: the back of a cape or floor is lit from its own side.
    let facing = select(-1.0, 1.0, front) * v.seed_side.y;
    var n = normalize(v.normal) * facing;

    var base = color;
    var roughness = v.color_roughness.a;
    if detail.x > 0.0 || detail.z > 0.0 {
        let seed = v.seed_side.x;
        let n1 = surface_noise(v.uv, detail.w, seed);
        let n2 = surface_noise(v.uv, detail.w * 2.7, seed + 3.0);
        base = clamp(color * vec3(
            1.0 + (n1 - 0.5) * detail.z + (n2 - 0.5) * detail.z * 0.7,
            1.0 + (n2 - 0.5) * detail.z * 0.8,
            1.0 + (n1 - 0.5) * detail.z * 1.15), vec3(0.0), vec3(1.2));
        roughness += (n2 - 0.5) * 0.56 * detail.z;
        let det = dux.x * duy.y - duy.x * dux.y;
        if abs(det) > 1e-14 {
            let tangent = normalize((dpx * duy.y - dpy * dux.y) * sign(det) + vec3(1e-12));
            let bitangent = normalize((dpy * dux.x - dpx * duy.x) * sign(det) + vec3(1e-12));
            let m1 = surface_noise(v.uv, detail.w * 2.2, seed);
            let gx = surface_noise(v.uv + vec2(0.012, 0.0), detail.w * 2.2, seed) - m1;
            let gy = surface_noise(v.uv + vec2(0.0, 0.012), detail.w * 2.2, seed) - m1;
            let bump = (tangent * gx + bitangent * gy) * detail.x * (0.9 + detail.y * 2.7);
            n = normalize(n + bump - n * dot(bump, n));
        }
    }
    if v.pattern.x > 0.5 || v.pattern.w > 0.01 || v.cloth.y > 0.01 || v.cloth.w > 0.01 {
        let made = finish(v, base, length(g.eye.xyz - v.world), Slopes(dpx, dpy, dux, duy));
        base = made.base;
        roughness += made.roughness * (1.0 - v.paint.a);
        metallic = mix(metallic, 0.9, made.metal);
        let bump = made.bump * (1.0 - v.paint.a);
        n = normalize(n + bump - n * dot(bump, n));
    }
    if v.paint.a > 0.0 {
        let grain = surface_noise(v.uv, 9.0, v.seed_side.x + 5.0) * 0.6 + surface_noise(v.uv, 42.0, v.seed_side.x) * 0.4;
        base = base * (1.0 - v.paint.a) + v.paint.rgb * (0.80 + 0.40 * grain);
    }
    roughness = clamp(roughness, 0.04, 1.0);

    let ndv = max(dot(n, view), 0.001);
    let edge = pow(1.0 - ndv, 3.0);
    let f0 = mix(vec3(0.08 * specular), base, metallic);
    let up = n.y * 0.5 + 0.5;
    var open = 1.0;
    if FINE && v.seed_side.z >= 1.0 {
        open = openness(v.clip.xy, v.world);
    }
    var lit = base * g.params.x * (0.55 + 0.45 * n.y) * (1.0 - 0.6 * ao * (1.0 - up));

    if FINE {
        lit = fine_ambient(base, n, metallic, open * (1.0 - 0.6 * ao * (1.0 - up)));
    }

    let alpha = max(roughness * roughness, 0.004);
    var box_light = vec3(0.0);
    for (var i = 0u; i < u32(g.eye.w); i++) {
        let light = g.lights[i];
        var l = -light.place.xyz;
        var fade = 1.0;
        if light.place.w > 0.5 {
            let to = light.place.xyz - v.world;
            let dist = max(length(to), 0.001);
            l = to / dist;
            fade = 1.0 / (1.0 + 0.06 * dist * dist);
        }
        if light.params.z > 0.5 {
            if FINE {
                let seen = fine_shadow(v.world, normalize(v.normal) * facing, pattern_turn(v.clip.xy));
                fade *= mix(0.14, 1.0, seen) * mix(1.0, open, 0.4);
                box_light = light.color.rgb * light.color.a * mix(0.14, 1.0, seen)
                    * light_box(reflect(-view, n), l, max(roughness * 0.35, 0.05));
            } else {
                fade *= 0.30 + 0.70 * shadow(v.world, normalize(v.normal) * facing, l);
            }
        } else if FINE {
            // Lights without a shadow map still do not reach into corners.
            fade *= open;
        }
        let raw = dot(n, l);
        let wrap = subsurface * 0.55;
        let diffuse = pow(clamp((raw + wrap) / (1.0 + wrap), 0.0, 1.0), 1.25) * (1.0 - metallic * 0.85);
        let through = pow(max(dot(view, -l), 0.0), 3.0) * subsurface * (0.35 + 0.65 * edge);
        var radiance = base * (diffuse + through);
        if FINE && subsurface > 0.0 {
            // Light runs further under the skin in the colour of the flesh.
            let deep = wrap * (0.35 + 0.95 * base / max(max(base.r, max(base.g, base.b)), 1e-3));
            let soft = pow(clamp((vec3(raw) + deep) / (1.0 + deep), vec3(0.0), vec3(1.0)), vec3(1.25));
            radiance = base * (soft * (1.0 - metallic * 0.85) + through);
        }
        if light.params.y > 0.5 && raw > 0.0 {
            let ndl = max(raw, 0.001);
            let h = normalize(l + view);
            let ndh = max(dot(n, h), 0.0);
            let vdh = max(dot(view, h), 0.0);
            let wide = sqrt(alpha * alpha + light.params.x * light.params.x);
            var spec = ggx(ndh, ndl, ndv, vdh, alpha, wide, f0);
            if !FINE && light.params.z > 0.5 && coat > 0.0 {
                spec += ggx(ndh, ndl, ndv, vdh, 0.06, 0.06, vec3(0.04)) * coat * 2.2;
            }
            radiance += spec * ndl;
        }
        lit += radiance * light.color.rgb * light.color.a * fade;
    }

    let flat_n = normalize(v.normal) * facing;
    let place = Place(v.world, n, flat_n, view, base, f0, metallic, alpha, coat, subsurface, pattern_turn(v.clip.xy));
    lit += lamp_light(place);
    if v.cloth.x > 0.01 {
        lit += (base + vec3(0.10, 0.10, 0.11)) * edge * v.cloth.x * 0.35;
    }
    if FINE {
        let lacquer = coat * mirror_part(vec3(0.04), 0.1, ndv) + metallic * f0 * 0.35;
        lit += box_light * lacquer * 7.0;
        lit += fine_mirror(place, roughness, open);
        lit += g.env_horizon.rgb * edge * coat * 0.24 * g.params.y * open;
        return max(lit, vec3(0.0)) + emissive;
    }
    if f.counts.z > 0.5 {
        // `lit` started with the simple ambient light: put the sky in its place.
        lit -= base * g.params.x * (0.55 + 0.45 * n.y) * (1.0 - 0.6 * ao * (1.0 - up));
        return max(lit, vec3(0.0)) + sky_light(place, roughness, 1.0 - 0.6 * ao * (1.0 - up)) + emissive;
    }

    let mirror = environment(reflect(-view, n), roughness);
    let strength = (0.04 + 0.96 * pow(1.0 - ndv, 5.0)) * (1.0 - roughness * 0.82) * g.params.y
        * (0.35 + 0.65 * max(coat, metallic));
    lit += mirror * strength * mix(vec3(1.0), base * 1.8, metallic);
    // Rim from the environment: separates glossy figures from the backdrop.
    lit += g.env_horizon.rgb * edge * coat * 0.24 * g.params.y;
    return lit + emissive;
}

// ------------------------------------------------------------ backdrop, grid, outline

struct Screen {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_screen(@builtin(vertex_index) i: u32) -> Screen {
    var o: Screen;
    o.uv = vec2(f32((i << 1u) & 2u), f32(i & 2u));
    o.clip = vec4(o.uv.x * 2.0 - 1.0, 1.0 - o.uv.y * 2.0, 0.0, 1.0);
    return o;
}

@fragment
fn fs_backdrop(s: Screen) -> @location(0) vec4<f32> {
    // Shown as authored: no tone curve.
    return vec4(backdrop(s) + dither(s.clip.xy), 1.0);
}

fn backdrop(s: Screen) -> vec3<f32> {
    if g.back_a.a > 1.5 {
        return sky(s.uv);
    }
    var t = s.uv.y;
    if g.back_a.a > 0.5 {
        let d = clamp(length(vec2((s.uv.x - 0.5) * 1.25, s.uv.y - 0.40)) * 1.55, 0.0, 1.0);
        t = d * d * (3.0 - 2.0 * d);
    }
    // Blended in sRGB, as the colours are picked.
    return mix(to_srgb(g.back_a.rgb), to_srgb(g.back_b.rgb), t);
}

struct GridOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec2<f32>,
};

@vertex
fn vs_grid(@builtin(vertex_index) i: u32) -> GridOut {
    var corners = array<vec2<f32>, 6>(
        vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0));
    var o: GridOut;
    o.at = g.grid.xz + corners[i] * g.grid.w;
    o.clip = g.view_proj * vec4(o.at.x, 0.0, o.at.y, 1.0);
    // Slightly nearer than a floor at height 0.
    o.clip.z *= 1.002;
    return o;
}

fn grid_lines(at: vec2<f32>, step: f32, width: vec2<f32>) -> f32 {
    let cell = at / step;
    let w = width / step;
    let d = abs(fract(cell - 0.5) - 0.5) / max(w, vec2(1e-6));
    // Fade out once the cells are smaller than a few pixels.
    let fade = 1.0 - smoothstep(0.15, 0.5, max(w.x, w.y));
    return (1.0 - min(min(d.x, d.y), 1.0)) * fade;
}

@fragment
fn fs_grid(v: GridOut) -> @location(0) vec4<f32> {
    return grid(v);
}

fn grid(v: GridOut) -> vec4<f32> {
    let w = fwidth(v.at);
    let reach = 1.0 - smoothstep(0.25, 1.0, length(v.at - g.grid.xz) / g.grid.w);
    var a = max(grid_lines(v.at, 1.0, w) * 0.22, grid_lines(v.at, 10.0, w) * 0.42);
    var c = vec3(0.62, 0.66, 0.72);
    let on_z = 1.0 - min(abs(v.at.x) / max(w.x * 1.3, 1e-6), 1.0);
    let on_x = 1.0 - min(abs(v.at.y) / max(w.y * 1.3, 1e-6), 1.0);
    if on_x > 0.0 {
        c = vec3(0.86, 0.27, 0.30);
        a = max(a, on_x * 0.8);
    }
    if on_z > on_x {
        c = vec3(0.27, 0.50, 0.92);
        a = max(a, on_z * 0.8);
    }
    return vec4(c, a * reach);
}

@group(1) @binding(0) var mask: texture_2d<f32>;

@fragment
fn fs_outline(s: Screen) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(mask));
    let at = vec2<i32>(s.clip.xy);
    if textureLoad(mask, at, 0).r > 0.5 {
        return vec4(0.0);
    }
    var near = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let q = at + vec2(x, y);
            if all(q >= vec2(0)) && all(q < size) && textureLoad(mask, q, 0).r > 0.5 {
                near = max(near, 2.7 - length(vec2(f32(x), f32(y))));
            }
        }
    }
    return vec4(1.0, 0.58, 0.16, clamp(near, 0.0, 1.0));
}
