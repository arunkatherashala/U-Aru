import { setKey } from "./timeline.js";
import { EXPRESSION_NAMES, expressionMove } from "./expressions.js";
import { MARTIAL_MOVES } from "./martial.js";
import { POWER_MOVES } from "./powers.js";

// Each step: [frame, dx, dy, dz, rx, ry, rz, dsx, dsy, dsz], offsets from
// the rest pose. Friendly, toddler-safe action only: nobody gets hurt.
const BODY_MOVES = {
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
  // Phase 2 body movements.
  dance: { length: 48, parts: {
    Hero: [[0,0,0,0,0,0,0],[6,-.3,.35,0,0,0,.18],[12,0,0,0,0,0,0],[18,.3,.35,0,0,0,-.18],[24,0,0,0,0,0,0],[30,-.3,.35,0,0,0,.18],[36,0,0,0,0,0,0],[42,.3,.35,0,0,0,-.18],[47,0,0,0,0,0,0]],
    "Left fist": [[0,0,0,0,0,0,0],[6,-.2,1.1,0,0,0,0],[18,.2,.2,0,0,0,0],[30,-.2,1.1,0,0,0,0],[47,0,0,0,0,0,0]],
    "Right fist": [[0,0,0,0,0,0,0],[6,-.2,.2,0,0,0,0],[18,.2,1.1,0,0,0,0],[30,-.2,.2,0,0,0,0],[42,.2,1.1,0,0,0,0],[47,0,0,0,0,0,0]],
    "Left shoe": [[0,0,0,0,0,0,0],[6,0,.4,.3,0,0,0],[18,0,0,0,0,0,0],[30,0,.4,.3,0,0,0],[47,0,0,0,0,0,0]],
    "Right shoe": [[0,0,0,0,0,0,0],[18,0,.4,.3,0,0,0],[30,0,0,0,0,0,0],[42,0,.4,.3,0,0,0],[47,0,0,0,0,0,0]] } },
  wave: { length: 36, parts: {
    "Right fist": [[0,0,0,0,0,0,0],[7,.5,1.6,.2,0,0,-.5],[13,.9,1.7,.2,0,0,.4],[19,.5,1.6,.2,0,0,-.5],[25,.9,1.7,.2,0,0,.4],[35,0,0,0,0,0,0]],
    "Right arm": [[0,0,0,0,0,0,0],[7,.3,.7,0,0,0,-.6],[25,.3,.7,0,0,0,-.6],[35,0,0,0,0,0,0]],
    Hero: [[0,0,0,0,0,0,0],[10,0,.12,0,0,0,-.06],[24,0,.12,0,0,0,.06],[35,0,0,0,0,0,0]] } },
  run: { length: 42, parts: {
    Hero: [[0,0,0,0,0,0,0],[7,0,.22,0,.22,0,.07],[14,0,0,0,.22,0,-.07],[21,0,.22,0,.22,0,.07],[28,0,0,0,.22,0,-.07],[35,0,.22,0,.22,0,.07],[41,0,0,0,0,0,0]],
    "Left shoe": [[0,0,0,0,0,0,0],[7,0,.55,-.7,-.6,0,0],[14,0,0,.5,.4,0,0],[21,0,.55,-.7,-.6,0,0],[28,0,0,.5,.4,0,0],[35,0,.55,-.7,-.6,0,0],[41,0,0,0,0,0,0]],
    "Right shoe": [[0,0,0,0,0,0,0],[7,0,0,.5,.4,0,0],[14,0,.55,-.7,-.6,0,0],[21,0,0,.5,.4,0,0],[28,0,.55,-.7,-.6,0,0],[35,0,0,.5,.4,0,0],[41,0,0,0,0,0,0]],
    "Left fist": [[0,0,0,0,0,0,0],[7,0,.2,-.8,0,0,0],[14,0,-.1,.8,0,0,0],[21,0,.2,-.8,0,0,0],[28,0,-.1,.8,0,0,0],[41,0,0,0,0,0,0]],
    "Right fist": [[0,0,0,0,0,0,0],[7,0,-.1,.8,0,0,0],[14,0,.2,-.8,0,0,0],[21,0,-.1,.8,0,0,0],[28,0,.2,-.8,0,0,0],[41,0,0,0,0,0,0]] } },
  bow: { length: 36, parts: {
    Hero: [[0,0,0,0,0,0,0],[12,0,-.45,.35,.75,0,0],[22,0,-.45,.35,.75,0,0],[35,0,0,0,0,0,0]],
    "Left fist": [[0,0,0,0,0,0,0],[12,.5,-.7,.5,0,0,0],[22,.5,-.7,.5,0,0,0],[35,0,0,0,0,0,0]],
    "Right fist": [[0,0,0,0,0,0,0],[12,-.5,-.7,.5,0,0,0],[22,-.5,-.7,.5,0,0,0],[35,0,0,0,0,0,0]] } },
  clap: { length: 36, parts: {
    "Left fist": [[0,0,0,0,0,0,0],[6,1.25,.1,1.1,0,0,0],[10,.55,.1,1.1,0,0,0],[15,1.25,.1,1.1,0,0,0],[19,.55,.1,1.1,0,0,0],[24,1.25,.1,1.1,0,0,0],[28,.55,.1,1.1,0,0,0],[35,0,0,0,0,0,0]],
    "Right fist": [[0,0,0,0,0,0,0],[6,-1.25,.1,1.1,0,0,0],[10,-.55,.1,1.1,0,0,0],[15,-1.25,.1,1.1,0,0,0],[19,-.55,.1,1.1,0,0,0],[24,-1.25,.1,1.1,0,0,0],[28,-.55,.1,1.1,0,0,0],[35,0,0,0,0,0,0]],
    Hero: [[0,0,0,0,0,0,0],[6,0,.18,0,0,0,0],[15,0,.18,0,0,0,0],[24,0,.18,0,0,0,0],[35,0,0,0,0,0,0]] } },
  wiggle: { length: 36, parts: {
    Hero: [[0,0,0,0,0,0,0],[5,-.18,.1,0,0,0,.22],[10,.18,.1,0,0,0,-.22],[15,-.18,.1,0,0,0,.22],[20,.18,.1,0,0,0,-.22],[25,-.18,.1,0,0,0,.22],[30,.18,.1,0,0,0,-.22],[35,0,0,0,0,0,0]],
    "Left fist": [[0,0,0,0,0,0,0],[10,-.3,.6,0,0,0,0],[20,.1,.9,0,0,0,0],[35,0,0,0,0,0,0]],
    "Right fist": [[0,0,0,0,0,0,0],[10,.3,.6,0,0,0,0],[20,-.1,.9,0,0,0,0],[35,0,0,0,0,0,0]] } },
};

