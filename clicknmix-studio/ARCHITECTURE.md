# ClickNMix Studio Architecture Guide

## System Overview

ClickNMix Studio is a cinematic 3D animation system built entirely in Killer—Sai's own programming language. The architecture is designed around a core philosophy: **Studio grows Killer, not the other way around.** When Studio needs new capabilities, Killer gains them.

```
┌─────────────────────────────────────────────────────────────────┐
│                   APPLICATION LAYER                             │
│          User Killer Scripts (.killer files)                    │
│  - Characters defined in Killer                                │
│  - Animations keyframed in Killer                              │
│  - Movie scripted in Killer                                    │
│  - Render triggered from Killer                               │
└──────────────────────────┬──────────────────────────────────────┘
                           │
                           ▼
┌─────────────────────────────────────────────────────────────────┐
│                   KILLER RUNTIME LAYER                          │
│                                                                 │
│  ┌────────────────────────────────────────────────────────┐   │
│  │  killer-vm (Killer Execution + Studio Native API)      │   │
│  │  - Script parsing and execution                        │   │
│  │  - Killer language interpreter                         │   │
│  │  - Studio API binding (studio.*, hero.*)               │   │
│  │  - Movie plan compilation (segments, clips, poses)     │   │
│  └────────────────────────────────────────────────────────┘   │
│                                                                 │
│  ┌────────────────────────────────────────────────────────┐   │
│  │  killer-core (3D Engine + Scene Management)            │   │
│  │  - Scene graph (Node hierarchy)                        │   │
│  │  - Animation system (clips, keyframes, blending)       │   │
│  │  - Character rigging (bones, IK)                       │   │
│  │  - Lighting (sun, ambient, specular)                   │   │
│  │  - Physics (rigid bodies, cloth, particles)            │   │
│  │  - VFX (emitters, trails, effects)                     │   │
│  │  - Mathematics (Vec3, Quat, Mat4)                      │   │
│  │  - 60+ specialized modules (facial, hair, fluids...)   │   │
│  └────────────────────────────────────────────────────────┘   │
│                                                                 │
│  ┌────────────────────────────────────────────────────────┐   │
│  │  killer-render (Rendering)                             │   │
│  │  - CPU software renderer (v0.1)                        │   │
│  │  - Z-buffer rasterization                              │   │
│  │  - Smooth shading (Phong + subsurface)                │   │
│  │  - Shadow mapping (PCF soft shadows)                   │   │
│  │  - Texture mapping & patterns                          │   │
│  │  - Supersampling anti-aliasing                         │   │
│  │  - Multi-pass output (beauty, depth, normal, etc.)    │   │
│  └────────────────────────────────────────────────────────┘   │
└──────────────────────────┬──────────────────────────────────────┘
                           │
                           ▼
┌─────────────────────────────────────────────────────────────────┐
│                      COMMAND LAYER                              │
│          killer-cli (One-Button Movie Maker)                   │
│  - Parse .killer script files                                 │
│  - Execute Killer scripts                                     │
│  - Render frame sequence                                      │
│  - Output PNG files                                           │
└─────────────────────────────────────────────────────────────────┘
```

---

## Layer Breakdown

### 1. Application Layer

**What runs here:** User Killer scripts (`.killer` files).

The user writes Killer code that:
- Defines characters with parts (geometry)
- Creates animation clips with keyframes
- Scripts the movie timeline (play clips, move camera, add captions)
- Triggers rendering

**Key files:**
- `examples/*.killer` - Movie scripts
- `killer/characters/*.killer` - Character definitions
- `killer/animations/*.killer` - Animation clip libraries

**Example:**
```killer
let studio = ClickNMixStudio()
studio.title("Watermelon Hero")
include("../killer/characters/watermelon_hero.killer")
let hero = studio.character("WatermelonHero")
include("../killer/animations/hero_moves.killer")
studio.play(hero, "idle", 1.0)
studio.render_movie("output", 90)
```

---

### 2. Killer Runtime Layer

Three integrated crates form the runtime:

#### A. killer-vm (Killer Virtual Machine)

**Purpose:** Execute Killer scripts and provide the Studio API.

