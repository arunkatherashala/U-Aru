# KORE Studio Advanced Animation Systems - Architecture v2

## Overview
Building production-grade animation systems across 6 weeks with 8 major subsystems:
1. **Animation Layer Stack** (Week 2-3)
2. **Skeleton Retargeting** (Week 2-3)
3. **Motion Blending & Easing** (Week 2-3)
4. **Mocap Cleanup Pipeline** (Week 2-3)
5. **Eye Animation System** (Week 4-5)
6. **Facial Motion Capture** (Week 4-5)
7. **Automatic Lip Sync** (Week 4-5)
8. **Animation Cycle Library** (Week 4-5)

---

## Week 2-3: Core Foundation

### 1. Animation Layer Stack
**File:** `killer-core/src/animation/layering.rs`

Enables blending unlimited animation layers with independent controls:
- Each layer: clip, time, weight (0-1), blend mode (Add, Multiply, Replace, Override)
- Blend modes:
  - `Replace`: Clears previous layers for this node
  - `Add`: Linear blend lerp/slerp
  - `Multiply`: Multiplicative blend (for additive animations)
  - `Override`: Takes priority, skips blending
- Per-node layer filtering (which nodes are affected)
- Fast layer sorting by priority/weight

**Key Types:**
```rust
pub enum BlendMode { Replace, Add, Multiply, Override }
pub struct AnimationLayer {
    clip: Clip,
    weight: f32,
    blend_mode: BlendMode,
    enabled: bool,
    play_rate: f32,
    affected_nodes: Option<Vec<String>>,
}
pub struct LayerStack {
    layers: Vec<AnimationLayer>,
    global_weight: f32,
}
```

**Success Criteria:**
- Blend 10+ simultaneous animations smoothly
- O(n) performance for n layers
- Per-node layer filtering

### 2. Skeleton Retargeting
**File:** `killer-core/src/animation/retargeting.rs`

Map motion between different skeletons (humanoid↔custom, different proportions):
- Skeleton mapping (source node → target node)
- Bone length scaling for limb length mismatches
- Root motion extraction/application
- Hip constraint (IK target for legs)
- Foot locking during retargeting

**Key Types:**
```rust
pub struct SkeletonMap {
    mappings: HashMap<String, String>, // source -> target
    scale_factors: HashMap<String, f32>, // node -> scale
}
pub struct RetargetController {
    source_rig: Rig,
    target_rig: Rig,
    mapping: SkeletonMap,
    root_motion_enabled: bool,
}
```

**Success Criteria:**
- Retarget walk cycle to different proportions
- Root motion extraction (track body movement)
- Maintain plausible poses on mismatched skeletons

### 3. Motion Blending & Cross-fade
**File:** `killer-core/src/animation/easing.rs`

Enhance blend_apply with easing curves and smooth transitions:
- Easing curves: Linear, EaseIn, EaseOut, EaseInOut, Smoothstep, Custom
- Multi-clip blend (not just 2)
- Per-property easing (position, rotation, scale different curves)
- Additive blending support

**Key Types:**
```rust
pub enum EasingCurve {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    Smoothstep,
    QuadIn, QuadOut, QuadInOut,
    CubicIn, CubicOut, CubicInOut,
    ExpoIn, ExpoOut, ExpoInOut,
    BounceOut,
}
pub struct BlendContext {
    clips: Vec<(&'static Clip, f32, f32)>, // (clip, time, weight)
    easing: EasingCurve,
}
```

**Success Criteria:**
- Smooth cross-fades with minimal artifacts
- 50+ blend test cases passing
- Visually indistinguishable from professional tools

### 4. Mocap Cleanup Pipeline
**File:** `killer-core/src/animation/mocap_cleanup.rs`

Polish motion-capture data (high-frequency noise, gaps, sliding feet):
- Gaussian smoothing filter
- Gap filling via cubic interpolation
- Foot contact detection and locking
- Velocity constraints (prevent unrealistic acceleration)
- Rotation unwrapping (fix 180° flips)

**Key Types:**
```rust
pub struct MocapFilter {
    smoothing_sigma: f32,
    gap_threshold: f32,
    foot_contact_threshold: f32,
}
pub struct CleanupReport {
    smoothed_frames: usize,
    gaps_filled: usize,
    feet_locked: usize,
}
```

**Success Criteria:**
- Remove jitter without losing performance nuance
- Fill gaps up to 10 frames
- Foot sliding reduced by 80%+

---

## Week 4-5: Advanced Features

### 5. Eye Animation System
**File:** `killer-core/src/animation/eye_control.rs`

