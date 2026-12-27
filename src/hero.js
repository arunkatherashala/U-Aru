const T = window.THREE;

/** Builds the watermelon hero and returns its parts by name. */
export function createHero(scene) {
  const hero = new T.Group();
  scene.add(hero);
  const parts = { Hero: hero };
  const add = (name, color, pos, scale) => {
    const m = new T.Mesh(new T.SphereGeometry(1, 40, 28), new T.MeshStandardMaterial({ color, roughness: 0.4 }));
    m.position.set(...pos);
    m.scale.set(...scale);
    m.name = name;
    hero.add(m);
    return (parts[name] = m);
  };
  const c = document.createElement("canvas");
  c.width = 512; c.height = 256;
  const g = c.getContext("2d");
  g.fillStyle = "#79c11f"; g.fillRect(0, 0, 512, 256);
  g.strokeStyle = "#22660f"; g.lineWidth = 18;
  for (let i = 0; i < 12; i++) {
    g.beginPath();
    for (let y = 0; y <= 256; y += 16) g.lineTo(i * 43 + 20 + Math.sin(y / 14) * 7, y);
    g.stroke();
  }
  add("Body", 0xffffff, [0, 2.3, 0], [1.1, 1.05, 1.05]).material.map = new T.CanvasTexture(c);
  for (const [s, side] of [[-1, "Left"], [1, "Right"]]) {
    add(`${side} eye`, 0xffffff, [s * 0.33, 2.55, 0.94], [0.23, 0.26, 0.15]);
    add(`${side} pupil`, 0x2a1000, [s * 0.31, 2.53, 1.08], [0.1, 0.12, 0.06]);
    add(`${side} brow`, 0x080808, [s * 0.36, 2.9, 1], [0.33, 0.07, 0.08]).rotation.z = s * 0.4;
    add(`${side} arm`, 0x5fa818, [s * 1.35, 2.25, 0], [0.6, 0.3, 0.3]);
    add(`${side} fist`, 0x79c11f, [s * 1.9, 2.75, 0.3], [0.42, 0.42, 0.42]);
    add(`${side} leg`, 0x5fa818, [s * 0.65, 1, 0], [0.32, 0.65, 0.32]);
    add(`${side} shoe`, 0xd81414, [s * 0.75, 0.25, 0.2], [0.36, 0.25, 0.55]);
  }
  add("Mouth", 0x150505, [0, 1.98, 1], [0.36, 0.2, 0.12]);
  return parts;
}
