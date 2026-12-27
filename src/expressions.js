// Phase 2: facial expressions. Pure data + helpers (no DOM/three), so the
// same definitions drive keyframe tracks (actions.js), the expression
// picker and movie scenes (applyExpression), and unit tests.
//
// Each expression is a set of offsets from the rest pose per face part:
// [dx, dy, dz, rx, ry, rz, dsx, dsy, dsz] — the same step format moves use.

const zero = [0, 0, 0, 0, 0, 0, 0, 0, 0];
const off = (dx = 0, dy = 0, dz = 0, rx = 0, ry = 0, rz = 0, dsx = 0, dsy = 0, dsz = 0) =>
  [dx, dy, dz, rx, ry, rz, dsx, dsy, dsz];

export const FACE_PARTS = ["Mouth",
  "Left eye", "Right eye", "Left pupil", "Right pupil",
  "Left brow", "Right brow", "Left cheek", "Right cheek"];

export const EXPRESSIONS = {
  happy: {
    label: "Happy",
    parts: {
      Mouth: off(0, 0.05, 0, 0, 0, 0, 0.35, 0.3, 0),
      "Left cheek": off(0, 0.06, 0, 0, 0, 0, 0.08, 0.05, 0),
      "Right cheek": off(0, 0.06, 0, 0, 0, 0, 0.08, 0.05, 0),
      "Left brow": off(0, 0.08), "Right brow": off(0, 0.08),
    },
  },
  surprised: {
    label: "Surprised",
    parts: {
      // Mouth shrinks sideways and grows tall: a round "Ooo!" mouth.
      Mouth: off(0, -0.05, 0, 0, 0, 0, -0.55, 0.65, 0),
      "Left eye": off(0, 0, 0, 0, 0, 0, 0.08, 0.1, 0),
      "Right eye": off(0, 0, 0, 0, 0, 0, 0.08, 0.1, 0),
      "Left pupil": off(0, 0.04, 0, 0, 0, 0, -0.03, -0.03, 0),
      "Right pupil": off(0, 0.04, 0, 0, 0, 0, -0.03, -0.03, 0),
      "Left brow": off(0, 0.22), "Right brow": off(0, 0.22),
      Hero: off(0, 0.12),
    },
  },
  laughing: {
    label: "Laughing",
    parts: {
      Mouth: off(0, 0.02, 0, 0, 0, 0, 0.55, 0.55, 0),
      // Eyes squeeze shut with joy.
      "Left eye": off(0, 0, 0, 0, 0, 0, 0.05, -0.19, 0),
      "Right eye": off(0, 0, 0, 0, 0, 0, 0.05, -0.19, 0),
      "Left pupil": off(0, 0, 0, 0, 0, 0, 0, -0.1, 0),
      "Right pupil": off(0, 0, 0, 0, 0, 0, 0, -0.1, 0),
      "Left cheek": off(0, 0.1, 0, 0, 0, 0, 0.12, 0.08, 0),
      "Right cheek": off(0, 0.1, 0, 0, 0, 0, 0.12, 0.08, 0),
      "Left brow": off(0, 0.12), "Right brow": off(0, 0.12),
    },
  },
  sleepy: {
    label: "Sleepy",
    parts: {
      Mouth: off(0, -0.04, 0, 0, 0, 0, -0.35, -0.25, 0),
      "Left eye": off(0, -0.04, 0, 0, 0, 0, 0, -0.2, 0),
      "Right eye": off(0, -0.04, 0, 0, 0, 0, 0, -0.2, 0),
      "Left pupil": off(0, -0.05, 0, 0, 0, 0, 0, -0.08, 0),
      "Right pupil": off(0, -0.05, 0, 0, 0, 0, 0, -0.08, 0),
      "Left brow": off(0, -0.1, 0, 0, 0, -0.15), "Right brow": off(0, -0.1, 0, 0, 0, 0.15),
      Hero: off(0, -0.08, 0, 0, 0, 0.09),
    },
  },
  determined: {
    label: "Determined",
    parts: {
      Mouth: off(0, 0, 0, 0, 0, 0, 0.15, -0.45, 0),
      // Brows angle down toward the middle: "I can do it!"
      "Left brow": off(0.05, -0.08, 0, 0, 0, -0.55), "Right brow": off(-0.05, -0.08, 0, 0, 0, 0.55),
      "Left pupil": off(0, 0, 0, 0, 0, 0, 0.02, 0.03, 0),
      "Right pupil": off(0, 0, 0, 0, 0, 0, 0.02, 0.03, 0),
      "Left fist": off(0.2, 0.55, 0.3), "Right fist": off(-0.2, 0.55, 0.3),
      Hero: off(0, 0.06),
    },
  },
  love: {
    label: "Love",
    parts: {
      Mouth: off(0, 0.06, 0, 0, 0, 0, 0.4, 0.35, 0),
      // Big sparkly pupils and extra-rosy cheeks (heart-eyes feel).
      "Left pupil": off(0, 0.02, 0, 0, 0, 0, 0.09, 0.11, 0),
      "Right pupil": off(0, 0.02, 0, 0, 0, 0, 0.09, 0.11, 0),
      "Left cheek": off(0, 0.05, 0, 0, 0, 0, 0.14, 0.1, 0),
      "Right cheek": off(0, 0.05, 0, 0, 0, 0, 0.14, 0.1, 0),
      "Left brow": off(0, 0.14, 0, 0, 0, 0.2), "Right brow": off(0, 0.14, 0, 0, 0, -0.2),
      Hero: off(0, 0.05, 0, 0, 0, -0.06),
    },
  },
  blink: {
    label: "Blink",
    parts: {
      "Left eye": off(0, 0, 0, 0, 0, 0, 0, -0.22, 0),
      "Right eye": off(0, 0, 0, 0, 0, 0, 0, -0.22, 0),
      "Left pupil": off(0, 0, 0, 0, 0, 0, 0, -0.11, 0),
      "Right pupil": off(0, 0, 0, 0, 0, 0, 0, -0.11, 0),
    },
  },
};

