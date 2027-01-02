// From linear light to the finished picture: samples joined, depth of field,
// motion blur, glow, exposure, vignette and tone curve.

@group(1) @binding(4) var source_a: texture_2d<f32>;
@group(1) @binding(5) var source_b: texture_2d<f32>;
@group(1) @binding(6) var smooth_sampler: sampler;
@group(1) @binding(7) var samples_color: texture_multisampled_2d<f32>;
@group(1) @binding(8) var samples_depth: texture_depth_multisampled_2d;

const FAR_AWAY: f32 = 60000.0;

/// Undoes `grade` and the exposure, so that authored colours stay as picked.
fn ungrade(srgb: vec3<f32>) -> vec3<f32> {
    let s = clamp(srgb, vec3(0.0), vec3(1.0));
    let c = select(pow((s + 0.055) / 1.055, vec3(2.4)), s / 12.92, s <= vec3(0.04045));
    // The saturation step keeps the luma.
    let y = min(clamp((c - dot(c, vec3(0.2126, 0.7152, 0.0722))) / 1.08 + dot(c, vec3(0.2126, 0.7152, 0.0722)),
        vec3(0.0), vec3(1.0)), vec3(0.9999));
    // v (2.51 v + 0.03) = y (v (2.43 v + 0.59) + 0.14)
    let a = 2.51 - 2.43 * y;
    let b = 0.03 - 0.59 * y;
    let v = (-b + sqrt(b * b + 4.0 * a * 0.14 * y)) / (2.0 * a);
    return v / (0.95 * f.tone.x);
}

@fragment
fn fs_mesh_film(v: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return vec4(min(surface(v, front), vec3(FAR_AWAY)), cover(v.seed_side.z));
}

/// The fog that the film look sets; its colour is meant as it looks.
fn film_fog(color: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    if f.fog.a <= 0.0 {
        return color;
    }
    let d = max(length(world - g.eye.xyz) - f.grain.w, 0.0) * f.fog.a;
    return mix(color, ungrade(f.fog.rgb), 1.0 - exp(-d));
}

// With haze (a world with fog, or a film look with fog): a separate entry, so that films without fog stay as they were.
@fragment
fn fs_mesh_film_haze(v: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return vec4(min(film_fog(haze_linear(surface(v, front), v.world), v.world), vec3(FAR_AWAY)), cover(v.seed_side.z));
}

/// How much of what is behind a see-through surface it covers. `opacity` is
/// meant as it looks; in linear light a bright surface covers more than that.
fn cover(opacity: f32) -> f32 {
    if FINE {
        return pow(opacity, 1.8);
    }
    return opacity;
}

@fragment
fn fs_backdrop_film(s: Screen) -> @location(0) vec4<f32> {
    return vec4(ungrade(backdrop(s)), 1.0);
}

@fragment
fn fs_grid_film(v: GridOut) -> @location(0) vec4<f32> {
    let c = grid(v);
    return vec4(ungrade(c.rgb), c.a);
}

/// Distance along the view direction.
fn distance_of(depth: f32) -> f32 {
    return min(f.ray_ahead.w / max(depth, 1e-9), FAR_AWAY);
}

/// Joins the 4 samples; bright ones count less, so that their edges stay
/// smooth. a: distance of the nearest.
@fragment
fn fs_join(s: Screen) -> @location(0) vec4<f32> {
    let at = vec2<i32>(s.clip.xy);
    var sum = vec3(0.0);
    var weights = 0.0;
    var nearest = 0.0;
    for (var i = 0; i < 4; i++) {
        let c = textureLoad(samples_color, at, i).rgb;
        let w = 1.0 / (1.0 + max(max(c.r, c.g), c.b) * f.tone.x);
        sum += c * w;
        weights += w;
        nearest = max(nearest, textureLoad(samples_depth, at, i));
    }
    return vec4(sum / weights, distance_of(nearest));
}

/// Radius of the circle of confusion in pixels.
fn blur_radius(distance: f32) -> f32 {
    return f.blur.x * abs(f.blur.y - 1.0 / max(distance, 1e-4));
}

