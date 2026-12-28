import { enableImport } from "./model.js";
import { createEditor } from "./editor.js";
import { sample, LENGTH, FPS } from "./timeline.js";
import { createEffects } from "./effects.js";
import { createSoundEngine } from "./sound.js";
import { build, cues, movesLength } from "./actions.js";
import { createCharacter, listCharacters } from "./characters.js";
import { applyExpression, listExpressions, blinkFactor, breathScale } from "./expressions.js";
import { createEnvironment, listEnvironments } from "./environments.js";
import { createCameraRig, listCameraMoves } from "./camera.js";
import { parseCommand } from "./sequence.js";
import { MOVIE, movieDuration, movieRemainingSeconds } from "./movie.js";

const T = window.THREE;
const $ = (id) => document.getElementById(id);
const canvas = $("view");
const renderer = new T.WebGLRenderer({ canvas, antialias: true });
renderer.setSize(540, 960, false);
const scene = new T.Scene();
const camera = new T.PerspectiveCamera(45, 9 / 16, 0.1, 100);
scene.add(camera); // so caption/title overlays can ride on the camera
const rig = createCameraRig(camera);
const hemi = new T.HemisphereLight(0xffffff, 0x443344, 0.8);
scene.add(hemi);
const sun = new T.DirectionalLight(0xffffff, 0.8);
sun.position.set(4, 8, 6);
scene.add(sun);

// --- Caption + title/end-card overlays drawn into the canvas (so they are
// included when recording), with the DOM caption kept for screen readers.
function textPlane(w, h) {
  const c = document.createElement("canvas");
  c.width = 512; c.height = Math.round(512 * h / w);
  const texture = new T.CanvasTexture(c);
  const mesh = new T.Mesh(new T.PlaneGeometry(w, h),
    new T.MeshBasicMaterial({ map: texture, transparent: true, depthTest: false }));
  mesh.renderOrder = 10;
  mesh.visible = false;
  camera.add(mesh);
  return { mesh, canvas: c, texture };
}
const captionPlane = textPlane(2.7, 0.85);
captionPlane.mesh.position.set(0, -1.85, -6);
const cardPlane = textPlane(2.85, 5.0);
cardPlane.mesh.position.set(0, 0, -6.1);

function drawCaption(text) {
  $("caption").textContent = text ?? "";
  const { canvas: c, texture, mesh } = captionPlane;
  const ctx = c.getContext("2d");
  ctx.clearRect(0, 0, c.width, c.height);
  mesh.visible = !!text;
  if (!text) return;
  ctx.font = "800 44px system-ui, sans-serif";
  ctx.textAlign = "center"; ctx.textBaseline = "middle";
  const words = text.split(/\s+/), lines = [];
  let line = "";
  for (const word of words) {
    if (ctx.measureText(`${line} ${word}`).width > c.width - 24 && line) { lines.push(line); line = word; }
    else line = line ? `${line} ${word}` : word;
  }
  lines.push(line);
  lines.slice(0, 3).forEach((l, i) => {
    const y = c.height / 2 + (i - (Math.min(lines.length, 3) - 1) / 2) * 50;
    ctx.lineWidth = 9; ctx.strokeStyle = "#6b3fd4";
    ctx.strokeText(l, c.width / 2, y);
    ctx.fillStyle = "#ffffff";
    ctx.fillText(l, c.width / 2, y);
  });
  texture.needsUpdate = true;
}