export const EXPRESSION_NAMES = Object.keys(EXPRESSIONS);

export function listExpressions() {
  return EXPRESSION_NAMES.map((id) => ({ id, label: EXPRESSIONS[id].label }));
}

/** Keyframe move for an expression: ease in, hold, ease back to neutral. */
export function expressionMove(name, length = 36) {
  const def = EXPRESSIONS[name];
  if (!def) throw new Error(`Unknown expression: ${name}`);
  const parts = {};
  for (const [part, peak] of Object.entries(def.parts))
    parts[part] = [[0, ...zero], [9, ...peak], [length - 10, ...peak], [length - 1, ...zero]];
  return { length, parts };
}

/**
 * Holds an expression on the character (movie scenes, picker). Resets face
 * parts to rest first, then applies the expression offsets. write(part, v)
 * and rest {part: [9 numbers]} match app.js.
 */
export function applyExpression(parts, rest, name, write) {
  const def = EXPRESSIONS[name];
  if (!def) throw new Error(`Unknown expression: ${name}`);
  for (const part of [...FACE_PARTS, "Hero", "Left fist", "Right fist"])
    if (parts[part] && rest[part]) write(parts[part], rest[part]);
  for (const [part, peak] of Object.entries(def.parts))
    if (parts[part] && rest[part])
      write(parts[part], rest[part].map((n, i) => n + (peak[i] ?? 0)));
}

/** Auto-blink factor 0..1 (1 = eyes open) for a time in seconds. */
export function blinkFactor(t) {
  const cycle = t % 3.4; // blink roughly every 3.4 seconds
  if (cycle > 0.22) return 1;
  return 1 - Math.sin((cycle / 0.22) * Math.PI) * 0.9;
}

/** Gentle idle breathing scale for a time in seconds. */
export const breathScale = (t) => 1 + Math.sin(t * 1.8) * 0.012;