export const MOVES = {
  ...BODY_MOVES,
  ...Object.fromEntries(EXPRESSION_NAMES.map((n) => [n, expressionMove(n)])),
  ...MARTIAL_MOVES,
  ...POWER_MOVES,
};
export const MOVE_NAMES = Object.keys(MOVES);
export const moveLength = (name) => MOVES[name]?.length ?? 0;

// Command words (English + a little Roman Telugu). Longer phrases win over
// the single words inside them ("flying kick" is not also "kick"). English
// words are boundary-anchored so "spinach"/"waveform" do not match; Telugu
// stems keep a trailing \w* so inflected forms ("eguru", "tirugu") still do.
const WORDS = {
  "flying-kick": /\bflying\s+kick\b|\begiri\s+kick\b/i,
  roundhouse: /\broundhouse\b|\bspin\s+kick\b|\btirigi\s+kick\b/i,
  landing: /\bsuperhero\s+landing\b|\blanding\s+pose\b|\bhero\s+landing\b/i,
  backflip: /\bback\s*flip\b|\bbackflip\b|\bvenakki\s+flip\b/i,
  chop: /\bkarate\s+chop\b|\bchop\b/i,
  block: /\bblock\b|\baapu\w*/i,
  sparkles: /\bsparkles?\b|\bmagic\s+wand\b|\bwand\b/i,
  blast: /\bpower\s+blast\b|\bblast\b|\bbeam\b/i,
  rainbow: /\brainbow(?:\s+(?:explosion|blast|burst))?\b|\bconfetti\b/i,
  shield: /\bshield\b|\bbubble\b/i,
  "fruit-rain": /\bfruit\s+rain\b|\bmango\s+rain\b|\bvarsham\b/i,
  powerup: /\bpower\s*up\b|\baura\b|\bglow(?:ing)?\b/i,
  jump: /\bjump(?:s|ing|ed)?\b|\begur\w*|\bdook\w*/i,
  punch: /\bpunch(?:es|ing|ed)?\b|\bguddu\w*/i,
  spin: /\bspin(?:s|ning)?\b|\btirug\w*/i,
  kick: /\bkick(?:s|ing|ed)?\b|\bthann\w*/i,
  smash: /\bsmash(?:es|ing|ed)?\b|\bpagul\w*/i,
  dance: /\bdanc(?:e|es|ing)\b|\baata\b|\baadu\w*/i,
  wave: /\bwav(?:e|es|ing)\b|\bcheyyi\s+oopu\b|\bhello\b/i,
  run: /\brun(?:s|ning)?\b|\bparugu\w*/i,
  bow: /\bbow(?:s|ing|ed)?\b|\bvangi\w*/i,
  clap: /\bclap(?:s|ping|ped)?\b|\bchappatlu\b/i,
  wiggle: /\bwiggl(?:e|es|ing)\b|\boonugu\w*/i,
  happy: /\bhappy\b|\bsantosham\b/i,
  surprised: /\bsurprised\b|\baascharyam\b|\bwow\b/i,
  laughing: /\blaugh(?:s|ing|ter)?\b|\bnavvu\w*/i,
  sleepy: /\bsleepy\b|\bnidra\b/i,
  determined: /\bdetermined\b|\btry\s+again\b|\bnever\s+give\s+up\b/i,
  love: /\blove\b|\bprema\b/i,
  blink: /\bblink(?:s|ing|ed)?\b/i,
};

