//! K-Studios GPU-ready raster path (Track 2).
//!
//! Honest scope: this VM has no GPU device and no wgpu/Vulkan
//! dependency is added. Nothing here executes on a GPU. What IS
//! built, tested and measured is the raster architecture a GPU
//! backend consumes, running today as a CPU fallback with
//! pixel-identical output to the legacy row-band path:
//!
//! - [`RenderPath`]: legacy bands vs tiled/binning rasterizer,
//!   selectable from Killer via `studio.render_path("tiled")`.
//! - Tile binning + tile culling: projected triangles are binned
//!   into screen tiles; empty tiles are culled (never scheduled),
//!   each tile rasterizes only its own bin, clipped to the tile.
//! - Depth prepass + early-z (opaque, non-carve triangles): a
//!   depth-only pass writes nearest depth per pixel; the shading
//!   pass rejects occluded fragments before any shading work.
//!   Carve triangles bypass early-z (their effective depth is
//!   the cavity wall, not the surface) and transparent layers
//!   keep back-to-front blending, so the final image is
//!   identical to the legacy path — proven by test.
//! - [`CommandBuffer`] / draw-list abstraction: passes, pipelines,
//!   bind groups and indexed draws in the order a wgpu/Vulkan
//!   backend would record them, with validation + text trace.
//! - [`FramebufferFormat`]: attachment formats named after the
//!   GPU formats they map to (no dependency, just the contract).
//! - [`RasterStats`]: measured frame ms, triangles, fragments
//!   tested / early-z rejected, pixels shaded, overdraw.

use std::fmt::Write as _;

/// Which raster path drives a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RenderPath {
    /// Original path: 4 horizontal row bands, front-to-back
    /// opaque sort, depth test inside shading. Default, so
    /// existing scripts render exactly as before.
    #[default]
    LegacyBands,
    /// GPU-ready path: tile binning/culling + depth prepass +
    /// early-z + recorded command buffer. CPU fallback executes
    /// it today; a future GPU backend consumes the same
    /// command buffer / draw list.
    TiledGpuReady,
}

impl RenderPath {
    pub fn parse(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "legacy" | "bands" | "cpu" => Some(Self::LegacyBands),
            "tiled" | "gpu_ready" | "gpu-ready" | "gpu" => {
                Some(Self::TiledGpuReady)
            }
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::LegacyBands => "legacy",
            Self::TiledGpuReady => "tiled",
        }
    }
}

/// Raster configuration for one frame (the "profile" a Killer
/// script selects; tile size is the main tuning knob).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RasterProfile {
    pub path: RenderPath,
    /// Tile edge in pixels (tiled path). Clamped 8..=256.
    pub tile_size: u32,
    /// Depth-only prepass before opaque shading (tiled path).
    pub depth_prepass: bool,
    /// Reject occluded fragments before shading (needs prepass).
    pub early_z: bool,
}

impl Default for RasterProfile {
    fn default() -> Self {
        // Tiled + depth prepass + early-z is the default now:
        // proven pixel-identical to legacy bands, occluded
        // fragments are rejected before shading (CPU speed gap).
        Self { path: RenderPath::TiledGpuReady, tile_size: 32,
               depth_prepass: true, early_z: true }
    }
}

impl RasterProfile {
    pub fn legacy() -> Self {
        Self { path: RenderPath::LegacyBands, tile_size: 32,
               depth_prepass: false, early_z: false }
    }
    pub fn tiled(tile_size: u32) -> Self {
        Self { path: RenderPath::TiledGpuReady,
               tile_size: tile_size.clamp(8, 256),
               depth_prepass: true, early_z: true }
    }
    /// Named presets selectable from Killer / CLI.
    pub fn parse(name: &str, tile_size: Option<u32>) -> Option<Self> {
        let path = RenderPath::parse(name)?;
        Some(match path {
            RenderPath::LegacyBands => Self::legacy(),
            RenderPath::TiledGpuReady => Self::tiled(tile_size.unwrap_or(32)),
        })
    }
}

/// Framebuffer attachment format contract. Names/byte sizes are
/// the GPU formats these map to (wgpu `TextureFormat` spelling);
/// the CPU fallback stores RGB8 color + f32 view-distance depth,
/// which is the same information at different precision/layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FramebufferFormat {
    Rgba8Unorm,
    Rgba8UnormSrgb,
    Bgra8UnormSrgb,
    Rgba16Float,
    Depth32Float,
    Depth24PlusStencil8,
}

