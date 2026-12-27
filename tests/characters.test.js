import test from "node:test";
import assert from "node:assert/strict";
import { CHARACTER_IDS, listCharacters, createCharacter } from "../src/characters.js";

// Minimal THREE stub: enough geometry/material/scene surface for the builders.
class Vec {
  set(x, y, z) { Object.assign(this, { x, y, z }); return this; }
}
class Obj {
  constructor() {
    this.children = [];
    this.position = new Vec();
    this.rotation = new Vec();
    this.scale = new Vec();
    this.name = "";
  }
  add(child) { this.children.push(child); return this; }
}
class Mesh extends Obj {
  constructor(geometry, material) {
    super();
    this.geometry = geometry;
    this.material = material;
  }
}
const geometry = (kind) => class { constructor(...args) { this.kind = kind; this.args = args; } };
const T = {
  Group: Obj,
  Mesh,
  MeshStandardMaterial: class { constructor(opts) { Object.assign(this, opts); } },
  SphereGeometry: geometry("sphere"),
  ConeGeometry: geometry("cone"),
  CylinderGeometry: geometry("cylinder"),
  TorusGeometry: geometry("torus"),
};
const scene = () => ({ added: [], add(o) { this.added.push(o); } });

// Parts the moves (actions.js) and editor rely on for every character.
const REQUIRED = ["Hero", "Body", "Mouth",
  "Left eye", "Right eye", "Left pupil", "Right pupil", "Left brow", "Right brow",
  "Left cheek", "Right cheek", "Left arm", "Right arm", "Left fist", "Right fist",
  "Left leg", "Right leg", "Left shoe", "Right shoe"];

test("registry lists the Phase 1 cast with unique ids and labels", () => {
  assert.deepEqual(CHARACTER_IDS,
    ["banana", "apple", "orange", "strawberry", "mango", "watermelon", "bablu"]);
  const list = listCharacters();
  assert.equal(new Set(list.map((c) => c.id)).size, list.length);
  for (const c of list) assert.ok(c.label.length > 0);
  assert.equal(list.find((c) => c.id === "banana").label, "Wizard Banana");
  assert.equal(list.find((c) => c.id === "bablu").label, "Bablu Mango Bear");
});

test("every character builds with the shared rig parts and joins the scene", () => {
  for (const id of CHARACTER_IDS) {
    const s = scene();
    const parts = createCharacter(id, s, T);
    for (const name of REQUIRED) assert.ok(parts[name], `${id} missing ${name}`);
    assert.equal(s.added[0], parts.Hero, `${id} hero added to scene`);
    assert.ok(parts.Hero.children.length >= REQUIRED.length - 1, `${id} has meshes`);
    for (const [name, part] of Object.entries(parts))
      if (name !== "Hero") assert.equal(part.name, name, `${id} part named ${name}`);
  }
});

test("signature extras: wizard hat, bear ears/belly, stripes, seeds, leaf", () => {
  const banana = createCharacter("banana", scene(), T);
  assert.ok(banana.Hat && banana["Hat brim"] && banana["Hat star"]);
  const bablu = createCharacter("bablu", scene(), T);
  assert.ok(bablu["Left ear"] && bablu.Belly && bablu.Muzzle && bablu["Leaf hat"]);
  const melon = createCharacter("watermelon", scene(), T);
  assert.ok(melon["Stripe 1"] && melon["Stripe 6"]);
  const berry = createCharacter("strawberry", scene(), T);
  assert.ok(berry["Seed 1"] && berry["Leaf 1"]);
  for (const id of ["apple", "orange", "mango"])
    assert.ok(createCharacter(id, scene(), T).Leaf, `${id} leaf`);
});

test("unknown character and missing THREE fail clearly", () => {
  assert.throws(() => createCharacter("dragon", scene(), T), /Unknown character: dragon/);
  assert.throws(() => createCharacter("apple", scene(), null), /THREE is not loaded/);
});
