import { LENGTH, setKey } from "./timeline.js";

// Each step: [frame, dx, dy, dz, rx, ry, rz], offsets from the rest pose.
const MOVES = {
  jump: { length: 36, parts: { Hero: [[0,0,0,0,0,0,0],[9,0,-.25,0,0,0,0],[20,0,2,0,0,0,0],[30,0,-.2,0,0,0,0],[35,0,0,0,0,0,0]] } },
  punch: { length: 30, parts: {
    "Left fist": [[0,0,0,0,0,0,0],[8,.9,-.4,2,0,0,0],[15,0,0,0,0,0,0]],
    "Right fist": [[0,0,0,0,0,0,0],[14,0,0,0,0,0,0],[22,-.9,-.4,2,0,0,0],[29,0,0,0,0,0,0]] } },
  spin: { length: 30, parts: { Hero: [[0,0,0,0,0,0,0],[29,0,0,0,0,6.283,0]] } },
  kick: { length: 24, parts: { "Right shoe": [[0,0,0,0,0,0,0],[10,.3,1.2,1.4,-1,0,0],[23,0,0,0,0,0,0]] } },
  smash: { length: 30, hit: 16, parts: {
    Hero: [[0,0,0,0,0,0,0],[8,0,1.2,0,0,0,0],[16,0,-.3,0,0,0,0],[29,0,0,0,0,0,0]],
    "Left fist": [[0,0,0,0,0,0,0],[8,.3,.8,0,0,0,0],[16,.9,-2,1,0,0,0],[29,0,0,0,0,0,0]],
    "Right fist": [[0,0,0,0,0,0,0],[8,-.3,.8,0,0,0,0],[16,-.9,-2,1,0,0,0],[29,0,0,0,0,0,0]] } },
};
const WORDS = { jump: /jump|egur|dook/i, punch: /punch|guddu/i, spin: /spin|tirug/i, kick: /kick|thann/i, smash: /smash|blast|pagul/i };

/** Moves named in the text, in the order they are written. */
export function parse(text) {
  return Object.entries(WORDS)
    .map(([name, re]) => [text.search(re), name])
    .filter(([at]) => at >= 0)
    .sort((a, b) => a[0] - b[0])
    .map(([, name]) => name);
}

/** Builds tracks for the moves, one after another. rest: {part: [9 numbers]}. */
export function build(moves, rest) {
  const tracks = {};
  let start = 0;
  for (const name of moves) {
    const move = MOVES[name];
    if (start + move.length > LENGTH) break;
    for (const [part, steps] of Object.entries(move.parts)) {
      for (const [f, ...d] of steps) {
        const v = rest[part].map((n, i) => n + (d[i] ?? 0));
        tracks[part] = setKey(tracks[part], start + f, v);
      }
    }
    start += move.length;
  }
  return tracks;
}

/** Impact moments as {f, blast}, matching the timing used by build(). */
export function events(moves) {
  const hits = { punch: [8, 22], kick: [10], jump: [30], smash: [MOVES.smash.hit], spin: [] };
  const out = [];
  let start = 0;
  for (const name of moves) {
    if (start + MOVES[name].length > LENGTH) break;
    for (const f of hits[name]) out.push({ f: start + f, blast: name === "smash" });
    start += MOVES[name].length;
  }
  return out;
}
