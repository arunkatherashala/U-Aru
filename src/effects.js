// Phase 3/4 visual effects: motion trails, magic sparkles, rainbow confetti
// explosion, shield bubble, fruit rain, power-up aura and a friendly beam.
// All kid-safe and colorful. THREE is injectable for tests.

export const EFFECT_NAMES = ["sparkles", "rainbow", "shield", "fruit-rain", "aura", "beam", "trail"];
export const RAINBOW = [0xff4757, 0xff8a00, 0xffd93b, 0x2ed573, 0x1e90ff, 0x7d4fe0, 0xff6b9d];
export const FRUIT_COLORS = [0xffd93b, 0xe8232a, 0xff8a00, 0xf43a5a, 0xffb020, 0x79c11f, 0x9b59d0];

const rand = (seed) => {
  // Deterministic pseudo-random so effects look the same every run.
  let s = seed;
  return () => ((s = (s * 16807) % 2147483647) / 2147483647);
};

export function createEffects(scene, T = globalThis.THREE) {
  if (!T) throw new Error("THREE is not loaded yet");
  const group = new T.Group();
  group.name = "Effects";
  scene.add(group);
  const sphereGeo = new T.SphereGeometry(0.09, 8, 6);
  const boxGeo = new T.BoxGeometry(0.16, 0.05, 0.02);

  // Particle pool shared by sparkles / rainbow / fruit rain / trail.
  const particles = Array.from({ length: 220 }, (_, i) => {
    const m = new T.Mesh(i % 3 ? sphereGeo : boxGeo,
      new T.MeshBasicMaterial({ color: RAINBOW[i % RAINBOW.length], transparent: true }));
    m.visible = false;
    group.add(m);
    return { mesh: m, vel: [0, 0, 0], life: 0, maxLife: 1, gravity: 0, spin: 0, bounce: false };
  });
  let cursor = 0;
  const spawn = (count, setup) => {
    for (let n = 0; n < count; n++) {
      const p = particles[cursor++ % particles.length];
      setup(p, n);
      p.mesh.visible = true;
      p.mesh.material.opacity = 1;
    }
  };

  // Shield bubble + aura: translucent spheres around the hero.
  const bubble = new T.Mesh(new T.SphereGeometry(2.1, 28, 20),
    new T.MeshBasicMaterial({ color: 0x7fd4ff, transparent: true, opacity: 0, depthWrite: false }));
  bubble.position.set(0, 2.3, 0);
  bubble.visible = false;
  group.add(bubble);
  const aura = new T.Mesh(new T.SphereGeometry(1.9, 28, 20),
    new T.MeshBasicMaterial({ color: 0xffd93b, transparent: true, opacity: 0, depthWrite: false }));
  aura.position.set(0, 2.3, 0);
  aura.visible = false;
  group.add(aura);
  const auraRing = new T.Mesh(new T.TorusGeometry(1.7, 0.07, 10, 44),
    new T.MeshBasicMaterial({ color: 0xff8a00, transparent: true, opacity: 0 }));
  auraRing.position.set(0, 0.35, 0);
  auraRing.rotation.x = Math.PI / 2;
  auraRing.visible = false;
  group.add(auraRing);

  // Friendly rainbow beam: a glowing cylinder fired forward (+z).
  const beam = new T.Mesh(new T.CylinderGeometry(0.42, 0.42, 7, 18),
    new T.MeshBasicMaterial({ color: 0xff6b9d, transparent: true, opacity: 0, depthWrite: false }));
  beam.rotation.x = Math.PI / 2;
  beam.position.set(0, 2.6, 4.6);
  beam.visible = false;
  group.add(beam);

  const timers = {}; // effect name -> seconds remaining
  const fire = (name, origin = [0, 2.6, 0.8]) => {
    const r = rand(1234 + name.length * 777 + cursor);
    if (name === "sparkles") {
      timers.sparkles = 1.6;
      spawn(70, (p) => {
        const a = r() * Math.PI * 2, rad = 0.4 + r() * 1.5;
        p.mesh.position.set(origin[0] + Math.cos(a) * rad, origin[1] + r() * 1.8 - 0.4, origin[2] + Math.sin(a) * rad * 0.6);
        p.vel = [(r() - 0.5) * 0.7, 0.7 + r() * 1.1, (r() - 0.5) * 0.7];
        p.life = p.maxLife = 0.9 + r() * 0.9;
        p.gravity = -0.6; p.spin = 4 + r() * 6; p.bounce = false;
        p.mesh.material.color?.set?.(RAINBOW[Math.floor(r() * RAINBOW.length)]);
        p.mesh.scale.setScalar?.(0.7 + r() * 0.9);
      });
    } else if (name === "rainbow") {
      timers.rainbow = 1.8;
      spawn(130, (p) => {
        const a = r() * Math.PI * 2, speed = 1.6 + r() * 3.4;
        p.mesh.position.set(origin[0], Math.max(0.4, origin[1] - 1.6), origin[2]);
        p.vel = [Math.cos(a) * speed, 3.2 + r() * 4.2, Math.sin(a) * speed * 0.7];
        p.life = p.maxLife = 1.1 + r() * 0.8;
        p.gravity = 7.5; p.spin = 6 + r() * 10; p.bounce = true;
        p.mesh.material.color?.set?.(RAINBOW[Math.floor(r() * RAINBOW.length)]);
        p.mesh.scale.setScalar?.(0.9 + r() * 1.1);
      });
    } else if (name === "fruit-rain") {
      timers["fruit-rain"] = 2.4;
      spawn(80, (p) => {
        p.mesh.position.set((r() - 0.5) * 7, 6.5 + r() * 3.5, (r() - 0.5) * 3.5);
        p.vel = [(r() - 0.5) * 0.5, -1.2 - r() * 1.4, 0];
        p.life = p.maxLife = 2.2 + r();
        p.gravity = 2.2; p.spin = 2 + r() * 4; p.bounce = true;
        p.mesh.material.color?.set?.(FRUIT_COLORS[Math.floor(r() * FRUIT_COLORS.length)]);
        p.mesh.scale.setScalar?.(1.7 + r() * 1.3); // chunky mini fruits
      });
    } else if (name === "trail") {
      timers.trail = 0.7;
      spawn(42, (p, i) => {
        // Speed lines streaking past the hero.
        const side = i % 2 ? 1 : -1;
        p.mesh.position.set(side * (1 + r() * 1.6), 0.8 + r() * 3.4, origin[2] + r() * 1.5);
        p.vel = [side * (2.5 + r() * 3), (r() - 0.5) * 1.2, 2 + r() * 2];
        p.life = p.maxLife = 0.35 + r() * 0.3;
        p.gravity = 0; p.spin = 0; p.bounce = false;
        p.mesh.material.color?.set?.(0xffffff);
        p.mesh.scale.set?.(3.2, 0.5, 0.5);
      });
    } else if (name === "shield") {
      timers.shield = 2.2;
      bubble.visible = true;
    } else if (name === "aura") {
      timers.aura = 2.6;
      aura.visible = auraRing.visible = true;
    } else if (name === "beam") {
      timers.beam = 1.1;
      beam.visible = true;
      spawn(50, (p) => {
        p.mesh.position.set((r() - 0.5) * 0.9, 2.6 + (r() - 0.5) * 0.9, 1.4 + r() * 5.5);
        p.vel = [(r() - 0.5) * 1.4, (r() - 0.5) * 1.4, 3.5 + r() * 3];
        p.life = p.maxLife = 0.5 + r() * 0.5;
        p.gravity = 0; p.spin = 5; p.bounce = false;
        p.mesh.material.color?.set?.(RAINBOW[Math.floor(r() * RAINBOW.length)]);
        p.mesh.scale.setScalar?.(0.8 + r());
      });
    }
  };

  let last = null;
  const update = (now = performance.now()) => {
    const dt = last === null ? 0.016 : Math.min(0.05, (now - last) / 1000);
    last = now;
    for (const p of particles) {
      if (p.life <= 0) continue;
      p.life -= dt;
      if (p.life <= 0) { p.mesh.visible = false; continue; }
      p.vel[1] -= p.gravity * dt;
      const pos = p.mesh.position;
      pos.x += p.vel[0] * dt; pos.y += p.vel[1] * dt; pos.z += p.vel[2] * dt;
      if (p.bounce && pos.y < 0.12 && p.vel[1] < 0) { pos.y = 0.12; p.vel[1] *= -0.45; }
      p.mesh.rotation.z += p.spin * dt;
      p.mesh.material.opacity = Math.min(1, (p.life / p.maxLife) * 1.6);
    }
    for (const name of Object.keys(timers)) if (timers[name] > 0) timers[name] -= dt;
    if (bubble.visible) {
      const t = Math.max(0, timers.shield ?? 0);
      bubble.material.opacity = Math.min(0.32, t * 0.35) * (0.85 + Math.sin(now / 160) * 0.15);
      const s = 1 + Math.sin(now / 240) * 0.03;
      bubble.scale.set?.(s, s, s);
      if (t <= 0) bubble.visible = false;
    }
    if (aura.visible) {
      const t = Math.max(0, timers.aura ?? 0);
      aura.material.opacity = Math.min(0.3, t * 0.3) * (0.8 + Math.sin(now / 120) * 0.2);
      auraRing.material.opacity = Math.min(0.9, t);
      auraRing.rotation.z += dt * 2.4;
      const s = 1 + Math.sin(now / 180) * 0.06;
      aura.scale.set?.(s, s * 1.08, s);
      if (t <= 0) aura.visible = auraRing.visible = false;
    }
    if (beam.visible) {
      const t = Math.max(0, timers.beam ?? 0);
      beam.material.opacity = Math.min(0.75, t * 1.4);
      beam.material.color?.set?.(RAINBOW[Math.floor(now / 140) % RAINBOW.length]);
      const s = 1 + Math.sin(now / 60) * 0.18;
      beam.scale.set?.(s, 1, s);
      if (t <= 0) beam.visible = false;
    }
  };

  return { fire, update, group };
}

/** Back-compat: the original smash blast, now a rainbow confetti burst. */
export function createBlast(scene, T) {
  const fx = createEffects(scene, T);
  return { fire: () => fx.fire("rainbow"), update: (now) => fx.update(now) };
}
