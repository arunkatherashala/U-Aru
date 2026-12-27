// Phase 5: cinematic camera moves. cameraPose() is pure (testable);
// createCameraRig() animates a real THREE camera between poses.

export const BASE_POSE = { pos: [4, 4, 12], look: [0, 2.3, 0] };

const DEFS = {
  "zoom-in": { label: "Zoom in", to: { pos: [1.6, 3.2, 7], look: [0, 2.4, 0] } },
  "zoom-out": { label: "Zoom out", to: { pos: [6.5, 6, 17], look: [0, 2.2, 0] } },
  "pan-left": { label: "Pan left", to: { pos: [-4.5, 4, 12], look: [0, 2.3, 0] } },
  "pan-right": { label: "Pan right", to: { pos: [7.5, 4, 10.5], look: [0, 2.3, 0] } },
  orbit: { label: "Orbit", orbit: true },
  shake: { label: "Gentle shake", shake: true },
  "close-up": { label: "Close-up", to: { pos: [0.7, 2.9, 4.6], look: [0, 2.6, 0] } },
  reset: { label: "Reset camera", to: BASE_POSE },
};

export const CAMERA_NAMES = Object.keys(DEFS);
export const listCameraMoves = () =>
  CAMERA_NAMES.map((id) => ({ id, label: DEFS[id].label }));

const WORDS = {
  "close-up": /close\s*up/i,
  "zoom-in": /zoom\s*in/i,
  "zoom-out": /zoom\s*out/i,
  "pan-left": /pan\s*left|camera\s*left/i,
  "pan-right": /pan\s*right|camera\s*right/i,
  orbit: /orbit|camera\s*round/i,
  shake: /camera\s*shake|shake\s*camera/i,
  reset: /reset\s*camera|normal\s*camera/i,
};

/** Camera move named in the text, or null. */
export function parseCamera(text) {
  let best = null;
  for (const [id, re] of Object.entries(WORDS)) {
    const m = re.exec(text);
    if (m && (!best || m.index < best.at)) best = { id, at: m.index };
  }
  return best?.id ?? null;
}

const ease = (r) => r * r * (3 - 2 * r);
const mix = (a, b, r) => a.map((n, i) => n + (b[i] - n) * r);

/**
 * Camera pose at progress t (0..1) of a move, starting from `from` pose.
 * Returns {pos:[x,y,z], look:[x,y,z]}.
 */
export function cameraPose(name, t, from = BASE_POSE) {
  const def = DEFS[name];
  if (!def) throw new Error(`Unknown camera move: ${name}`);
  const r = Math.min(1, Math.max(0, t));
  if (def.orbit) {
    const a = Math.atan2(from.pos[0], from.pos[2]) + r * Math.PI * 2;
    const rad = Math.hypot(from.pos[0], from.pos[2]);
    return { pos: [Math.sin(a) * rad, from.pos[1] + Math.sin(r * Math.PI) * 1.2, Math.cos(a) * rad], look: [...from.look] };
  }
  if (def.shake) {
    const amp = Math.sin(r * Math.PI) * 0.16; // gentle, fades in and out
    return {
      pos: [from.pos[0] + Math.sin(r * 55) * amp, from.pos[1] + Math.cos(r * 47) * amp, from.pos[2]],
      look: [...from.look],
    };
  }
  const e = ease(r);
  return { pos: mix(from.pos, def.to.pos, e), look: mix(from.look, def.to.look, e) };
}

/** Animates a THREE camera; call update(now) every frame. */
export function createCameraRig(camera) {
  let current = { pos: [...BASE_POSE.pos], look: [...BASE_POSE.look] };
  let anim = null; // {name, from, started, duration}
  const apply = (pose) => {
    current = pose;
    camera.position.set(...pose.pos);
    camera.lookAt(...pose.look);
  };
  apply(current);
  return {
    play(name, durationMs = 2400, now = performance.now()) {
      if (!DEFS[name]) throw new Error(`Unknown camera move: ${name}`);
      anim = { name, from: current, started: now, duration: durationMs };
    },
    update(now = performance.now()) {
      if (!anim) return;
      const t = (now - anim.started) / anim.duration;
      apply(cameraPose(anim.name, t, anim.from));
      if (t >= 1) anim = null;
    },
    reset() {
      anim = null;
      apply({ pos: [...BASE_POSE.pos], look: [...BASE_POSE.look] });
    },
    get pose() { return current; },
    get moving() { return anim !== null; },
  };
}