function drawCard(title, sub) {
  const { canvas: c, texture, mesh } = cardPlane;
  const ctx = c.getContext("2d");
  ctx.clearRect(0, 0, c.width, c.height);
  mesh.visible = !!title;
  if (!title) return;
  const grad = ctx.createRadialGradient(c.width / 2, c.height * 0.38, 40, c.width / 2, c.height / 2, c.height * 0.7);
  grad.addColorStop(0, "rgba(107,63,212,0.62)");
  grad.addColorStop(1, "rgba(21,22,26,0.9)");
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, c.width, c.height);
  ctx.textAlign = "center";
  ctx.font = "900 72px system-ui, sans-serif";
  ctx.lineWidth = 12; ctx.strokeStyle = "#e8232a";
  const words = title.split(/\s+/), lines = [];
  let line = "";
  for (const word of words) {
    if (ctx.measureText(`${line} ${word}`).width > c.width - 40 && line) { lines.push(line); line = word; }
    else line = line ? `${line} ${word}` : word;
  }
  lines.push(line);
  lines.forEach((l, i) => {
    const y = c.height * 0.4 + i * 82;
    ctx.strokeText(l, c.width / 2, y);
    ctx.fillStyle = "#ffd93b";
    ctx.fillText(l, c.width / 2, y);
  });
  if (sub) {
    ctx.font = "700 40px system-ui, sans-serif";
    ctx.lineWidth = 8; ctx.strokeStyle = "#6b3fd4";
    const y = c.height * 0.4 + lines.length * 82 + 36;
    ctx.strokeText(sub, c.width / 2, y);
    ctx.fillStyle = "#ffffff";
    ctx.fillText(sub, c.width / 2, y);
  }
  texture.needsUpdate = true;
}

// --- Character, environment, effects, sound state.
const parts = createCharacter("watermelon", scene);
const read = (o) => [...o.position.toArray(), o.rotation.x, o.rotation.y, o.rotation.z, ...o.scale.toArray()];
const write = (o, v) => {
  o.position.set(v[0], v[1], v[2]);
  o.rotation.set(v[3], v[4], v[5]);
  o.scale.set(v[6], v[7], v[8]);
};
let rest = Object.fromEntries(Object.entries(parts).map(([n, o]) => [n, read(o)]));
let characterId = "watermelon";
let environment = null;
const fx = createEffects(scene);
const sound = createSoundEngine();
let tracks = {}, cueList = [], last = 0, started = null, recorder = null;
let currentMoves = []; // last sequence played, so recording can restart it
let playLength = LENGTH; // frames in the current move sequence
let movie = null; // {sceneIndex, sceneStarted, movesFrames}

function setCharacter(id) {
  if (id === characterId && parts.Hero) return;
  const old = parts.Hero;
  scene.remove(old);
  old.traverse((o) => { o.geometry?.dispose(); o.material?.dispose(); });
  for (const name in parts) delete parts[name];
  Object.assign(parts, createCharacter(id, scene));
  characterId = id;
  rest = Object.fromEntries(Object.entries(parts).map(([n, o]) => [n, read(o)]));
  $("expression").value = "";
  $("character").value = id;
  editor?.refreshParts();
}

function setEnvironment(id) {
  if (environment?.id === id) return;
  environment?.dispose();
  environment = createEnvironment(id, scene);
  scene.background = new T.Color(environment.sky);
  scene.fog = new T.Fog(...environment.fog);
  hemi.color.set(environment.hemi[0]);
  hemi.groundColor.set(environment.hemi[1]);
  hemi.intensity = environment.hemi[2];
  sun.color.set(environment.sun);
  $("environment").value = id;
}

function playMoves(moves) {
  currentMoves = moves;
  for (const name in parts) write(parts[name], rest[name]);
  tracks = build(moves, rest);
  cueList = cues(moves);
  playLength = Math.max(1, movesLength(moves));
  $("frame").max = playLength - 1; // editor slider covers long sequences
  last = 0;
  started = performance.now();
}

function animate(text) {
  const plan = parseCommand(text);
  if (!plan.moves.length && !plan.environment && !plan.camera && !plan.character && !plan.caption)
    return ($("note").textContent = "Try: dance, flying kick, sparkles, magic forest, zoom in.");
  stopMovie();
  sound.resume();
  if (plan.character) setCharacter(plan.character);
  if (plan.environment) setEnvironment(plan.environment);
  if (plan.camera) rig.play(plan.camera);
  drawCard(null);
  drawCaption(plan.caption);
  if (plan.moves.length) playMoves(plan.moves);
  $("note").textContent = plan.moves.length
    ? `Playing: ${plan.moves.join(", ")}`
    : plan.caption ? `Caption: ${plan.caption}` : "Scene change";
}

$("form").onsubmit = (e) => { e.preventDefault(); animate($("ask").value); };
$("caption-form").onsubmit = (e) => {
  e.preventDefault();
  drawCaption($("caption-text").value.trim() || null);
};

