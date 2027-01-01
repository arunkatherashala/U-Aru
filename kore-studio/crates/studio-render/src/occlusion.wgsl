// How open a place is to the light around it: corners, folds and the ground
// under feet are darker (ground truth ambient occlusion, Jimenez 2016).
// Only for films with fine light; worked out before the main pass.

/// True in the pipelines of films with fine light. A constant, so that the
/// pictures of all other films keep their bits.
override FINE: bool = false;

/// r: 1 open, 0 closed; g: distance.
@group(1) @binding(9) var open_map: texture_2d<f32>;
@group(1) @binding(10) var scene_depth: texture_depth_2d;

const AO_SLICES: u32 = 3u;
const AO_STEPS: u32 = 7u;
/// How far away something still shades a place, in metres.
const AO_REACH: f32 = 0.9;

fn ray_at(pixel: vec2<f32>) -> vec3<f32> {
    let ndc = vec2(pixel.x / f.ray_right.w * 2.0 - 1.0, 1.0 - pixel.y / f.ray_up.w * 2.0);
    return f.ray_ahead.xyz + f.ray_right.xyz * ndc.x + f.ray_up.xyz * ndc.y;
}

/// Place seen in a pixel, from the eye.
fn seen_at(pixel: vec2<i32>) -> vec3<f32> {
    let q = clamp(pixel, vec2(0), vec2<i32>(textureDimensions(scene_depth)) - 1);
    return ray_at(vec2<f32>(q) + 0.5) * distance_of(textureLoad(scene_depth, q, 0));
}

/// The same between the pixels. The stored depth changes evenly over a flat
/// surface: `slope` is that change in the pixel that asks, so that a flat
/// surface lies exactly flat and does not shade itself.
fn seen_between(at: vec2<f32>, slope: vec2<f32>) -> vec3<f32> {
    let q = vec2<i32>(floor(at));
    let depth = textureLoad(scene_depth, q, 0);
    let moved = depth + dot(slope, at - vec2<f32>(q) - 0.5);
    return ray_at(at) * distance_of(select(depth, moved, depth > 0.0 && moved > depth * 0.5));
}

/// Step to the next pixel along `way`, from the side that stays on the same
/// surface. At the border of the picture there is only one side.
fn step_along(at: vec2<i32>, way: vec2<i32>, p: vec3<f32>) -> vec3<f32> {
    let a = seen_at(at + way) - p;
    let b = p - seen_at(at - way);
    if any(at - way < vec2(0)) {
        return a;
    }
    if any(at + way >= vec2<i32>(textureDimensions(scene_depth))) {
        return b;
    }
    return select(b, a, dot(a, a) < dot(b, b));
}