**Architecture:**
```
┌──────────────────────────────────────┐
│   Killer Script Parser               │
│   (lexer + parser)                   │
└───────────────┬──────────────────────┘
                │
                ▼
┌──────────────────────────────────────┐
│   Killer Interpreter                 │
│   - Variable evaluation               │
│   - Function/method calls             │
│   - Control flow (if/for/while)       │
└───────────────┬──────────────────────┘
                │
                ▼
┌──────────────────────────────────────┐
│   Studio Native API Bindings          │
│   - studio.character(...)             │
│   - studio.play(...)                  │
│   - hero.part(...)                    │
│   - hero.clip(...)                    │
│   - studio.render_movie(...)          │
└───────────────┬──────────────────────┘
                │
                ▼
┌──────────────────────────────────────┐
│   MoviePlan                           │
│   - Characters with clips             │
│   - Segments (scene timeline)         │
│   - Poses (keyframed states)          │
│   - Render commands                   │
└──────────────────────────────────────┘
```

**Key Types:**

```rust
// The result of executing a Killer script
pub struct MoviePlan {
    pub title: String,
    pub characters: Vec<CharacterDef>,
    pub segments: Vec<Segment>,
    pub clips: HashMap<String, Clip>,
}

// A scene segment (shot) in the movie
pub struct Segment {
    pub hero: String,                   // Main character
    pub clip: String,                   // Animation to play
    pub also: Vec<(String, String)>,    // Team poses
    pub camera_target: (f32, f32),      // Focus point
    pub seconds: f32,                   // Duration
    pub camera_from: f32,               // Orbit start angle
    pub camera_to: f32,                 // Orbit end angle
    pub camera_radius: f32,             // Distance
    pub caption: Option<String>,        // Subtitle
    pub background: String,             // Backdrop
    pub fade: f32,                      // Crossfade to previous
    pub shot: Option<ShotSpec>,         // Cinematic shot (advanced)
    pub transition: TransitionSpec,     // Transition effect
}

// Poster frame configuration
pub struct PosterDef {
    pub file: String,                   // Output path
    pub hero: Option<String>,           // Which character (None = all)
    pub clip: String,                   // Animation to freeze
    pub also: Vec<(String, String)>,    // Team members
    pub background: String,
    pub hidden: Vec<String>,            // Hidden parts
    pub width: u32,
    pub height: u32,
    pub camera: Option<PosterCamera>,
}
```

**Killer API Surface:**

```killer
// Studio creation
let studio = ClickNMixStudio()

// Configuration
studio.title(name)
studio.environment(backdrop)
studio.camera(mode, distance)

// Character management
let hero = studio.character(name)
hero.part(parent, name, shape, scale, color, x, y, z)
hero.clip(name, duration)
hero.key(clip, part, time, x, y, z, rx, ry, rz)
hero.place(x, y, z)
hero.scale(factor)

// Movie scripting
studio.play(character, clip, duration, caption?)
studio.also(character, clip, duration?)
studio.caption(text)
studio.orbit(degrees)
studio.focus(character)
studio.poster(path, time?)

// Rendering
studio.render_movie(dir, frame_count)
```

#### B. killer-core (3D Engine & Scene Management)

**Purpose:** Provide all 3D graphics, animation, physics, and specialized effects.