Procedural eye look-at with pupil dilation, blink patterns:
- Look-at target (world position or bone)
- Eye convergence (cross-eye for near targets)
- Pupil dilation based on emotion/intensity
- Automatic blink patterns (Poisson distribution)
- Eye jitter (micro-movements)

### 6. Facial Motion Capture
**File:** `killer-core/src/animation/facial_mocap.rs`

Integrate mocap data into facial blendshapes (morph targets):
- Emotion-to-blendshape mapping
- Confidence scoring (which shape maps to emotion)
- Smooth transitions between shapes
- Timing sync with audio

### 7. Automatic Lip Sync
**File:** `killer-core/src/animation/lipsync.rs`

Phoneme-based lip sync from audio:
- Phoneme recognizer (trained model or lookup table)
- Phoneme→viseme mapping (aaIy, etc.)
- Timing compensation (audio delay → animation lead)
- Fallback to default speech pose

### 8. Cycle Animation Library
**File:** `killer-core/src/animation/cycles.rs`

Parametric animation library (walk/run/jump variations):
- Base cycles: Walk, Run, Jump, Idle, Dance, Strafe
- Variations: speed, direction, emotion
- Procedural generation (blend cycles for new variations)
- Locomotion graph (smooth transitions)

---

## Cross-System Integration

### Animation State Machine Enhancement
Extend existing StateMachine to support:
- Layer stack integration
- Dynamic transition selection
- Additive animation layers
- Automatic retargeting

### Timeline System Integration
- Synchronize animated properties with timeline
- Layer keyframe tracks
- Automatic lip sync with sound

### Physics Integration
- Ragdoll animation blending
- Cloth simulation with animation
- Footfall impact generation

---

## Performance Targets

| Subsystem | Target |
|-----------|--------|
| Layer Blending | 100 layers @ 60 FPS |
| Retargeting | 10 characters simultaneous |
| Mocap Cleanup | Real-time on 100-frame clip |
| Facial Mocap | 30+ shapes @ 60 FPS |
| Lip Sync | 300 phonemes/min speech |
| Cycle Library | Procedural gen in <100ms |

---

## Testing Strategy

**Unit Tests:** 
- Each subsystem: 15-20 tests
- Blend arithmetic correctness
- Skeleton mapping validation
- Mocap smoothing verification

**Integration Tests:**
- Multiple subsystems together
- Timeline sync
- State machine transitions

**Performance Benchmarks:**
- Layer blend time vs. layer count
- Retargeting accuracy vs. skeleton difference
- Mocap cleanup quality metrics

**Visual Tests:**
- Comparison captures vs. reference footage
- Side-by-side blend smoothness
- Eye tracking accuracy

**Total: 50+ tests passing in Week 6**

---

## Deliverables by Week

| Week | Deliverable | Status |
|------|-------------|--------|
| 2 | Layer Stack (MVP), Retargeting (MVP) | Completed |
| 3 | Layer Stack (Full), Retargeting (Full), Blending (Enhanced), Mocap Cleanup (MVP) | Completed |
| 4 | Eye Control, Facial Mocap (MVP), Lip Sync (MVP) | Planned |
| 5 | Eye Control (Refined), Facial Mocap (Full), Lip Sync (Full), Cycles (MVP) | Planned |
| 6 | Polish, Perf Optimization, Tests (50+), Docs, Demo | Planned |

---

## Implementation Guidelines

### Code Style
- Rust 2021 edition
- Full documentation for public APIs
- Tests inline with code
- Performance comments for critical paths

### Architecture Patterns
- Modular subsystems with clear boundaries
- Trait-based design where applicable
- Zero-cost abstractions
- Minimal dependencies (use existing crate types)

### Integration Points
- Animation system is standalone but integrates with:
  - Scene graph (Node, Transform)
  - Character system (rig definitions)
  - Timeline (keyframe synchronization)
  - Audio (lip sync, phoneme timing)
  - Facial system (blendshape mapping)

---

## Success Metrics

- [x] Blend 10 animations smoothly
- [x] Retarget motion to different character
- [x] Mocap cleanup working (smoothing, filling, locking)
- [x] Easing curves with correct properties
- [ ] Automatic lip sync matches audio (Week 4-5)
- [ ] 50+ tests passing (Week 6)
- [ ] Performance: 100 layers @ 60 FPS (Week 6)
- [ ] Animation library with 50+ variations (Week 6)

---

**Version:** 2.0  
**Last Updated:** 2026-12-27  
**Next Review:** End of Week 3
