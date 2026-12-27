# KORE Studio: Crowd Simulation and AI Systems (Workstream 8)

**Status:** Week 1 - Architecture & Design Phase  
**Timeline:** 6 weeks (Weeks 1-6 of parallel execution)  
**Branch:** `feature/crowds`

## Overview

This workstream implements a complete crowd simulation and AI system for KORE Studio, enabling the rendering and animation of 50,000+ agents with realistic behaviors, formations, and animations.

### Key Features

- **Crowd Agent System**: Individual agents with position, velocity, goals, and behavioral states
- **Behavior Trees**: Hierarchical decision-making system with selectors, sequences, actions, and conditions
- **Steering Behaviors**: Separation, alignment, cohesion, pursuit, evasion for realistic crowd motion
- **Formation System**: Wedge, line, square, circle formations for military/tactical crowds
- **Pathfinding**: A* algorithm with dynamic navigation mesh generation
- **Animation Blending**: Smooth locomotion transitions between walk, run, idle, idle_fidget states
- **GPU Rendering Optimization**: Instanced rendering with level-of-detail (LOD) system

## Architecture

### Core Crate: `studio-crowds`

Located at `crates/studio-crowds/`, the crate is organized into modules:

1. **agent.rs** - Agent entity system
   - `Agent`: Individual crowd member with physics and state
   - `AgentId`: Unique identifier for agents
   - `AgentState`: Behavioral state (Idle, Moving, Engaged, Fleeing, Waiting, Dead)
   - `AgentConfig`: Template configuration for agent types

2. **behavior.rs** - Behavior tree system
   - `BehaviorTree`: Complete decision tree for an agent
   - `BehaviorNode`: Trait for behavior tree nodes
   - `Selector`: OR logic (try each child until one succeeds)
   - `Sequence`: AND logic (all children must succeed)
   - `Behavior`: Concrete implementations (MoveToTarget, Wait, HasTarget, ReachedTarget)
   - `BehaviorResult`: Success/Running/Failure

3. **steering.rs** - Flocking and crowd behaviors
   - `SteeringBehavior`: Individual steering force producers
   - `SteeringType`: Types of steering (Separation, Alignment, Cohesion, Pursuit, Evasion, Seek, Arrive)
   - `SteeringMixer`: Combines multiple behaviors with weighting
   - Implementations of classic Boids algorithm behaviors

4. **formation.rs** - Army and group tactics
   - `Formation`: Defines slot positions for agents relative to a leader
   - `FormationType`: Line, Wedge, Square, Circle, Column
   - `FormationManager`: Manages multiple active formations
   - Tactical positioning calculations

5. **pathfinding.rs** - Navigation and path finding
   - `Path`: Waypoint sequence from start to goal
   - `Waypoint`: Individual point in a path
   - `NavigationMesh`: Graph of connected navigation nodes
   - `NavNode`: Individual navigation node
   - `PathFinder`: A* algorithm implementation
   - `PathRequest`: Async path finding requests

6. **animation.rs** - Locomotion and animation blending
   - `LocomotionState`: Animation states (Idle, Walk, Run, Sprint)
   - `AnimationClip`: Animation clip metadata
   - `AnimationBlend`: Smooth transition between animation states
   - `LocomotionCycle`: Per-creature-type animation configuration
   - `AnimationManager`: Animation state machine

7. **rendering.rs** - GPU optimization and rendering
   - `LodLevel`: Full/Medium/Low/Culled quality levels
   - `LodConfig`: Distance-based LOD configuration
   - `InstanceData`: GPU instance data structure (position, rotation, scale, blend, LOD)
   - `RenderBatch`: Batched instances for a single model/LOD
   - `CrowdRenderer`: Main rendering system with LOD and batching
   - `RenderingStats`: Performance metrics

8. **lib.rs** - Main simulation system
   - `CrowdSimulation`: Main crowd simulator managing all agents
   - `SpatialHash`: Efficient proximity queries
   - Integration of all systems

### Main Simulation Loop

```rust
let mut sim = CrowdSimulation::new();

// Spawn agents
let agent_id = sim.spawn_agent(Vec3::new(0.0, 0.0, 0.0), 0.5);

// Step simulation
loop {
    // Update behaviors
    for agent in sim.agents.values_mut() {
        agent.reset_steering();
        // Apply behavior tree
        // Apply steering behaviors
        agent.apply_steering(sim.dt);
        agent.update_animation_state();
    }
    
    // Update simulation
    sim.step();
}
```

## Implementation Timeline

### Week 1 (Complete) - Architecture & Design
- [x] Behavior tree editor infrastructure design
- [x] Agent architecture and state machine design
- [x] Core module organization
- [x] Spatial hash data structure for proximity queries

