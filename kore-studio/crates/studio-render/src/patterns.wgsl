// What a surface is made of beyond its colour: peel, cloth, stone, worn
// paint, folds and curls. Ported from killer-render (see docs/PROVENANCE.md).
// Patterns live in UV space; their numbers are `PATTERN_*` in killer-core.

struct Slopes {
    world_x: vec3<f32>,
    world_y: vec3<f32>,
    uv_x: vec2<f32>,
    uv_y: vec2<f32>,
};

struct Finish {
    base: vec3<f32>,
    roughness: f32,
    /// How much of the surface is bare metal.
    metal: f32,
    /// Added to the normal.
    bump: vec3<f32>,
};

struct Pattern {
    /// Factor of the colour.
    tint: vec3<f32>,
    roughness: f32,
    height: f32,
};

fn unit(v: f32) -> f32 {
    return clamp(v, 0.0, 1.0);
}

fn wave(v: f32) -> f32 {
    return sin(v * 2.0 * PI) * 0.5 + 0.5;
}

fn bell(v: f32) -> f32 {
    return exp(-v * v);
}

/// Distance to the nearest dot of a grid whose odd rows are shifted.
fn dots(uv: vec2<f32>, cols: f32, rows: f32) -> f32 {
    let shift = 0.5 * (floor(uv.y * rows) - 2.0 * floor(uv.y * rows * 0.5));
    return length(vec2(fract(uv.x * cols + shift), fract(uv.y * rows)) - 0.5);
}

/// 0 on the border of a cell, 1 inside.
fn inside(at: f32, sharp: f32) -> f32 {
    return unit(min(at, 1.0 - at) * sharp);
}