/** Moves named in the text, in the order they are written, repeats kept. */
export function parse(text) {
  const found = [];
  for (const [name, re] of Object.entries(WORDS)) {
    const global = new RegExp(re.source, re.flags.includes("g") ? re.flags : re.flags + "g");
    for (const m of text.matchAll(global))
      found.push({ at: m.index, len: m[0].length, name, text: m[0].toLowerCase() });
  }
  found.sort((a, b) => a.at - b.at || b.len - a.len);
  const out = [];
  let covered = -1, prev = null;
  for (const f of found) {
    if (f.at < covered) continue; // inside a longer phrase already taken
    // Adjacent synonyms are one move ("shield bubble"), but a repeated
    // word is a repeat ("dance dance") and is kept.
    if (prev && f.name === prev.name && f.text !== prev.text && f.at - covered === 1) {
      covered = f.at + f.len;
      continue;
    }
    covered = f.at + f.len;
    prev = f;
    out.push(f.name);
  }
  return out;
}

/** Total frames the moves take (unknown names are skipped, not truncating). */
export function movesLength(moves) {
  let total = 0;
  for (const name of moves) total += MOVES[name]?.length ?? 0;
  return total;
}

/** Builds tracks for the moves, one after another. rest: {part: [9 numbers]}. */
export function build(moves, rest) {
  const tracks = {};
  let start = 0;
  for (const name of moves) {
    const move = MOVES[name];
    if (!move) continue;
    for (const [part, steps] of Object.entries(move.parts)) {
      if (!rest[part]) continue;
      for (const [f, ...d] of steps) {
        const v = rest[part].map((n, i) => n + (d[i] ?? 0));
        tracks[part] = setKey(tracks[part], start + f, v);
      }
    }
    start += move.length;
  }
  return tracks;
}

// Sound/effect cues per move: [{f, sound, effect, blast}] within the move.
const CUES = {
  jump: [{ f: 30, sound: "boing" }],
  punch: [{ f: 8, sound: "whoosh" }, { f: 22, sound: "whoosh" }],
  kick: [{ f: 10, sound: "whoosh", effect: "trail" }],
  smash: [{ f: 16, sound: "blast", effect: "rainbow", blast: true }],
  dance: [{ f: 6, sound: "cheer" }],
  wave: [{ f: 7, sound: "pop" }],
  run: [{ f: 7, sound: "whoosh" }],
  bow: [{ f: 12, sound: "sparkle" }],
  clap: [{ f: 6, sound: "pop" }, { f: 15, sound: "pop" }, { f: 24, sound: "pop" }],
  wiggle: [{ f: 5, sound: "boing" }],
  happy: [{ f: 9, sound: "sparkle" }],
  surprised: [{ f: 9, sound: "pop" }],
  laughing: [{ f: 9, sound: "cheer" }],
  sleepy: [{ f: 9, sound: "sparkle" }],
  determined: [{ f: 9, sound: "cheer" }],
  love: [{ f: 9, sound: "sparkle", effect: "sparkles" }],
  "flying-kick": [{ f: 18, sound: "whoosh", effect: "trail" }],
  roundhouse: [{ f: 16, sound: "whoosh", effect: "trail" }],
  chop: [{ f: 12, sound: "whoosh", effect: "trail" }],
  block: [{ f: 10, sound: "pop", effect: "shield" }],
  backflip: [{ f: 8, sound: "boing" }, { f: 34, sound: "pop" }],
  landing: [{ f: 20, sound: "blast", effect: "rainbow", blast: true }],
  sparkles: [{ f: 10, sound: "sparkle", effect: "sparkles" }],
  blast: [{ f: 14, sound: "blast", effect: "beam", blast: true }],
  rainbow: [{ f: 12, sound: "cheer", effect: "rainbow", blast: true }],
  shield: [{ f: 8, sound: "sparkle", effect: "shield" }],
  "fruit-rain": [{ f: 8, sound: "cheer", effect: "fruit-rain" }],
  powerup: [{ f: 8, sound: "sparkle", effect: "aura" }],
};

/** Rich cues (sound + effect) at absolute frames, matching build() timing. */
export function cues(moves) {
  const out = [];
  let start = 0;
  for (const name of moves) {
    if (!MOVES[name]) continue;
    for (const c of CUES[name] ?? [])
      out.push({ f: start + c.f, move: name, sound: c.sound ?? null, effect: c.effect ?? null, blast: !!c.blast });
    start += MOVES[name].length;
  }
  return out;
}

/** Impact moments as {f, blast}, matching the timing used by build(). */
export function events(moves) {
  return cues(moves)
    .filter((c) => ["jump", "punch", "kick", "smash"].includes(c.move))
    .map((c) => ({ f: c.f, blast: c.blast }));
}