fn pattern_turn(pixel: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(floor(pixel), vec2(0.06711056, 0.00583715)))) * 6.2831853;
}

/// Every pixel asks its surroundings: does your blur reach me?
@fragment
fn fs_focus(s: Screen) -> @location(0) vec4<f32> {
    let at = vec2<i32>(s.clip.xy);
    let center = textureLoad(source_a, at, 0);
    // Only as far as the widest blur nearby: more samples where they count.
    let tiles = vec2<i32>(textureDimensions(source_b)) - 1;
    let mine = at / tile_size();
    var reach = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            reach = max(reach, textureLoad(source_b, clamp(mine + vec2(x, y), vec2(0), tiles), 0).z);
        }
    }
    if reach < 0.5 {
        return center;
    }
    let own = min(blur_radius(center.a), reach);
    reach += 0.5;
    let count = clamp(PI * reach * reach, 24.0, 96.0);
    let last = vec2<i32>(textureDimensions(source_a)) - 1;
    let turn = pattern_turn(s.clip.xy);
    // A point spreads its light over its own disc: a small disc is brighter.
    var sum = vec3(0.0);
    var part = 0.0;
    for (var i = 0u; i < u32(count); i++) {
        let step = disc_point(i, count, turn) * reach;
        let c = textureLoad(source_a, clamp(at + vec2<i32>(round(step)), vec2(0), last), 0);
        var r = min(blur_radius(c.a), reach);
        if c.a > center.a {
            // What lies behind does not run over a sharp edge in front.
            r = min(r, own * 2.0);
        }
        let d = length(step);
        let size = max(r, 0.6);
        let w = smoothstep(d - 0.5, d + 0.5, r) * reach * reach / (size * size * count);
        sum += c.rgb * w;
        part += w;
    }
    // Where the surroundings do not cover the pixel, it shows itself.
    let rest = max(1.0 - part, 0.0);
    return vec4((sum + center.rgb * rest) / (part + rest), center.a);
}

/// Way of what a pixel shows while the shutter was open, in pixels.
fn way_of(pixel: vec2<f32>, distance: f32) -> vec2<f32> {
    let size = vec2(f.ray_right.w, f.ray_up.w);
    let ndc = vec2(pixel.x / size.x * 2.0 - 1.0, 1.0 - pixel.y / size.y * 2.0);
    let ray = f.ray_ahead.xyz + f.ray_right.xyz * ndc.x + f.ray_up.xyz * ndc.y;
    let old = f.before * vec4(g.eye.xyz + ray * distance, 1.0);
    if old.w <= 1e-4 {
        return vec2(0.0);
    }
    let way = pixel - vec2(old.x / old.w * 0.5 + 0.5, 0.5 - old.y / old.w * 0.5) * size;
    return way * min(1.0, size.y * 0.06 / max(length(way), 1e-4));
}

/// Longest way and widest blur in each tile.
@fragment
fn fs_tiles(s: Screen) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(source_a));
    let tile = tile_size();
    let start = vec2<i32>(s.clip.xy) * tile;
    var longest = vec2(0.0);
    var widest = 0.0;
    let moving = f.blur.w > 0.5;
    for (var y = 0; y < tile; y++) {
        for (var x = 0; x < tile; x++) {
            let at = start + vec2(x, y);
            if all(at < size) {
                let distance = textureLoad(source_a, at, 0).a;
                widest = max(widest, blur_radius(distance));
                if moving {
                    let way = way_of(vec2<f32>(at) + 0.5, distance);
                    longest = select(longest, way, dot(way, way) > dot(longest, longest));
                }
            }
        }
    }
    return vec4(longest, min(widest, f.blur.z), 1.0);
}

/// Two tiles are as long as the longest way.
fn tile_size() -> i32 {
    return i32(ceil(f.ray_up.w * 0.03)) + 1;
}