/// `coarse` and `fine` are noise, `d` the strength of the detail.
fn pattern_at(kind: u32, uv: vec2<f32>, coarse: f32, fine: f32, d: f32, color: vec3<f32>) -> Pattern {
    let grain = fine - 0.5;
    switch kind {
        case 1u: { // apple: pale dots, faint streaks
            let dot = unit((0.17 - dots(uv, 30.0, 24.0)) * 7.0) * d;
            let streak = sin(uv.x * 2.0 * PI * 34.0 + (coarse - 0.5) * 5.0) * 0.5 + 0.5;
            let blush = 0.94 + streak * 0.10 * d + (coarse - 0.5) * 0.10 * d;
            let pore = unit((fine - 0.82) * 5.0) * d;
            return Pattern(
                blush * (1.0 + dot * vec3(0.35, 2.0, 1.5) - pore * vec3(0.18, 0.10, 0.10)),
                dot * 0.10 + pore * 0.12 - streak * 0.04 * d,
                0.5 + dot * 0.18 - pore * 0.25 + grain * 0.15 * d);
        }
        case 2u: { // grape: powdery patches
            let bloom = unit((coarse - 0.45) * 1.8) * d;
            return Pattern(1.0 + bloom * vec3(0.52, 0.48, 0.66), bloom * 0.28, 0.5 + grain * 0.2 * d);
        }
        case 3u: { // dragon fruit: domed scales with dark seams
            let cell = dots(uv, 14.0, 10.0);
            let seam = unit((cell - 0.28) * 5.5) * d;
            let dome = unit(1.0 - cell * 2.0);
            let m = 0.92 + dome * 0.20 * d - seam * 0.38 + (coarse - 0.5) * 0.14 * d + grain * 0.10 * d;
            return Pattern(
                m * vec3(1.0 - seam * 0.25, 0.96 + seam * 0.85, 1.02 - seam * 0.10),
                seam * 0.22 - dome * 0.08 * d,
                0.25 + dome * 0.75);
        }
        case 4u: { // orange: deep pores
            let pore = unit((0.26 - dots(uv, 18.0, 14.0)) * 5.0) * d;
            let m = 1.0 - pore * 0.38 + grain * 0.08 * d;
            return Pattern(m * vec3(1.0, 0.94, 0.88), pore * 0.30, 0.55 - pore * 0.55);
        }
        case 5u: { // banana: ridges and brown spots
            let ridge = wave(uv.x * 5.0);
            let spot = unit((fine - 0.80) * 5.0) * d;
            return Pattern(
                (0.84 + ridge * 0.26 * d) * (1.0 - spot * vec3(0.45, 0.55, 0.70)),
                (1.0 - ridge) * 0.10 * d + spot * 0.15,
                ridge);
        }
        case 6u: { // strawberry: pale seeds in dimples
            let far = dots(uv, 14.0, 12.0);
            let seed = unit((0.22 - far) * 6.0) * d;
            let dimple = unit((0.30 - far) * 3.5) * d;
            return Pattern(
                1.0 + seed * vec3(0.85, 1.15, 0.55) - dimple * vec3(0.10, 0.16, 0.16),
                seed * 0.22 - dimple * 0.05,
                0.6 - dimple * 0.45 + seed * 0.25);
        }
        case 7u: { // stone blocks with mortar
            let row = floor(uv.y * 7.0);
            let along = uv.x * 5.0 + 0.5 * (row - 2.0 * floor(row * 0.5));
            let block = min(inside(fract(along), 14.0), inside(fract(uv.y * 7.0), 14.0));
            let mortar = (1.0 - block) * d;
            let tone = hash3(vec3(vec2<i32>(vec2(floor(along), row)), 3), 1.7);
            let m = (0.74 + tone * 0.52 + grain * 0.38 * d) * (1.0 - mortar * 0.62);
            return Pattern(m * vec3(0.94 + tone * 0.12, 0.99, 1.08 - tone * 0.10), mortar * 0.24, block);
        }
        case 8u: { // roof tiles
            let row = floor(uv.y * 9.0);
            let down = fract(uv.y * 9.0);
            let lip = unit((down + sin(uv.x * 2.0 * PI * 12.0) * 0.06 - 0.82) * 8.0) * d;
            let along = uv.x * 18.0 + row * 0.5;
            let seam = (1.0 - inside(fract(along), 9.0)) * d;
            let tone = 0.82 + hash3(vec3(vec2<i32>(vec2(floor(along), row)), 7), 2.3) * 0.36;
            let m = (tone * (0.88 + down * 0.20) + grain * 0.22 * d) * (1.0 - lip * 0.50) * (1.0 - seam * 0.38);
            return Pattern(m * vec3(1.0, 0.97, 1.04), lip * 0.14 + seam * 0.08, down);
        }
        case 9u: { // iris
            let m = 0.78 + wave(uv.x * 28.0) * 0.45 * d + grain * 0.15 * d;
            return Pattern(m * vec3(1.0, 1.0, 1.06), 0.0, 0.5);
        }
        case 10u: { // melon: uneven dark bands on pale rind
            let along = uv.x * 11.0 + 0.19;
            let uneven = hash3(vec3(i32(floor(along)), 7, 3), 1.3) - 0.5;
            let wobble = sin(uv.y * 2.0 * PI * 2.0 + uneven * 2.4) * 0.75 + (coarse - 0.5) * 0.85;
            let band = sin((along + uneven * 0.55) * 2.0 * PI + wobble) * 0.5 + 0.5;
            let width = 0.42 + uneven * 0.08;
            let t = unit((band - width) / 0.34);
            let stripe = t * t * (3.0 - 2.0 * t);
            let groove = unit((band - width + 0.16) / 0.16) * (1.0 - stripe);
            let pore = unit((0.15 - dots(uv, 48.0, 36.0)) * 7.0) * d;
            let m = 1.0 - stripe * 0.80 * d + groove * 0.10 * d - pore * 0.08 + grain * 0.07 * d;
            return Pattern(
                m * (vec3(0.92, 0.98, 0.72) - stripe * vec3(0.80, 0.55, 0.48)),
                stripe * 0.05 * d + pore * 0.14,
                0.45 + stripe * 0.15 + groove * 0.10 - pore * 0.22);
        }
        case 22u: { // watermelon: torn light stripes on a dark rind
            let along = uv.x * 10.0 + 0.5 + (surface_noise(uv, 3.0, 4.0) - 0.5) * 0.35;
            let own = hash3(vec3(i32(floor(along)), 5, 2), 2.7);
            let torn = (surface_noise(uv, 15.0, 9.0) - 0.5) * 0.34 + (surface_noise(uv, 48.0, 3.0) - 0.5) * 0.22;
            let off = abs(fract(along) - 0.5 + (own - 0.5) * 0.10) + torn;
            let stripe = 1.0 - smoothstep(0.17 + own * 0.05, 0.205 + own * 0.05, off);
            let heart = 1.0 - smoothstep(0.0, 0.16, off);
            let vein = bell((surface_noise(uv, 26.0, 21.0) - 0.5) / 0.035) * stripe;
            let blotch = surface_noise(uv, 34.0, 12.0) - 0.5;
            let dark = vec3(1.0, 1.0, 1.0) * (1.0 + (coarse - 0.5) * 0.5 + blotch * 0.7 * d + grain * 0.4 * d);
            let light = vec3(6.0, 3.0, 2.8) * (0.80 + heart * 0.34 - vein * 0.34 * d + blotch * 0.5 * d + grain * 0.25 * d);
            return Pattern(
                mix(dark, light, stripe * (0.55 + 0.45 * d)),
                stripe * 0.06 + grain * 0.05,
                0.5 + stripe * 0.06 - vein * 0.12 + blotch * 0.12 * d);
        }
        case 11u: { // skin
            let pore = unit((0.20 - dots(uv, 64.0, 52.0)) * 7.0) * d;
            let m = 1.0 - pore * 0.16 + grain * 0.07 * d + (coarse - 0.5) * 0.05 * d;
            return Pattern(
                m * vec3(1.0 + pore * 0.05, 0.97, 0.94),
                pore * 0.20,
                0.55 - pore * 0.38 + grain * 0.12 * d);
        }
        case 12u: { // woven cloth
            let weave = sqrt(wave(uv.x * 72.0) * wave(uv.y * 72.0));
            let m = 0.88 + weave * 0.22 * d + grain * 0.06 * d;
            return Pattern(m * vec3(1.0, 0.99, 1.02), (1.0 - weave) * 0.18 * d, 0.30 + weave * 0.55);
        }
        case 13u: { // suit: panel seams and two gold lines
            let seam = (1.0 - min(inside(fract(uv.x * 6.0), 18.0), inside(fract(uv.y * 5.0), 18.0))) * d;
            let weave = sin(uv.x * 2.0 * PI * 64.0) * sin(uv.y * 2.0 * PI * 64.0) * 0.5 + 0.5;
            let line = min(abs(uv.x - 0.685), abs(uv.x - 0.815)) < 0.006 && abs(uv.y - 0.5) < 0.42;
            let m = (0.96 + weave * 0.06 * d) * (1.0 - seam * 0.26);
            let gold = vec3(0.52, 0.32, 0.04) / max(color, vec3(0.004));
            return Pattern(select(vec3(m), gold, line), seam * 0.16, 0.55 - seam * 0.40);
        }
        case 14u: { // plaid
            let cell = fract(uv * 2.0);
            let dark = f32(cell.x < 0.22) + f32(cell.y < 0.22);
            let pin = f32(min(abs(cell.x - 0.40), abs(cell.y - 0.40)) < 0.018);
            let weave = sin(uv.x * 160.0) * sin(uv.y * 160.0) * 0.5 + 0.5;
            let m = (1.0 - dark * 0.35 + weave * 0.04 * d) * (1.0 - pin * 0.35) + pin * 0.35;
            return Pattern(m * vec3(1.0, 0.92 + pin * 0.20, 0.92 + pin * 0.20), dark * 0.05, 0.45 + weave * 0.2);
        }
        case 15u: { // knitted
            let side = abs(fract(uv.x * 26.0) - 0.5);
            let stitch = min(side, fract(uv.y * 18.0 + side * 0.8)) * 2.0;
            let m = 0.78 + stitch * 0.34 * d + grain * 0.08 * d;
            return Pattern(m * vec3(1.0, 1.0, 1.02), (1.0 - stitch) * 0.22 * d, 0.25 + stitch * 0.6);
        }
        case 16u: { // denim, worn pale in the middle
            let twill = abs(fract((uv.x + uv.y) * 42.0) - 0.5);
            let pale = f32(abs(uv.y - 0.45) < 0.16) * (0.5 + coarse * 0.5);
            let m = 0.86 + twill * 0.28 * d + pale * 0.42 * d;
            return Pattern(m * vec3(0.92 + pale * 0.25, 1.0, 1.05 + pale * 0.18), twill * 0.10, 0.40 + twill * 0.3);
        }
        case 17u: { // pineapple: diamonds with an eye
            let a = inside(fract(uv.x * 14.0 + uv.y * 9.0), 7.0);
            let b = inside(fract(uv.x * 14.0 - uv.y * 9.0), 7.0);
            let groove = (1.0 - min(a, b)) * d;
            let eye = unit((0.16 - dots(uv, 14.0, 9.0)) * 6.0) * d;
            let m = max(1.02 - groove * 0.48 - eye * 0.30 + grain * 0.10 * d, 0.2);
            return Pattern(
                m * vec3(1.0, 0.92 - groove * 0.25, 0.72 - groove * 0.35),
                groove * 0.30 + eye * 0.15,
                0.85 - groove * 0.65 - eye * 0.2);
        }
        case 18u: { // a slice of citrus
            let at = uv - 0.5;
            let r = length(at) * 2.0;
            let part = fract(atan2(at.y, at.x) / (2.0 * PI) * 10.0 + 0.5);
            let skin = (1.0 - inside(part, 10.0)) * d;
            let pale = max(skin, max(unit((r - 0.86) * 8.0), unit((0.14 - r) * 8.0)) * d);
            let juice = unit((fine - 0.55) * 1.4) * d;
            let m = 1.0 + pale * 0.55 + juice * 0.12;
            return Pattern(
                m * vec3(1.0, 0.82 + pale * 0.55, 0.55 + pale * 1.05),
                pale * 0.18 - juice * 0.06,
                0.55 + pale * 0.25 - juice * 0.15);
        }
        case 19u: { // fuzz of short fibres
            let streak = sin(uv.x * 2.0 * PI * 90.0 + (coarse - 0.5) * 9.0) * 0.5 + 0.5;
            let m = 0.78 + streak * 0.38 * d + grain * 0.22 * d;
            return Pattern(m * vec3(1.0, 0.96, 0.88), 0.25 * d + (1.0 - streak) * 0.18 * d, 0.35 + streak * 0.5);
        }
        case 20u: { // mango: yellow to red
            let blush = unit((uv.y - 0.35) * 1.6) * d;
            let pore = unit((0.18 - dots(uv, 36.0, 28.0)) * 6.0) * d;
            let m = 1.02 - pore * 0.18 + grain * 0.06 * d;
            return Pattern(m * vec3(1.0, 1.0 - blush * 0.38, 0.82 - blush * 0.55), pore * 0.15, 0.55 - pore * 0.3);
        }
        default: {
            return Pattern(vec3(1.0), 0.0, 0.5);
        }
    }
}