**Architecture:**
```
┌──────────────────────────────────────────────────────────┐
│                    Scene Graph                           │
│                                                          │
│         Node (recursive tree structure)                  │
│         ├─ name, transform                               │
│         ├─ mesh (geometry)                               │
│         ├─ material                                      │
│         └─ children (Vec<Node>)                          │
│                                                          │
│  Example: WatermelonHero scene tree                      │
│         WatermelonHero                                   │
│         ├─ Body (sphere mesh)                           │
│         │  ├─ Head (sphere)                             │
│         │  │  ├─ LeftEye (sphere)                       │
│         │  │  │  └─ LeftPupil (sphere)                 │
│         │  │  └─ RightEye (sphere)                      │
│         │  │     └─ RightPupil (sphere)                │
│         │  ├─ LeftArm (box)                             │
│         │  ├─ RightArm (box)                            │
│         │  ├─ LeftLeg (box)                             │
│         │  ├─ RightLeg (box)                            │
│         │  └─ Cape (box)                                │
│         └─ [More characters in team scenes]             │
└──────────────────────────────────────────────────────────┘

┌──────────────────────────────────────────────────────────┐
│              Animation System                            │
│                                                          │
│  Clip (animation sequence)                              │
│  └─ Track[] (one per animated part)                     │
│     └─ Key[] (keyframes)                                │
│        ├─ time (position in clip)                       │
│        ├─ position (Vec3)                               │
│        └─ rotation (Quat)                               │
│                                                          │
│  At runtime:                                            │
│  - Interpolate between keyframes                        │
│  - Blend multiple clips (walk + gesture)                │
│  - Apply to scene nodes                                 │
│  - Support state machines (idle→walk→run)               │
└──────────────────────────────────────────────────────────┘

┌──────────────────────────────────────────────────────────┐
│          Lighting System (killer-core::gi)               │
│                                                          │
│  - Directional sun light (key light)                     │
│  - Ambient hemisphere lighting                          │
│  - Specular highlights (Phong)                          │
│  - PCF soft shadows from key light                      │
│  - Optional irradiance probes (GI)                      │
│  - Volumetric scattering & fog                          │
└──────────────────────────────────────────────────────────┘

┌──────────────────────────────────────────────────────────┐
│          Physics System (killer-core::physics)           │
│                                                          │
│  - World container (gravity, collisions)                │
│  - RigidBody (sphere, box primitives)                   │
│  - Cloth simulation                                     │
│  - Constraints (joints, springs)                        │
│  - Fixed timestep (FIXED_DT = 1/60)                    │
└──────────────────────────────────────────────────────────┘

┌──────────────────────────────────────────────────────────┐
│          VFX System (killer-core::vfx)                   │
│                                                          │
│  - Particle emitters                                     │
│  - Trail ribbons                                        │
│  - Event-triggered effects                              │
│  - Presets: fire, magic, impact, etc.                   │
│  - Closed-form & seeded for determinism                │
└──────────────────────────────────────────────────────────┘

┌──────────────────────────────────────────────────────────┐
│      Specialized Modules (60+ features)                  │
│                                                          │
│  Character:    facial, hair, muscle, grooming           │
│  Procedural:   modeling, sculpting, texturing, bake     │
│  World:        worldgen, vehicles, buildings            │
│  Pipeline:     capture, compositing, retopo             │
│  Advanced:     fluids, curves, SDF, pathtracing         │
└──────────────────────────────────────────────────────────┘
```

**Core Data Types:**

```rust
// Scene graph node
pub struct Node {
    pub name: String,
    pub transform: Transform,
    pub mesh: Option<Mesh>,
    pub children: Vec<Node>,
}

// Transformation
pub struct Transform {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

// 3D geometry
pub struct Mesh {
    pub vertices: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub indices: Vec<u32>,
    pub material: Material,
}

// Surface properties
pub struct Material {
    pub base_color: Color,
    pub roughness: f32,
    pub metallic: f32,
    pub emission: Color,
}

// Animation clip
pub struct Clip {
    pub name: String,
    pub duration: f32,
    pub tracks: Vec<Track>,  // Per-part keyframe sequences
}

pub struct Track {
    pub part_name: String,
    pub keys: Vec<Key>,
}

pub struct Key {
    pub time: f32,
    pub position: Vec3,
    pub rotation: Quat,
}

// Light source
pub struct Light {
    pub position: Vec3,
    pub color: Color,
    pub intensity: f32,
    pub radius: f32,
}
```

#### C. killer-render (Rendering Engine)

**Purpose:** Convert scenes to pixels.

