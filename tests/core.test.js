import test from "node:test";
import assert from "node:assert/strict";
import { sample, setKey, removeKey, LENGTH } from "../src/timeline.js";
import { parse, build, events } from "../src/actions.js";

const rest = Object.fromEntries(["Hero", "Left fist", "Right fist", "Right shoe"].map((n) => [n, [0,0,0,0,0,0,1,1,1]]));

test("sample interpolates and clamps", () => {
  const t = [{ f: 0, v: [0] }, { f: 10, v: [10] }];
  assert.deepEqual(sample(t, 5), [5]);
  assert.deepEqual(sample(t, 50), [10]);
  assert.equal(sample([], 1), null);
});

test("keys are replaced, sorted and removed", () => {
  let t = setKey(setKey([], 9, [1]), 2, [2]);
  t = setKey(t, 9, [3]);
  assert.deepEqual(t.map((k) => [k.f, k.v[0]]), [[2, 2], [9, 3]]);
  assert.equal(removeKey(t, 2).length, 1);
});

test("parse keeps the written order", () => {
  assert.deepEqual(parse("kick then jump"), ["kick", "jump"]);
  assert.deepEqual(parse("dance"), ["dance"]); // Phase 2 body move
  assert.deepEqual(parse("hello there"), ["wave"]);
  // Longer phrases win: "flying kick" is one move, not flying-kick + kick.
  assert.deepEqual(parse("flying kick then dance"), ["flying-kick", "dance"]);
  assert.deepEqual(parse("spin kick"), ["roundhouse"]);
  assert.deepEqual(parse("power blast and fruit rain"), ["blast", "fruit-rain"]);
});

test("build keeps every key inside the timeline and keeps scale", () => {
  const tracks = build(["jump", "punch", "spin", "kick", "jump"], rest);
  for (const track of Object.values(tracks))
    for (const k of track) {
      assert.ok(k.f < LENGTH);
      assert.deepEqual(k.v.slice(6), [1, 1, 1]);
    }
});

test("events line up with moves and stop at the timeline end", () => {
  assert.deepEqual(events(["jump", "smash"]), [{ f: 30, blast: false }, { f: 52, blast: true }]);
  assert.ok(events(Array(20).fill("punch")).every((e) => e.f < LENGTH));
});
