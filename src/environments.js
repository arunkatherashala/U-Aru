// Phase 5: cinematic environments, built procedurally with Three.js shapes.
// Each returns a group plus sky/fog/light settings for the app to apply.
// THREE is injectable for tests. Everything original and toddler-bright.

const DEFS = {
  "magic-forest": { label: "Magic Forest", sky: 0x8fe3ff, fog: [0x8fe3ff, 18, 46], ground: 0x58c24a, hemi: [0xffffff, 0x3d7a33, 0.95], sun: 0xfff2cc },
  "fruit-city": { label: "Fruit City", sky: 0xffd9a0, fog: [0xffd9a0, 20, 52], ground: 0xf2b8c6, hemi: [0xffffff, 0x8a5a6b, 0.9], sun: 0xffe3b3 },
  "candy-clouds": { label: "Candy Clouds", sky: 0xffc7ec, fog: [0xffc7ec, 16, 44], ground: 0xffffff, hemi: [0xffffff, 0xd98ac2, 1.0], sun: 0xffffff },
  underwater: { label: "Underwater Party", sky: 0x1b7fbf, fog: [0x1b7fbf, 10, 38], ground: 0xf7e3a1, hemi: [0xbfeaff, 0x14507a, 0.95], sun: 0xbfeaff },
  stage: { label: "Magic Stage", sky: 0x2a1b3d, fog: [0x2a1b3d, 16, 42], ground: 0x6b3fd4, hemi: [0xffe9ff, 0x33224d, 0.85], sun: 0xffffff },
};

export const ENVIRONMENT_IDS = Object.keys(DEFS);
export const listEnvironments = () =>
  ENVIRONMENT_IDS.map((id) => ({ id, label: DEFS[id].label }));

// Boundary-anchored so e.g. "sea" does not match inside "search"/"season".
const WORDS = {
  "magic-forest": /\bmagic\s+forest\b|\bforest\b|\badavi\b/i,
  "fruit-city": /\bfruit\s+city\b|\bcity\b|\bnagaram\b/i,
  "candy-clouds": /\bcandy\s+clouds?\b|\bclouds?\b|\bsky\b|\bmeghalu\b/i,
  underwater: /\bunderwater\b|\bocean\b|\bsea\b|\bneellu\b/i,
  stage: /\bstage\b|\btheatre\b|\btheater\b/i,
};

/** Environment named in the text, or null. */
export function parseEnvironment(text) {
  let best = null;
  for (const [id, re] of Object.entries(WORDS)) {
    const m = re.exec(text);
    if (m && (!best || m.index < best.at)) best = { id, at: m.index };
  }
  return best?.id ?? null;
}

function builder(T, group) {
  const add = (geo, color, pos, scale = [1, 1, 1], rot = [0, 0, 0], basic = false) => {
    const Mat = basic ? T.MeshBasicMaterial : T.MeshStandardMaterial;
    const m = new T.Mesh(geo, new Mat({ color, roughness: 0.7 }));
    m.position.set(...pos);
    m.scale.set(...scale);
    m.rotation.set(...rot);
    group.add(m);
    return m;
  };
  return {
    add,
    sphere: (color, pos, scale, basic) => add(new T.SphereGeometry(1, 24, 18), color, pos, scale, [0, 0, 0], basic),
    box: (color, pos, scale, rot) => add(new T.BoxGeometry(1, 1, 1), color, pos, scale, rot),
    cone: (color, pos, scale, rot) => add(new T.ConeGeometry(1, 1, 20), color, pos, scale, rot),
    cyl: (color, pos, scale, rot) => add(new T.CylinderGeometry(1, 1, 1, 18), color, pos, scale, rot),
    tree(x, z, s = 1, leaf = 0x2f9e44) {
      this.cyl(0x7a4a12, [x, 0.9 * s, z], [0.22 * s, 1.8 * s, 0.22 * s]);
      this.sphere(leaf, [x, 2.6 * s, z], [1.25 * s, 1.35 * s, 1.25 * s]);
      this.sphere(leaf, [x - 0.8 * s, 2.0 * s, z + 0.3], [0.8 * s, 0.85 * s, 0.8 * s]);
      this.sphere(leaf, [x + 0.8 * s, 2.1 * s, z - 0.2], [0.85 * s, 0.9 * s, 0.85 * s]);
      // Little fruit dots on the tree.
      for (let i = 0; i < 5; i++)
        this.sphere([0xff4757, 0xffd93b, 0xff8a00][i % 3],
          [x + Math.sin(i * 2.4) * s, (2 + (i % 3) * 0.55) * s, z + Math.cos(i * 2.4) * s * 0.9],
          [0.16 * s, 0.16 * s, 0.16 * s], true);
    },
    cloud(x, y, z, s = 1, color = 0xffffff) {
      this.sphere(color, [x, y, z], [1.5 * s, 0.75 * s, 1 * s], true);
      this.sphere(color, [x - 1.1 * s, y - 0.15 * s, z], [1 * s, 0.6 * s, 0.85 * s], true);
      this.sphere(color, [x + 1.15 * s, y - 0.1 * s, z], [1.05 * s, 0.65 * s, 0.9 * s], true);
    },
    house(x, z, wall, roof, s = 1) {
      this.box(wall, [x, 1.1 * s, z], [1.9 * s, 2.2 * s, 1.7 * s]);
      this.cone(roof, [x, 2.85 * s, z], [1.7 * s, 1.4 * s, 1.5 * s], [0, Math.PI / 4, 0]);
      this.box(0x7a4a12, [x, 0.65 * s, z + 0.87 * s], [0.55 * s, 1.3 * s, 0.06]);
      this.box(0xfff2a8, [x - 0.55 * s, 1.5 * s, z + 0.87 * s], [0.45 * s, 0.45 * s, 0.06]);
      this.box(0xfff2a8, [x + 0.55 * s, 1.5 * s, z + 0.87 * s], [0.45 * s, 0.45 * s, 0.06]);
    },
  };
}