**Architecture:**
```
┌─────────────────────────────────────────────────┐
│          Renderer Trait                         │
│  Abstraction for different render backends      │
│                                                 │
│  pub trait Renderer {                          │
│      fn render(&mut self,                      │
│                scene: &Scene,                   │
│                width: u32,                      │
│                height: u32)                     │
│          -> Frame;                             │
│  }                                             │
└──────────────────┬────────────────────────────┘
                   │
        ┌──────────┴──────────┐
        │                     │
        ▼                     ▼
   ┌─────────────┐   ┌──────────────────┐
   │ Software    │   │  GPU Renderer    │
   │ Renderer    │   │  (v0.5+)         │
   │ (v0.1 now)  │   │  wgpu/Vulkan     │
   └─────────────┘   └──────────────────┘

┌─────────────────────────────────────────────────┐
│      SoftwareRenderer Pipeline                  │
│                                                 │
│  1. Frustum Culling                             │
│     - Reject off-screen nodes                   │
│     - Reject backface triangles                 │
│                                                 │
│  2. Rasterization (Z-buffer)                   │
│     - Project scene triangles to screen        │
│     - Fill with interpolated attributes        │
│                                                 │
│  3. Shading (per-pixel Phong)                  │
│     - Base color (texture lookup)               │
│     - Diffuse (N·L)                            │
│     - Specular (V·R)                           │
│     - Shadow factor (PCF soft shadows)         │
│     - Ambient (hemisphere light)               │
│                                                 │
│  4. Post-Processing                            │
│     - Compositing (layer blending)              │
│     - Color grading                             │
│     - Supersampling resolve (2x/3x down)       │
│                                                 │
│  5. Output                                      │
│     - Multi-pass: beauty, depth, normal, etc.  │
│     - Convert to PNG/PPM                       │
└─────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────┐
│          Frame Output                           │
│                                                 │
│  pub struct Frame {                            │
│      pub width: u32,                           │
│      pub height: u32,                          │
│      pub pixels: Vec<u8>,  // RGB byte array   │
│  }                                             │
│                                                 │
│  Can save as:                                  │
│  - PPM (portable pixmap, raw format)           │
│  - PNG (lossless compressed)                   │
└─────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────┐
│          Render Passes (Multi-pass)            │
│                                                 │
│  pub struct RenderPasses {                     │
│      pub beauty: Frame,        // Final color  │
│      pub depth: Frame,         // Z-depth      │
│      pub normal: Frame,        // Surface normals
│      pub emission: Frame,      // Self-lit     │
│      pub albedo: Frame,        // Base color   │
│      pub shadow: Frame,        // Shadow map   │
│      pub clay: Frame,          // Wireframe    │
│      pub rig: Frame,           // Skeleton     │
│      pub texture: Frame,       // UVs + checker│
│      pub uv: Frame,            // UV layout    │
│  }                                            │
│                                                 │
│  Used for:                                     │
│  - Compositing (combine passes)                │
│  - Diagnostics (debugging shading)             │
│  - Animation breakdown (onion skin)            │
└─────────────────────────────────────────────────┘
```

---

### 3. Command Layer

#### killer-cli

**Purpose:** Entry point for users. Parses `.killer` scripts and orchestrates rendering.

**Workflow:**
```
User runs:
$ cargo run --release -- examples/watermelon_hero.killer

                  ▼

┌──────────────────────────────────────┐
│  killer-cli main.rs                  │
│  - Parse command-line args           │
│  - Load .killer script file           │
└──────────────────┬───────────────────┘
                   │
                   ▼
┌──────────────────────────────────────┐
│  run_killer_script_in()               │
│  (killer-vm entry point)              │
│  - Execute script                     │
│  - Return MoviePlan                   │
└──────────────────┬───────────────────┘
                   │
                   ▼
┌──────────────────────────────────────┐
│  Movie Rendering Loop                │
│  for frame_index in 0..frame_count:  │
│    1. Build scene for this frame     │
│    2. Apply animations               │
│    3. Apply VFX/particles             │
│    4. Render scene                    │
│    5. Save Frame as PNG               │
└──────────────────┬───────────────────┘
                   │
                   ▼
┌──────────────────────────────────────┐
│  Output Files                        │
│  output/frame_0.png                  │
│  output/frame_1.png                  │
│  ...                                 │
│  output/hero.png (best frame)         │
│  output/poster_*.png (poster frames)  │
└──────────────────────────────────────┘
```

**Key Functions:**

```rust
// Main entry point (from killer-vm)
pub fn run_killer_script_in(script: &str, 
                             include_dir: &Path) 
                     -> Result<MoviePlan, Error>

// Executed once per frame (from killer-cli)
// Builds scene for current segment time
fn build_scene_for_frame(plan: &MoviePlan, 
                         frame_index: u32,
                         frame_rate: u32) 
                     -> Scene

// Apply pose at specific time
fn apply_animation_state(scene: &mut Scene,
                        character: &CharacterDef,
                        clip: &Clip,
                        local_time: f32)

// Add VFX for this frame
fn apply_event_vfx(plan: &MoviePlan,
                   scene: &mut Scene,
                   performing: &[(String, String)],
                   seg_start_t: f32,
                   global_t: f32,
                   state: &mut VfxState)
```

---

## Data Flow

### From Script to Rendered Frame

