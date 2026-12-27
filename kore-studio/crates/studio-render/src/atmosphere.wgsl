// Sky and distance haze (P5). Joined to the end of shader.wgsl; uses only
// spare numbers of its `Globals`:
//   back_a.a = 2      the backdrop is a sky, back_a overhead, back_b at the horizon
//   env_top.a         haze per metre
//   env_horizon.a     distance where the haze starts
//   back_b.a          stars
// The sun is the first light. Colours leave in sRGB, after the tone curve, so
// that haze at the end of the ground meets the sky without an edge.

fn sky_color(dir: vec3<f32>) -> vec3<f32> {
    let up = clamp(dir.y, 0.0, 1.0);
    var c = mix(to_srgb(g.back_b.rgb), to_srgb(g.back_a.rgb), 1.0 - pow(1.0 - up, 3.2));
    if g.eye.w > 0.5 && g.lights[0].place.w < 0.5 {
        let sun = to_srgb(clamp(g.lights[0].color.rgb, vec3(0.0), vec3(1.0)));
        let power = clamp(g.lights[0].color.a, 0.0, 1.0);
        let near = max(dot(dir, -g.lights[0].place.xyz), 0.0);
        c = mix(c, sun, (0.38 * pow(near, 10.0) + 0.45 * pow(near, 180.0)) * power);
        // Half a degree of sun, with a soft edge.
        c = mix(c, mix(sun, vec3(1.0), 0.6), smoothstep(0.99972, 0.99986, near));
    }
    return c;
}

fn sky(uv: vec2<f32>) -> vec3<f32> {
    // The rows of the view matrix hold the directions of the picture.
    let m = transpose(g.view_proj);
    let x = m[0].xyz / dot(m[0].xyz, m[0].xyz);
    let y = m[1].xyz / dot(m[1].xyz, m[1].xyz);
    let dir = normalize(m[3].xyz + x * (uv.x * 2.0 - 1.0) + y * (1.0 - uv.y * 2.0));
    var c = sky_color(dir);
    if g.back_b.a > 0.0 && dir.y > 0.0 {
        // One star in some cells of a grid around the viewer.
        let p = dir * 90.0;
        let cell = floor(p);
        let h = hash3(vec3<i32>(cell), 17.0);
        if h > 0.93 {
            let at = cell + 0.2 + 0.6 * vec3(hash3(vec3<i32>(cell), 3.0), hash3(vec3<i32>(cell), 5.0), hash3(vec3<i32>(cell), 9.0));
            let off = length(cross(dir, at)) / 0.11;
            c += vec3(clamp(1.0 - off, 0.0, 1.0) * (h - 0.93) * 13.0 * g.back_b.a * min(dir.y * 5.0, 1.0));
        }
    }
    return c;
}

fn haze(color: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let way = world - g.eye.xyz;
    let d = max(length(way) - g.env_horizon.a, 0.0) * g.env_top.a;
    if d <= 0.0 {
        return color;
    }
    let dir = normalize(vec3(way.x, max(way.y, 0.0), way.z) + vec3(1e-9));
    return mix(color, sky_color(dir), 1.0 - exp(-d));
}

/// [`haze`] for light that is still linear and unbent (the film path).
fn haze_linear(color: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let way = world - g.eye.xyz;
    let d = max(length(way) - g.env_horizon.a, 0.0) * g.env_top.a;
    if d <= 0.0 {
        return color;
    }
    let dir = normalize(vec3(way.x, max(way.y, 0.0), way.z) + vec3(1e-9));
    return mix(color, ungrade(sky_color(dir)), 1.0 - exp(-d));
}