### Week 2-3 (In Progress) - Core Implementation
- [ ] Crowd agent simulation (complete implementation)
- [ ] Behavior tree runtime (full editor integration)
- [ ] Steering behaviors (all 7 types with weighting)
- [ ] Formation system (all formation types)
- [ ] A* pathfinding (working implementation with navmesh)
- [ ] 50+ unit tests
- [ ] Performance profiling for 10k agents

### Week 4-5 - Advanced Features
- [ ] Animation blending with locomotion cycles
- [ ] GPU rendering optimization and LOD
- [ ] Dynamic group formation changes
- [ ] Large crowd performance (10k+ agents)
- [ ] 50 behavior templates library
- [ ] Stress testing (10k-50k agents)

### Week 6 - Polish & Testing
- [ ] Stress test: 50k agents
- [ ] 50+ comprehensive behavior tests
- [ ] Performance benchmark (<100ms for 10k agents)
- [ ] Behavior library and templates
- [ ] Complete documentation
- [ ] Example scenes and demos

## Testing Strategy

### Unit Tests
- Agent creation and state transitions
- Behavior tree execution (selector, sequence, actions)
- Steering force calculations
- Formation position calculations
- Pathfinding (A* algorithm, navmesh)
- Animation blending and state transitions
- Spatial hash queries
- LOD calculations

### Integration Tests
- Full crowd simulation loop
- Behavior tree with multiple agents
- Formation movement and agent assignment
- Pathfinding with dynamic obstacles
- Animation blending in real-time

### Performance Tests
- 100 agents baseline
- 1,000 agents with behaviors
- 10,000 agents with formations
- 50,000 agents with LOD culling
- Target: <100ms per frame at 60 FPS (1.67ms per update)

## Dependencies

### Internal
- `studio-core`: Scene graph and asset management
- `studio-physics`: Collision detection and physics simulation
- `studio-render`: Rendering backend and mesh management
- `studio-animation`: Animation clip system integration

### External
- `glam = "0.34"`: Vector and matrix math
- `serde = "1.0"`: Serialization for configs and recordings
- `thiserror = "1"`: Error handling

## Success Criteria

1. **Functional**: 
   - Simulate 50k agents without crashes
   - Behavior trees execute deterministically
   - Formation changes are smooth and responsive

2. **Performance**:
   - 10k agents: <100ms per frame
   - 50k agents: <200ms per frame
   - GPU instancing reduces draw calls by 100x

3. **Completeness**:
   - 50+ unit tests passing
   - 50+ behavior templates
   - Full animation blending system
   - Comprehensive pathfinding

4. **Quality**:
   - Code documented and tested
   - Performance profiled and optimized
   - Behavior library well-organized
   - Example scenes demonstrating features

## File Structure

```
crates/studio-crowds/
├── Cargo.toml
└── src/
    ├── lib.rs              # Main simulation and CrowdSimulation
    ├── agent.rs            # Agent entities and states
    ├── behavior.rs         # Behavior trees
    ├── steering.rs         # Steering behaviors and Boids
    ├── formation.rs        # Formations and tactics
    ├── pathfinding.rs      # A* and navigation
    ├── animation.rs        # Animation blending and locomotion
    └── rendering.rs        # GPU optimization and LOD
```

## Integration Points

### With studio-core
- Scene graph integration for rendering
- Asset management for animation clips

### With studio-physics
- Collision avoidance using spatial hash
- Rigid body integration for agent physics

### With studio-render
- GPU instancing backend
- Mesh LOD management
- Material and shader integration

### With studio-animation
- Animation clip playback
- Skeletal animation blending

## Known Limitations (Week 1)

1. Behavior trees currently use trait objects (some runtime overhead)
2. Pathfinding is basic A* (no hierarchical pathfinding)
3. Animation clips are stubbed (need integration with studio-animation)
4. GPU rendering is simulated (need integration with studio-render)
5. No persistent formation groups yet (agents can join/leave dynamically)

## Next Steps

1. Create comprehensive test suite (50+ tests)
2. Implement full behavior tree editor
3. Add formation group management
4. Integrate with actual animation system
5. Performance profiling and optimization
6. GPU backend integration
7. Stress testing with 50k agents

## References

- Boids Algorithm: https://en.wikipedia.org/wiki/Boids
- Behavior Trees: https://en.wikipedia.org/wiki/Behavior_tree_(control_structure)
- Formation Flying: https://en.wikipedia.org/wiki/Formation_flying
- A* Pathfinding: https://en.wikipedia.org/wiki/A*_search_algorithm
- GPU Instancing: Efficient rendering of multiple meshes via GPU instance buffers
- Level of Detail: Distance-based geometry simplification

## Contacts & Responsibility

This workstream is part of KORE Studio's parallel execution system for 120 features in 6 weeks.

---

**Last Updated:** 2026-12-27  
**Status:** Architecture complete, ready for core implementation  
**Next Milestone:** Week 2-3 integration testing