// --- Pickers.
$("character").replaceChildren(...listCharacters().map((c) => new Option(c.label, c.id)));
$("character").value = characterId;
$("character").onchange = () => {
  stopMovie();
  setCharacter($("character").value);
  tracks = {}; cueList = []; started = null;
  $("note").textContent = `Character: ${parts.Hero.name}`;
};
$("expression").replaceChildren(new Option("Normal face", ""),
  ...listExpressions().map((c) => new Option(c.label, c.id)));
function setExpression(name) {
  applyExpression(parts, rest, name, write);
  // Remember the expression's eye scale so auto-blink multiplies it.
  for (const side of ["Left", "Right"]) {
    if (parts[`${side} eye`]) parts[`${side} eye`].userData.baseY = parts[`${side} eye`].scale.y;
    if (parts[`${side} pupil`]) parts[`${side} pupil`].userData.baseY = parts[`${side} pupil`].scale.y;
  }
}
$("expression").onchange = () => {
  const name = $("expression").value;
  if (name) setExpression(name);
  else for (const n in parts) write(parts[n], rest[n]);
  if (name) sound.play(name === "laughing" ? "cheer" : "sparkle");
};
$("environment").replaceChildren(...listEnvironments().map((c) => new Option(c.label, c.id)));
$("environment").onchange = () => setEnvironment($("environment").value);
$("camera").replaceChildren(...listCameraMoves().map((c) => new Option(c.label, c.id)));
$("camera-go").onclick = () => rig.play($("camera").value);
setEnvironment("magic-forest");

// --- Sound controls.
$("music").onclick = () => {
  if (sound.musicOn) { sound.stopMusic(); $("music").textContent = "Music: off"; }
  else { sound.startMusic(); $("music").textContent = "Music: on"; }
};
$("mute").onclick = () => {
  sound.setMuted(!sound.muted);
  $("mute").textContent = sound.muted ? "Unmute" : "Mute";
};
$("volume").oninput = () => sound.setVolume(Number($("volume").value) / 100);
sound.setVolume(0.8);

// --- Phase 7 movie player: scenes play end-to-end, moves loop per scene.
function startScene(index, now) {
  const sceneDef = MOVIE.scenes[index];
  setCharacter(sceneDef.character);
  setEnvironment(sceneDef.environment);
  rig.play(sceneDef.camera, Math.min(4000, sceneDef.duration * 1000), now);
  playMoves(sceneDef.moves);
  setExpression(sceneDef.expression);
  drawCaption(sceneDef.caption);
  if (sceneDef.type === "title") drawCard(MOVIE.title, MOVIE.subtitle);
  else if (sceneDef.type === "end") drawCard("ClickNMix", "Fun + Magic + Motivation");
  else drawCard(null);
  movie = { sceneIndex: index, sceneStarted: now, movesFrames: playLength };
  $("note").textContent = `🎬 ${MOVIE.title} — scene ${index + 1}/${MOVIE.scenes.length}: ${sceneDef.id}`;
}
function stopMovie() {
  if (!movie) return;
  movie = null;
  $("movie").textContent = "▶ Bablu Movie (3–5 min)";
}
$("movie").onclick = () => {
  if (movie) { stopMovie(); started = null; drawCard(null); drawCaption(null); return; }
  sound.resume();
  if (!sound.musicOn) $("music").click();
  $("movie").textContent = "⏹ Stop movie";
  startScene(0, performance.now());
  $("note").textContent = `🎬 ${MOVIE.title} (${Math.round(movieDuration() / 60 * 10) / 10} min)`;
};

// --- Recording (canvas + generated sound, captions included).
let recordTimer = null, downloadUrl = null;

function stopRecording() {
  if (recorder?.state === "recording") recorder.stop();
}
$("stop-record").onclick = stopRecording;

