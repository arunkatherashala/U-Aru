// Pure animation data: no DOM, no three.js, so it can be unit tested.
// Default timeline length (editor slider start value). Sequences may run
// longer than this; nothing truncates at LENGTH any more.
export const LENGTH = 120;
export const FPS = 30;
const ease = (r) => r * r * (3 - 2 * r);

/** Value of a sorted keyframe track [{f, v:[numbers]}] at frame f. */
export function sample(track, f) {
  if (!track?.length) return null;
  let a = track[0], b = track[track.length - 1];
  for (const k of track) {
    if (k.f <= f) a = k;
    if (k.f >= f) { b = k; break; }
  }
  const r = a.f === b.f ? 0 : ease(Math.min(1, Math.max(0, (f - a.f) / (b.f - a.f))));
  return a.v.map((n, i) => n + (b.v[i] - n) * r);
}

/** Returns a new track with the key added or replaced. */
export function setKey(track = [], f, v) {
  const frame = Math.max(0, Math.round(f));
  return [...track.filter((k) => k.f !== frame), { f: frame, v: [...v] }].sort((a, b) => a.f - b.f);
}

export const removeKey = (track = [], f) => track.filter((k) => k.f !== Math.round(f));
