const T = window.THREE;

export function createBlast(scene) {
  const bits = Array.from({ length: 70 }, (_, i) => {
    const m = new T.Mesh(new T.SphereGeometry(0.09, 8, 6), new T.MeshBasicMaterial({ color: i % 2 ? 0xffb020 : 0xff4422 }));
    m.visible = false;
    scene.add(m);
    return m;
  });
  let from = null;
  return {
    fire() {
      from = performance.now();
    },
    update() {
      if (from === null) return;
      const t = (performance.now() - from) / 1000;
      bits.forEach((m, i) => {
        const angle = i * 2.4, speed = 2 + (i % 7) * 0.5;
        const y = (3 + (i % 5)) * t - 6 * t * t;
        m.visible = y > 0;
        m.position.set(Math.cos(angle) * speed * t, y, 1 + Math.sin(angle) * speed * t);
      });
      if (t > 1.2) from = null;
    },
  };
}

export function createSound() {
  const audio = new AudioContext();
  const out = audio.createMediaStreamDestination();
  return {
    stream: out.stream,
    resume: () => audio.resume(),
    hit(big) {
      const now = audio.currentTime, len = big ? 0.6 : 0.18;
      const osc = audio.createOscillator(), gain = audio.createGain();
      osc.frequency.setValueAtTime(big ? 110 : 180, now);
      osc.frequency.exponentialRampToValueAtTime(35, now + len);
      gain.gain.setValueAtTime(0.8, now);
      gain.gain.exponentialRampToValueAtTime(0.001, now + len);
      osc.connect(gain);
      gain.connect(audio.destination);
      gain.connect(out);
      osc.start(now);
      osc.stop(now + len);
    },
  };
}