/// Streaks from the movement of the camera while the shutter was open.
@fragment
fn fs_motion(s: Screen) -> @location(0) vec4<f32> {
    let at = vec2<i32>(s.clip.xy);
    let center = textureLoad(source_a, at, 0);
    let tiles = vec2<i32>(textureDimensions(source_b)) - 1;
    let mine = at / tile_size();
    var way = vec2(0.0);
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let w = textureLoad(source_b, clamp(mine + vec2(x, y), vec2(0), tiles), 0).xy;
            way = select(way, w, dot(w, w) > dot(way, way));
        }
    }
    let long = length(way);
    if long < 0.25 {
        return center;
    }
    let last = vec2<i32>(textureDimensions(source_a)) - 1;
    let shift = fract(pattern_turn(s.clip.xy) * 0.15915494);
    let count = clamp(ceil(long), 8.0, 48.0);
    // Something that was here while the shutter was open is now further along.
    var sum = vec3(0.0);
    var part = 0.0;
    for (var i = 0.0; i < count; i += 1.0) {
        let u = (i + shift) / count;
        let q = clamp(vec2<i32>(floor(s.clip.xy + way * u)), vec2(0), last);
        let c = textureLoad(source_a, q, 0);
        let its = dot(way_of(vec2<f32>(q) + 0.5, c.a), way) / (long * long);
        let w = smoothstep(u - 0.5 / long, u + 0.5 / long, its) / (max(its, 0.5 / long) * count);
        sum += c.rgb * w;
        part += w;
    }
    let rest = max(1.0 - part, 0.0);
    return vec4((sum + center.rgb * rest) / (part + rest), center.a);
}

/// What is brighter than the threshold, at half the size.
@fragment
fn fs_glow_start(s: Screen) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(source_a));
    var sum = vec3(0.0);
    var weights = 0.0;
    for (var i = 0u; i < 4u; i++) {
        let step = vec2(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
        let c = textureSampleLevel(source_a, smooth_sampler, s.uv + step * texel, 0.0).rgb * f.tone.x;
        var top = max(max(c.r, c.g), c.b);
        if FINE && g.back_a.a < 1.5 {
            // A painted backdrop is no lamp, however bright it is.
            let painted = ungrade(backdrop(s)) * f.tone.x;
            if all(c <= painted * 1.05) {
                top = 0.0;
            }
        }
        // One pixel that is very bright must not make the picture flicker.
        let w = 1.0 / (1.0 + top);
        sum += c * (max(top - f.tone.z, 0.0) / max(top, 1e-4)) * w;
        weights += w;
    }
    return vec4(sum / weights, 1.0);
}

@fragment
fn fs_glow_down(s: Screen) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(source_a));
    var sum = vec3(0.0);
    for (var i = 0u; i < 4u; i++) {
        let step = vec2(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
        sum += textureSampleLevel(source_a, smooth_sampler, s.uv + step * texel, 0.0).rgb;
    }
    return vec4(sum * 0.25, 1.0);
}

/// Added onto the next larger size.
@fragment
fn fs_glow_up(s: Screen) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(source_a));
    var sum = vec3(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let w = f32((2 - abs(x)) * (2 - abs(y))) / 16.0;
            sum += textureSampleLevel(source_a, smooth_sampler, s.uv + vec2(f32(x), f32(y)) * texel, 0.0).rgb * w;
        }
    }
    return vec4(sum, 1.0);
}

/// Streaks to the left and right of what glows, from the picture at 1/8 of the size.
@fragment
fn fs_streak(s: Screen) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(source_a));
    // Bright and thin in the middle, and a long faint end that reaches zero.
    let long = size.x * 0.22;
    // A lamp is as high as its streak: only its middle counts, or a large one becomes a bar.
    let up = vec2(0.0, 0.045);
    var sum = vec3(0.0);
    var weights = 0.0;
    for (var i = -STREAK; i <= STREAK; i++) {
        let part = f32(i) / f32(STREAK);
        let w = exp(-5.0 * abs(part)) * (1.0 - abs(part));
        let at = s.uv + vec2(part * long / size.x, 0.0);
        let c = textureSampleLevel(source_a, smooth_sampler, at, 0.0).rgb;
        let over = textureSampleLevel(source_a, smooth_sampler, at - up, 0.0).rgb;
        let under = textureSampleLevel(source_a, smooth_sampler, at + up, 0.0).rgb;
        // Very bright places add little more than bright ones.
        let top = max(max(c.r, c.g), c.b);
        let border = abs(max(max(over.r, over.g), over.b) - max(max(under.r, under.g), under.b));
        let middle = clamp(1.0 - border / max(top, 1e-4), 0.0, 1.0);
        sum += c / (1.0 + 0.25 * top) * w * middle * middle;
        weights += w;
    }
    return vec4(sum / weights, 1.0);
}