const SCENES = {
  "magic-forest"(b) {
    b.tree(-4.6, -3.4, 1.25); b.tree(4.8, -3.8, 1.4, 0x37b24d); b.tree(-6.4, -6.5, 1.6);
    b.tree(6.6, -6.8, 1.7, 0x2b8a3e); b.tree(0.4, -8.5, 1.9); b.tree(-3.2, -6, 1.1, 0x40c057);
    b.cloud(-4.5, 7.6, -9, 1.2); b.cloud(4.2, 8.4, -10, 1.45);
    b.sphere(0xffd93b, [5.6, 8.8, -11], [1.1, 1.1, 0.4], true); // sun
    for (let i = 0; i < 14; i++) { // flowers + mushrooms
      const x = Math.sin(i * 2.7) * (2.6 + (i % 4)), z = -1 - (i % 5) * 1.1;
      b.sphere([0xff6b9d, 0xffd93b, 0xff8a00, 0xffffff][i % 4], [x, 0.28, z], [0.17, 0.17, 0.17], true);
      b.cyl(0x2f9e44, [x, 0.12, z], [0.035, 0.24, 0.035]);
    }
    for (const x of [-2.8, 3.1]) {
      b.cyl(0xfff2d9, [x, 0.3, -2.2], [0.22, 0.6, 0.22]);
      b.cone(0xff4757, [x, 0.85, -2.2], [0.62, 0.55, 0.62]);
    }
  },
  "fruit-city"(b) {
    b.house(-4.4, -4.2, 0xffe3ec, 0xe8232a, 1.15);
    b.house(4.5, -4.6, 0xfff3bf, 0xff8a00, 1.3);
    b.house(-6.8, -7.5, 0xd3f9d8, 0x2f9e44, 1.5);
    b.house(6.9, -8, 0xd0ebff, 0x1e90ff, 1.6);
    b.house(0.2, -9.5, 0xf3d9fa, 0x7d4fe0, 1.8);
    b.tree(-2.9, -2.6, 0.85, 0xff8fab); b.tree(3.0, -2.8, 0.9, 0xffa94d);
    b.box(0x9aa5b1, [0, 0.02, -3.4], [3.2, 0.05, 9]); // road
    for (let i = 0; i < 5; i++) b.box(0xffffff, [0, 0.06, -0.6 - i * 1.6], [0.28, 0.03, 0.8]);
    b.cloud(-4, 8, -10, 1.3); b.cloud(4.6, 8.8, -11, 1.1);
    b.sphere(0xffd93b, [-5.8, 8.6, -11], [1, 1, 0.4], true);
  },
  "candy-clouds"(b) {
    b.cloud(-4.2, 0.1, -3.2, 1.7, 0xffe3f3); b.cloud(4.3, 0.15, -3.6, 1.85, 0xe3f6ff);
    b.cloud(-6.5, 0.2, -7, 2.2, 0xfff3bf); b.cloud(6.6, 0.25, -7.5, 2.3, 0xd3f9d8);
    b.cloud(0, 0.1, -9.5, 2.6, 0xf3d9fa);
    b.cloud(-4.8, 7.8, -9, 1.2); b.cloud(4.8, 8.5, -10, 1.35);
    // Rainbow arcs.
    const T = b.T;
    [0xff4757, 0xff8a00, 0xffd93b, 0x2ed573, 0x1e90ff].forEach((c, i) =>
      b.add(new T.TorusGeometry(6.4 - i * 0.42, 0.2, 10, 40, Math.PI), c, [0, 0.4, -10.5], [1, 1, 1], [0, 0, 0], true));
    for (let i = 0; i < 12; i++) // candy stars
      b.sphere(0xffd93b, [Math.sin(i * 3.1) * 6.5, 4.5 + (i % 4) * 1.3, -8 - (i % 3)], [0.16, 0.16, 0.16], true);
  },
  underwater(b) {
    for (const [x, z, c] of [[-4.4, -3.2, 0xff6b9d], [4.6, -3.6, 0xff8a00], [-6.4, -6.5, 0xff4757], [6.6, -7, 0x9b59d0], [0.5, -8.8, 0xff6b9d]]) {
      b.cone(c, [x, 0.9, z], [0.75, 1.9, 0.75]);
      b.sphere(c, [x + 0.7, 0.45, z + 0.4], [0.45, 0.6, 0.45]);
      b.sphere(c, [x - 0.65, 0.35, z + 0.3], [0.38, 0.5, 0.38]);
    }
    for (let i = 0; i < 9; i++) { // seaweed
      const x = -6 + i * 1.5, z = -2.6 - (i % 3) * 1.8;
      b.cone(0x2f9e44, [x, 1.0, z], [0.22, 2.1 + (i % 3) * 0.5, 0.22], [0, 0, Math.sin(i * 2.2) * 0.22]);
    }
    for (let i = 0; i < 16; i++) // bubbles
      b.sphere(0xd6f4ff, [Math.sin(i * 2.9) * 5.5, 1.2 + (i % 6) * 1.15, -2 - (i % 4) * 1.6],
        [0.14 + (i % 3) * 0.07, 0.14 + (i % 3) * 0.07, 0.14], true);
    for (let i = 0; i < 5; i++) { // friendly fish silhouettes
      const x = -5 + i * 2.6, y = 5.4 + (i % 2) * 1.2;
      b.sphere([0xffd93b, 0xff8a00, 0xff6b9d][i % 3], [x, y, -7.5], [0.62, 0.34, 0.2], true);
      b.cone([0xffd93b, 0xff8a00, 0xff6b9d][i % 3], [x - 0.8, y, -7.5], [0.3, 0.55, 0.12], [0, 0, Math.PI / 2]);
    }
  },
  stage(b) {
    b.cyl(0x8a5cf6, [0, 0.14, -0.6], [3.4, 0.28, 3.4]); // round stage platform
    b.cyl(0xffd93b, [0, 0.3, -0.6], [3.45, 0.06, 3.45]);
    for (const s of [-1, 1]) { // curtains
      b.box(0xc2255c, [s * 5.1, 4.2, -4.6], [2.4, 8.6, 0.5]);
      b.box(0xe64980, [s * 4.2, 4.2, -4.4], [0.7, 8.6, 0.55]);
      b.sphere(0xffd93b, [s * 5.1, 8.7, -4.4], [0.32, 0.32, 0.32], true);
    }
    b.box(0xc2255c, [0, 8.9, -4.6], [12.6, 1.5, 0.5]); // top valance
    for (let i = 0; i < 11; i++) // marquee bulbs
      b.sphere(0xfff2a8, [-5 + i, 8.15, -4.25], [0.17, 0.17, 0.17], true);
    for (let i = 0; i < 18; i++) // backdrop stars
      b.sphere(0xffd93b, [Math.sin(i * 3.7) * 4.6, 2 + (i % 6) * 1.15, -5.4], [0.13, 0.13, 0.13], true);
  },
};

/**
 * Builds an environment into the scene. Returns {id, label, group, sky, fog,
 * hemi, sun} so the app can apply background/fog/lighting, and dispose()
 * to remove it again.
 */
export function createEnvironment(id, scene, T = globalThis.THREE) {
  const def = DEFS[id];
  if (!def) throw new Error(`Unknown environment: ${id}. Try: ${ENVIRONMENT_IDS.join(", ")}`);
  if (!T) throw new Error("THREE is not loaded yet");
  const group = new T.Group();
  group.name = def.label;
  const b = builder(T, group);
  b.T = T;
  // Ground disc (stage gets its platform on top of this).
  b.add(new T.CircleGeometry(17, 40), def.ground, [0, -0.02, -3], [1, 1, 1], [-Math.PI / 2, 0, 0]);
  SCENES[id](b);
  scene.add(group);
  return {
    id, label: def.label, group,
    sky: def.sky, fog: def.fog, hemi: def.hemi, sun: def.sun,
    dispose() {
      scene.remove?.(group);
      group.traverse?.((o) => { o.geometry?.dispose?.(); o.material?.dispose?.(); });
    },
  };
}
