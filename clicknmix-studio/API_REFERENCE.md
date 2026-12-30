# ClickNMix Studio API Reference

Complete API documentation for killer-core, killer-vm, and killer-render.

## Table of Contents

1. [ClickNMixStudio API](#clicknmixstudio-api)
2. [Character API](#character-api)
3. [Animation API](#animation-api)
4. [Camera API](#camera-api)
5. [Scene API](#scene-api)
6. [Math API](#math-api)
7. [Rendering API](#rendering-api)
8. [VFX API](#vfx-api)
9. [Sculpting API](#sculpting-api)
10. [Data Types](#data-types)

---

## ClickNMixStudio API

The main entry point for creating movies. This is the top-level object that controls the entire studio.

### Constructor

```rust
pub fn ClickNMixStudio() -> Studio
```

Creates a new studio instance. This must be called first in every Killer script.

```killer
let studio = ClickNMixStudio()
```

### Core Methods

#### `title(name: String)`

Set the movie title.

```killer
studio.title("Watermelon Hero's Adventure")
```

#### `environment(backdrop: String)`

Set the studio backdrop/environment.

**Valid values:**
- `"purple"` - Purple gradient backdrop
- `"green"` - Green gradient backdrop
- `"yellow"` - Yellow gradient backdrop
- `"red"` - Red gradient backdrop
- `"team"` - Multi-color team backdrop
- `"magic_forest"` - Forest environment with trees

```killer
studio.environment("magic_forest")
```

#### `camera(mode: String, distance: f32)`

Configure the camera.

**Parameters:**
- `mode`: "cinematic" for professional movie mode
- `distance`: Camera distance in meters (typically 7-15)

```killer
studio.camera("cinematic", 9.0)
```

#### `character(name: String) -> Character`

Create a new character in the scene.

```killer
let hero = studio.character("WatermelonHero")
let companion = studio.character("SidekickPal")
```

**Returns:** Character object for further configuration.

---

#### `play(character: Character, clip: String, duration: f32, caption: String?)`

Play an animation clip for the main character.

**Parameters:**
- `character`: The character to animate
- `clip`: Name of the animation clip
- `duration`: How long to play (in seconds)
- `caption`: Optional caption/subtitle

```killer
studio.play(hero, "idle", 1.0)
studio.play(hero, "jump", 1.0, "Here we go!")
studio.play(hero, "dance", 2.0)
```

#### `also(character: Character, clip: String, duration: f32?)`

Play an animation clip for a secondary character (team pose).

**Parameters:**
- `character`: The character to animate
- `clip`: Name of the animation clip
- `duration`: Optional duration (defaults to clip duration)

```killer
studio.also(companion, "wave", 1.0)
studio.play(hero, "idle", 1.0)      // Main character's action
```

#### `focus(character: Character)`

Point the camera at a specific character.

```killer
studio.focus(hero)
studio.play(hero, "superhero_landing", 1.4)
```

#### `orbit(degrees: f32)`

Rotate the camera around the scene by the specified degrees.

**Parameters:**
- `degrees`: Rotation angle (positive = right, negative = left)

```killer
studio.orbit(45)                    // Rotate 45° right
studio.orbit(-90)                   // Rotate 90° left
```

#### `caption(text: String)`

Add a caption/subtitle to the current segment.

```killer
studio.caption("Preparing to attack...")
```

#### `poster(output_path: String, time: f32?)`

Render a still poster frame at the specified time.

**Parameters:**
- `output_path`: File path for the poster (without extension)
- `time`: Optional time in current clip (defaults to current)

```killer
studio.poster("output/hero_poster", 0.7)
```

#### `render_movie(output_dir: String, frame_count: u32)`

Render the entire movie to PNG frames.

**Parameters:**
- `output_dir`: Directory to write frames to
- `frame_count`: Number of frames to render

```killer
studio.render_movie("output", 90)   // Render 90 frames
```

#### `shot(spec: ShotSpec)`

Apply a cinematic shot specification (advanced camera moves).

```killer
studio.shot(some_shot_spec)
```

#### `transition(spec: TransitionSpec)`

Apply a transition effect to the next segment.

```killer
studio.transition(crossfade_spec)
```

---

## Character API

A character represents a 3D animated entity composed of parts.

### Character Methods

#### `part(parent: String, name: String, shape: String, scale: f32, color: String, x: f32, y: f32, z: f32)`

Add a part (geometric shape) to the character.

**Parameters:**
- `parent`: Parent part name or root character name
- `name`: Unique name for this part
- `shape`: Shape type (see below)
- `scale`: Size multiplier (1.0 = default)
- `color`: Color as named string or hex
- `x, y, z`: Position relative to parent

**Shape Types:**
- `"sphere"` - Sphere/ball
- `"box"` - Rectangular box
- `"cylinder"` - Cylinder
- `"cone"` - Cone
- `"torus"` - Torus (donut shape)
- `"band"` - Flat band (for belts, headbands)
- `"icosphere"` - Subdivided sphere (smoother than sphere)

**Color Examples:**
- Named: `"red"`, `"green"`, `"blue"`, `"gold"`, `"lightgreen"`, `"darkgreen"`, `"white"`, `"black"`
- Hex: `"#FF0000"`, `"#00FF00"`

```killer
let hero = studio.character("Hero")
hero.part("Hero", "Body", "sphere", 1.05, "green", 0, 1.75, 0)
hero.part("Body", "Head", "sphere", 0.5, "lightgreen", 0, 0.65, 0)
hero.part("Body", "LeftArm", "box", 0.3, "darkgreen", -0.6, 0.3, 0)
```

#### `clip(name: String, duration: f32)`

Create a new animation clip.

**Parameters:**
- `name`: Unique clip name
- `duration`: Length in seconds

```killer
hero.clip("idle", 1.0)
hero.clip("jump", 1.2)
hero.clip("dance", 2.5)
```

#### `key(clip: String, part: String, time: f32, x: f32, y: f32, z: f32, rx: f32, ry: f32, rz: f32)`

Add a keyframe to an animation clip.

**Parameters:**
- `clip`: Name of the target clip
- `part`: Name of the part to animate
- `time`: Time in clip (0 to duration)
- `x, y, z`: Position of the part
- `rx, ry, rz`: Rotation (Euler angles or encoded quaternion)

```killer
hero.key("idle", "Body", 0.0, 0, 1.75, 0, 0, 0, 0)
hero.key("idle", "Body", 0.5, 0, 1.76, 0, 0.1, 0, 0)
hero.key("idle", "Body", 1.0, 0, 1.75, 0, 0, 0, 0)
```

#### `place(x: f32, y: f32, z: f32)`

Set the character's position in the scene.

```killer
hero.place(0, 1.75, 0)              // Position at origin
hero.place(2, 1.75, 0)              // Position to the right
```

#### `scale(factor: f32)`

Scale the entire character uniformly.

**Parameters:**
- `factor`: Scale multiplier (1.0 = original size)

```killer
hero.scale(1.5)                     // 50% larger
hero.scale(0.8)                     // 20% smaller
```

#### `part_finish(part: String, finish: String)`

Set the material finish for a part (glossy, matte, glow, etc.).

**Finish Types:**
- `"glossy"` - Shiny, reflective
- `"matte"` - Dull, non-reflective
- `"glow"` - Self-illuminated
- `"metallic"` - Metal appearance

```killer
hero.part_finish("Badge", "glossy")
hero.part_finish("Eyes", "glow")
```

---

## Animation API

Control and query animation states and clips.

### Key Types

#### `Clip`

Represents an animation clip with keyframes.

```rust
pub struct Clip {
    pub name: String,
    pub duration: f32,
    pub tracks: Vec<Track>,
}
```

#### `Track`

A track contains keyframes for a single part over time.

```rust
pub struct Track {
    pub part_name: String,
    pub keys: Vec<Key>,
}
```

#### `Key`

A single keyframe in an animation.

```rust
pub struct Key {
    pub time: f32,
    pub position: Vec3,
    pub rotation: Quat,
}
```

#### `AnimState`

Tracks the current state of a character's animation.

```rust
pub struct AnimState {
    pub clip_name: String,
    pub local_time: f32,
    pub speed: f32,
    pub weight: f32,
}
```

### Animation Functions

#### `find_clip(character: &Character, clip_name: &str) -> Option<Clip>`

Look up an animation clip by name.

```rust
if let Some(clip) = find_clip(hero, "jump") {
    println!("Jump duration: {} seconds", clip.duration);
}
```

#### `world_position(node: &Node, part_name: &str) -> Option<Vec3>`

Get the world-space position of a part.

```rust
if let Some(pos) = world_position(hero_node, "RightHand") {
    println!("Hand position: {:?}", pos);
}
```

#### `blend_apply(state1: &AnimState, state2: &AnimState, weight: f32) -> AnimState`

Blend between two animation states.

```rust
let blended = blend_apply(&idle_state, &walk_state, 0.5);
```

#### `crossfade_weight(elapsed: f32, fade_duration: f32) -> f32`

Calculate crossfade weight for smooth transitions.

```rust
let w = crossfade_weight(elapsed, 0.5);  // Weight from 0 to 1 over 0.5s
```

---

## Camera API

Control cinematic camera movements and framing.

### Camera Types

#### `CameraPath`

Defines a camera's movement over time.

```rust
pub struct CameraPath {
    pub keys: Vec<CameraKey>,
}
```

#### `CameraKey`

A camera keyframe with position and look-at target.

```rust
pub struct CameraKey {
    pub time: f32,
    pub position: Vec3,
    pub target: Vec3,
    pub fov: f32,
}
```

#### `ShotSpec`

Cinematic shot parameters for professional framing.

```rust
pub struct ShotSpec {
    pub camera_type: String,
    pub duration: f32,
    pub target: Vec3,
    pub focus_distance: f32,
}
```

### Camera Functions

#### `perspective(fov: f32, aspect: f32) -> Mat4`

Create a perspective projection matrix.

```rust
let proj = perspective(45.0, 16.0 / 9.0);
```

#### `orthographic(width: f32, height: f32) -> Mat4`

Create an orthographic projection matrix.

```rust
let proj = orthographic(10.0, 10.0);
```

#### `look_at(eye: Vec3, target: Vec3, up: Vec3) -> Mat4`

Create a view matrix from camera position and target.

```rust
let view = look_at(
    Vec3::new(0, 10, 10),
    Vec3::new(0, 1, 0),
    Vec3::new(0, 1, 0)
);
```

#### `handheld_offset(time: f32, intensity: f32) -> Vec3`

Generate handheld camera shake.

```rust
let offset = handheld_offset(frame_time, 0.1);
```

---

## Scene API

Manage the scene graph, lights, materials, and 3D objects.

### Core Types

#### `Scene`

The root scene object containing all nodes.

```rust
pub struct Scene {
    pub root: Node,
    pub lights: Vec<Light>,
    pub camera: ViewportCamera,
}
```

#### `Node`

A scene graph node representing a 3D object or transform.

```rust
pub struct Node {
    pub name: String,
    pub transform: Transform,
    pub mesh: Option<Mesh>,
    pub children: Vec<Node>,
}
```

#### `Transform`

Position, rotation, and scale of a node.

```rust
pub struct Transform {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}
```

#### `Material`

Surface properties for rendering.

```rust
pub struct Material {
    pub base_color: Color,
    pub roughness: f32,
    pub metallic: f32,
    pub emission: Color,
}
```

#### `Light`

A light source in the scene.

```rust
pub struct Light {
    pub position: Vec3,
    pub color: Color,
    pub intensity: f32,
    pub radius: f32,
}
```

#### `Camera`

Camera configuration.

```rust
pub struct Camera {
    pub position: Vec3,
    pub target: Vec3,
    pub fov: f32,
}
```

### Scene Functions

#### `serialize_scene(scene: &Scene) -> Vec<u8>`

Convert a scene to binary format.

```rust
let bytes = serialize_scene(&scene);
std::fs::write("scene.bin", bytes)?;
```

#### `deserialize_scene(bytes: &[u8]) -> Scene`

Load a scene from binary format.

```rust
let bytes = std::fs::read("scene.bin")?;
let scene = deserialize_scene(&bytes);
```

#### `grid_mesh(width: u32, height: u32, cell_size: f32) -> Mesh`

Create a grid mesh.

```rust
let ground = grid_mesh(100, 100, 1.0);
```

---

## Math API

Vector and matrix mathematics for transformations and physics.

### Core Types

#### `Vec3`

3D vector (x, y, z).

```rust
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub fn new(x: f32, y: f32, z: f32) -> Self;
    pub fn length(&self) -> f32;
    pub fn normalize(&self) -> Vec3;
    pub fn dot(&self, other: &Vec3) -> f32;
    pub fn cross(&self, other: &Vec3) -> Vec3;
}
```

#### `Quat`

Quaternion for rotations.

```rust
pub struct Quat {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Quat {
    pub fn identity() -> Self;
    pub fn from_axis_angle(axis: Vec3, angle: f32) -> Quat;
    pub fn slerp(&self, other: &Quat, t: f32) -> Quat;
}
```

#### `Mat4`

4x4 transformation matrix.

```rust
pub struct Mat4 {
    pub m: [f32; 16],
}

impl Mat4 {
    pub fn identity() -> Self;
    pub fn translate(tx: f32, ty: f32, tz: f32) -> Mat4;
    pub fn scale(sx: f32, sy: f32, sz: f32) -> Mat4;
    pub fn inverse(&self) -> Mat4;
}
```

### Math Functions

#### Vector Operations

```rust
// Creation
let v = Vec3::new(1.0, 2.0, 3.0);

// Operations
let len = v.length();
let n = v.normalize();
let d = v.dot(&v);
let c = v.cross(&Vec3::new(0.0, 1.0, 0.0));

// Arithmetic
let v2 = v + other_v;
let v3 = v * 2.0;
```

#### Matrix Operations

```rust
// Creation
let identity = Mat4::identity();
let translation = Mat4::translate(1.0, 0.0, 0.0);
let scale = Mat4::scale(2.0, 2.0, 2.0);

// Operations
let combined = translation * scale;
let inverse = combined.inverse();
```

---

## Rendering API

Control rendering output and frame generation.

### Core Types

#### `Renderer`

Trait for rendering a scene to a frame.

```rust
pub trait Renderer {
    fn render(&mut self, scene: &Scene, width: u32, height: u32) -> Frame;
}
```

#### `Frame`

A rendered frame as RGB pixels.

```rust
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Frame {
    pub fn new(width: u32, height: u32) -> Self;
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 3];
    pub fn write_ppm(&self, path: &Path) -> std::io::Result<()>;
    pub fn write_png(&self, path: &Path) -> Result<(), Box<dyn std::error::Error>>;
}
```

#### `RenderStats`

Performance metrics from rendering.

```rust
pub struct RenderStats {
    pub triangles_total: usize,
    pub triangles_culled_frustum: usize,
    pub nodes_culled_frustum: usize,
    pub triangles_culled_backface: usize,
    pub triangles_drawn: usize,
}
```

#### `RenderPasses`

Multi-pass render output for compositing.

```rust
pub struct RenderPasses {
    pub width: u32,
    pub height: u32,
    pub beauty: Frame,          // Final color
    pub depth: Frame,           // Depth map
    pub normal: Frame,          // Surface normals
    pub emission: Frame,        // Emissive surfaces
    pub albedo: Frame,          // Unlit base color
    pub shadow: Frame,          // Shadow factors
    pub clay: Frame,            // Clay shading (geometry)
    pub rig: Frame,             // Skeleton overlay
    pub texture: Frame,         // Textured albedo
    pub uv: Frame,              // UV coordinates
}
```

### Rendering Functions

#### `onion_skin(prev: &RenderPasses, cur: &RenderPasses, next: &RenderPasses) -> Frame`

Create an onion-skin breakdown (animation check).

```rust
let breakdown = onion_skin(&prev_frame, &current_frame, &next_frame);
```

---

## VFX API

Visual effects and particles.

### Core Types

#### `Emitter`

Particle emitter configuration.

```rust
pub struct Emitter {
    pub position: Vec3,
    pub velocity: Vec3,
    pub lifetime: f32,
    pub count: u32,
}
```

#### `Particle`

A single particle in an effect.

```rust
pub struct Particle {
    pub position: Vec3,
    pub velocity: Vec3,
    pub age: f32,
    pub lifetime: f32,
    pub color: Color,
}
```

#### `FxSpec`

Visual effect specification.

```rust
pub struct FxSpec {
    pub kind: String,  // "fire", "magic", "trail", etc.
    pub duration: f32,
    pub position: Vec3,
}
```

### VFX Functions

#### `build_vfx_node(spec: &FxSpec) -> Node`

Create a VFX node for rendering.

```rust
let fire = build_vfx_node(&FxSpec {
    kind: "fire".to_string(),
    duration: 2.0,
    position: Vec3::new(0.0, 1.0, 0.0),
});
```

#### `simulate(emitter: &Emitter, dt: f32) -> Vec<Particle>`

Simulate particle physics for one timestep.

```rust
let particles = simulate(&emitter, 0.016);  // ~60fps
```

---

## Sculpting API

Mesh sculpting and modification tools.

### Core Types

#### `SculptSession`

Sculpting context.

```rust
pub struct SculptSession {
    pub mesh: Mesh,
    pub undo_stack: Vec<Mesh>,
}
```

#### `Brush`

Sculpting brush configuration.

```rust
pub struct Brush {
    pub kind: String,  // "grab", "smooth", "crease", etc.
    pub size: f32,
    pub strength: f32,
}
```

### Sculpting Functions

#### `apply_brush(mesh: &mut Mesh, brush: &Brush, center: Vec3, normal: Vec3)`

Apply a sculpting brush to a mesh.

```rust
apply_brush(&mut mesh, &brush, hit_point, surface_normal);
```

---

## Data Types

### Color

```rust
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub fn rgb(r: f32, g: f32, b: f32) -> Color;
    pub fn from_hex(hex: &str) -> Color;
}
```

**Usage:**
```rust
let red = Color::rgb(1.0, 0.0, 0.0);
let green = Color::from_hex("00FF00");
```

### Mesh

```rust
pub struct Mesh {
    pub vertices: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub indices: Vec<u32>,
    pub material: Material,
}
```

---

## Common Patterns

### Creating a Simple Scene

```killer
let studio = ClickNMixStudio()
studio.environment("magic_forest")

let hero = studio.character("Hero")
hero.part("Hero", "Body", "sphere", 1.0, "gold", 0, 1.75, 0)

hero.clip("idle", 1.0)
hero.key("idle", "Body", 0.0, 0, 1.75, 0, 0, 0, 0)
hero.key("idle", "Body", 1.0, 0, 1.75, 0, 0, 0, 0)

studio.camera("cinematic", 9.0)
studio.play(hero, "idle", 1.0)
studio.render_movie("output", 60)
```

### Multi-Character Animation

```killer
let hero1 = studio.character("Hero1")
let hero2 = studio.character("Hero2")

hero1.place(0, 1.75, 0)
hero2.place(2, 1.75, 0)

// Define clips for both...

studio.also(hero2, "wave", 1.0)
studio.play(hero1, "idle", 1.0)
```

### Poster Rendering

```killer
studio.play(hero, "superhero_landing", 1.4)
studio.poster("output/poster_landing", 0.7)
```

---

## See Also

- [User Guide](USER_GUIDE.md) - Getting started and tutorials
- [Architecture Guide](ARCHITECTURE.md) - System design and internals
- Example scripts in `examples/` directory
- Character definitions in `killer/characters/`
- Animation clips in `killer/animations/`