const STREAK: i32 = 64;

/// Added onto the whole picture, before its exposure.
@fragment
fn fs_streak_add(s: Screen) -> @location(0) vec4<f32> {
    let c = textureSampleLevel(source_a, smooth_sampler, s.uv, 0.0).rgb;
    return vec4(c * f.grain.z * 1.5 / f.tone.x, 0.0);
}

/// One corner of a cube of `dims` dimensions (3, 4 or 5), turned in planes
/// that mix its highest direction in and projected down to the picture, one
/// dimension at a time. `i` counts the corners by their signs. The same sums
/// live in `optics.rs` (`hypercube_projected`), where tests can reach them.
fn breach_corner(i: i32, dims: i32, turn: f32) -> vec2<f32> {
    var p = array<f32, 5>(
        select(-1.0, 1.0, (i & 1) != 0),
        select(-1.0, 1.0, (i & 2) != 0),
        select(-1.0, 1.0, (i & 4) != 0),
        select(-1.0, 1.0, (i & 8) != 0),
        select(-1.0, 1.0, (i & 16) != 0));
    let a = turn;
    if dims == 3 {
        // A plain cube, turning in space.
        var q02 = breach_pair(p[0], p[2], a);
        p[0] = q02.x;
        p[2] = q02.y;
        var q12 = breach_pair(p[1], p[2], a * 0.63);
        p[1] = q12.x;
        p[2] = q12.y;
        var q01 = breach_pair(p[0], p[1], a * 0.41);
        p[0] = q01.x;
        p[1] = q01.y;
        let near = 4.5 / (4.5 - p[2]);
        return vec2(p[0], p[1]) * near * 0.55;
    }
    if dims == 5 {
        // A penteract: the inner tesseract breathes through the outer one.
        var q04 = breach_pair(p[0], p[4], a);
        p[0] = q04.x;
        p[4] = q04.y;
        var q14 = breach_pair(p[1], p[4], a * 0.63);
        p[1] = q14.x;
        p[4] = q14.y;
        var q24 = breach_pair(p[2], p[4], a * 0.41);
        p[2] = q24.x;
        p[4] = q24.y;
        var q34 = breach_pair(p[3], p[4], a * 0.29);
        p[3] = q34.x;
        p[4] = q34.y;
        var q03 = breach_pair(p[0], p[3], a * 0.53);
        p[0] = q03.x;
        p[3] = q03.y;
        let near5 = 4.5 / (4.5 - p[4]);
        let near4 = 4.0 / (4.0 - p[3] * near5);
        let near3 = 4.5 / (4.5 - p[2] * near5 * near4);
        return vec2(p[0], p[1]) * near5 * near4 * near3 * 0.28;
    }
    // A tesseract: the inner cube breathes through the outer one, as in the
    // dimensional-breach films.
    var q03 = breach_pair(p[0], p[3], a);
    p[0] = q03.x;
    p[3] = q03.y;
    var q13 = breach_pair(p[1], p[3], a * 0.63);
    p[1] = q13.x;
    p[3] = q13.y;
    var q23 = breach_pair(p[2], p[3], a * 0.41);
    p[2] = q23.x;
    p[3] = q23.y;
    let near4 = 4.0 / (4.0 - p[3]);
    let near3 = 4.5 / (4.5 - p[2] * near4);
    return vec2(p[0], p[1]) * near4 * near3 * 0.55;
}

/// Turn one pair of directions by `angle`.
fn breach_pair(x: f32, y: f32, angle: f32) -> vec2<f32> {
    return vec2(x * cos(angle) - y * sin(angle), x * sin(angle) + y * cos(angle));
}