```
watermelon_hero.killer
│
│ (Killer code)
│ let studio = ClickNMixStudio()
│ let hero = studio.character("WatermelonHero")
│ hero.part("Body", ...)
│ hero.clip("idle", 1.0)
│ hero.key("idle", "Body", 0.0, ...)
│ studio.play(hero, "idle", 1.0)
│ studio.render_movie("output", 90)
│
└─► killer-vm::run_killer_script_in()
    │
    ├─ Parse Killer syntax
    ├─ Execute script line-by-line
    ├─ Call native functions (studio.character(), hero.part(), etc.)
    │
    └─► Returns: MoviePlan {
            characters: [CharacterDef { name: "WatermelonHero", ... }],
            segments: [Segment { hero: "WatermelonHero", clip: "idle", ... }],
            clips: { "idle": Clip { ... } },
            ...
        }
        │
        └─► killer-cli render loop:
            │
            for frame in 0..90:
            │
            └─► build_scene_for_frame(plan, frame)
                │
                ├─ Create Scene with lights, camera
                ├─ Add character nodes from CharacterDef
                ├─ Find current segment (by frame time)
                ├─ Get clip to play ("idle")
                ├─ Interpolate keyframes for this frame time
                ├─ Set node transforms
                ├─ Apply lighting
                ├─ Apply physics/cloth/VFX
                │
                └─► Scene {
                        root: Node {
                            name: "WatermelonHero",
                            transform: Transform { ... },
                            children: [
                                Node { name: "Body", ... },
                                Node { name: "Head", ... },
                                ...
                            ]
                        },
                        lights: [...],
                        camera: ViewportCamera { ... }
                    }
                    │
                    └─► killer-render::SoftwareRenderer::render()
                        │
                        ├─ Frustum culling
                        ├─ Rasterize scene triangles
                        ├─ Per-pixel Phong shading
                        ├─ Soft shadow lookup (PCF)
                        ├─ Composite passes
                        │
                        └─► Frame { width: 360, height: 640, pixels: [...] }
                            │
                            └─► Output: frame_0.png, frame_1.png, ...
```

---

## Module Organization

### killer-core Modules

| Module | Purpose | Exports |
|--------|---------|---------|
| **animation** | Clips, keyframes, blending | `Clip`, `Track`, `Key`, `AnimState`, blend functions |
| **ai_assist** | AI-driven animation/instruction parsing | `parse_instruction`, `Instruction` |
| **bake** | Texture baking, displacement maps | `bake_displacement`, `UdimSet` |
| **camera** | Camera paths, lenses, cinematic | `CameraPath`, `CameraKey`, `LENS_PRESETS` |
| **capture** | Production pipeline tools | `ai_inbetween`, `tracked_project`, `usd_import/export` |
| **character** | Predefined characters (Watermelon Hero) | `watermelon_superhero`, `build_character` |
| **cinematic** | Cinematic effects, grading | `CinematicSettings`, `ShotSpec` |
| **cloth** | Cloth simulation | Gravity, wind, constraints |
| **color** | Color utilities | `Color::rgb`, `Color::from_hex` |
| **compositing** | Render pass compositing | `CompGraph`, `CompNode`, `RenderPasses` |
| **concept** | Concept art tools, digital doubles | `concept_variants`, `PaintCanvas` |
| **core_engine** | Scene graph, ECS, dependency mgmt | `Scene`, `Node`, `Ecs`, `DependencyManager` |
| **crowd** | Crowd simulation, LOD | Instancing, occlusion |
| **curves** | NURBS, Bezier curves | `catmull_rom`, `cubic_bezier`, `NurbsCurve` |
| **dyntopo** | Dynamic topology sculpting | `dyntopo_dab`, `dyntopo_refine` |
| **editor** | UI layout, panels, hit testing | `Editor`, `Panel`, `Control` |
| **facial** | Facial animation, lip-sync, expressions | `FacialController`, `viseme_for`, `auto_blink` |
| **fluids** | Fluid simulation (SPH) | `SphFluid`, `ocean_height` |
| **framework** | Character building framework | `build_character`, `standard_rig`, `CharacterConfig` |
| **gi** | Global illumination, light probes | `IrradianceProbe`, `gi_lambert`, `hdr_sky` |
| **grooming** | Hair and fur systems | `FurSystem`, `HairSystem`, `GarmentPattern` |
| **hair** | Hair strand simulation | `HairStrand`, `HairSystem` |
| **math** | Linear algebra | `Vec3`, `Quat`, `Mat4` |
| **mesh** | (see modeling) | Procedural mesh generation |
| **modeling** | Procedural geometry | `boolean_union`, `extrude_face`, `array_radial` |
| **muscle** | Muscle deformation, anatomy | `Muscle`, `MuscleSystem` |
| **pathtrace** | Offline path tracing | `pathtrace_render`, `denoise_bilateral` |
| **physics** | Rigid bodies, collisions, cloth | `RigidBody`, `Constraint`, `World` |
| **production** | Production planning, animatics | `Screenplay`, `Animatic`, `ReferenceBoard` |
| **quality** | Quality specs, validation | `QualityProfile`, `QualitySpec`, `validate_rig` |
| **retopo** | Automatic retopology | Mesh optimization |
| **rig** | Character rigging (skeleton, IK) | `Rig`, `Bone`, `ik_pose`, `two_bone_ik` |
| **scene** | Scene graph, lights, materials | `Scene`, `Node`, `Light`, `Material`, `Mesh` |
| **sdf** | Signed distance fields | `SdfScene`, `SdfPrimitive`, `smooth_min` |
| **sculpt_mesh** | Sculpted mesh storage | `SculptMesh`, `SculptMeshStats` |
| **sculpting** | Brush-based sculpting | `SculptSession`, `Brush`, `apply_brush` |
| **texture** | UV mapping, texture baking | `uv_spherical`, `uv_planar`, `Texture` |
| **validate** | Mesh/scene validation | `validate_mesh`, `validate_scene` |
| **vehicle** | Vehicle systems, vehicles | `Vehicle` |
| **vfx** | Particle effects, emitters | `Emitter`, `Particle`, `simulate`, `PRESETS` |
| **viewport** | Viewport, gizmos, picking | `Viewport`, `GizmoAxis`, `pick_spheres` |
| **weather** | Weather effects, rain, snow | Particle storms |
| **worldgen** | Procedural world generation | `City`, `District`, `WorldStreamer` |

