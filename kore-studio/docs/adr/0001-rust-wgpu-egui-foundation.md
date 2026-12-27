# 0001. Keep Rust, wgpu and egui as the runtime foundation

Status: Accepted (2026-12-27)

## Context

Studio already renders with wgpu, draws with egui and keeps its engine, project format and tests in Rust. Replacing any of them (a C++/Vulkan/Qt stack, a second scene system, a new renderer) would add months of work and risk without advancing the Killer milestones.

## Decision

Keep Rust for runtime infrastructure: mesh storage, undo stack, file format, wgpu rendering, egui drawing. New features extend these crates. No second scene system, no renderer or UI backend replacement.

## Consequences

Killer behaviour must reach these systems through small, tested seams (commands, host functions). Rewrites are out of scope until a measured limit appears.