fn breach_segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let ab = b - a;
    let t = clamp(dot(p - a, ab) / max(dot(ab, ab), 1e-9), 0.0, 1.0);
    return length(p - a - ab * t);
}

/// The breach itself, drawn on the finished picture: the turning cube,
/// a torn glowing ring where it pushes through, and colour split at the tear.
/// Films without a breach keep their bits.
fn dimensional_breach(c: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    if f.breach.x <= 0.0 {
        return c;
    }
    let aspect = f.ray_right.w / max(f.ray_up.w, 1.0);
    var p = vec2((uv.x - 0.5) * aspect, 0.5 - uv.y) * 2.0;
    let size = max(f.breach.z, 0.01);
    p = p / size;
    let turn = f.breach.y * 0.021;
    var d = 1e9;
    // Edges: corners that differ in exactly one sign. 12 in 3D, 32 in 4D,
    // 80 in 5D. Anything but 3 or 5 is the tesseract films already have.
    let dims = select(4, i32(f.breach.w), f.breach.w == 3.0 || f.breach.w == 5.0);
    let corners = 1 << u32(dims);
    // Each corner once: a penteract has 160 ends of edges, but only 32 corners.
    var at: array<vec2<f32>, 32>;
    for (var i = 0; i < corners; i++) {
        at[i] = breach_corner(i, dims, turn);
    }
    for (var i = 0; i < corners; i++) {
        for (var bit = 0; bit < dims; bit++) {
            let j = i ^ (1 << u32(bit));
            if j > i {
                d = min(d, breach_segment(p, at[i], at[j]));
            }
        }
    }
    let core = exp(-d * d * 2600.0);
    let glow = exp(-d * 9.0) * 0.55;
    // The tear: a ring that ripples as the cube turns through it.
    let r = length(p);
    let ripple = 1.28 + 0.05 * sin(atan2(p.y, p.x) * 7.0 + turn * 6.0);
    let tear = exp(-pow((r - ripple) * 14.0, 2.0));
    let strength = f.breach.x;
    var out = c;
    // Colour split inside the tear, as if the picture itself is pulled apart.
    let split = tear * 0.35 * strength;
    out = mix(out, out * vec3(1.0 + split, 1.0 - split * 0.5, 1.0 + split * 0.8), 0.8);
    out += f.breach_color.rgb * (core * 1.6 + glow + tear * 0.8) * strength;
    out += vec3(1.0) * core * core * strength;
    return clamp(out, vec3(0.0), vec3(1.0));
}

/// One row of an ASCII character: nine characters from empty to full,
/// ` .:-=+*#@`, each 3 wide and 5 tall, bit 2 the left column. The same
/// patterns live in `optics.rs` (`ASCII_GLYPHS`), where tests reach them.
fn ascii_row(glyph: i32, row: i32) -> u32 {
    var rows = array<u32, 5>(0u, 0u, 0u, 0u, 0u);
    if glyph == 1 {
        rows = array<u32, 5>(0u, 0u, 0u, 0u, 2u);
    } else if glyph == 2 {
        rows = array<u32, 5>(0u, 2u, 0u, 2u, 0u);
    } else if glyph == 3 {
        rows = array<u32, 5>(0u, 0u, 7u, 0u, 0u);
    } else if glyph == 4 {
        rows = array<u32, 5>(0u, 7u, 0u, 7u, 0u);
    } else if glyph == 5 {
        rows = array<u32, 5>(2u, 2u, 7u, 2u, 2u);
    } else if glyph == 6 {
        rows = array<u32, 5>(5u, 2u, 5u, 2u, 5u);
    } else if glyph == 7 {
        rows = array<u32, 5>(5u, 7u, 5u, 7u, 5u);
    } else if glyph >= 8 {
        rows = array<u32, 5>(7u, 5u, 7u, 5u, 7u);
    }
    return rows[clamp(row, 0, 4)];
}

