// Phase 6 editing: one instruction line can sequence everything —
// environment, camera, moves/expressions/powers and a caption.
// Example: magic forest, zoom in, dance, happy "Yummy yummy banana!"

import { parse } from "./actions.js";
import { parseEnvironment } from "./environments.js";
import { parseCamera } from "./camera.js";
import { CHARACTER_IDS } from "./characters.js";

const CHARACTER_WORDS = {
  banana: /wizard\s*banana|\bbanana\b/i,
  apple: /\bapple\b/i,
  orange: /\borange\b/i,
  strawberry: /strawberry/i,
  mango: /\bmango\b(?!\s*(bear|rain|song))/i,
  watermelon: /watermelon/i,
  bablu: /bablu|mango\s*bear|\bbear\b/i,
};

/** Character named in the text, or null. */
export function parseCharacter(text) {
  let best = null;
  for (const [id, re] of Object.entries(CHARACTER_WORDS)) {
    const m = re.exec(text);
    if (m && (!best || m.index < best.at)) best = { id, at: m.index };
  }
  return best && CHARACTER_IDS.includes(best.id) ? best.id : null;
}

/**
 * Parses a full instruction into a scene plan:
 * {character, environment, camera, moves, caption} — nulls when not named.
 * Caption is the text inside quotes, if any.
 */
export function parseCommand(text) {
  const quoted = /"([^"]+)"/.exec(text) || /'([^']+)'/.exec(text);
  const command = quoted ? text.replace(quoted[0], " ") : text; // caption words are not commands
  return {
    character: parseCharacter(command),
    environment: parseEnvironment(command),
    camera: parseCamera(command),
    moves: parse(command),
    caption: quoted ? quoted[1].trim() : null,
  };
}
