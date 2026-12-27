// Phase 1: original procedural 3D fruit characters (no external models).
// Every character returns the same named parts the moves/editor expect
// (Hero, Body, Left/Right eye, pupil, brow, arm, fist, leg, shoe, Mouth),
// plus its own extras (Hat, Leaf, Ears, ...), so jump/punch/spin/kick/smash
// and keyframe editing work on the whole cast.

const builders = {
  banana: {
    label: "Wizard Banana",
    build(b) {
      // Curved body: overlapping spheres along a gentle banana arc.
      b.sphere("Body", 0xffd93b, [0, 2.45, 0], [0.72, 0.85, 0.7]);
      b.sphere("Banana lower", 0xffd93b, [-0.16, 1.8, 0], [0.64, 0.78, 0.62]);
      b.sphere("Banana bottom", 0xf5c81e, [-0.34, 1.28, 0], [0.5, 0.62, 0.5]);
      b.sphere("Banana upper", 0xffd93b, [0.2, 3.05, 0], [0.6, 0.72, 0.58]);
      b.sphere("Banana tip", 0xf5c81e, [0.42, 3.48, 0], [0.42, 0.55, 0.42]);
      for (const s of [-1, 1])
        b.sphere(`Banana ridge ${s < 0 ? "left" : "right"}`, 0xe0a800, [s * 0.36, 2.4, 0.56], [0.06, 0.95, 0.06], [0, 0, s * 0.12]);
      b.add("Stem", new b.T.CylinderGeometry(0.09, 0.13, 0.4, 12), 0x7a4a12, [0.52, 3.95, 0], [1, 1, 1], [0, 0, -0.5]);
      // Tiny wizard hat: brim, tilted cone, gold star ball.
      b.add("Hat brim", new b.T.CylinderGeometry(0.58, 0.58, 0.09, 28), 0x6b3fd4, [0.34, 3.78, 0], [1, 1, 0.85], [0.12, 0, -0.28]);
      b.add("Hat", new b.T.ConeGeometry(0.44, 1.0, 28), 0x7d4fe0, [0.46, 4.28, 0], [1, 1, 1], [0.12, 0, -0.35]);
      b.sphere("Hat star", 0xffc21f, [0.66, 4.72, 0.08], [0.15, 0.15, 0.15]);
      b.face({ eyeX: 0.27, eyeY: 2.72, eyeZ: 0.62, mouthY: 2.32, mouthZ: 0.68, cheekX: 0.46 });
      b.limbs({ arm: 0xf5c81e, fist: 0xffffff, leg: 0xf5c81e, shoe: 0x6b3fd4, armX: 0.95, fistX: 1.42, legX: 0.45 });
    },
  },

  apple: {
    label: "Apple",
    build(b) {
      b.sphere("Body", 0xe8232a, [0, 2.3, 0], [1.08, 1.02, 1.0]);
      b.sphere("Apple shine", 0xff7a6b, [-0.45, 2.75, 0.82], [0.3, 0.42, 0.18], [0, 0, 0.4]);
      b.add("Stem", new b.T.CylinderGeometry(0.07, 0.1, 0.5, 12), 0x7a4a12, [0.05, 3.45, 0], [1, 1, 1], [0, 0, -0.25]);
      b.sphere("Leaf", 0x3fae2a, [0.42, 3.5, 0], [0.42, 0.16, 0.24], [0, 0, -0.45]);
      b.face({ eyeY: 2.55, eyeZ: 0.92, mouthY: 2.05, mouthZ: 0.98 });
      b.limbs({ arm: 0xc21420, fist: 0xffffff, leg: 0xc21420, shoe: 0x2456d6 });
    },
  },

  orange: {
    label: "Orange",
    build(b) {
      b.sphere("Body", 0xff8a00, [0, 2.3, 0], [1.05, 1.0, 1.0]);
      const dimples = [[-0.62, 2.9, 0.72], [0.68, 2.75, 0.66], [-0.78, 2.25, 0.6], [0.8, 2.05, 0.58], [0.15, 1.65, 0.92]];
      dimples.forEach((pos, i) => b.sphere(`Dimple ${i + 1}`, 0xe06f00, pos, [0.09, 0.09, 0.05]));
      b.add("Stem", new b.T.CylinderGeometry(0.07, 0.1, 0.42, 12), 0x5d7a16, [0, 3.42, 0]);
      b.sphere("Leaf", 0x3fae2a, [0.38, 3.48, 0], [0.4, 0.15, 0.23], [0, 0, -0.4]);
      b.face({ eyeY: 2.55, eyeZ: 0.92, mouthY: 2.05, mouthZ: 0.98 });
      b.limbs({ arm: 0xe06f00, fist: 0xffffff, leg: 0xe06f00, shoe: 0x1f9d55 });
    },
  },

  strawberry: {
    label: "Strawberry",
    build(b) {
      b.sphere("Body", 0xf43a5a, [0, 2.68, 0], [1.0, 0.86, 0.92]);
      b.add("Strawberry tip", new b.T.ConeGeometry(0.92, 1.55, 32), 0xe82a4c, [0, 1.78, 0], [1, 1, 0.92], [0, 0, Math.PI]);
      const seeds = [[-0.55, 2.95, 0.72], [0.55, 2.95, 0.72], [-0.78, 2.5, 0.55], [0.78, 2.5, 0.55],
        [-0.45, 2.05, 0.72], [0.45, 2.05, 0.72], [0, 1.65, 0.62], [-0.28, 1.35, 0.42], [0.28, 1.35, 0.42]];
      seeds.forEach((pos, i) => b.sphere(`Seed ${i + 1}`, 0xfff2c9, pos, [0.07, 0.11, 0.04]));
      for (let i = 0; i < 5; i++) {
        const a = (i / 5) * Math.PI * 2;
        b.sphere(`Leaf ${i + 1}`, 0x2f9e44, [Math.cos(a) * 0.48, 3.48, Math.sin(a) * 0.4], [0.38, 0.13, 0.22], [Math.sin(a) * 0.5, -a, Math.cos(a) * 0.5]);
      }
      b.add("Stem", new b.T.CylinderGeometry(0.06, 0.09, 0.4, 12), 0x2f9e44, [0, 3.68, 0], [1, 1, 1], [0, 0, 0.2]);
      b.face({ eyeY: 2.72, eyeZ: 0.86, mouthY: 2.28, mouthZ: 0.88 });
      b.limbs({ arm: 0xd81f45, fist: 0xffffff, leg: 0xd81f45, shoe: 0xffc21f, armX: 1.2, fistX: 1.72, legX: 0.5 });
    },
  },

  mango: {
    label: "Mango",
    build(b) {
      b.sphere("Body", 0xffb020, [0, 2.32, 0], [0.98, 1.14, 0.92]);
      b.sphere("Mango blush", 0xff7a45, [-0.52, 2.0, 0.58], [0.5, 0.72, 0.42], [0, 0, 0.3]);
      b.add("Stem", new b.T.CylinderGeometry(0.07, 0.1, 0.42, 12), 0x7a4a12, [0.08, 3.55, 0], [1, 1, 1], [0, 0, -0.3]);
      b.sphere("Leaf", 0x2f9e44, [0.45, 3.58, 0], [0.46, 0.15, 0.24], [0, 0, -0.5]);
      b.face({ eyeY: 2.62, eyeZ: 0.84, mouthY: 2.12, mouthZ: 0.9 });
      b.limbs({ arm: 0xf08c00, fist: 0xffffff, leg: 0xf08c00, shoe: 0xe8232a });
    },
  },

  watermelon: {
    label: "Watermelon",
    build(b) {
      b.sphere("Body", 0x79c11f, [0, 2.3, 0], [1.1, 1.05, 1.05]);
      for (let i = 0; i < 6; i++)
        b.add(`Stripe ${i + 1}`, new b.T.TorusGeometry(1.07, 0.055, 8, 44), 0x22660f,
          [0, 2.3, 0], [1.03, 0.99, 1], [0, (i / 6) * Math.PI, 0]);
      b.add("Stem", new b.T.CylinderGeometry(0.06, 0.09, 0.36, 12), 0x22660f, [0.05, 3.45, 0], [1, 1, 1], [0, 0, -0.35]);
      b.face({ eyeY: 2.55, eyeZ: 0.98, mouthY: 2.02, mouthZ: 1.04 });
      b.limbs({ arm: 0x5fa818, fist: 0x79c11f, leg: 0x5fa818, shoe: 0xd81414 });
    },
  },

  bablu: {
    label: "Bablu Mango Bear",
    build(b) {
      b.sphere("Body", 0xb5772e, [0, 2.25, 0], [1.18, 1.1, 1.0]);
      b.sphere("Belly", 0xf7e3b8, [0, 1.92, 0.8], [0.68, 0.78, 0.36]);
      for (const s of [-1, 1]) {
        const side = s < 0 ? "Left" : "Right";
        b.sphere(`${side} ear`, 0xb5772e, [s * 0.84, 3.32, 0], [0.36, 0.36, 0.3]);
        b.sphere(`${side} inner ear`, 0xf2a7b8, [s * 0.84, 3.32, 0.24], [0.19, 0.19, 0.12]);
      }
      b.sphere("Muzzle", 0xf7e3b8, [0, 2.38, 0.92], [0.44, 0.32, 0.28]);
      b.sphere("Nose", 0x3a2110, [0, 2.52, 1.16], [0.16, 0.11, 0.09]);
      // Tiny mango-leaf hat, Bablu's signature.
      b.sphere("Leaf hat", 0x2f9e44, [0.18, 3.52, 0.1], [0.5, 0.16, 0.3], [0.2, 0, -0.35]);
      b.face({ eyeX: 0.38, eyeY: 2.92, eyeZ: 0.9, mouthY: 2.2, mouthZ: 1.14, cheekX: 0.72, mouthScale: 0.7 });
      b.limbs({ arm: 0xa56824, fist: 0xb5772e, leg: 0xa56824, shoe: 0x8a5518, armX: 1.45, fistX: 2.0, legX: 0.68 });
    },
  },
};