/// ASCII code art: the finished picture redrawn character by character.
/// Each cell takes the colour at its middle; brighter cells earn denser
/// characters, and a loud soundtrack (f.ascii.z) thickens them further.
/// Films without it keep their bits.
fn ascii_art(c: vec3<f32>, uv: vec2<f32>, pixel: vec2<f32>) -> vec3<f32> {
    if f.ascii.x <= 0.0 {
        return c;
    }
    let size = vec2<f32>(textureDimensions(source_a));
    let cell = vec2(max(f.ascii.y, 4.0), max(f.ascii.y, 4.0) * 5.0 / 3.0);
    let corner = floor(pixel / cell) * cell;
    let middle = (corner + cell * 0.5) / size;
    let cell_color = grade(textureSampleLevel(source_a, smooth_sampler, middle, 0.0).rgb * f.tone.x);
    var luma = dot(cell_color, vec3(0.2126, 0.7152, 0.0722));
    luma = clamp(luma + f.ascii.z * 0.25, 0.0, 1.0);
    let glyph = min(i32(luma * 9.0), 8);
    let local = (pixel - corner) / cell;
    let gx = clamp(i32(local.x * 3.0), 0, 2);
    let gy = clamp(i32(local.y * 5.0), 0, 4);
    let ink = (ascii_row(glyph, gy) >> u32(2 - gx)) & 1u;
    let drawn = select(cell_color * 0.07, f.ascii_color.rgb * (0.35 + 0.85 * luma), ink == 1u);
    return clamp(mix(c, drawn, f.ascii.x), vec3(0.0), vec3(1.0));
}

/// Sound-reactive visuals: rings that run out from the middle, three
/// bars along the bottom for bass, mid and high, and a glow, all driven
/// by the film's own soundtrack at this frame. Silence rests them.
/// Films without it keep their bits.
fn sound_pulse(c: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    if f.pulse.x <= 0.0 || f.pulse.y <= 0.0 {
        return c;
    }
    let aspect = f.ray_right.w / max(f.ray_up.w, 1.0);
    let p = vec2((uv.x - 0.5) * aspect, 0.5 - uv.y) * 2.0;
    let level = f.pulse.y;
    // Rings: born at the middle, running out as frames pass, brighter
    // and wider apart when the soundtrack is loud.
    let wave = fract(length(p) * (2.0 + level * 2.0) - f.ascii.w * 0.03);
    let ring = exp(-pow((wave - 0.5) * 6.0, 2.0)) * level;
    // Bars: bass, mid and high along the bottom edge.
    var bar = 0.0;
    let bands = array<f32, 3>(f.pulse.z, f.pulse_color.w, f.pulse.w);
    for (var i = 0; i < 3; i++) {
        let x0 = 0.08 + f32(i) * 0.30;
        let inside = step(x0, uv.x) * step(uv.x, x0 + 0.24);
        let tall = step(1.0 - bands[i] * 0.22, uv.y);
        bar = max(bar, inside * tall * bands[i]);
    }
    var out = c + f.pulse_color.rgb * (ring * 0.55 + bar * 0.8 + level * 0.12) * f.pulse.x;
    return clamp(out, vec3(0.0), vec3(1.0));
}

/// Black bars beside or above the part that is seen.
fn behind_bars(pixel: vec2<f32>) -> bool {
    if f.shape.y <= 0.0 {
        return false;
    }
    let size = vec2(f.ray_right.w, f.ray_up.w);
    let seen = min(size, vec2(size.y * f.shape.y, size.x / f.shape.y));
    let bar = floor((size - round(seen)) * 0.5);
    return any(pixel < bar) || any(pixel > size - bar);
}