fn flat_hash(at: vec2<i32>, seed: f32) -> f32 {
    return hash3(vec3(at, 0), seed);
}

/// Noise on a flat panel: unlike `surface_noise` it does not wrap around.
fn flat_noise(p: vec2<f32>, seed: f32) -> f32 {
    return value_noise(vec3(p, 0.0), seed) * 0.62 + value_noise(vec3(p * 2.7, 0.0), seed + 7.0) * 0.38;
}

/// Worn paint on a panel: x bare metal, y factor of the colour, z added roughness.
fn worn(uv: vec2<f32>, seed: f32, wear: f32) -> vec3<f32> {
    let edge = max(min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y)), 0.0);
    let breakup = flat_noise(uv * 13.0, seed + 31.0);
    let reach = 0.012 + 0.062 * wear;
    var metal = (1.0 - smoothstep(reach * 0.25, reach, edge + (breakup - 0.5) * 0.045 * wear))
        * (0.45 + 0.55 * smoothstep(0.25, 0.75, breakup + wear * 0.35));
    let chip = smoothstep(0.78 - wear * 0.08, 0.84 - wear * 0.08, flat_noise(uv * 8.0, seed + 57.0))
        * (0.25 + 0.75 * (1.0 - smoothstep(0.0, 0.30, edge)));
    metal = max(metal, chip * wear);
    var scratch = 0.0;
    for (var k = 0; k < 16; k++) {
        let s = seed + f32(k) * 13.73;
        if flat_hash(vec2(k, 91), s) > wear * 1.15 {
            continue;
        }
        let middle = vec2(flat_hash(vec2(k, 7), s), flat_hash(vec2(k, 17), s));
        let angle = flat_hash(vec2(k, 27), s) * 2.0 * PI;
        let half_length = 0.06 + flat_hash(vec2(k, 37), s) * 0.30;
        let along = vec2(cos(angle), sin(angle));
        let t = clamp(dot(uv - middle, along), -half_length, half_length);
        let width = 0.0022 + flat_hash(vec2(k, 47), s) * 0.0034;
        let line = 1.0 - smoothstep(width, width * 2.6, distance(uv, middle + along * t));
        let fade = 1.0 - pow(abs(t / half_length), 3.0);
        scratch = max(scratch, line * fade * (0.38 + 0.34 * flat_hash(vec2(k, 67), s)));
    }
    metal = max(metal, scratch * wear);
    // A groove along the border with rivets on it.
    var shade = (1.0 - bell((edge - 0.075) / 0.0075) * 0.34 + bell((edge - 0.092) / 0.006) * 0.08)
        * (1.0 - scratch * wear * 0.62);
    let near = select(select(vec2(0.5), vec2(0.075), uv < vec2(0.2875)), vec2(0.925), uv > vec2(0.7125));
    let d = distance(uv, near);
    if any(near != vec2(0.5)) && d < 0.030 {
        let top = 1.0 - smoothstep(0.010, 0.017, d);
        let ring = smoothstep(0.017, 0.021, d) * (1.0 - smoothstep(0.021, 0.030, d));
        shade = shade * (1.0 - ring * 0.45) + top * (0.82 + 0.45 * clamp((near.y - uv.y) / 0.017, -1.0, 1.0)) * 0.30;
        metal = max(metal, top * 0.7);
    }
    let grime = flat_noise(uv * 3.2, seed + 83.0);
    let corner = 1.0 - smoothstep(0.0, 0.16, edge);
    shade *= 1.0 - wear * (0.10 + 0.22 * smoothstep(0.45, 0.85, grime) + 0.10 * corner);
    return vec3(unit(metal), clamp(shade, 0.25, 1.25), wear * 0.16 * grime - metal * 0.14);
}

