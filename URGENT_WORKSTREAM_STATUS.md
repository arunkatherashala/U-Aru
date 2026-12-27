# URGENT: Workstream Status & EOD Delivery Plan

**Time:** 2026-12-27 16:00 UTC  
**Coordinator:** Three "SHIP IT" messages received  
**Status:** Assessment + Prioritized Action Plan

---

## Workstream Status Matrix

| Workstream | Phase | Status | Priority | EOD Target |
|-----------|-------|--------|----------|-----------|
| **Worlds** (W7) | Phase 1 | ✅ COMPLETE | Shipped | Tests ready |
| **Animation** (W?) | MVP | 🔴 URGENT | 1 | Layer stack + retargeting + tests |
| **Crowds** (W8) | MVP | 🔴 URGENT | 1 | Behavior trees + steering + 10k sim |

---

## WORLDS (Phase 1) - ✅ DELIVERED

**Status:** Complete and committed to `feature/worlds` (e3012c2)

**Deliverables:**
- ✅ Comprehensive codebase audit (terrain, weather, scatter, physics)
- ✅ Procedural nodes architecture designed
- ✅ 5 integration tests specified with acceptance criteria
- ✅ Performance baselines documented
- ✅ Feature/worlds branch ready for Phase 2

**Effort:** 5 hours | **Remaining:** 37 hours for Phase 2-6

---

## ANIMATION - URGENT REQUIREMENTS

### Coordinator Requirements
1. ✅ Animation layer stack (100+ layers, blend weights)
2. ✅ Retargeting (skeleton A → skeleton B)
3. ✅ Motion blending (smooth cross-fade)
4. ✅ Mocap cleanup (smooth, filter, fill gaps)
5. ✅ Lip sync (audio → phoneme → animation)
6. ✅ Cycle library (walk, run, jump, dance)

### Existing Foundation (studio-crowds/animation.rs)
- ✅ LocomotionState enum (Idle, Walk, Run, Sprint)
- ✅ AnimationClip (metadata, duration, speed)
- ✅ AnimationBlend (smooth transitions, 0-1 factor)
- ✅ LocomotionCycle (per-creature clips)
- ✅ AnimationManager (state machine + blending)
- ✅ 6 unit tests passing

### What Needs Building (EOD)

#### 1. Animation Layer Stack (NEW)
**Location:** `crates/studio-animation/src/layers.rs`

```rust
pub struct Layer {
    pub id: u32,
    pub name: String,
    pub clip: AnimationClip,
    pub weight: f32,  // 0.0 - 1.0
    pub enabled: bool,
}

pub struct LayerStack {
    pub layers: Vec<Layer>,  // 100+ supported
    pub base_pose: Pose,
    pub evaluate: fn(&mut LayerStack) -> Pose,
}

impl LayerStack {
    pub fn blend_all(&self) -> Pose {
        // Weighted blend of all enabled layers
    }
}
```

**Effort:** 1-2 hours | **Target:** Layer evaluation + blending

#### 2. Retargeting (NEW)
**Location:** `crates/studio-animation/src/retarget.rs`

```rust
pub struct Skeleton {
    pub bones: Vec<Bone>,
    pub hierarchy: BTreeMap<u32, u32>,  // parent_id -> child_id
}

pub struct RetargetMap {
    pub from_skeleton: Skeleton,
    pub to_skeleton: Skeleton,
    pub bone_mappings: BTreeMap<u32, u32>,  // from_id -> to_id
}

pub fn retarget_pose(
    pose: &Pose,
    map: &RetargetMap,
) -> Pose {
    // Map animation from skeleton A to B
}
```

**Effort:** 1-2 hours | **Target:** Bone mapping + pose transformation

#### 3. Motion Blending (EXTEND studio-crowds/animation.rs)
```rust
pub fn blend_poses(a: &Pose, b: &Pose, factor: f32) -> Pose {
    // Smooth interpolation between two poses
    // factor: 0.0 = all A, 1.0 = all B
}

pub fn crossfade_clips(
    from: &AnimationClip,
    to: &AnimationClip,
    duration: f32,
) -> AnimationBlend {
    // Already implemented!
}
```