impl FramebufferFormat {
    pub fn name(self) -> &'static str {
        match self {
            Self::Rgba8Unorm => "Rgba8Unorm",
            Self::Rgba8UnormSrgb => "Rgba8UnormSrgb",
            Self::Bgra8UnormSrgb => "Bgra8UnormSrgb",
            Self::Rgba16Float => "Rgba16Float",
            Self::Depth32Float => "Depth32Float",
            Self::Depth24PlusStencil8 => "Depth24PlusStencil8",
        }
    }
    pub fn bytes_per_pixel(self) -> usize {
        match self {
            Self::Rgba8Unorm | Self::Rgba8UnormSrgb
            | Self::Bgra8UnormSrgb | Self::Depth32Float
            | Self::Depth24PlusStencil8 => 4,
            Self::Rgba16Float => 8,
        }
    }
    pub fn is_depth(self) -> bool {
        matches!(self, Self::Depth32Float | Self::Depth24PlusStencil8)
    }
    /// Attachment memory for a frame of this size, in bytes.
    pub fn byte_size(self, width: u32, height: u32) -> usize {
        width as usize * height as usize * self.bytes_per_pixel()
    }
}

/// One indexed draw in the draw list. On a GPU backend this is
/// one `draw_indexed(index_count, 1, first_index, vertex_offset,
/// 0)`; the CPU fallback expands the same range per tile bin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawCall {
    pub label: String,
    pub pipeline: &'static str,
    pub index_count: u32,
    pub first_index: u32,
    pub vertex_offset: i32,
}

