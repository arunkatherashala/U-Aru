import test from "node:test";
import assert from "node:assert/strict";
import { ENVIRONMENT_IDS, listEnvironments, parseEnvironment, createEnvironment } from "../src/environments.js";
import { CAMERA_NAMES, cameraPose, parseCamera, BASE_POSE } from "../src/camera.js";
import { SOUND_NAMES, MUSIC_CHORDS, musicNote } from "../src/sound.js";
import { EFFECT_NAMES, createEffects } from "../src/effects.js";
import { parseCommand, parseCharacter } from "../src/sequence.js";
import { MOVIE, movieDuration, validateMovie } from "../src/movie.js";

// Minimal THREE stub covering environments + effects.
class Vec { set(x, y, z) { Object.assign(this, { x, y, z }); return this; } setScalar(s) { return this.set(s, s, s); } }
class Obj {
  constructor() { this.children = []; this.position = new Vec(); this.rotation = new Vec(); this.scale = new Vec(); this.visible = true; }
  add(c) { this.children.push(c); return this; }
  traverse(fn) { fn(this); this.children.forEach((c) => c.traverse?.(fn)); }
}
class Mesh extends Obj { constructor(geometry, material) { super(); this.geometry = geometry; this.material = material; } }
const geo = (kind) => class { constructor(...args) { this.kind = kind; this.args = args; } dispose() {} };
const T = {
  Group: Obj, Mesh,
  MeshStandardMaterial: class { constructor(o) { Object.assign(this, o); } dispose() {} },
  MeshBasicMaterial: class { constructor(o) { Object.assign(this, o); this.color = { set() {} }; } dispose() {} },
  SphereGeometry: geo("sphere"), ConeGeometry: geo("cone"), CylinderGeometry: geo("cylinder"),
  TorusGeometry: geo("torus"), BoxGeometry: geo("box"), CircleGeometry: geo("circle"),
};
const scene = () => ({ added: [], add(o) { this.added.push(o); }, remove(o) { this.added = this.added.filter((x) => x !== o); } });

test("environments: registry, parse, every scene builds props", () => {
  assert.deepEqual(ENVIRONMENT_IDS, ["magic-forest", "fruit-city", "candy-clouds", "underwater", "stage"]);
  assert.equal(listEnvironments().length, 5);
  assert.equal(parseEnvironment("dance in the magic forest"), "magic-forest");
  assert.equal(parseEnvironment("underwater party"), "underwater");
  assert.equal(parseEnvironment("just dance"), null);
  for (const id of ENVIRONMENT_IDS) {
    const s = scene();
    const env = createEnvironment(id, s, T);
    assert.equal(env.id, id);
    assert.ok(env.group.children.length >= 15, `${id} has props`);
    assert.ok(env.sky && env.fog.length === 3);
    env.dispose();
    assert.equal(s.added.length, 0);
  }
  assert.throws(() => createEnvironment("moon", scene(), T), /Unknown environment/);
});

test("camera: poses interpolate, orbit returns, shake is gentle", () => {
  assert.ok(CAMERA_NAMES.includes("close-up"));
  assert.equal(parseCamera("zoom in and dance"), "zoom-in");
  assert.equal(parseCamera("close up please"), "close-up");
  const start = cameraPose("zoom-in", 0);
  assert.deepEqual(start.pos, BASE_POSE.pos);
  const end = cameraPose("zoom-in", 1);
  assert.ok(end.pos[2] < BASE_POSE.pos[2], "zoom-in moves closer");
  const orb = cameraPose("orbit", 1);
  assert.ok(Math.abs(orb.pos[0] - BASE_POSE.pos[0]) < 0.01, "orbit completes the circle");
  for (let t = 0; t <= 1; t += 0.05) {
    const p = cameraPose("shake", t);
    assert.ok(Math.abs(p.pos[0] - BASE_POSE.pos[0]) <= 0.17, "shake stays gentle");
  }
  assert.throws(() => cameraPose("drone", 0.5), /Unknown camera/);
});

test("sound: names and music loop notes are valid", () => {
  assert.deepEqual(SOUND_NAMES, ["boing", "pop", "sparkle", "whoosh", "cheer", "blast", "hit"]);
  assert.equal(MUSIC_CHORDS.length, 4);
  for (let step = 0; step < 64; step++) {
    const f = musicNote(step);
    assert.ok(f > 150 && f < 600, `step ${step} frequency ${f}`);
  }
  assert.equal(musicNote(0), MUSIC_CHORDS[0][0]);
  assert.equal(musicNote(32), musicNote(0)); // loop repeats every 4 bars
});

test("effects: every effect fires and updates without error", () => {
  const s = scene();
  const fx = createEffects(s, T);
  for (const name of EFFECT_NAMES) fx.fire(name);
  fx.update(1000);
  fx.update(1200);
  fx.update(4000); // everything expires cleanly
  assert.ok(fx.group.children.length > 200);
});

test("sequence: one line plans character, place, camera, moves, caption", () => {
  const plan = parseCommand('Bablu in magic forest, zoom in, dance, happy "Yummy mango!"');
  assert.equal(plan.character, "bablu");
  assert.equal(plan.environment, "magic-forest");
  assert.equal(plan.camera, "zoom-in");
  assert.deepEqual(plan.moves, ["dance", "happy"]);
  assert.equal(plan.caption, "Yummy mango!");
  assert.equal(parseCharacter("mango bear runs"), "bablu");
  assert.equal(parseCharacter("mango hero"), "mango");
  assert.equal(parseCharacter("mango rain"), null); // a power, not a character switch
  assert.deepEqual(parseCommand("jump"), {
    character: null, environment: null, camera: null, moves: ["jump"], caption: null,
  });
});

test("movie: Bablu script is valid and runs 3-5 minutes", () => {
  assert.deepEqual(validateMovie(), []);
  const total = movieDuration();
  assert.ok(total >= 180 && total <= 300, `duration ${total}s`);
  assert.equal(MOVIE.scenes[0].type, "title");
  assert.equal(MOVIE.scenes.at(-1).type, "end");
  assert.ok(MOVIE.scenes.length >= 12);
  // Every phase is used somewhere in the movie.
  const moves = new Set(MOVIE.scenes.flatMap((s) => s.moves));
  for (const m of ["dance", "flying-kick", "backflip", "sparkles", "rainbow", "fruit-rain", "shield", "powerup"])
    assert.ok(moves.has(m), `movie uses ${m}`);
  const envs = new Set(MOVIE.scenes.map((s) => s.environment));
  assert.equal(envs.size, 5, "movie visits every environment");
  // Broken scripts are reported, not silently played.
  const broken = structuredClone(MOVIE);
  broken.scenes[1].character = "dragon";
  broken.scenes[2].duration = 0;
  assert.ok(validateMovie(broken).length >= 2);
});