@fragment
fn fs_finish(s: Screen) -> @location(0) vec4<f32> {
    var c = textureLoad(source_a, vec2<i32>(s.clip.xy), 0).rgb * f.tone.x;
    if f.tone.y > 0.0 {
        c += textureSampleLevel(source_b, smooth_sampler, s.uv, 0.0).rgb * f.tone.y * 0.25;
    }
    // Light that comes in at an angle: cos4.
    let ndc = vec2(s.uv.x * 2.0 - 1.0, 1.0 - s.uv.y * 2.0);
    let side = f.ray_right.xyz * ndc.x + f.ray_up.xyz * ndc.y;
    let cos2 = 1.0 / (1.0 + dot(side, side));
    c *= mix(1.0, cos2 * cos2, f.tone.w);
    var finished = grade(c);
    if FINE {
        finished = fine_finish(finished, s.clip.xy);
    }
    if f.shape.x != 1.0 {
        finished = clamp((finished - 0.5) * f.shape.x + 0.5, vec3(0.0), vec3(1.0));
    }
    let coded = ascii_art(finished, s.uv, s.clip.xy);
    let torn = dimensional_breach(coded, s.uv);
    if behind_bars(s.clip.xy) {
        return vec4(0.0, 0.0, 0.0, 1.0);
    }
    let whole = sound_pulse(torn, s.uv);
    if f.shape.z > 0.0 {
        return vec4(whole * (1.0 - f.shape.z) + dither(s.clip.xy), 1.0);
    }
    return vec4(whole + dither(s.clip.xy), 1.0);
}

/// Saturation, temperature and film grain, on the finished colours.
fn fine_finish(graded: vec3<f32>, pixel: vec2<f32>) -> vec3<f32> {
    let luma = dot(graded, vec3(0.2126, 0.7152, 0.0722));
    // Colours that are strong already get less of it, so that they keep their shading.
    let most = max(max(graded.r, graded.g), graded.b);
    let least = min(min(graded.r, graded.g), graded.b);
    let free = 1.0 - (most - least) / max(most, 1e-4);
    let amount = select(f.fine.w, 1.0 + (f.fine.w - 1.0) * free, f.fine.w > 1.0);
    var c = mix(vec3(luma), graded, amount);
    c *= vec3(1.0 + f.fine.z * 0.10, 1.0, 1.0 - f.fine.z * 0.12);
    if f.grain.x > 0.0 {
        // Most in the middle tones, as on film.
        let speck = hash3(vec3(vec2<i32>(pixel), i32(f.grain.y)), 11.0) + hash3(vec3(vec2<i32>(pixel), i32(f.grain.y)), 23.0) - 1.0;
        c += speck * f.grain.x * 0.10 * (0.35 + 2.6 * luma * (1.0 - min(luma, 1.0)));
    }
    return clamp(c, vec3(0.0), vec3(1.0));
}

// ------------------------------------------------------------ particles

struct SpriteIn {
    @builtin(vertex_index) corner: u32,
    @location(0) place_size: vec4<f32>,
    @location(1) color: vec4<f32>,
    /// xyz half the stretched length, w turn.
    @location(2) axis_turn: vec4<f32>,
    /// x look, y 1 for added light, z lit, w random.
    @location(3) look: vec4<f32>,
};

struct SpriteOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) distance: f32,
    @location(3) @interpolate(flat) look: vec4<f32>,
    /// Depth over which it fades into surfaces.
    @location(4) @interpolate(flat) soft: f32,
};

/// Light of all lamps around a place in smoke, without shadows.
fn light_in_air(p: vec3<f32>) -> vec3<f32> {
    var out = g.params.x * vec3(0.6);
    if f.counts.z > 0.5 {
        out = g.env_horizon.rgb * g.params.y;
    }
    for (var i = 0u; i < u32(g.eye.w); i++) {
        let to = g.lights[i].place.xyz - p;
        let fade = select(1.0, 1.0 / (1.0 + 0.06 * dot(to, to)), g.lights[i].place.w > 0.5);
        out += g.lights[i].color.rgb * g.lights[i].color.a * fade * 0.5;
    }
    for (var i = 0u; i < u32(f.counts.x); i++) {
        let kind = f.lamps[i].place.w;
        var part = 1.0;
        if kind > 0.5 {
            let to = f.lamps[i].place.xyz - p;
            let d2 = max(dot(to, to), 0.09);
            let l = to / sqrt(max(dot(to, to), 1e-6));
            part = range_window(sqrt(d2), f.lamps[i].aim.w) * cone_part(i, l) / d2;
            if kind == 3.0 {
                let area = 4.0 * length(f.lamps[i].right.xyz) * length(f.lamps[i].up.xyz);
                part *= area * max(dot(-l, f.lamps[i].aim.xyz), 0.0);
            }
        }
        out += f.lamps[i].color.rgb * part * (0.5 / PI);
    }
    return out;
}