/// Recorded command stream for one frame, in submission order.
/// This is the abstraction boundary: scene extraction and the
/// rasterizer produce it, a GPU backend would replay it, and the
/// CPU fallback executes the identical pass structure.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    BeginRenderPass {
        label: String,
        color: Option<FramebufferFormat>,
        depth: Option<FramebufferFormat>,
        clear_depth: Option<f32>,
    },
    SetPipeline(&'static str),
    SetBindGroup { group: u32, label: &'static str },
    DrawIndexed(DrawCall),
    /// Tile/binning dispatch metadata for the tiled path: how
    /// many tiles exist, how many survived culling, bin entries.
    DispatchTiles { tiles_total: usize, tiles_touched: usize,
                    bin_entries: usize, tile_size: u32 },
    /// Post pass (SSAO/bloom/grade) as a compute-style dispatch.
    DispatchPost { label: &'static str, width: u32, height: u32 },
    EndRenderPass,
    Submit,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CommandBuffer {
    pub commands: Vec<Command>,
}

impl CommandBuffer {
    pub fn new() -> Self { Self::default() }
    pub fn push(&mut self, cmd: Command) { self.commands.push(cmd); }

    pub fn draw_calls(&self) -> impl Iterator<Item = &DrawCall> {
        self.commands.iter().filter_map(|c| match c {
            Command::DrawIndexed(d) => Some(d),
            _ => None,
        })
    }
    pub fn triangles_submitted(&self) -> usize {
        self.draw_calls().map(|d| (d.index_count / 3) as usize).sum()
    }

    /// Structural validation a GPU backend relies on: balanced
    /// passes, draws only inside a pass with a pipeline set,
    /// depth format actually a depth format, single Submit last.
    pub fn validate(&self) -> Result<(), String> {
        let mut in_pass = false;
        let mut pipeline_set = false;
        let mut submits = 0;
        for (i, cmd) in self.commands.iter().enumerate() {
            match cmd {
                Command::BeginRenderPass { label, depth, .. } => {
                    if in_pass {
                        return Err(format!("pass '{label}' begins inside a pass"));
                    }
                    if let Some(d) = depth {
                        if !d.is_depth() {
                            return Err(format!(
                                "pass '{label}' depth format {} is not depth",
                                d.name()));
                        }
                    }
                    in_pass = true;
                    pipeline_set = false;
                }
                Command::SetPipeline(_) => {
                    if !in_pass { return Err("SetPipeline outside pass".into()); }
                    pipeline_set = true;
                }
                Command::DrawIndexed(d) => {
                    if !in_pass {
                        return Err(format!("draw '{}' outside pass", d.label));
                    }
                    if !pipeline_set {
                        return Err(format!("draw '{}' with no pipeline", d.label));
                    }
                    if d.index_count % 3 != 0 {
                        return Err(format!(
                            "draw '{}' index_count {} not multiple of 3",
                            d.label, d.index_count));
                    }
                }
                Command::EndRenderPass => {
                    if !in_pass { return Err("EndRenderPass with no pass".into()); }
                    in_pass = false;
                }
                Command::Submit => {
                    submits += 1;
                    if i + 1 != self.commands.len() {
                        return Err("Submit is not the last command".into());
                    }
                }
                Command::SetBindGroup { .. } | Command::DispatchTiles { .. }
                | Command::DispatchPost { .. } => {}
            }
        }
        if in_pass { return Err("unterminated render pass".into()); }
        if submits != 1 { return Err(format!("expected 1 Submit, got {submits}")); }
        Ok(())
    }

    /// Human-readable trace (docs/demo/debug; also what a GPU
    /// backend log would print before submission).
    pub fn trace(&self) -> String {
        let mut out = String::new();
        for cmd in &self.commands {
            match cmd {
                Command::BeginRenderPass { label, color, depth, clear_depth } => {
                    let _ = writeln!(out, "BeginRenderPass {label} color={} depth={} clear_depth={}",
                        color.map(|f| f.name()).unwrap_or("none"),
                        depth.map(|f| f.name()).unwrap_or("none"),
                        clear_depth.map(|d| d.to_string()).unwrap_or_else(|| "load".into()));
                }
                Command::SetPipeline(p) => { let _ = writeln!(out, "  SetPipeline {p}"); }
                Command::SetBindGroup { group, label } => {
                    let _ = writeln!(out, "  SetBindGroup {group} {label}");
                }
                Command::DrawIndexed(d) => {
                    let _ = writeln!(out, "  DrawIndexed {} pipeline={} indices={} first={} vtx_offset={}",
                        d.label, d.pipeline, d.index_count, d.first_index,
                        d.vertex_offset);
                }
                Command::DispatchTiles { tiles_total, tiles_touched, bin_entries, tile_size } => {
                    let _ = writeln!(out, "DispatchTiles tile={tile_size}px tiles={tiles_touched}/{tiles_total} bin_entries={bin_entries}");
                }
                Command::DispatchPost { label, width, height } => {
                    let _ = writeln!(out, "DispatchPost {label} {width}x{height}");
                }
                Command::EndRenderPass => { let _ = writeln!(out, "EndRenderPass"); }
                Command::Submit => { let _ = writeln!(out, "Submit"); }
            }
        }
        out
    }
}

/// Screen-space tile grid + triangle bins for one phase.
/// Bins preserve submission (projected) order, which is what
/// makes tiled output pixel-identical to the legacy path: for
/// any pixel, its tile bin lists triangles in the same order
/// the legacy band scan visited them.
#[derive(Clone, Debug, Default)]
pub struct TileBins {
    pub tile_size: u32,
    pub tiles_x: usize,
    pub tiles_y: usize,
    /// Per-tile triangle indices (row-major tiles).
    pub bins: Vec<Vec<usize>>,
}

impl TileBins {
    /// Bin triangles by screen bbox `(min_x, min_y, max_x, max_y)`
    /// (float pixels, may extend off-screen). `indices` selects
    /// which triangles belong to this phase, in order.
    pub fn build(width: u32, height: u32, tile_size: u32,
                 bboxes: &[(f32, f32, f32, f32)],
                 indices: impl Iterator<Item = usize>) -> Self {
        let tile = tile_size.clamp(8, 256);
        let tiles_x = (width.max(1) as usize).div_ceil(tile as usize);
        let tiles_y = (height.max(1) as usize).div_ceil(tile as usize);
        let mut bins = vec![Vec::new(); tiles_x * tiles_y];
        for idx in indices {
            let (min_x, min_y, max_x, max_y) = bboxes[idx];
            if !(min_x.is_finite() && min_y.is_finite()
                 && max_x.is_finite() && max_y.is_finite()) {
                continue;
            }
            // Tile range overlapped by the bbox, clamped on-screen.
            // A bbox fully off-screen bins nowhere (tile culling).
            let tx0 = (min_x.floor() as i32).div_euclid(tile as i32);
            let tx1 = (max_x.floor() as i32).div_euclid(tile as i32);
            let ty0 = (min_y.floor() as i32).div_euclid(tile as i32);
            let ty1 = (max_y.floor() as i32).div_euclid(tile as i32);
            let (tx0, tx1) = (tx0.max(0), tx1.min(tiles_x as i32 - 1));
            let (ty0, ty1) = (ty0.max(0), ty1.min(tiles_y as i32 - 1));
            if tx0 > tx1 || ty0 > ty1 { continue; }
            for ty in ty0..=ty1 {
                for tx in tx0..=tx1 {
                    bins[ty as usize * tiles_x + tx as usize].push(idx);
                }
            }
        }
        Self { tile_size: tile, tiles_x, tiles_y, bins }
    }

    pub fn tiles_total(&self) -> usize { self.bins.len() }
    /// Tiles with at least one triangle (the rest are culled).
    pub fn tiles_touched(&self) -> usize {
        self.bins.iter().filter(|b| !b.is_empty()).count()
    }
    pub fn tiles_culled_empty(&self) -> usize {
        self.tiles_total() - self.tiles_touched()
    }
    pub fn bin_entries(&self) -> usize {
        self.bins.iter().map(|b| b.len()).sum()
    }
    pub fn max_bin(&self) -> usize {
        self.bins.iter().map(|b| b.len()).max().unwrap_or(0)
    }
    pub fn avg_bin_touched(&self) -> f32 {
        let touched = self.tiles_touched();
        if touched == 0 { 0.0 } else { self.bin_entries() as f32 / touched as f32 }
    }
    /// Inclusive pixel clip rect for tile `(tx, ty)`.
    pub fn tile_rect(&self, tx: usize, ty: usize,
                     width: u32, height: u32) -> (i32, i32, i32, i32) {
        let t = self.tile_size as i32;
        let x0 = tx as i32 * t;
        let y0 = ty as i32 * t;
        (x0, y0,
         (x0 + t - 1).min(width as i32 - 1),
         (y0 + t - 1).min(height as i32 - 1))
    }
}

/// Measured per-frame raster counters. Counts are real (incremented
/// in the rasterizer), never estimated.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RasterStats {
    pub path: RenderPath,
    pub tile_size: u32,
    pub width: u32,
    pub height: u32,
    /// Wall time of the whole native-resolution render (ms).
    pub frame_ms: f32,
    /// Wall time in collect/project/bin/prepass/raster phases (ms),
    /// i.e. before post (AO/bloom/DOF/grade).
    pub raster_ms: f32,
    pub triangles_submitted: usize,
    pub tiles_total: usize,
    pub tiles_touched: usize,
    pub tiles_culled_empty: usize,
    pub bin_entries: usize,
    pub max_bin: usize,
    /// Fragments that passed barycentric coverage in the depth
    /// prepass (opaque non-carve only; 0 on legacy path).
    pub depth_prepass_fragments: u64,
    /// Fragments coverage-tested in shading passes.
    pub fragments_tested: u64,
    /// Fragments rejected by early-z before shading (tiled only).
    pub early_z_rejected: u64,
    /// Whole tile-draws culled by tile depth range (Hi-Z style):
    /// triangle nearest depth behind the tile's farthest prepass
    /// depth, so every fragment would early-z reject.
    pub tile_culled_draws: u64,
    /// Fragments that actually ran the shading path and wrote.
    pub pixels_shaded: u64,
    /// Pixels covered by geometry (finite depth) at frame end.
    pub covered_pixels: u64,
}

impl RasterStats {
    /// Shaded fragments per covered pixel (>1 = overdraw that
    /// reached shading; early-z keeps this near 1 for opaque).
    pub fn overdraw(&self) -> f32 {
        if self.covered_pixels == 0 { 0.0 }
        else { self.pixels_shaded as f32 / self.covered_pixels as f32 }
    }
    /// Coverage-tested fragments per covered pixel (raw overdraw
    /// before depth rejection).
    pub fn tested_overdraw(&self) -> f32 {
        if self.covered_pixels == 0 { 0.0 }
        else { self.fragments_tested as f32 / self.covered_pixels as f32 }
    }
    pub fn summary(&self) -> String {
        format!(
            "raster path={} tile={} {}x{} frame={:.2}ms raster={:.2}ms \
             tris={} tiles={}/{} culled={} bin_entries={} max_bin={} \
             prepass_frags={} frags_tested={} early_z_rejected={} tile_culled_draws={} \
             pixels_shaded={} covered={} overdraw={:.2} tested_overdraw={:.2}",
            self.path.name(), self.tile_size, self.width, self.height,
            self.frame_ms, self.raster_ms, self.triangles_submitted,
            self.tiles_touched, self.tiles_total, self.tiles_culled_empty,
            self.bin_entries, self.max_bin, self.depth_prepass_fragments,
            self.fragments_tested, self.early_z_rejected,
            self.tile_culled_draws,
            self.pixels_shaded, self.covered_pixels,
            self.overdraw(), self.tested_overdraw())
    }
}

/// Per-thread fragment counters, summed after band threads join.
#[derive(Clone, Copy, Debug, Default)]
pub struct FragmentCounters {
    pub tested: u64,
    pub early_z_rejected: u64,
    pub tile_culled: u64,
    pub shaded: u64,
    pub prepass: u64,
}

impl FragmentCounters {
    pub fn add(&mut self, other: FragmentCounters) {
        self.tested += other.tested;
        self.early_z_rejected += other.early_z_rejected;
        self.tile_culled += other.tile_culled;
        self.shaded += other.shaded;
        self.prepass += other.prepass;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_parse_and_clamp() {
        assert_eq!(RasterProfile::parse("legacy", None).unwrap().path,
                   RenderPath::LegacyBands);
        let t = RasterProfile::parse("gpu_ready", Some(64)).unwrap();
        assert_eq!(t.path, RenderPath::TiledGpuReady);
        assert_eq!(t.tile_size, 64);
        assert!(t.depth_prepass && t.early_z);
        assert_eq!(RasterProfile::tiled(1).tile_size, 8);
        assert_eq!(RasterProfile::tiled(9999).tile_size, 256);
        assert!(RasterProfile::parse("vulkan", None).is_none());
        assert_eq!(RasterProfile::default().path, RenderPath::TiledGpuReady);
    }

    #[test]
    fn framebuffer_formats() {
        assert_eq!(FramebufferFormat::Rgba8UnormSrgb.bytes_per_pixel(), 4);
        assert_eq!(FramebufferFormat::Rgba16Float.byte_size(1920, 1080),
                   1920 * 1080 * 8);
        assert!(FramebufferFormat::Depth32Float.is_depth());
        assert!(!FramebufferFormat::Rgba8Unorm.is_depth());
    }

    #[test]
    fn tile_binning_culling_and_order() {
        // 128x64, tile 32 => 4x2 tiles.
        let bboxes = vec![
            (0.0, 0.0, 10.0, 10.0),      // tile (0,0)
            (40.0, 0.0, 90.0, 40.0),     // tiles x 1..2, y 0..1
            (-500.0, -500.0, -400.0, -400.0), // off-screen: culled
            (0.0, 0.0, 127.0, 63.0),     // every tile
        ];
        let bins = TileBins::build(128, 64, 32, &bboxes, 0..4);
        assert_eq!(bins.tiles_total(), 8);
        assert_eq!(bins.tiles_touched(), 8); // full-screen tri touches all
        assert!(!bins.bins.iter().flatten().any(|&i| i == 2),
                "off-screen triangle must bin nowhere");
        // Order preserved inside a bin (submission order).
        assert_eq!(bins.bins[0], vec![0, 3]);
        assert_eq!(bins.tile_rect(3, 1, 128, 64), (96, 32, 127, 63));
        // Without the full-screen tri, empty tiles are culled.
        let bins = TileBins::build(128, 64, 32, &bboxes, 0..3);
        assert!(bins.tiles_culled_empty() > 0);
        assert_eq!(bins.bin_entries(), 1 + 4);
        assert_eq!(bins.max_bin(), 1);
    }

    #[test]
    fn command_buffer_validation_and_trace() {
        let mut cb = CommandBuffer::new();
        cb.push(Command::BeginRenderPass {
            label: "depth_prepass".into(), color: None,
            depth: Some(FramebufferFormat::Depth32Float),
            clear_depth: Some(1.0) });
        cb.push(Command::SetPipeline("depth_only"));
        cb.push(Command::DrawIndexed(DrawCall {
            label: "opaque".into(), pipeline: "depth_only",
            index_count: 300, first_index: 0, vertex_offset: 0 }));
        cb.push(Command::EndRenderPass);
        cb.push(Command::Submit);
        assert!(cb.validate().is_ok());
        assert_eq!(cb.triangles_submitted(), 100);
        let trace = cb.trace();
        assert!(trace.contains("BeginRenderPass depth_prepass"));
        assert!(trace.contains("DrawIndexed opaque"));
        assert!(trace.trim_end().ends_with("Submit"));
        // Broken buffers are rejected, not silently submitted.
        let mut bad = CommandBuffer::new();
        bad.push(Command::DrawIndexed(DrawCall {
            label: "x".into(), pipeline: "p", index_count: 3,
            first_index: 0, vertex_offset: 0 }));
        bad.push(Command::Submit);
        assert!(bad.validate().is_err());
        let mut bad2 = CommandBuffer::new();
        bad2.push(Command::BeginRenderPass {
            label: "p".into(), color: None,
            depth: Some(FramebufferFormat::Rgba8Unorm), clear_depth: None });
        bad2.push(Command::EndRenderPass);
        bad2.push(Command::Submit);
        assert!(bad2.validate().is_err(), "color format as depth rejected");
    }
}
