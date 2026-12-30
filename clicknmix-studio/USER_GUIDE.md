# ClickNMix Studio User Guide

## Welcome to ClickNMix Studio! 🎬

ClickNMix Studio is a **cinematic 3D animation software built entirely in Killer—Sai's own programming language**. This guide will walk you through creating your first animated movie with beautiful 3D characters, dynamic camera work, and professional rendering.

## Table of Contents

1. [Getting Started](#getting-started)
2. [Basic Concepts](#basic-concepts)
3. [Creating Your First Movie](#creating-your-first-movie)
4. [Working with Characters](#working-with-characters)
5. [Creating Animations](#creating-animations)
6. [Camera Control](#camera-control)
7. [Rendering Your Movie](#rendering-your-movie)
8. [Advanced Techniques](#advanced-techniques)
9. [Troubleshooting](#troubleshooting)

---

## Getting Started

### Installation

ClickNMix Studio is built on Rust and uses Cargo for package management. To get started:

```bash
# Clone the repository
git clone https://github.com/arunkatherashala/U-Aru.git
cd U-Aru/clicknmix-studio

# Build the project
cargo build --release

# Run the included example
cargo run --release -- examples/watermelon_hero.killer
```

### Your First Render

The simplest way to create a movie is to run the built-in example:

```bash
cargo run --release -- examples/watermelon_hero.killer
```

This renders a 90-frame movie (vertical 9:16 format, 360×640 PNG) to the `output/` directory. You'll see:
- Individual frames: `output/frame_0.png`, `output/frame_1.png`, etc.
- Hero poster: `output/hero.png` (a quick look at your character)

---

## Basic Concepts

### The Killer Language

Everything in ClickNMix Studio is written in Killer—a language designed from the ground up for 3D animation and graphics:

```killer
let studio = ClickNMixStudio()           // Create a studio
studio.title("My Movie")                  // Set the title
studio.environment("magic_forest")        // Choose a backdrop
studio.play(character, "idle", 1.0)      // Play an animation
studio.render_movie("output", 90)         // Render 90 frames
```

### Key Objects

| Object | Purpose | Example |
|--------|---------|---------|
| **ClickNMixStudio** | Main movie controller | `let studio = ClickNMixStudio()` |
| **Character** | 3D character with parts and animations | `let hero = studio.character("Hero")` |
| **Clip** | Animation sequence | `studio.play(hero, "idle", 1.0)` |
| **Scene** | Collection of characters, lights, camera | Implicit in Studio |
| **Camera** | Cinematic camera with orbit/focus | `studio.camera("cinematic", 9.0)` |

### Variables and Strings

Killer supports basic programming constructs:

```killer
let hero_name = "Watermelon Hero"
let age = 25
let message = "Hello, " + hero_name + "!"
```

### Loops and Control Flow

Create multiple characters or repeated motions with loops:

```killer
for i in range(0, 3)
  studio.play(hero, "jump", 1.0)
end
```

---

## Creating Your First Movie

### Step 1: Set Up the Studio

```killer
let studio = ClickNMixStudio()
studio.title("My Epic Adventure")
studio.environment("magic_forest")  // Choose from: purple, green, yellow, red, team, magic_forest
```

### Step 2: Create a Character

The simplest character is a sphere (the Watermelon Hero):

```killer
include("../killer/characters/watermelon_hero.killer")  // Load predefined character
let hero = studio.character("WatermelonHero")
```

Or create a custom character from scratch:

```killer
let hero = studio.character("MyHero")
hero.part("MyHero", "Body", "sphere", 1.0, "green", 0, 1.75, 0)
hero.part("Body", "Head", "sphere", 0.5, "lightgreen", 0, 0.5, 0)
hero.part("Body", "LeftArm", "box", 0.3, "darkgreen", -0.6, 0, 0)
hero.part("Body", "RightArm", "box", 0.3, "darkgreen", 0.6, 0, 0)
```

### Step 3: Define Animation Clips

Each character needs animation clips (keyframed poses):

```killer
hero.clip("idle", 1.0)                                    // 1 second duration
hero.key("idle", "Body", 0.0, 0, 1.75, 0, 0, 0, 0)       // Frame 0
hero.key("idle", "Body", 0.5, 0, 1.76, 0, 0.1, 0, 0)     // Frame 0.5 (subtle bob)
hero.key("idle", "Body", 1.0, 0, 1.75, 0, 0, 0, 0)       // Frame 1.0
```

Keyframe format: `hero.key(clip_name, part_name, time, x, y, z, rx, ry, rz)`
- `time`: Position in the animation (0 to duration)
- `x, y, z`: Position of the part
- `rx, ry, rz`: Rotation (in radians or as quaternion-encoded values)

### Step 4: Script the Movie Timeline

```killer
studio.camera("cinematic", 9.0)        // Set up cinematic camera at 9m distance

studio.play(hero, "idle", 1.0)          // Play 1 second of idle
studio.caption("Waking up...")

studio.play(hero, "jump", 1.0)          // Play 1 second of jump
studio.caption("Here we go!")

studio.play(hero, "dance", 2.0)         // Play 2 seconds of dance
studio.caption("Let's celebrate!")
```

### Step 5: Render

```killer
studio.render_movie("output", 90)       // Render 90 frames to output/
```

---

## Working with Characters

### Character Parts

Characters are built from geometric parts. Each part is a 3D primitive:

```killer
let hero = studio.character("Hero")

// Add a body part
hero.part(parent, name, shape, scale, color, x, y, z)
```

**Parameters:**
- `parent`: Name of the parent part (e.g., "Hero", or "Body" if attaching to body)
- `name`: Unique name for this part (e.g., "Head", "LeftLeg")
- `shape`: "sphere", "box", "cylinder", "cone", "torus", "band" (belt-like), "icosphere"
- `scale`: Size multiplier (1.0 = default)
- `color`: Color as string ("red", "green", "blue", "gold", etc.) or hex ("gold")
- `x, y, z`: Position relative to parent

**Example: Building a Watermelon-Styled Hero**

```killer
let hero = studio.character("FruitHero")

// Body: green sphere with watermelon stripes
hero.part("FruitHero", "Body", "sphere", 1.05, "green", 0, 1.75, 0)
hero.part("Body", "Stripe1", "box", 0.05, "darkgreen", -0.5, 0, 0.5)
hero.part("Body", "Stripe2", "box", 0.05, "darkgreen", 0.5, 0, 0.5)

// Head on body
hero.part("Body", "Head", "sphere", 0.6, "lightgreen", 0, 0.65, 0)

// Eyes on head
hero.part("Head", "LeftEye", "sphere", 0.15, "white", -0.2, 0.1, 0.4)
hero.part("Head", "RightEye", "sphere", 0.15, "white", 0.2, 0.1, 0.4)
hero.part("LeftEye", "LeftPupil", "sphere", 0.08, "black", 0, 0, 0.1)
hero.part("RightEye", "RightPupil", "sphere", 0.08, "black", 0, 0, 0.1)

// Arms
hero.part("Body", "LeftArm", "box", 0.3, "green", -0.6, 0.3, 0)
hero.part("Body", "RightArm", "box", 0.3, "green", 0.6, 0.3, 0)

// Legs
hero.part("Body", "LeftLeg", "box", 0.3, "green", -0.3, -0.8, 0)
hero.part("Body", "RightLeg", "box", 0.3, "green", 0.3, -0.8, 0)

// Cape for drama
hero.part("Body", "Cape", "box", 1.5, "red", 0, 0.5, -0.8)
```

### Part Hierarchy

Parts form a hierarchy—child parts move with their parents. This makes animation natural:

```
FruitHero
├── Body
│   ├── Head
│   │   ├── LeftEye
│   │   │   └── LeftPupil
│   │   └── RightEye
│   │       └── RightPupil
│   ├── LeftArm
│   ├── RightArm
│   ├── LeftLeg
│   ├── RightLeg
│   └── Cape
```

---

## Creating Animations

### Animation Clips

An animation clip is a sequence of keyframes that define motion over time.

```killer
hero.clip("walk", 0.8)                  // Create a 0.8-second clip named "walk"
```

### Keyframing

Add keyframes to define motion:

```killer
hero.key(clip, part, time, x, y, z, rx, ry, rz)
```

**Example: A simple "wave" animation**

```killer
hero.clip("wave", 1.0)

// Arm at rest
hero.key("wave", "RightArm", 0.0, 0.6, 0.3, 0, 0, 0, 0)

// Arm raised and rotated (wave starts)
hero.key("wave", "RightArm", 0.25, 0.6, 0.8, 0, 0.5, 0, 0)

// Arm waves
hero.key("wave", "RightArm", 0.5, 0.6, 0.8, 0, -0.3, 0, 0)
hero.key("wave", "RightArm", 0.75, 0.6, 0.8, 0, 0.5, 0, 0)

// Back to rest
hero.key("wave", "RightArm", 1.0, 0.6, 0.3, 0, 0, 0, 0)
```

### Easing and Curves

The system supports easing curves for smooth motion. Keyframes are automatically interpolated between:

```killer
// Linear interpolation (default)
hero.key("jump", "Body", 0.0, 0, 1.75, 0, 0, 0, 0)
hero.key("jump", "Body", 0.5, 0, 2.5, 0, 0, 0, 0)
hero.key("jump", "Body", 1.0, 0, 1.75, 0, 0, 0, 0)
```

---

## Camera Control

### Camera Modes

ClickNMix Studio supports multiple camera approaches:

#### 1. Cinematic Camera (Recommended)

```killer
studio.camera("cinematic", 9.0)         // 9 meter distance, smooth cinematic focus
studio.play(hero, "idle", 1.0)
studio.orbit(45)                        // Rotate 45 degrees around hero
```

#### 2. Focus Camera

```killer
studio.focus(hero)                      // Camera looks at the hero
studio.play(hero, "dance", 2.0)
```

#### 3. Orbit Camera

```killer
studio.orbit(-35)                       // Orbit left
studio.orbit(70)                        // Orbit right
```

---

## Rendering Your Movie

### Basic Render

```killer
studio.render_movie("output", 90)       // Render 90 frames
```

### Custom Resolution

By default, ClickNMix Studio renders in vertical 9:16 format (360×640). You can override via CLI:

```bash
cargo run --release -- examples/watermelon_hero.killer --width 1920 --height 1080
```

### Output Format

- Each frame renders as a PNG file: `output/frame_0.png`, `output/frame_1.png`, etc.
- Best hero frame: `output/hero.png`
- Poster frames: `output/poster_*.png` (if you define posters in your script)

---

## Advanced Techniques

### Multi-Character Scenes

```killer
let hero1 = studio.character("Hero1")
let hero2 = studio.character("Hero2")

// Position characters
hero1.place(0, 1.75, 0)                 // x, y, z position
hero2.place(2, 1.75, 0)

// Scale character
hero1.scale(1.5)
hero2.scale(0.8)

// Play in parallel
studio.also(hero1, "idle", 1.0)
studio.also(hero2, "dance", 1.0)
studio.play(hero1, "jump", 1.0)         // Main character's action
```

### Posters (Still Frames)

Render a poster frame at a specific point in the timeline:

```killer
studio.play(hero, "superhero_landing", 1.4)
studio.poster("output/hero_poster", 1.0)   // Render at 1.0 second into this clip
```

### Costume Shapes

Add special costume elements (belts, headbands, etc.):

```killer
hero.part("Body", "Belt", "torus", 0.5, "gold", 0, 0, 0)
hero.part("Head", "Crown", "band", 1.2, "gold", 0, 0.4, 0)
```

### Generating Content Programmatically

Use loops and string building to generate content:

```killer
let hero = studio.character("FruitHero")
hero.part("FruitHero", "Body", "sphere", 1.0, "purple", 0, 1.75, 0)

// Add 8 grapes in a cluster
for i in range(0, 8)
  let angle = i * 3.14159 * 2 / 8
  let x = 0.5 * cos(angle)
  let z = 0.5 * sin(angle)
  let grape_name = "Grape" + i
  hero.part("Body", grape_name, "sphere", 0.3, "purple", x, 0.3, z)
end
```

---

## Troubleshooting

### "File not found" error

**Problem:** `examples/watermelon_hero.killer` not found when running.

**Solution:** Make sure you're in the `clicknmix-studio` directory when running:
```bash
cd U-Aru/clicknmix-studio
cargo run --release -- examples/watermelon_hero.killer
```

### Render takes too long

**Problem:** Rendering hundreds of frames feels slow.

**Solution:** Reduce frame count or resolution during development:
```bash
cargo run --release -- examples/watermelon_hero.killer --frames 10 --width 480 --height 854
```

### Character doesn't appear

**Problem:** You created a character but it's not visible.

**Solution:** 
1. Check that parts have correct positions (y should be ~1.75 for humanoid height)
2. Verify color is not black or matching the backdrop
3. Ensure camera is positioned correctly: `studio.camera("cinematic", 9.0)`

### Animation looks jerky

**Problem:** Animation stutters or has visible steps.

**Solution:** Add more keyframes for smoother motion:
```killer
// Before (2 keyframes = jerky)
hero.key("jump", "Body", 0.0, 0, 1.75, 0, 0, 0, 0)
hero.key("jump", "Body", 1.0, 0, 1.75, 0, 0, 0, 0)

// After (5 keyframes = smooth)
hero.key("jump", "Body", 0.0, 0, 1.75, 0, 0, 0, 0)
hero.key("jump", "Body", 0.25, 0, 2.0, 0, 0, 0, 0)
hero.key("jump", "Body", 0.5, 0, 2.3, 0, 0, 0, 0)
hero.key("jump", "Body", 0.75, 0, 2.0, 0, 0, 0, 0)
hero.key("jump", "Body", 1.0, 0, 1.75, 0, 0, 0, 0)
```

---

## Example: Complete Movie Script

Here's a complete, minimal movie script to get you started:

```killer
let studio = ClickNMixStudio()
studio.title("My First ClickNMix Movie")
studio.environment("magic_forest")

// Create a simple character
let hero = studio.character("SimpleHero")
hero.part("SimpleHero", "Body", "sphere", 1.0, "gold", 0, 1.75, 0)
hero.part("Body", "Head", "sphere", 0.5, "lightyellow", 0, 0.65, 0)
hero.part("Body", "LeftArm", "box", 0.3, "gold", -0.6, 0.3, 0)
hero.part("Body", "RightArm", "box", 0.3, "gold", 0.6, 0.3, 0)

// Define animations
hero.clip("idle", 1.0)
hero.key("idle", "Body", 0.0, 0, 1.75, 0, 0, 0, 0)
hero.key("idle", "Body", 0.5, 0, 1.76, 0, 0.1, 0, 0)
hero.key("idle", "Body", 1.0, 0, 1.75, 0, 0, 0, 0)

hero.clip("jump", 1.0)
hero.key("jump", "Body", 0.0, 0, 1.75, 0, 0, 0, 0)
hero.key("jump", "Body", 0.5, 0, 2.5, 0, 0, 0, 0)
hero.key("jump", "Body", 1.0, 0, 1.75, 0, 0, 0, 0)

// Set up camera
studio.camera("cinematic", 9.0)

// Script the movie
studio.play(hero, "idle", 1.0)
studio.caption("Hello, world!")

studio.play(hero, "jump", 1.0)
studio.caption("I can jump!")

// Render
studio.render_movie("output", 60)
```

Save this as `my_first_movie.killer` and run:
```bash
cargo run --release -- my_first_movie.killer
```

---

## Next Steps

- Explore the `examples/` directory for more complex movies
- Check `killer/characters/` for pre-built character definitions
- Review `killer/animations/` for animation clip libraries
- Consult the [API Reference](API_REFERENCE.md) for all available functions
- Study the [Architecture](ARCHITECTURE.md) to understand how the system works

Happy creating! 🎬✨
