# K-STUDIOS DEVELOPER GUIDE

## Quick Start

### Build
```bash
cargo build --release
```

### Test
```bash
cargo test --workspace
```

### Run Examples
```bash
cargo run --example killer_demo
```

## Architecture

### killer-core
Physics engine + scene management
- **Purpose:** Core simulation and scene graph
- **Key Types:** Body, Joint, Constraint, Transform
- **Performance:** Sub-millisecond physics step

### killer-vm
Scene interpretation virtual machine
- **Purpose:** Execute scene descriptions
- **Key Types:** Scene, Node, Command, State
- **Performance:** Sub-frame evaluation

### killer-render
GPU rendering pipeline
- **Purpose:** Render scenes to target
- **Key Types:** Mesh, Material, Shader, Framebuffer
- **Performance:** 60fps target (1080p)

### killer-cli
Command-line interface
- **Purpose:** Batch processing + automation
- **Commands:** render, bake, export, benchmark

## Development Workflow

1. **Create feature branch**
   ```bash
   git checkout -b feature/my-improvement
   ```

2. **Make changes**
   - Edit code in relevant crate
   - Add tests in crates/*/tests/
   - Update docs

3. **Test thoroughly**
   ```bash
   cargo test --workspace
   cargo test --release
   ```

4. **Commit & push**
   ```bash
   git add -A
   git commit -m "feature: description"
   git push origin feature/my-improvement
   ```

## Performance Guidelines

- Keep frame time <16.67ms (60fps)
- Profile before optimizing
- Avoid allocations in hot loops
- Use SIMD for math operations
- Cache expensive computations

## Testing Standards

- **Unit tests:** >80% coverage
- **Integration tests:** End-to-end workflows
- **Performance tests:** Regression detection
- **GPU tests:** Correctness validation

## Code Style

- Follow Rust 2021 idioms
- Use meaningful variable names
- Document public APIs
- Keep functions <100 lines
- Max 120 column width

## Common Tasks

### Add a new physics constraint
1. Define constraint type in killer-core/src/constraint.rs
2. Add solver in killer-core/src/solver.rs
3. Write tests in crates/killer-core/tests/
4. Update documentation

### Add a new rendering feature
1. Define shader in killer-render/src/shaders/
2. Add pipeline in killer-render/src/pipeline.rs
3. Write GPU tests
4. Benchmark performance

### Add CLI command
1. Define command in killer-cli/src/commands/
2. Add argument parsing
3. Integrate with VM execution
4. Add tests + examples

---

**Last Updated:** 2026-12-30