/// Side of a box a normal belongs to, as a number.
fn side_of(n: vec3<f32>) -> f32 {
    let a = abs(n);
    if a.x >= a.y && a.x >= a.z {
        return sign(n.x) * 21.0;
    }
    return select(sign(n.z) * 87.0, sign(n.y) * 51.0, a.y >= a.z);
}

/// How far apart two places of a closed circle of length 1 are, over `width`.
fn around(v: f32, at: f32, width: f32) -> f32 {
    let d = abs(v - at);
    return bell(min(d, 1.0 - d) / width);
}

fn finish(v: VertexOut, color: vec3<f32>, away: f32, s: Slopes) -> Finish {
    var o = Finish(color, 0.0, 0.0, vec3(0.0));
    let uv = v.uv;
    let seed = v.seed_side.x;
    let kind = u32(v.pattern.x + 0.5);
    if kind != 0u {
        let grain = v.normal_height_var_noise.w;
        // Fine detail would flicker once it is smaller than a pixel.
        let d = v.pattern.y * clamp(1.15 - max(away - 7.0, 0.0) * 0.055, 0.35, 1.0);
        let coarse = surface_noise(uv, grain, seed);
        let fine = surface_noise(uv, grain * 6.0, seed + 11.0);
        let finest = surface_noise(uv, grain * 15.0, seed + 23.0);
        let authored = v.color_roughness.rgb;
        let p = pattern_at(kind, uv, coarse, fine, unit(d), authored);
        o.base = clamp(color * p.tint, vec3(0.0), vec3(1.2));
        o.roughness = p.roughness + ((fine - 0.5) * 0.14 + (finest - 0.5) * 0.12 + (0.5 - p.height) * 0.16) * d;
        let det = s.uv_x.x * s.uv_y.y - s.uv_y.x * s.uv_x.y;
        if abs(det) > 1e-14 {
            let tangent = normalize((s.world_x * s.uv_y.y - s.world_y * s.uv_x.y) * sign(det) + vec3(1e-12));
            let bitangent = normalize((s.world_y * s.uv_x.x - s.world_x * s.uv_y.x) * sign(det) + vec3(1e-12));
            let step = 0.004;
            let along = pattern_at(kind, uv + vec2(step, 0.0), coarse, fine, unit(d), authored).height - p.height;
            let down = pattern_at(kind, uv + vec2(0.0, step), coarse, fine, unit(d), authored).height - p.height;
            o.bump = (tangent * along + bitangent * down) * 3.0 * v.normal_height_var_noise.x
                * (0.9 + v.normal_height_var_noise.y * 2.7)
                * (0.65 + v.pattern.z * d + abs(p.height - 0.5) * d);
            o.bump *= min(1.0, 0.38 / max(length(o.bump), 1e-6));
        }
    }
    let wear = unit(v.pattern.w);
    if wear > 0.01 {
        let w = worn(uv, abs(seed + side_of(v.own_normal)), wear);
        o.base = mix(o.base, vec3(0.21, 0.22, 0.23), w.x * 0.88) * w.y;
        o.metal = w.x;
        o.roughness += w.z;
    }
    if v.cloth.y > 0.01 {
        let valley = 1.0 - wave(uv.x * max(v.cloth.z, 1.0));
        o.base *= 1.0 - v.cloth.y * 0.30 * valley * valley * (0.35 + 0.65 * unit(uv.y));
    }
    if v.cloth.w > 0.01 {
        // V runs around the tube of a curl: 0.25 is its front, 0.5 the groove.
        let t = fract(uv.y);
        let dark = around(t, 0.5, 0.13) * 0.48 + around(t, 0.0, 0.13) * 0.20 + around(t, 0.75, 0.16) * 0.24;
        let light = around(t, 0.25, 0.14) * 0.16 + 0.05 * sin(uv.x * 2.0 * PI);
        o.base *= clamp(1.0 + v.cloth.w * (light - dark), 0.35, 1.25);
    }
    return o;
}