$("save").onclick = () => {
  sound.resume();
  if (recorder?.state === "recording") return;
  const type = ["video/mp4", "video/webm"].find((t) => window.MediaRecorder?.isTypeSupported(t));
  if (!type) return ($("note").textContent = "This browser cannot record video.");
  // Restart the current sequence so the whole thing is captured, and size
  // the recording to what will actually play (movie: time remaining).
  let seconds;
  if (movie) {
    seconds = movieRemainingSeconds(
      MOVIE.scenes, movie.sceneIndex, (performance.now() - movie.sceneStarted) / 1000);
  } else {
    if (currentMoves.length) playMoves(currentMoves);
    else if (started === null) animate($("ask").value);
    seconds = playLength / FPS;
  }
  const chunks = [];
  const stream = canvas.captureStream(FPS);
  // Clone the audio track: stopping our clone on cleanup must not kill the
  // sound engine's shared destination track for later recordings.
  sound.stream?.getAudioTracks().forEach((t) => stream.addTrack(t.clone()));
  recorder = new MediaRecorder(stream, {
    mimeType: type,
    videoBitsPerSecond: 2_500_000, // 540x960 @ 30fps; bounds file/memory size
    audioBitsPerSecond: 128_000,
  });
  const cleanup = () => {
    clearTimeout(recordTimer);
    recordTimer = null;
    stream.getTracks().forEach((t) => t.stop());
    $("stop-record").hidden = true;
    recorder = null;
  };
  recorder.ondataavailable = (e) => { if (e.data.size) chunks.push(e.data); };
  let failed = false;
  recorder.onerror = (e) => {
    failed = true;
    cleanup();
    $("note").textContent = `Recording failed: ${e.error?.message ?? "unknown error"}`;
  };
  recorder.onstop = () => {
    if (failed) return; // onerror already reported and cleaned up
    cleanup();
    if (!chunks.length) return ($("note").textContent = "Recording was empty — try again.");
    if (downloadUrl) URL.revokeObjectURL(downloadUrl);
    downloadUrl = URL.createObjectURL(new Blob(chunks, { type }));
    const a = $("download");
    a.href = downloadUrl;
    a.download = `clicknmix.${type.includes("mp4") ? "mp4" : "webm"}`;
    a.hidden = false;
    $("note").textContent = "Video ready — tap Download video.";
  };
  recorder.start(1000); // 1s timeslices: chunks arrive during recording
  $("stop-record").hidden = false;
  recordTimer = setTimeout(stopRecording, Math.max(1, seconds) * 1000);
  $("note").textContent = `Recording ${Math.round(seconds)}s… tap Stop recording to finish early.`;
};

const editor = createEditor({
  parts, read, write,
  getTracks: () => tracks,
  pause: () => { started = null; stopMovie(); },
  play: (frame) => (started = started === null ? performance.now() - (frame / FPS) * 1000 : null),
});

enableImport(() => parts.Hero);

renderer.setAnimationLoop(() => {
  const now = performance.now();
  if (movie) {
    const sceneDef = MOVIE.scenes[movie.sceneIndex];
    if ((now - movie.sceneStarted) / 1000 >= sceneDef.duration) {
      if (movie.sceneIndex + 1 < MOVIE.scenes.length) startScene(movie.sceneIndex + 1, now);
      else { stopMovie(); started = null; $("note").textContent = "🎬 Movie finished! The end."; }
    }
  }
  if (started !== null) {
    const frame = (((now - started) / 1000) * FPS) % playLength;
    for (const [name, track] of Object.entries(tracks))
      if (track.length && parts[name]) write(parts[name], sample(track, frame));
    if (frame < last) last = 0;
    for (const c of cueList)
      if (c.f > last && c.f <= frame) {
        if (c.sound) sound.play(c.sound);
        if (c.effect) fx.fire(c.effect);
      }
    last = frame;
    editor.show(Math.round(frame));
  }
  // Idle life: auto-blink + gentle breathing (Phase 2), applied after tracks.
  const t = now / 1000, blink = blinkFactor(t);
  for (const side of ["Left", "Right"]) {
    const eye = parts[`${side} eye`], pupil = parts[`${side} pupil`];
    if (eye && rest[`${side} eye`]) eye.scale.y = (eye.userData.baseY ?? rest[`${side} eye`][7]) * blink;
    if (pupil && rest[`${side} pupil`]) pupil.scale.y = (pupil.userData.baseY ?? rest[`${side} pupil`][7]) * blink;
  }
  if (parts.Hero && started === null) {
    const b = breathScale(t);
    parts.Hero.scale.set(b, b, b);
  } else if (parts.Hero && !tracks.Hero) {
    parts.Hero.scale.set(1, 1, 1);
  }
  rig.update(now);
  fx.update(now);
  renderer.render(scene, camera);
});