@fragment
fn fs_open(s: Screen) -> @location(0) vec4<f32> {
    let at = vec2<i32>(s.clip.xy);
    let depth = textureLoad(scene_depth, at, 0);
    let distance = distance_of(depth);
    if depth <= 0.0 {
        return vec4(1.0, distance, 0.0, 1.0);
    }
    let p = seen_at(at);
    let dx = step_along(at, vec2(1, 0), p);
    let dy = step_along(at, vec2(0, 1), p);
    let view = normalize(-p);
    var n = normalize(cross(dy, dx) + view * 1e-9);
    n = select(-n, n, dot(n, view) > 0.0);

    // Change of the stored depth over this surface, from its plane: the depth of
    // a ray is near x (n . ray) / (n . p).
    let level = f.ray_ahead.w / dot(n, p);
    let slope = vec2(dot(n, f.ray_right.xyz) * 2.0 / f.ray_right.w, -dot(n, f.ray_up.xyz) * 2.0 / f.ray_up.w) * level;

    // Metres at this distance to pixels; never more than a part of the picture.
    let scale = f.ray_up.w / (2.0 * length(f.ray_up.xyz) * distance);
    let reach = min(AO_REACH * scale, f.ray_up.w * 0.16);
    if reach < 1.5 {
        return vec4(1.0, distance, 0.0, 1.0);
    }
    let metres = reach / scale;
    let right = normalize(f.ray_right.xyz);
    let up = normalize(f.ray_up.xyz);
    let turn = pattern_turn(s.clip.xy) / 6.2831853;
    let shift = fract(turn * 7.0 + 0.37 * f32((at.x ^ at.y) & 3));
    let size = vec2<f32>(textureDimensions(scene_depth));
    let here = s.clip.xy;
    var open = 0.0;
    for (var i = 0u; i < AO_SLICES; i++) {
        let angle = (f32(i) + turn) * PI / f32(AO_SLICES);
        let way = vec2(cos(angle), sin(angle));
        // Rows of the picture go down, `up` goes up.
        let along = right * way.x - up * way.y;
        let side = along - view * dot(along, view);
        let axis = normalize(cross(along, view));
        let flat_n = n - axis * dot(n, axis);
        let long = max(length(flat_n), 1e-5);
        let cosine = clamp(dot(flat_n, view) / long, -1.0, 1.0);
        let gamma = select(-1.0, 1.0, dot(side, flat_n) >= 0.0) * acos(cosine);
        let low = vec2(cos(gamma + PI * 0.5), cos(gamma - PI * 0.5));
        var high = low;
        for (var k = 0u; k < AO_STEPS; k++) {
            let u = (f32(k) + shift) / f32(AO_STEPS);
            let step = way * (u * u * reach + 1.2);
            // Nothing is known outside the picture: it shades nothing.
            let ina = all(here + step >= vec2(0.0)) && all(here + step < size);
            let inb = all(here - step >= vec2(0.0)) && all(here - step < size);
            let a = seen_between(here + step, slope) - p;
            let b = seen_between(here - step, slope) - p;
            let la = max(length(a), 1e-5);
            let lb = max(length(b), 1e-5);
            // What is far in front is another thing: it fades out.
            let wa = select(0.0, clamp(1.6 - 1.6 * la / metres, 0.0, 1.0), ina);
            let wb = select(0.0, clamp(1.6 - 1.6 * lb / metres, 0.0, 1.0), inb);
            high.x = max(high.x, mix(low.x, dot(a, view) / la, wa));
            high.y = max(high.y, mix(low.y, dot(b, view) / lb, wb));
        }
        let h0 = -acos(clamp(high.y, -1.0, 1.0));
        let h1 = acos(clamp(high.x, -1.0, 1.0));
        let arc = (cosine + 2.0 * h0 * sin(gamma) - cos(2.0 * h0 - gamma)
            + cosine + 2.0 * h1 * sin(gamma) - cos(2.0 * h1 - gamma)) * 0.25;
        open += long * arc;
    }
    return vec4(clamp(open / f32(AO_SLICES), 0.0, 1.0), distance, 0.0, 1.0);
}

/// Takes the grain out without running over edges.
@fragment
fn fs_open_smooth(s: Screen) -> @location(0) vec4<f32> {
    let at = vec2<i32>(s.clip.xy);
    let last = vec2<i32>(textureDimensions(open_map)) - 1;
    let center = textureLoad(open_map, at, 0);
    // How the distance changes along the surface, so that floors seen flat are smoothed too.
    let l = textureLoad(open_map, clamp(at - vec2(1, 0), vec2(0), last), 0).g - center.g;
    let r = textureLoad(open_map, clamp(at + vec2(1, 0), vec2(0), last), 0).g - center.g;
    let t = textureLoad(open_map, clamp(at - vec2(0, 1), vec2(0), last), 0).g - center.g;
    let b = textureLoad(open_map, clamp(at + vec2(0, 1), vec2(0), last), 0).g - center.g;
    let slope = vec2(select(r, -l, abs(l) < abs(r)), select(b, -t, abs(t) < abs(b)));
    var sum = 0.0;
    var weights = 0.0;
    for (var y = -3; y <= 3; y++) {
        for (var x = -3; x <= 3; x++) {
            let c = textureLoad(open_map, clamp(at + vec2(x, y), vec2(0), last), 0);
            let off = abs(c.g - center.g - dot(slope, vec2(f32(x), f32(y))));
            let w = exp(-f32(x * x + y * y) / 9.0) * max(1.0 - off / (center.g * 0.012), 0.0);
            sum += c.r * w;
            weights += w;
        }
    }
    return vec4(select(center.r, sum / weights, weights > 1e-4), center.g, 0.0, 1.0);
}

