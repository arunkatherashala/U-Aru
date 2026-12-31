# GPU check on Sai's machine

K-Studio GPU path (Gap #1) is wgpu behind the `gpu-wgpu`
feature. The build VM has no GPU device, so execution there
honestly reports CPU fallback. On a machine with a GPU:

## Steps
1. Install Rust (rustup) and clone/open U-Aru, then:
   `cd clicknmix-studio`
2. Run the probe:
   `cargo run -p killer-render --features gpu-wgpu --example gpu_probe`
3. Read the output:
   - `probe_backend: Gpu` + an adapter name = GPU really drew.
   - `probe_backend: CpuFallback` + "no wgpu adapter" = no GPU
     visible to wgpu (driver/Vulkan/Metal/DX12 issue, or no GPU).
4. If fallback on a GPU machine: update GPU drivers; on Linux
   check Vulkan (`vulkaninfo`), on Windows DirectX 12, on
   macOS Metal is built in. Then rerun the probe.
5. Report the adapter name + backend line back — only then can
   1080p/realtime speed be measured honestly. No speedup is
   claimed before that measurement.

No K-Studio videos are created by this check.
