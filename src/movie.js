// Phase 7: "Bablu Mango Bear — The Magic Mango Chase", a built-in original
// 3-5 minute movie. Scenes are plain data so Sai can edit them: each scene
// names a character, environment, camera move, expression, moves, caption
// and duration in seconds. The app plays them end-to-end (Movie button).

import { CHARACTER_IDS } from "./characters.js";
import { MOVE_NAMES, movesLength } from "./actions.js";
import { FPS } from "./timeline.js";
import { EXPRESSION_NAMES } from "./expressions.js";
import { ENVIRONMENT_IDS } from "./environments.js";
import { CAMERA_NAMES } from "./camera.js";

export const MOVIE = {
  title: "Bablu Mango Bear",
  subtitle: "The Magic Mango Chase",
  scenes: [
    { id: "title", type: "title", duration: 6, character: "bablu", environment: "magic-forest",
      camera: "zoom-in", expression: "happy", moves: ["wave", "dance"],
      caption: "Bablu Mango Bear — The Magic Mango Chase!" },
    { id: "morning", duration: 20, character: "bablu", environment: "magic-forest",
      camera: "pan-right", expression: "sleepy", moves: ["wiggle", "wave", "happy"],
      caption: "Good morning! Bablu wakes up in the magic forest." },
    { id: "hungry", duration: 20, character: "bablu", environment: "magic-forest",
      camera: "close-up", expression: "surprised", moves: ["run", "surprised", "run"],
      caption: "Yummy mango smell! Bablu is hungry for mangoes!" },
    { id: "banana", duration: 22, character: "banana", environment: "magic-forest",
      camera: "zoom-in", expression: "happy", moves: ["sparkles", "wave", "dance"],
      caption: "Wizard Banana waves his magic wand. Sparkles everywhere!" },
    { id: "chase1", duration: 24, character: "bablu", environment: "magic-forest",
      camera: "pan-left", expression: "determined", moves: ["run", "jump", "run", "flying-kick"],
      caption: "Run run Mango Bear! The magic mango is rolling away!" },
    { id: "strawberry", duration: 20, character: "strawberry", environment: "candy-clouds",
      camera: "orbit", expression: "laughing", moves: ["dance", "spin", "clap"],
      caption: "Strawberry dances on candy clouds. Come and play, Bablu!" },
    { id: "city", duration: 22, character: "bablu", environment: "fruit-city",
      camera: "pan-right", expression: "determined", moves: ["run", "backflip", "run", "landing"],
      caption: "Through Fruit City! Flip, run, superhero landing!" },
    { id: "apple-orange", duration: 20, character: "apple", environment: "fruit-city",
      camera: "zoom-in", expression: "happy", moves: ["wave", "clap", "dance"],
      caption: "Apple and Orange cheer: You can do it, Bablu!" },
    { id: "underwater", duration: 22, character: "orange", environment: "underwater",
      camera: "orbit", expression: "surprised", moves: ["wiggle", "spin", "shield"],
      caption: "Splash! An underwater party with a bubble shield!" },
    { id: "watermelon", duration: 20, character: "watermelon", environment: "underwater",
      camera: "close-up", expression: "determined", moves: ["powerup", "blast", "rainbow"],
      caption: "Watermelon power! Rainbow blast of happiness!" },
    { id: "mango-tree", duration: 24, character: "mango", environment: "magic-forest",
      camera: "zoom-out", expression: "love", moves: ["sparkles", "fruit-rain", "dance"],
      caption: "The Magic Mango Tree! Mango rain for everyone!" },
    { id: "share", duration: 22, character: "bablu", environment: "magic-forest",
      camera: "close-up", expression: "love", moves: ["bow", "clap", "happy", "dance"],
      caption: "Bablu shares every mango. Sharing is caring!" },
    { id: "stage", duration: 24, character: "banana", environment: "stage",
      camera: "orbit", expression: "laughing", moves: ["dance", "roundhouse", "rainbow", "clap"],
      caption: "Fruit dance party on the magic stage!" },
    { id: "finale", duration: 20, character: "bablu", environment: "stage",
      camera: "zoom-in", expression: "happy", moves: ["dance", "jump", "wave", "bow"],
      caption: "Never give up, try again, you can do it!" },
    { id: "end", type: "end", duration: 8, character: "bablu", environment: "stage",
      camera: "reset", expression: "love", moves: ["wave"],
      caption: "ClickNMix — Fun + Magic + Motivation. Subscribe!" },
  ],
};

export const movieDuration = (movie = MOVIE) =>
  movie.scenes.reduce((sum, s) => sum + s.duration, 0);

/** Seconds of movie left from a scene, given seconds already spent in it. */
export function movieRemainingSeconds(scenes, sceneIndex, elapsedInScene = 0) {
  const rest = scenes.slice(sceneIndex).reduce((sum, s) => sum + s.duration, 0);
  return Math.max(0, rest - Math.max(0, elapsedInScene));
}

/** Returns a list of problems with the script ([] means it is playable). */
export function validateMovie(movie = MOVIE) {
  const errors = [];
  if (!movie.title) errors.push("movie has no title");
  if (!movie.scenes?.length) errors.push("movie has no scenes");
  const ids = new Set();
  for (const scene of movie.scenes ?? []) {
    const where = `scene ${scene.id ?? "?"}`;
    if (!scene.id) errors.push(`${where}: missing id`);
    if (ids.has(scene.id)) errors.push(`${where}: duplicate id`);
    ids.add(scene.id);
    if (!(scene.duration > 0)) errors.push(`${where}: duration must be positive`);
    if (!CHARACTER_IDS.includes(scene.character)) errors.push(`${where}: unknown character ${scene.character}`);
    if (!ENVIRONMENT_IDS.includes(scene.environment)) errors.push(`${where}: unknown environment ${scene.environment}`);
    if (!CAMERA_NAMES.includes(scene.camera)) errors.push(`${where}: unknown camera ${scene.camera}`);
    if (!EXPRESSION_NAMES.includes(scene.expression)) errors.push(`${where}: unknown expression ${scene.expression}`);
    if (!scene.moves?.length) errors.push(`${where}: no moves`);
    for (const move of scene.moves ?? [])
      if (!MOVE_NAMES.includes(move)) errors.push(`${where}: unknown move ${move}`);
    // Every move must be able to finish before the scene ends; otherwise
    // the tail moves would silently never play.
    const movesSeconds = movesLength(scene.moves ?? []) / FPS;
    if (scene.duration > 0 && movesSeconds > scene.duration)
      errors.push(`${where}: moves need ${movesSeconds}s but scene is ${scene.duration}s (tail moves would not play)`);
    if (!scene.caption) errors.push(`${where}: missing caption`);
  }
  const total = movieDuration(movie);
  if (total < 180 || total > 300)
    errors.push(`total duration ${total}s is outside 3-5 minutes (180-300s)`);
  return errors;
}