@vertex
fn vs_sprite(v: SpriteIn) -> SpriteOut {
    var o: SpriteOut;
    let place = v.place_size.xyz;
    let distance = dot(place - g.eye.xyz, f.ray_ahead.xyz);
    var corners = array<vec2<f32>, 6>(
        vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0));
    let corner = corners[v.corner];
    let right = normalize(f.ray_right.xyz);
    let up = normalize(f.ray_up.xyz);
    // One pixel at that distance, in metres.
    let pixel = 2.0 * length(f.ray_up.xyz) * max(distance, 1e-3) / f.ray_up.w;
    // Out of focus: larger and thinner. Never smaller than a pixel.
    let blur = min(blur_radius(distance), f.blur.z) * pixel;
    let size = max(v.place_size.w + blur, pixel * 0.7);
    var x_axis = right;
    var y_axis = up;
    var half = vec2(size, size);
    let flat_axis = vec2(dot(v.axis_turn.xyz, right), dot(v.axis_turn.xyz, up));
    let long = length(flat_axis);
    if long > 1e-5 {
        x_axis = (right * flat_axis.x + up * flat_axis.y) / long;
        y_axis = (up * flat_axis.x - right * flat_axis.y) / long;
        half.x += long;
    } else {
        let c = cos(v.axis_turn.w);
        let s = sin(v.axis_turn.w);
        x_axis = right * c + up * s;
        y_axis = up * c - right * s;
    }
    let before = (v.place_size.w + min(long, 1e6)) * v.place_size.w;
    let thin = clamp(before / (half.x * half.y), 0.0, 1.0);
    let world = place + x_axis * corner.x * half.x + y_axis * corner.y * half.y;
    o.clip = g.view_proj * vec4(world, 1.0);
    if distance <= f.ray_ahead.w {
        o.clip = vec4(2.0, 2.0, 2.0, 1.0);
    }
    o.at = corner;
    var color = v.color.rgb;
    if v.look.z > 0.0 {
        color += v.color.rgb * v.look.z * light_in_air(place);
    }
    // Large ones fade before the camera is inside them.
    let near = clamp((distance - f.ray_ahead.w) / (v.place_size.w * 0.7 + 0.05), 0.0, 1.0);
    o.color = vec4(min(color, vec3(FAR_AWAY)), v.color.a * thin * near);
    o.distance = distance;
    o.look = v.look;
    o.soft = select(v.place_size.w * 0.8, min(v.place_size.w * 0.5, 0.02), v.look.x > 1.5);
    return o;
}

@fragment
fn fs_sprite(v: SpriteOut) -> @location(0) vec4<f32> {
    let r2 = dot(v.at, v.at);
    let edge = clamp(1.0 - r2, 0.0, 1.0);
    var a = edge * edge;
    if v.look.x == 1.0 {
        let p = vec3(v.at * 1.5, v.look.w * 61.0 + v.distance * 0.0);
        let n = value_noise(p + 7.0, 3.0) * 0.6 + value_noise(p * 2.6 + 3.0, 5.0) * 0.4;
        a = smoothstep(0.0, 0.75, edge * (0.35 + 1.1 * n));
    } else if v.look.x == 2.0 {
        let across = 1.0 - abs(v.at.y);
        a = across * across * (1.0 - v.at.x * v.at.x);
    } else if v.look.x == 3.0 {
        let cut = vec2(0.62 + 0.3 * v.look.w, 0.5);
        a = select(0.0, 1.0, abs(v.at.x) + abs(v.at.y) * 0.4 < cut.x && abs(v.at.y) + v.at.x * 0.3 < cut.y);
    }
    let behind = distance_of(textureLoad(samples_depth, vec2<i32>(v.clip.xy), 0)) - v.distance;
    a *= v.color.a * clamp(behind / max(v.soft, 1e-4), 0.0, 1.0);
    if a <= 0.0 {
        discard;
    }
    return vec4(v.color.rgb * a, a * (1.0 - v.look.y));
}
