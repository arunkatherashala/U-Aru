// Bends a mesh with its bones. The result is an ordinary vertex buffer, so all
// other shaders stay as they are. Same formulas as crates/studio-rig/src/skin.rs.

struct Params {
    count: u32,
    dual: u32,
    pad0: u32,
    pad1: u32,
};

struct Influence {
    /// Two bone numbers in each of x and y.
    bones: vec4<u32>,
    weights: vec4<f32>,
};

/// Rows of a matrix; or turn, shift and size of a dual quaternion.
struct Bone {
    a: vec4<f32>,
    b: vec4<f32>,
    c: vec4<f32>,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> rest: array<u32>;
@group(0) @binding(2) var<storage, read> influences: array<Influence>;
@group(0) @binding(3) var<storage, read> bones: array<Bone>;
@group(0) @binding(4) var<storage, read_write> bent: array<u32>;

fn turned(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= params.count {
        return;
    }
    let o = i * 10u;
    let at = bitcast<vec3<f32>>(vec3(rest[o], rest[o + 1u], rest[o + 2u]));
    let normal = bitcast<vec3<f32>>(vec3(rest[o + 3u], rest[o + 4u], rest[o + 5u]));
    let v = influences[i];
    let b = array<u32, 4>(v.bones.x & 0xffffu, v.bones.x >> 16u, v.bones.y & 0xffffu, v.bones.y >> 16u);
    let w = array<f32, 4>(v.weights.x, v.weights.y, v.weights.z, v.weights.w);
    var m: Bone;
    let first = bones[b[0]].a;
    for (var k = 0u; k < 4u; k += 1u) {
        if w[k] == 0.0 {
            break;
        }
        let bone = bones[b[k]];
        var near = w[k];
        if params.dual == 1u && dot(bone.a, first) < 0.0 {
            near = -near;
        }
        m.a += bone.a * near;
        m.b += bone.b * near;
        m.c += bone.c * w[k];
    }
    var p: vec3<f32>;
    var n: vec3<f32>;
    if params.dual == 1u {
        let l = max(length(m.a), 1e-6);
        let q = m.a / l;
        let d = m.b / l;
        let moved = 2.0 * (q.w * d.xyz - d.w * q.xyz + cross(q.xyz, d.xyz));
        p = turned(q, at * m.c.xyz) + moved;
        n = turned(q, normal * m.c.yzx * m.c.zxy);
    } else {
        let h = vec4(at, 1.0);
        p = vec3(dot(m.a, h), dot(m.b, h), dot(m.c, h));
        n = vec3(dot(m.a.xyz, normal), dot(m.b.xyz, normal), dot(m.c.xyz, normal));
    }
    let l = length(n);
    if l > 0.0 {
        n = n / l;
    } else {
        n = normal;
    }
    bent[o] = bitcast<u32>(p.x);
    bent[o + 1u] = bitcast<u32>(p.y);
    bent[o + 2u] = bitcast<u32>(p.z);
    bent[o + 3u] = bitcast<u32>(n.x);
    bent[o + 4u] = bitcast<u32>(n.y);
    bent[o + 5u] = bitcast<u32>(n.z);
    bent[o + 6u] = rest[o + 6u];
    bent[o + 7u] = rest[o + 7u];
    bent[o + 8u] = rest[o + 8u];
    bent[o + 9u] = rest[o + 9u];
}
