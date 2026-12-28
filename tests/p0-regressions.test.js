import test from "node:test";
import assert from "node:assert/strict";
import { parse, build, cues, movesLength, moveLength } from "../src/actions.js";
import { parseEnvironment } from "../src/environments.js";
import { parseCommand } from "../src/sequence.js";
import { MOVIE, validateMovie, movieRemainingSeconds } from "../src/movie.js";
import { FPS } from "../src/timeline.js";

// Every part any move can touch, at rest pose.
const rest = new Proxy({}, { get: () => [0,0,0,0,0,0,1,1,1] });

test("P0: long sequences are not truncated at 120 frames", () => {
  const moves = ["run", "backflip", "run", "landing"]; // city scene, 180f
  assert.equal(movesLength(moves), moves.reduce((s, m) => s + moveLength(m), 0));
  assert.ok(movesLength(moves) > 120);
  // The tail move (landing) produces cues and keyframes past frame 120.
  assert.ok(cues(moves).some((c) => c.move === "landing" && c.f > 120));
  const tracks = build(moves, rest);
  assert.ok(Object.values(tracks).flat().some((k) => k.f > 120));
});

test("P0: every Bablu movie scene's moves actually play", () => {
  for (const scene of MOVIE.scenes) {
    const total = scene.moves.reduce((s, m) => s + moveLength(m), 0);
    assert.equal(movesLength(scene.moves), total, `${scene.id}: moves truncated`);
    assert.ok(total <= scene.duration * FPS, `${scene.id}: moves outlast scene`);
    // Last move starts before the sequence ends (it is not dropped).
    const lastStart = total - moveLength(scene.moves.at(-1));
    const tracks = build(scene.moves, rest);
    assert.ok(
      Object.values(tracks).flat().some((k) => k.f >= lastStart),
      `${scene.id}: last move ${scene.moves.at(-1)} never plays`);
  }
  assert.deepEqual(validateMovie(), []);
});

test("P0: validateMovie fails when scene moves cannot finish in the scene", () => {
  const broken = structuredClone(MOVIE);
  const city = broken.scenes.find((s) => s.id === "city");
  city.duration = 2; // moves need 6s; total stays within 3-5 minutes
  const errors = validateMovie(broken);
  assert.ok(errors.some((e) => e.includes("city")), JSON.stringify(errors));
});

test("P0: parser keeps repeated moves in order", () => {
  assert.deepEqual(parse("dance dance jump jump"), ["dance", "dance", "jump", "jump"]);
  assert.deepEqual(parse("spin kick kick"), ["roundhouse", "kick"]);
  assert.deepEqual(parse("kick, flying kick, kick"), ["kick", "flying-kick", "kick"]);
});

test("P0: parser ignores substrings inside other words", () => {
  assert.deepEqual(parse("spinach and waveform hello"), ["wave"]); // hello only
  assert.deepEqual(parse("spinach waveform"), []);
  assert.equal(parseEnvironment("search the sea and dance"), "underwater"); // real "sea"
  assert.equal(parseEnvironment("search for mangoes"), null); // no "sea" in "search"
  assert.equal(parseEnvironment("season of mangoes"), null);
});

test("P0: caption apostrophes do not break the command", () => {
  const plan = parseCommand("Bablu's mango, dance 'hi'");
  assert.equal(plan.caption, "hi");
  assert.deepEqual(plan.moves, ["dance"]);
  const plan2 = parseCommand(`dance "Bablu's mango!"`);
  assert.equal(plan2.caption, "Bablu's mango!");
  assert.deepEqual(plan2.moves, ["dance"]);
});

test("P0: caption-only command is a valid plan", () => {
  const plan = parseCommand('"Hello!"');
  assert.equal(plan.caption, "Hello!");
  assert.deepEqual(plan.moves, []);
});

test("P0: movie recording duration is the time remaining, not the full movie", () => {
  const total = MOVIE.scenes.reduce((s, x) => s + x.duration, 0);
  assert.equal(movieRemainingSeconds(MOVIE.scenes, 0, 0), total);
  // Halfway through scene 0: remaining drops by the elapsed part only.
  assert.equal(movieRemainingSeconds(MOVIE.scenes, 0, 3), total - 3);
  // Last scene, 5s in: only its remaining 3s are left.
  assert.equal(movieRemainingSeconds(MOVIE.scenes, MOVIE.scenes.length - 1, 5), 3);
  assert.equal(movieRemainingSeconds(MOVIE.scenes, MOVIE.scenes.length - 1, 99), 0);
});