---

## Key Design Decisions

### 1. Scene Graph is Core

Everything in Studio is a **Node** in a hierarchical scene graph. This design:
- **Enables natural animation:** Parent transformations cascade to children
- **Supports instancing:** Characters can be instantiated many times
- **Integrates physics:** Nodes can have rigid bodies, cloth, joints
- **Facilitates VFX:** Emitters attach to nodes and move with them

```
Character Node
├─ Body (sphere, animated)
│  ├─ Head (sphere, inherits Body's transform)
│  │  ├─ LeftEye (animated rotations)
│  │  ├─ RightEye (animated rotations)
│  │  └─ Mouth (blend shapes or keyframes)
│  ├─ LeftArm (box, animated)
│  ├─ LeftHand (sphere, inherits LeftArm)
│  └─ LeftFinger* (follow hand)
└─ ...
```

### 2. Animation is Keyframe-Based

Clips store keyframes (time, position, rotation) per part. At runtime:
1. Find the segment currently playing
2. Get the clip for that segment
3. Find surrounding keyframes for current time
4. Interpolate (linear or smooth easing)
5. Apply to node transforms

This is **deterministic, reproducible, and editor-free** (all in Killer code).

### 3. Rendering is Behind a Trait

```rust
pub trait Renderer {
    fn render(&mut self, scene: &Scene, width: u32, height: u32) -> Frame;
}
```

v0.1 uses `SoftwareRenderer` (CPU). v0.5 will add `GpuRenderer` (wgpu). **Killer scripts never change.**

### 4. Deterministic VFX

Particle effects are **seeded and closed-form**, not simulated per-frame:
- Same render always produces identical output
- No floating-point accumulation drift
- Perfect for reproducible cinematics

### 5. MoviePlan Intermediate

The `MoviePlan` struct captures the **intent** of a Killer script:
- Segments (which character plays which clip)
- Poses (keyframed states)
- Poster frames
- Render settings

This decouples script execution from rendering, enabling:
- Parallel frame renders (future optimization)
- Serialization/playback
- Timeline editing tools

---

## Performance Considerations

### Culling Strategy