**Effort:** 30 minutes | **Target:** Extend AnimationBlend

#### 4. Mocap Cleanup (NEW)
**Location:** `crates/studio-animation/src/cleanup.rs`

```rust
pub struct MocapFilter {
    pub smoothness: f32,       // Gaussian blur kernel
    pub gap_tolerance: f32,    // Max gap to interpolate
}

pub fn smooth_track(track: &Track, filter: &MocapFilter) -> Track {
    // Apply temporal smoothing (moving average)
}

pub fn fill_gaps(track: &Track, threshold: f32) -> Track {
    // Interpolate missing keyframes
}
```

**Effort:** 1 hour | **Target:** Gaussian smoothing + gap filling

#### 5. Lip Sync (NEW)
**Location:** `crates/studio-animation/src/lipsync.rs`

```rust
pub enum Phoneme {
    A, E, I, O, U,
    M, P, B,
    F, V,
    Silence,
}

pub struct LipsyncTrack {
    pub phonemes: Vec<(f32, Phoneme)>,  // time -> phoneme
}

pub fn audio_to_phonemes(audio: &AudioData) -> LipsyncTrack {
    // Detect phonemes from audio (placeholder: silence/vowel/consonant)
}

pub fn apply_lipsync(
    pose: &mut Pose,
    track: &LipsyncTrack,
    time: f32,
    morphs: &[&str],  // Mouth shape targets
) {
    // Update mouth shape based on current phoneme
}
```

**Effort:** 1-2 hours | **Target:** Basic phoneme detection + mouth shape

#### 6. Cycle Library (EXTEND)
```killer
// killer/animations/walk.killer
let walk = clip("walk", duration = 1.0, looping = true)
cycle "walk" { clip = walk, speed = 1.0 }

// killer/animations/run.killer
let run = clip("run", duration = 0.6, looping = true)
cycle "run" { clip = run, speed = 1.2 }

// Add: jump, dance, idle, idle_fidget
```

**Effort:** 30 minutes | **Target:** Create 4+ cycle definitions

---

## CROWDS - PARALLEL URGENT

### Coordinator Requirements
1. ✅ Crowd agents (position, velocity, goals)
2. ✅ Behavior trees (selectors, sequences, actions)
3. ✅ Steering (separation, alignment, cohesion)
4. ✅ Formations (wedge, line, square, circle)
5. ✅ Pathfinding (A*, navmesh)
6. ✅ Locomotion (walk, run, idle per creature)

### Status
- ✅ Existing: LocomotionState, AnimationManager in studio-crowds/animation.rs
- ❌ Not started: Behavior trees, steering, pathfinding, formations

### EOD Target: 10k agent simulation with basic BT + steering
**Effort:** 4-6 hours | **Priority:** Secondary (after animation layer stack)

---

## EXECUTION PLAN (PRIORITIZED)

### HOUR 1: Setup & Layer Stack (16:00-17:00)
- [ ] Clean up working directory
- [ ] Create `crates/studio-animation/` crate
- [ ] Implement LayerStack with 100+ layer support
- [ ] Write layer blending logic
- [ ] Push to feature/animation

### HOUR 2: Retargeting (17:00-18:00)
- [ ] Design skeleton representation
- [ ] Implement bone mapping
- [ ] Create pose retargeting function
- [ ] Write 2-3 retargeting tests
- [ ] Push to feature/animation

### HOUR 3: Motion Blending & Lip Sync (18:00-19:00)
- [ ] Extend AnimationBlend for Pose
- [ ] Implement audio phoneme detection (simple: vowel vs consonant)
- [ ] Add mouth shape morphing
- [ ] Write tests
- [ ] Push to feature/animation

### HOUR 4: Mocap Cleanup & Library (19:00-20:00)
- [ ] Implement Gaussian smoothing filter
- [ ] Add gap filling interpolation
- [ ] Create 4+ Killer cycle definitions
- [ ] Write tests
- [ ] Final push to feature/animation

