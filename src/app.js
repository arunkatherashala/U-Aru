import { enableImport } from "./model.js";
import { createEditor } from "./editor.js";
import { sample, LENGTH, FPS } from "./timeline.js";
import { createBlast, createSound } from "./effects.js";
import { parse, build, events } from "./actions.js";
import { createCharacter, listCharacters } from "./characters.js";

const T = window.THREE;
const $ = (id) => document.getElementById(id);
const canvas = $("view");
const renderer = new T.WebGLRenderer({ canvas, antialias: true });
renderer.setSize(540, 960, false);
const scene = new T.Scene();
scene.background = new T.Color(0x2a1b3d);
const camera = new T.PerspectiveCamera(45, 9 / 16, 0.1, 100);
camera.position.set(4, 4, 12);
camera.lookAt(0, 2.3, 0);
scene.add(new T.HemisphereLight(0xffffff, 0x443344, 0.8));
const sun = new T.DirectionalLight(0xffffff, 0.8);
sun.position.set(4, 8, 6);
scene.add(sun, new T.GridHelper(20, 20, 0x886699, 0x554466));

const parts = createCharacter("watermelon", scene);
const read = (o) => [...o.position.toArray(), o.rotation.x, o.rotation.y, o.rotation.z, ...o.scale.toArray()];
const write = (o, v) => {
  o.position.set(v[0], v[1], v[2]);
  o.rotation.set(v[3], v[4], v[5]);
  o.scale.set(v[6], v[7], v[8]);
};
let rest = Object.fromEntries(Object.entries(parts).map(([n, o]) => [n, read(o)]));

const blast = createBlast(scene);
const sound = createSound();
let tracks = {}, hits = [], last = 0, started = null, recorder = null;

function animate(text) {
  const moves = parse(text);
  if (!moves.length) return ($("note").textContent = "Try: jump, punch, spin, kick.");
  for (const name in parts) write(parts[name], rest[name]);
  tracks = build(moves, rest);
  hits = events(moves);
  last = 0;
  sound.resume();
  started = performance.now();
  $("note").textContent = `Playing: ${moves.join(", ")}`;
}

$("form").onsubmit = (e) => {
  e.preventDefault();
  animate($("ask").value);
};

$("save").onclick = () => {
  sound.resume();
  if (recorder?.state === "recording") return;
  const type = ["video/mp4", "video/webm"].find((t) => window.MediaRecorder?.isTypeSupported(t));
  if (!type) return ($("note").textContent = "This browser cannot record video.");
  const chunks = [];
  const stream = canvas.captureStream(FPS);
  sound.stream.getAudioTracks().forEach((t) => stream.addTrack(t));
  recorder = new MediaRecorder(stream, { mimeType: type });
  recorder.ondataavailable = (e) => chunks.push(e.data);
  recorder.onstop = () => {
    const a = $("download");
    a.href = URL.createObjectURL(new Blob(chunks, { type }));
    a.download = `clicknmix.${type.includes("mp4") ? "mp4" : "webm"}`;
    a.hidden = false;
  };
  started = performance.now();
  last = 0;
  recorder.start();
  setTimeout(() => recorder.stop(), (LENGTH / FPS) * 1000);
};

const editor = createEditor({
  parts, read, write,
  getTracks: () => tracks,
  pause: () => (started = null),
  play: (frame) => (started = started === null ? performance.now() - (frame / FPS) * 1000 : null),
});

// Character picker: swap the cast member, keeping the same parts object
// so the editor, moves and recording keep working unchanged.
$("character").replaceChildren(...listCharacters().map((c) => new Option(c.label, c.id)));
$("character").value = "watermelon";
$("character").onchange = () => {
  const old = parts.Hero;
  scene.remove(old);
  old.traverse((o) => {
    o.geometry?.dispose();
    o.material?.dispose();
  });
  for (const name in parts) delete parts[name];
  Object.assign(parts, createCharacter($("character").value, scene));
  rest = Object.fromEntries(Object.entries(parts).map(([n, o]) => [n, read(o)]));
  tracks = {};
  hits = [];
  started = null;
  editor.refreshParts();
  $("note").textContent = `Character: ${parts.Hero.name}`;
};

enableImport(() => parts.Hero);

renderer.setAnimationLoop(() => {
  if (started !== null) {
    const frame = (((performance.now() - started) / 1000) * FPS) % LENGTH;
    for (const [name, track] of Object.entries(tracks)) if (track.length) write(parts[name], sample(track, frame));
    if (frame < last) last = 0;
    for (const h of hits)
      if (h.f > last && h.f <= frame) {
        sound.hit(h.blast);
        if (h.blast) blast.fire();
      }
    last = frame;
    editor.show(frame);
    blast.update();
  }
  renderer.render(scene, camera);
});
