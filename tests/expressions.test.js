import test from "node:test";
import assert from "node:assert/strict";
import { EXPRESSION_NAMES, expressionMove, applyExpression, blinkFactor, breathScale, FACE_PARTS } from "../src/expressions.js";
import { MOVES, MOVE_NAMES, parse, build, cues } from "../src/actions.js";
import { MARTIAL_NAMES } from "../src/martial.js";
import { POWER_NAMES } from "../src/powers.js";

const rest = Object.fromEntries(
  ["Hero", "Left fist", "Right fist", "Left arm", "Right arm", "Left shoe", "Right shoe", ...FACE_PARTS]
    .map((n) => [n, [0, 0, 0, 0, 0, 0, 1, 1, 1]]));

test("expressions: registry, move shape, unknown fails", () => {
  assert.deepEqual(EXPRESSION_NAMES,
    ["happy", "surprised", "laughing", "sleepy", "determined", "love", "blink"]);
  for (const name of EXPRESSION_NAMES) {
    const move = expressionMove(name);
    assert.equal(move.length, 36);
    assert.ok(move.parts.Mouth || name === "blink");
    for (const steps of Object.values(move.parts)) {
      assert.deepEqual(steps[0].slice(1), [0, 0, 0, 0, 0, 0, 0, 0, 0]); // starts neutral
      assert.deepEqual(steps.at(-1).slice(1), [0, 0, 0, 0, 0, 0, 0, 0, 0]); // ends neutral
    }
  }
  assert.throws(() => expressionMove("angry"), /Unknown expression/);
});

test("applyExpression holds the face and resets previous expression", () => {
  const written = {};
  const parts = Object.fromEntries(Object.keys(rest).map((n) => [n, { name: n }]));
  const write = (part, v) => (written[part.name] = v);
  applyExpression(parts, rest, "surprised", write);
  assert.ok(written.Mouth[7] > 1.5, "surprised mouth grows tall (O shape)");
  assert.ok(written["Left brow"][1] > 0.2, "brows rise");
  applyExpression(parts, rest, "sleepy", write);
  assert.ok(written["Left eye"][7] < 0.85, "sleepy eyes droop");
  assert.deepEqual(written["Left brow"].slice(0, 2), [0, -0.1], "brows reset then droop");
});

test("blink and breathing are gentle and bounded", () => {
  for (let t = 0; t < 10; t += 0.05) {
    assert.ok(blinkFactor(t) >= 0.1 && blinkFactor(t) <= 1);
    assert.ok(Math.abs(breathScale(t) - 1) <= 0.012);
  }
  assert.equal(blinkFactor(1.5), 1); // eyes open between blinks
});

test("phase 2-4 moves all build tracks and parse from words", () => {
  for (const name of ["dance", "wave", "run", "bow", "clap", "wiggle", ...MARTIAL_NAMES, ...POWER_NAMES]) {
    assert.ok(MOVES[name], `${name} exists`);
    const tracks = build([name], rest);
    assert.ok(Object.keys(tracks).length >= 1, `${name} builds tracks`);
    for (const track of Object.values(tracks))
      for (const k of track) assert.ok(k.f < MOVES[name].length, `${name} keys inside move`);
  }
  assert.deepEqual(parse("dance, wave, clap"), ["dance", "wave", "clap"]);
  assert.deepEqual(parse("happy then laughing"), ["happy", "laughing"]);
  assert.deepEqual(parse("backflip, superhero landing"), ["backflip", "landing"]);
  assert.deepEqual(parse("magic wand, shield bubble, power up"), ["sparkles", "shield", "powerup"]);
  assert.ok(MOVE_NAMES.length >= 30);
});

test("cues pair moves with sounds and effects", () => {
  const c = cues(["sparkles", "landing"]);
  assert.equal(c[0].effect, "sparkles");
  assert.equal(c[0].sound, "sparkle");
  assert.equal(c[1].blast, true);
  assert.ok(c[1].f > c[0].f);
});
