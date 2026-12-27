# Evaluation graph: change one input, recompute only what depends on it

Status: design plus a small prototype (`killer-vm/src/evaluation.rs`, cargo feature `evaluation`, off by default).
The prototype does not touch the scene, the command stack or rendering.

## Problem

A character's arm length is an input. Rig bone lengths, skin weights, the pose of animation clips that reach for
something, physics collision shapes and the render data (vertex buffers, acceleration structures) all derive from it.
Today a change re-derives by hand or not at all. Wanted: each derived value is declared with its inputs, cached, and
recomputed only when an input that matters changed.

## Model

* Node = a named value. Input nodes hold data; computed nodes hold a function of their dependencies.
* Edges point from a dependency to its dependents. The graph is a DAG; a cycle is a load-time error naming the path
  (`dependency cycle: a -> b -> c -> a`).
* Global revision counter. Each node stores `changed_at` (revision when its value last differed) and `verified_at`.
* `set(input, v)`: if `v` equals the old value nothing happens; else revision += 1 and `changed_at` = revision.
* `get(node)`: pull evaluation. Ensure dependencies first; recompute only if some dependency has
  `changed_at > verified_at`. If the new value equals the old one, `changed_at` is unchanged (early cutoff), so
  dependents stay cached even though a dependency was recomputed.
* `dirty_set(input)`: the transitive dependents in evaluation order, for a profiler or UI ("this edit makes 5 things stale").
* Order: depth first, names sorted at every step, so order and results do not depend on hash order or declaration order.

Example (tested): `arm.length` -> `rig.reach` -> {`skin.weights`, `anim.reach_clip`, `physics.shape`} -> `render.data`,
with `light.power` -> `light.energy` -> `render.data`. Changing `arm.length` recomputes 5 nodes and not
`light.energy`; setting `arm.length = 0.3` together with `arm.scale = 2` recomputes only `rig.reach`, because its
value is unchanged.

## Killer syntax (experiment)

```
input arm.length { 0.6 }
computed rig.reach {
    depends_on arm.length, arm.scale
    emit(arm_length * arm_scale)
}
```
Dots in names become underscores inside a body. The body is ordinary Killer; `emit(value)` returns the result.
Errors keep file line numbers. The syntax is parsed outside the movie grammar, so existing scripts are unaffected.

## How it would connect to the Studio (not built)

1. Inputs mirror scene properties; the editor's command stack stays the only writer. After each command (including
   undo and redo) the host calls `set` for the properties the command touched; undo needs no special support because
   it is just another property change.
2. Computed nodes live in a graph owned by the scene's derived-data cache: rig, skin, physics shapes, render data.
   Their Rust functions are registered as hosts; a Killer `computed` block may replace them one at a time.
3. Large values (meshes) are `Arc` handles so equality is a pointer or version test, not a deep compare.
4. Evaluation runs on demand (a frame needs render data) or in a worker with the cancel token.

## Risks and limits

* Equality on floats makes early cutoff exact only for exact repeats; a tolerance is a later option.
* Values are the language `Value` enum; large data needs a handle type.
* One thread; no incremental structural changes (nodes are declared before `finalize`).
* Scene-wide use needs a property table in Rust (see audit, missing 9) and is not part of this milestone.