export const CHARACTER_IDS = Object.keys(builders);

/** Cast list for menus: [{id, label}] in display order. */
export function listCharacters() {
  return CHARACTER_IDS.map((id) => ({ id, label: builders[id].label }));
}

function makeBuilder(T, hero, parts) {
  const add = (name, geometry, color, pos, scale = [1, 1, 1], rot = [0, 0, 0]) => {
    const m = new T.Mesh(geometry, new T.MeshStandardMaterial({ color, roughness: 0.45 }));
    m.position.set(...pos);
    m.scale.set(...scale);
    m.rotation.set(...rot);
    m.name = name;
    hero.add(m);
    return (parts[name] = m);
  };
  const sphere = (name, color, pos, scale, rot) =>
    add(name, new T.SphereGeometry(1, 36, 26), color, pos, scale, rot);

  // Big friendly eyes, brows, rosy cheeks and a smile.
  const face = ({ eyeX = 0.33, eyeY, eyeZ, mouthY, mouthZ, cheekX = 0.62, mouthScale = 1 }) => {
    for (const [s, side] of [[-1, "Left"], [1, "Right"]]) {
      sphere(`${side} eye`, 0xffffff, [s * eyeX, eyeY, eyeZ], [0.23, 0.27, 0.15]);
      sphere(`${side} pupil`, 0x2a1000, [s * eyeX, eyeY - 0.02, eyeZ + 0.13], [0.1, 0.13, 0.06]);
      sphere(`${side} brow`, 0x3a2110, [s * (eyeX + 0.03), eyeY + 0.36, eyeZ + 0.05], [0.3, 0.06, 0.07], [0, 0, s * 0.25]);
      sphere(`${side} cheek`, 0xff9db0, [s * cheekX, mouthY + 0.08, mouthZ - 0.12], [0.17, 0.11, 0.06]);
    }
    // Half-torus turned so the arc is the bottom half: a smile.
    add("Mouth", new T.TorusGeometry(0.24, 0.05, 10, 28, Math.PI), 0x7a2a1a,
      [0, mouthY + 0.14, mouthZ], [mouthScale, mouthScale * 0.8, 1], [0, 0, Math.PI]);
  };

  const limbs = ({ arm, fist, leg, shoe, armX = 1.32, fistX = 1.88, legX = 0.62 }) => {
    for (const [s, side] of [[-1, "Left"], [1, "Right"]]) {
      sphere(`${side} arm`, arm, [s * armX, 2.25, 0], [0.58, 0.28, 0.28], [0, 0, s * -0.45]);
      sphere(`${side} fist`, fist, [s * fistX, 2.72, 0.3], [0.4, 0.4, 0.4]);
      sphere(`${side} leg`, leg, [s * legX, 1.0, 0], [0.3, 0.62, 0.3]);
      sphere(`${side} shoe`, shoe, [s * (legX + 0.12), 0.25, 0.22], [0.36, 0.25, 0.56]);
    }
  };

  return { T, add, sphere, face, limbs };
}

/**
 * Builds one character into the scene and returns its parts by name.
 * T defaults to the global THREE (browser); tests inject a stub.
 */
export function createCharacter(id, scene, T = globalThis.THREE) {
  const def = builders[id];
  if (!def) throw new Error(`Unknown character: ${id}. Try: ${CHARACTER_IDS.join(", ")}`);
  if (!T) throw new Error("THREE is not loaded yet");
  const hero = new T.Group();
  hero.name = def.label;
  scene.add(hero);
  const parts = { Hero: hero };
  def.build(makeBuilder(T, hero, parts));
  return parts;
}