/// Openness of a place in the main pass. At an edge a pixel holds two
/// surfaces: the neighbour at the same distance is asked.
fn openness(pixel: vec2<f32>, world: vec3<f32>) -> f32 {
    let at = vec2<i32>(pixel);
    let last = vec2<i32>(textureDimensions(open_map)) - 1;
    let distance = dot(world - g.eye.xyz, f.ray_ahead.xyz);
    var best = textureLoad(open_map, clamp(at, vec2(0), last), 0).rg;
    var off = abs(best.g - distance);
    if off > distance * 0.01 {
        var near = array<vec2<i32>, 8>(vec2(1, 0), vec2(-1, 0), vec2(0, 1), vec2(0, -1),
            vec2(1, 1), vec2(-1, 1), vec2(1, -1), vec2(-1, -1));
        for (var i = 0; i < 8; i++) {
            let c = textureLoad(open_map, clamp(at + near[i], vec2(0), last), 0).rg;
            if abs(c.g - distance) < off {
                best = c;
                off = abs(c.g - distance);
            }
        }
    }
    return mix(1.0, best.r, f.fine.x);
}

/// Light that bounces inside a corner takes the colour of the surface.
fn open_color(open: f32, base: vec3<f32>) -> vec3<f32> {
    let c = clamp(base, vec3(0.0), vec3(1.0));
    let x = 2.0404 * c - 0.3324;
    let y = -4.7951 * c + 0.6417;
    let z = 2.7552 * c + 0.6903;
    return max(vec3(open), ((open * x + y) * open + z) * open);
}

/// Part of the mirrored surroundings that is not hidden in a corner.
fn open_mirror(open: f32, ndv: f32, roughness: f32) -> f32 {
    return clamp(pow(ndv + open, exp2(-16.0 * roughness - 1.0)) - 1.0 + open, 0.0, 1.0);
}

/// The world light from all sides, with its colours by direction and the
/// strength that the film gives (`ambient`).
fn fine_ambient(base: vec3<f32>, n: vec3<f32>, metallic: f32, open: f32) -> vec3<f32> {
    let luma = vec3(0.2126, 0.7152, 0.0722);
    let both = sky_irradiance(vec3(0.0, 1.0, 0.0)) + sky_irradiance(vec3(0.0, -1.0, 0.0));
    let tint = clamp(sky_irradiance(n) / max(dot(both, luma) * 0.5, 1e-3), vec3(0.0), vec3(2.0));
    return base * g.params.x * mix(vec3(1.0), tint, 0.6) * (1.0 - 0.85 * metallic) * open_color(open, base);
}

/// The floor of a studio with a round wall: the backdrop goes on over it, with
/// the shadows of what stands there.
fn studio_floor(v: VertexOut) -> vec3<f32> {
    let uv = v.clip.xy / vec2(f.ray_right.w, f.ray_up.w);
    var c = backdrop(Screen(v.clip, uv));
    let away = length((v.world.xz - vec2(0.0, 0.4)) / vec2(4.6, 2.4));
    c += (1.0 - c) * v.pattern.y * 0.38 * pow(1.0 - clamp(away, 0.0, 1.0), 1.7);
    let seen = fine_shadow(v.world, vec3(0.0, 1.0, 0.0), pattern_turn(v.clip.xy));
    // Far back, where the floor is seen flat, it must melt into the wall.
    let far = smoothstep(9.0, 20.0, length(v.world.xz));
    let open = mix(openness(v.clip.xy, v.world), 1.0, far);
    // In the colours as they are shown, as the backdrop is authored.
    return ungrade(c * mix(0.62, 1.0, max(seen, far)) * mix(0.45, 1.0, open));
}

/// A large soft light box where the key light is, as it shows in lacquer.
fn light_box(r: vec3<f32>, l: vec3<f32>, roughness: f32) -> f32 {
    let ahead = dot(r, l);
    if ahead <= 0.05 {
        return 0.0;
    }
    let t = tangent_of(l);
    let q = vec2(dot(r, t), dot(r, cross(l, t))) / ahead;
    let soft = 0.05 + roughness * 0.7;
    let edge = smoothstep(vec2(-soft), vec2(soft), vec2(0.30, 0.42) - abs(q));
    return edge.x * edge.y / (1.0 + roughness * 6.0);
}

/// Mirrored surroundings of a surface and its lacquer.
fn fine_mirror(p: Place, roughness: f32, open: f32) -> vec3<f32> {
    let ndv = max(dot(p.n, p.view), 0.001);
    let r = reflect(-p.view, p.n);
    var out = sky_blurred(r, roughness) * mirror_part(p.f0, roughness, ndv) * open_mirror(open, ndv, roughness);
    out += sky_blurred(r, 0.15) * mirror_part(vec3(0.04), 0.15, ndv) * p.coat * open_mirror(open, ndv, 0.15);
    return out * g.params.y;
}