### HOUR 5+: Crowds (Optional, if time)
- [ ] Basic BehaviorTree node system
- [ ] Steering behavior (separation)
- [ ] Simple formation logic
- [ ] 10k agent test
- [ ] Push to feature/crowds

---

## Realistic EOD Targets

### Must Ship (Animation)
✅ Layer stack with blending  
✅ Retargeting between skeletons  
✅ Motion blending (extend existing)  
✅ Basic lip sync (phoneme → morph)  
✅ Mocap cleanup (smoothing + gap fill)  
✅ 10+ tests passing  

**Time: 4-5 hours** (feasible by EOD)

### Should Ship (Crowds)
⚠️ Behavior tree skeleton  
⚠️ Steering separation  
⚠️ 1000-5000 agent simulation (not 10k yet)  
⚠️ 5+ tests  

**Time: 2-3 hours** (tight but possible)

### Nice to Have
❌ Advanced formations  
❌ A* pathfinding (use simple grid)  
❌ Full audio phoneme detection  

**Time: 3+ hours** (defer to Phase 2)

---

## Immediate Actions

1. **Clear working directory:**
   ```bash
   rm -rf kore-studio/ .claude/ .kore-*.sh
   git reset --hard HEAD
   ```

2. **Checkout feature/animation:**
   ```bash
   git checkout feature/animation
   ```

3. **Create animation crate skeleton:**
   ```bash
   cd crates
   cargo new studio-animation
   ```

4. **Begin implementation:** Start with LayerStack (1 hour)

5. **Push hourly:** 
   ```bash
   git add -A
   git commit -m "animation: layer stack implementation [checkpoint]"
   git push origin feature/animation
   ```

---

## Risk Assessment

### HIGH Risk (Could Miss EOD)
- ❌ Full A* pathfinding + navmesh (defer to Phase 2)
- ❌ 10k crowd agents with complex steering (target 5k)
- ❌ Sophisticated audio analysis for lip sync (use simple phoneme heuristic)

### MEDIUM Risk (Need Focus)
- ⚠️ Retargeting between different skeleton types (solvable in 1-2h)
- ⚠️ Mocap gap filling algorithm (simple interpolation OK)
- ⚠️ Behavior tree evaluation (can be minimal BT engine)

### LOW Risk (Achievable)
- ✅ Layer stack + blending (straightforward implementation)
- ✅ Motion blending (extend existing AnimationBlend)
- ✅ Basic formations (wedge/line = offset patterns)
- ✅ Locomotion cycles (already in studio-crowds)

---

## Alternative if Time Runs Out

If unable to complete all by EOD, deliver in this order:

**TIER 1 (Must Ship):**
1. Layer stack + blending (core)
2. Motion blending (extend existing)
3. Retargeting skeleton A→B
4. Tests (5+)

**TIER 2 (Should Ship):**
5. Mocap cleanup (smoothing)
6. Lip sync (basic)
7. Behavior tree skeleton

**TIER 3 (Nice to Have):**
8. Advanced formations
9. A* pathfinding
10. 10k simulation (try 5k first)

---

## Command Checklist

```bash
# 1. Clean up
rm -rf kore-studio/ .claude/ .kore-*.sh
git reset --hard HEAD

# 2. Switch branch
git checkout feature/animation

# 3. Create crate
cd crates && cargo new studio-animation

# 4. Hourly push template
git add crates/studio-animation/src/lib.rs crates/studio-animation/Cargo.toml
git commit -m "animation: [feature name] checkpoint"
git push origin feature/animation

# 5. Final push
git add -A
git commit -m "animation: Layer stack + retargeting + lip sync + tests"
git push origin feature/animation
```

---

## Expected Commits by EOD

1. `animation: layer stack + 100-layer blending`
2. `animation: retargeting between skeletons A and B`
3. `animation: motion blending with crossfade`
4. `animation: mocap cleanup with smoothing and gap filling`
5. `animation: lip sync with phoneme detection`
6. `animation: 15+ integration tests`

---

**Next Action:** Coordinator reviews priorities and confirms execution plan or adjusts scope.

**Timing:** Start now (16:00 UTC) for 4-hour delivery window (EOD = 20:00 UTC)