**Frustum culling:** Reject nodes outside the camera view.
```
Frame time (90 frames × 360×640 = typical):
├─ Frustum cull: O(node_count)
├─ Render culled nodes' triangles: O(visible_triangles)
└─ Shade pixels: O(width × height)
```

**Result:** Visible geometry dominates runtime, not node hierarchy depth.

### Supersampling

Render at 2x or 3x resolution, downscale for anti-aliasing:
```
Target: 360×640, 2x supersampling
Actual render: 720×1280 (4x pixel count)
Downscale factor: 2 (box filter)
Time: ~4x longer render, 2x memory
Quality: Anti-aliased, smooth edges
```

### Soft Shadows (PCF)

Percentage-Closer Filtering for soft shadows:
```
For each shaded pixel:
  Shadow depth lookup (filtered 3×3 or 5×5)
  Soft shadow factor 0-1
Cost: ~5-25 shadow texture lookups per pixel
```

---

## Extension Points

### Adding a New Module

To extend killer-core with a new feature:

1. **Create module file:** `crates/killer-core/src/my_feature.rs`
2. **Define public types:**
   ```rust
   pub struct MyFeature { ... }
   impl MyFeature { pub fn new() -> Self { ... } }
   ```
3. **Export from lib.rs:**
   ```rust
   pub mod my_feature;
   pub use my_feature::{MyFeature, ...};
   ```
4. **Expose to Killer (killer-vm):**
   ```rust
   // In killer-vm, add native function
   "my_feature.new" => { ... },
   "my_feature.do_something" => { ... },
   ```

### Adding a New Render Backend

To add a GPU renderer:

1. **Implement the Renderer trait:**
   ```rust
   pub struct GpuRenderer { ... }
   impl Renderer for GpuRenderer {
       fn render(&mut self, scene: &Scene, w: u32, h: u32) -> Frame { ... }
   }
   ```
2. **Instantiate in killer-cli:**
   ```rust
   let mut renderer = GpuRenderer::new(device, queue);
   let frame = renderer.render(&scene, 1920, 1080);
   ```
3. **No Killer changes needed.** The API is stable.

---

## Roadmap and Future

| Phase | Capability | Status |
|-------|-----------|--------|
| **v0.1** | 3D viewport, objects, camera, lighting, Killer scripting, watermelon hero | ✅ Done |
| **v0.2** | Full character creation, rigging, fruit cast | In progress |
| **v0.3** | Animation timeline UI, motion blending, multi-character | Planned |
| **v0.4** | Physics, VFX, destruction | Planned |
| **v0.5** | GPU rendering (wgpu/Vulkan), 4K/8K | Planned |
| **v0.6** | Audio sync, voice, music | Planned |
| **v0.7** | AI animation assistance, text-to-character | Planned |

---

## References

- **User Guide:** See [USER_GUIDE.md](USER_GUIDE.md)
- **API Reference:** See [API_REFERENCE.md](API_REFERENCE.md)
- **Examples:** `examples/` directory
- **Character Definitions:** `killer/characters/`
- **Animation Clips:** `killer/animations/`

---

## Glossary

| Term | Definition |
|------|-----------|
| **Killer** | Sai's programming language; v0.1 is an interpreter |
| **Movie Script** | A `.killer` file that generates a movie |
| **MoviePlan** | Intermediate representation: segments, clips, poses, render commands |
| **Segment** | One shot in the movie (a character performs a clip) |
| **Clip** | Animation sequence with keyframes |
| **Keyframe** | A pose (position + rotation) at a specific time |
| **Part** | A geometric component of a character (sphere, box, etc.) |
| **Scene Graph** | Hierarchical tree of Nodes (transforms, meshes, etc.) |
| **Node** | A scene graph element with transform and optional mesh |
| **Render Pass** | A specific output layer (beauty, depth, normal, shadow, etc.) |
| **Supersampling** | Render at higher resolution for anti-aliasing |
| **PCF** | Percentage-Closer Filtering (soft shadows) |
| **Frustum Culling** | Reject geometry outside the camera view |
| **IK** | Inverse Kinematics (skeleton constraint solving) |
| **Rigging** | Adding skeleton/bones to a character |
| **Blending** | Interpolating between animation poses |
| **VFX** | Visual Effects (particles, trails, emitters) |

---

**ClickNMix Studio: Where Studio grows Killer, not the other way around.** 🎬✨
