//! ClickNMix Studio rendering engine — quality pass.
//!
//! CPU software renderer with the cinematic basics Sai asked for:
//! per-pixel smooth shading (wrap diffuse + subsurface feel), clearcoat
//! glossy specular for fruit skin, fresnel rim light, hemisphere ambient,
//! soft PCF shadows from the key light, radial-gradient studio
//! backdrops, vibrant color grading, and supersampling anti-aliasing
//! (render 2x/3x, downscale). Behind the [`Renderer`] trait so the
//! v0.5 wgpu/Vulkan GPU renderer replaces it without touching Killer
//! scripts.

pub mod audio;
pub mod caption;
pub mod export;
pub mod gpu;
pub mod hdri;
pub mod raster;
pub mod review;
pub mod sdf;

pub use raster::{Command, CommandBuffer, DrawCall, FramebufferFormat,
    RasterProfile, RasterStats, RenderPath, TileBins};

use std::path::Path;

use killer_core::math::{Mat4, Vec3};
use killer_core::scene::{CarveShape, Color, Material, Node, Scene,
    PATTERN_APPLE_SPECKLE, PATTERN_BANANA_RIDGES, PATTERN_DRAGON_SCALES,
    PATTERN_GRAPE_BLOOM, PATTERN_IRIS_RAYS, PATTERN_MELON_STRIPES,
    PATTERN_ORANGE_PORES, PATTERN_ROOF_TILES, PATTERN_STONE_BLOCKS,
    PATTERN_FABRIC_WEAVE, PATTERN_SKIN_PORES, PATTERN_STRAWBERRY_SEEDS,
    PATTERN_SUIT_SEAMS, PATTERN_PLAID, PATTERN_KNIT,
    PATTERN_DENIM, PATTERN_PINEAPPLE_DIAMOND, PATTERN_CITRUS_SLICE,
    PATTERN_FIBER_FUZZ, PATTERN_MANGO_BLUSH, TRIM_CHECKER, TRIM_MEANDER,
    TRIM_NONE, TRIM_STRIPE};

#[derive(Clone, Debug)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Frame {
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height, pixels: vec![0; (width * height * 3) as usize] }
    }
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 3] {
        let i = ((y * self.width + x) * 3) as usize;
        [self.pixels[i], self.pixels[i + 1], self.pixels[i + 2]]
    }
    fn set(&mut self, x: u32, y: u32, c: [u8; 3]) {
        let i = ((y * self.width + x) * 3) as usize;
        self.pixels[i..i + 3].copy_from_slice(&c);
    }
    pub fn write_ppm(&self, path: &Path) -> std::io::Result<()> {
        let mut out = format!("P6\n{} {}\n255\n", self.width, self.height).into_bytes();
        out.extend_from_slice(&self.pixels);
        std::fs::write(path, out)
    }
    pub fn write_png(&self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let file = std::fs::File::create(path)?;
        let writer = std::io::BufWriter::new(file);
        let mut encoder = png::Encoder::new(writer, self.width, self.height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut w = encoder.write_header()?;
        w.write_image_data(&self.pixels)?;
        Ok(())
    }
    /// Tent-filter downscale by integer factor (beauty-pass
    /// supersampling resolve). The old box filter weights every
    /// subpixel in the block equally and ignores neighbours, so
    /// a diagonal edge resolves to hard 0/50/100% steps —
    /// visible stair aliasing even at quality 2. A tent kernel
    /// (radius = factor, centre-weighted, reaching one block
    /// into each neighbour) spreads the edge over intermediate
    /// values like a real reconstruction filter. Flat fields
    /// resolve exactly (weights renormalise). Data passes
    /// (depth/normal/uv) keep the box filter below: tent would
    /// bleed values across silhouettes.
    fn downscale_tent(&self, factor: u32) -> Frame {
        if factor <= 1 {
            return self.clone();
        }
        let (w, h) = (self.width / factor, self.height / factor);
        let mut out = Frame::new(w, h);
        let f = factor as f32;
        for y in 0..h {
            for x in 0..w {
                let cx = x as f32 * f + (f - 1.0) / 2.0;
                let cy = y as f32 * f + (f - 1.0) / 2.0;
                let (mut acc, mut wsum) = ([0f32; 3], 0f32);
                let x0 = (cx - f).ceil() as i32;
                let x1 = (cx + f).floor() as i32;
                let y0 = (cy - f).ceil() as i32;
                let y1 = (cy + f).floor() as i32;
                for sy in y0..=y1 {
                    let wy = (1.0 - (sy as f32 - cy).abs() / f).max(0.0);
                    if wy <= 0.0 { continue; }
                    for sx in x0..=x1 {
                        let wx = (1.0 - (sx as f32 - cx).abs() / f).max(0.0);
                        if wx <= 0.0 { continue; }
                        // Edge replicate: renormalising over the
                        // clamped sample keeps borders exact.
                        let px = sx.clamp(0, self.width as i32 - 1) as u32;
                        let py = sy.clamp(0, self.height as i32 - 1) as u32;
                        let p = self.pixel(px, py);
                        let wgt = wx * wy;
                        for c in 0..3 { acc[c] += p[c] as f32 * wgt; }
                        wsum += wgt;
                    }
                }
                out.set(x, y, [
                    (acc[0] / wsum).round().clamp(0.0, 255.0) as u8,
                    (acc[1] / wsum).round().clamp(0.0, 255.0) as u8,
                    (acc[2] / wsum).round().clamp(0.0, 255.0) as u8,
                ]);
            }
        }
        out
    }
    /// FXAA-style edge anti-aliasing for quality-1 renders.
    /// q1 previously had NO AA (stair edges) and q2 costs 4x
    /// pixels; industry realtime engines (Unreal/Unity) run
    /// FXAA/TAA every frame instead. Luma-edge directed: only
    /// pixels on a strong luma edge blend toward the average
    /// along the edge direction; flat/detail areas are exact.
    pub fn fxaa(&self) -> Frame {
        let (w, h) = (self.width, self.height);
        if w < 3 || h < 3 { return self.clone(); }
        let luma = |p: [u8;3]| 0.2126*p[0] as f32 + 0.7152*p[1] as f32 + 0.0722*p[2] as f32;
        let mut out = self.clone();
        for y in 1..h-1 { for x in 1..w-1 {
            let c = self.pixel(x, y);
            let (n, s_, e, wst) = (self.pixel(x,y-1), self.pixel(x,y+1),
                                   self.pixel(x+1,y), self.pixel(x-1,y));
            let (lc, ln, ls, le, lw) = (luma(c), luma(n), luma(s_), luma(e), luma(wst));
            let range = lc.max(ln).max(ls).max(le).max(lw)
                      - lc.min(ln).min(ls).min(le).min(lw);
            if range < 32.0 { continue; } // not an edge: keep exact
            // Blend along the edge: if vertical gradient dominates,
            // edge runs horizontally -> average left/right, else up/down.
            let (a, b) = if (ln - ls).abs() > (le - lw).abs() { (wst, e) } else { (n, s_) };
            let mut k = ((range - 32.0) / 220.0).clamp(0.0, 0.35);
            if lc > 200.0 { k *= 0.3; } // preserve specular peaks
            out.set(x, y, [0,1,2].map(|i|
                (c[i] as f32 * (1.0-k) + (a[i] as f32 + b[i] as f32) * 0.5 * k)
                    .round().clamp(0.0,255.0) as u8));
        }}
        out
    }
    /// This frame as an image albedo texture (mips built).
    pub fn to_texture(&self) -> Option<killer_core::texture::Texture> {
        killer_core::texture::Texture::from_rgb8(
            self.width as usize, self.height as usize, &self.pixels)
    }
    /// Box-filter downscale by integer factor (data-pass
    /// supersampling resolve; beauty uses tent, above).
    fn downscale(&self, factor: u32) -> Frame {
        if factor <= 1 {
            return self.clone();
        }
        let (w, h) = (self.width / factor, self.height / factor);
        let mut out = Frame::new(w, h);
        let n = (factor * factor) as u32;
        for y in 0..h {
            for x in 0..w {
                let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
                for dy in 0..factor {
                    for dx in 0..factor {
                        let p = self.pixel(x * factor + dx, y * factor + dy);
                        r += p[0] as u32;
                        g += p[1] as u32;
                        b += p[2] as u32;
                    }
                }
                out.set(x, y, [((r + n/2) / n) as u8, ((g + n/2) / n) as u8, ((b + n/2) / n) as u8]);
            }
        }
        out
    }
}

pub trait Renderer {
    fn render(&mut self, scene: &Scene, width: u32, height: u32) -> Frame;
}

/// Per-frame culling statistics (performance phase: measurable).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RenderStats {
    pub triangles_total: usize,
    pub triangles_culled_frustum: usize,
    pub nodes_culled_frustum: usize,
    pub triangles_culled_backface: usize,
    pub triangles_drawn: usize,
}

/// Render passes for compositing (beauty/depth/normal/emission),
/// captured at output resolution during the beauty render.
#[derive(Clone, Debug)]
pub struct RenderPasses {
    pub width: u32,
    pub height: u32,
    pub beauty: Frame,
    pub depth: Frame,
    pub normal: Frame,
    pub emission: Frame,
    /// Unlit base color (material diagnostics).
    pub albedo: Frame,
    /// Key-light shadow factor, white = lit (shadow diagnostics).
    pub shadow: Frame,
    /// Breakdown: untextured grey clay shading (form check).
    pub clay: Frame,
    /// Breakdown: clay + wireframe edges + bone overlay (rig).
    pub rig: Frame,
    /// Breakdown: unlit textured albedo with UV checker proof.
    pub texture: Frame,
    /// UV coordinates encoded as R=u, G=v (texture diagnostics).
    pub uv: Frame,
}

/// Breakdown onion-skin (animation pass): previous/next clip
/// samples tinted red/cyan where their silhouette differs from
/// the current pose, over the current clay render. Static set
/// (floor/backdrop) cancels out, so only the moving character
/// trails show — the classic animation breakdown check.
pub fn onion_skin(prev: &RenderPasses, cur: &RenderPasses,
                  next: &RenderPasses) -> Frame {
    let mut out = cur.clay.clone();
    let mask = |p: &RenderPasses, i: usize| p.depth.pixels[i * 3] > 4;
    for i in 0..(cur.width * cur.height) as usize {
        let (a, b, c) = (mask(prev, i), mask(cur, i), mask(next, i));
        let tint = match (a && !b, c && !b) {
            (true, true) => Some([200u8, 90, 220]),
            (true, false) => Some([235, 70, 60]),
            (false, true) => Some([60, 200, 235]),
            (false, false) => None,
        };
        if let Some(t) = tint {
            for ch in 0..3 {
                out.pixels[i * 3 + ch] =
                    ((out.pixels[i * 3 + ch] as u32 + t[ch] as u32 * 2) / 3) as u8;
            }
        }
    }
    out
}

fn draw_line(frame: &mut Frame, x0: f32, y0: f32, x1: f32, y1: f32,
             color: [u8; 3], thick: i32) {
    let steps = ((x1 - x0).abs().max((y1 - y0).abs()) as i32).max(1);
    for s in 0..=steps {
        let t = s as f32 / steps as f32;
        let (cx, cy) = ((x0 + (x1 - x0) * t) as i32, (y0 + (y1 - y0) * t) as i32);
        for dy in -thick..=thick { for dx in -thick..=thick {
            let (x, y) = (cx + dx, cy + dy);
            if x >= 0 && y >= 0 && x < frame.width as i32 && y < frame.height as i32 {
                frame.set(x as u32, y as u32, color);
            }
        }}
    }
}

/// 3x5 label glyphs for breakdown panel titles (no font engine
/// in the CPU renderer; only the letters the titles need).
fn glyph(c: char) -> [&'static str; 5] {
    match c {
        'A' => ["010","101","111","101","101"],
        'C' => ["011","100","100","100","011"],
        'E' => ["111","100","110","100","111"],
        'F' => ["111","100","110","100","100"],
        'G' => ["011","100","101","101","011"],
        'I' => ["111","010","010","010","111"],
        'L' => ["100","100","100","100","111"],
        'M' => ["101","111","111","101","101"],
        'N' => ["101","111","111","101","101"],
        'O' => ["010","101","101","101","010"],
        'R' => ["110","101","110","101","101"],
        'S' => ["011","100","010","001","110"],
        'T' => ["111","010","010","010","010"],
        'U' => ["101","101","101","101","111"],
        'X' => ["101","101","010","101","101"],
        'Y' => ["101","101","010","010","010"],
        _ => ["000","000","000","000","000"],
    }
}

fn draw_label(frame: &mut Frame, x0: u32, y0: u32, text: &str) {
    let scale = 3u32;
    for (i, c) in text.chars().enumerate() {
        for (row, bits) in glyph(c).iter().enumerate() {
            for (col, b) in bits.bytes().enumerate() {
                if b != b'1' { continue; }
                for dy in 0..scale { for dx in 0..scale {
                    let x = x0 + (i as u32 * 4 + col as u32) * scale + dx;
                    let y = y0 + row as u32 * scale + dy;
                    if x < frame.width && y < frame.height {
                        frame.set(x, y, [245, 245, 245]);
                    }
                }}
            }
        }
    }
}

/// VFX-breakdown sheet: RIG / ANIMATION / CLAY / NORMALS /
/// TEXTURES / FINAL in one labelled 3x2 image (the reel order:
/// structure first, final beauty last). `animation` is the
/// onion-skin frame from [`onion_skin`].
pub fn breakdown_sheet(passes: &RenderPasses, animation: &Frame,
                       cell_w: u32, cell_h: u32) -> Frame {
    let label_h = 26u32;
    let mut sheet = Frame::new(cell_w * 3, (cell_h + label_h) * 2);
    let panels: [(&Frame, &str); 6] = [
        (&passes.rig, "RIG"), (animation, "ANIMATION"),
        (&passes.clay, "CLAY"), (&passes.normal, "NORMALS"),
        (&passes.texture, "TEXTURES"), (&passes.beauty, "FINAL"),
    ];
    for (i, (panel, title)) in panels.iter().enumerate() {
        let (ox, oy) = ((i as u32 % 3) * cell_w, (i as u32 / 3) * (cell_h + label_h));
        for y in 0..label_h { for x in 0..cell_w {
            sheet.set(ox + x, oy + y, [18, 18, 22]);
        }}
        draw_label(&mut sheet, ox + 10, oy + 5, title);
        let cell = panel.downscale_to(cell_w, cell_h);
        for y in 0..cell_h {
            let src = ((y * cell_w) * 3) as usize;
            let dst = (((oy + label_h + y) * sheet.width + ox) * 3) as usize;
            sheet.pixels[dst..dst + (cell_w * 3) as usize]
                .copy_from_slice(&cell.pixels[src..src + (cell_w * 3) as usize]);
        }
    }
    sheet
}

/// Compositor settings: bloom/glare, color grade, depth fog,
/// film grain, vignette. Applied in display space after grading.
#[derive(Clone, Copy, Debug)]
pub struct CompositeSettings {
    pub bloom: f32,       // 0..1 strength
    pub bloom_threshold: f32, // luminance 0..1 where bloom starts
    pub glare: f32,       // horizontal anamorphic streak 0..1
    pub exposure: f32,    // multiplier
    pub temperature: f32, // -1 cool .. +1 warm
    pub saturation: f32,  // 1 = neutral
    pub fog_density: f32, // depth fog 0..1
    pub fog_color: [u8; 3],
    pub grain: f32,       // film grain 0..1
    pub vignette: f32,    // 0..1
    pub seed: u64,        // grain determinism (frame number)
}

impl Default for CompositeSettings {
    fn default() -> Self {
        Self { bloom: 0.22, bloom_threshold: 0.88, glare: 0.08, exposure: 1.0, temperature: 0.05,
               saturation: 1.0, fog_density: 0.0, fog_color: [90, 70, 130],
               grain: 0.0, vignette: 0.55, seed: 0 }
    }
}

/// Effective clearcoat under a rich preset. Root cause of the
/// flat/pastel hero read: fruit-skin presets author clearcoat
/// 0.06-0.18 (apple 0.08, melon 0.06, banana 0.12, orange
/// 0.10), and rich gloss only *scaled* that small number and
/// only tightened roughness above a 0.15 gate — so
/// `studio.rich("vinyl")` barely touched most heroes while
/// Sai's originals are glossy. When a rich preset asks for
/// gloss > 1, fruit-like materials (strong subsurface, not
/// metal) gain a clearcoat floor proportional to the gloss
/// request; cloth/skin/metal keep their authored read, and
/// no rich preset (gloss = 1) changes nothing.
fn effective_clearcoat(mat: &Material, rich_gloss: f32) -> f32 {
    if rich_gloss <= 1.001 || mat.metallic > 0.05 || mat.subsurface < 0.35 {
        return mat.clearcoat;
    }
    (mat.clearcoat + (rich_gloss - 1.0) * 0.35).clamp(0.0, 0.85)
}

/// Native tone curve (own renderer — NOT Blender/Cycles).
/// Aces = previous filmic curve. AgxLike = AgX-style inset/log/
/// sigmoid/outset approximation: saturated fruit reds/magentas roll
/// toward pastel instead of clipping to neon, highlights desaturate
/// gradually (Blender AgX behaviour, reimplemented here).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToneCurve { Aces, AgxLike }

/// Worker threads for band raster + background + post.
/// Was hard-coded 4 bands: on Sai's machine (more cores) that
/// left CPU idle; 2 bands/core balances uneven triangle load.
pub fn render_threads() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4)
        .clamp(1, 32)
}

pub struct SoftwareRenderer {
    zbuffer: Vec<f32>,
    normal_buffer: Vec<u8>,
    emission_buffer: Vec<u8>,
    albedo_buffer: Vec<u8>,
    shadow_buffer: Vec<u8>,
    uv_buffer: Vec<u8>,
    /// HDR exposure multiplier applied before ACES (Visual Quality
    /// 2.0: <1 tames white clipping in magic-heavy scenes).
    pub exposure: f32,
    /// Supersampling factor: 1 = off, 2 = quality, 3 = poster.
    pub supersample: u32,
    /// FXAA at quality 1 (no supersampling): edge AA without
    /// the 4x pixel cost. Default on; q2/q3 already resolve AA.
    pub fxaa: bool,
    /// HDRI-style equirect environment image for reflections/GI
    /// probe. None = gradient probe (legacy). Roughness selects
    /// mip level, like prefiltered env maps in Unreal/Unity.
    pub env_texture: Option<std::sync::Arc<killer_core::texture::Texture>>,
    /// Multiplier for env_texture (studio.hdri(file, intensity)).
    /// Env pixels are LINEAR HDR (may exceed 1.0) — see hdri.rs.
    pub env_intensity: f32,
    pub stats: RenderStats,
    pub composite: CompositeSettings,
    /// Capture depth/normal/emission passes on the next renders.
    pub capture_passes: bool,
    pub passes: Option<RenderPasses>,
    /// Tone curve; ULTRA profile forces AgxLike.
    pub tone_curve: ToneCurve,
    /// Area-softbox amount 0..1: widens the key-light specular
    /// lobe + softens the diffuse terminator (large emitter).
    /// ULTRA profile raises this to at least 0.85.
    pub softbox: f32,
    /// Edge-aware denoise strength 0..1 (bilateral approx using
    /// luminance + depth edges). ULTRA raises to at least 0.55.
    pub denoise: f32,
    /// Track 2 raster path: legacy bands (default) or the
    /// GPU-ready tiled path (binning + depth prepass + early-z
    /// + command buffer), CPU fallback, identical output.
    /// Killer: `studio.render_path("tiled" [, tile_px])`.
    pub raster_profile: RasterProfile,
    /// Measured counters from the last native render.
    pub raster_stats: RasterStats,
    /// Command buffer recorded for the last native render
    /// (the draw list a GPU backend would replay).
    pub last_command_buffer: Option<CommandBuffer>,
}

impl Default for SoftwareRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl SoftwareRenderer {
    pub fn new() -> Self {
        Self { zbuffer: Vec::new(), normal_buffer: Vec::new(), emission_buffer: Vec::new(),
               albedo_buffer: Vec::new(), shadow_buffer: Vec::new(), uv_buffer: Vec::new(), exposure: 0.82,
               supersample: 2, fxaa: true, env_texture: None, env_intensity: 1.0, stats: RenderStats::default(),
               composite: CompositeSettings::default(),
               capture_passes: false, passes: None,
               tone_curve: ToneCurve::Aces, softbox: 0.0, denoise: 0.0,
               raster_profile: RasterProfile::default(),
               raster_stats: RasterStats::default(),
               last_command_buffer: None }
    }
    pub fn with_quality(supersample: u32) -> Self {
        Self { zbuffer: Vec::new(), normal_buffer: Vec::new(), emission_buffer: Vec::new(),
               albedo_buffer: Vec::new(), shadow_buffer: Vec::new(), uv_buffer: Vec::new(), exposure: 0.82,
               supersample: supersample.clamp(1, 3), fxaa: true, env_texture: None, env_intensity: 1.0, stats: RenderStats::default(),
               composite: CompositeSettings::default(),
               capture_passes: false, passes: None,
               tone_curve: ToneCurve::Aces, softbox: 0.0, denoise: 0.0,
               raster_profile: RasterProfile::default(),
               raster_stats: RasterStats::default(),
               last_command_buffer: None }
    }
    /// Effective native-quality settings for a scene: the ULTRA
    /// profile (studio.quality("ultra") in Killer) turns on
    /// AgX-like tone, area softbox and denoise in OUR renderer.
    fn quality_for(&self, scene: &Scene) -> (ToneCurve, f32, f32) {
        if scene.profile == killer_core::QualityProfile::Ultra {
            (ToneCurve::AgxLike, self.softbox.max(0.85), self.denoise.max(0.55))
        } else {
            (self.tone_curve, self.softbox, self.denoise)
        }
    }
}

/// Roadmap step 4 carve in world space: center + axis vectors
/// (axis direction * world radius, so node scale/rotation and
/// animation are baked in at collect time). Axes stay mutually
/// orthogonal under TRS transforms, which keeps the analytic
/// SDF / ray intersection exact in carve-local coordinates.
#[derive(Clone, Copy)]
struct WorldCarve {
    shape: CarveShape,
    center: Vec3,
    axes: [Vec3; 3],
    softness: f32,
    interior: Option<Color>,
}

#[derive(Clone)]
struct Tri {
    pts: [Vec3; 3],
    normals: [Vec3; 3],
    uvs: [[f32; 2]; 3],
    material: Material,
    /// Carve volumes on the owning node (None for almost all
    /// triangles; Arc so per-triangle clone stays cheap).
    carves: Option<std::sync::Arc<[WorldCarve]>>,
    /// Image albedo texture from the owning node (Arc clone).
    texture: Option<std::sync::Arc<killer_core::texture::Texture>>,
    /// Pass 3: far-side facet of a transmissive part, kept
    /// through backface culling so internal reflections show
    /// through the front surface. False for everything else.
    backface: bool,
}

/// Pass 3 caustic caster: one transmissive part large enough
/// to throw a tinted light pool on the studio floor.
#[derive(Clone, Copy)]
struct Caustic {
    center: Vec3,
    radius: f32,
    tint: Color,
    strength: f32,
}

/// Camera frustum planes (near/left/right/bottom/top) for node culling.
struct Frustum { cam: Vec3, forward: Vec3, right: Vec3, up: Vec3, half_w: f32, half_h: f32 }
impl Frustum {
    fn culls(&self, corners: &[Vec3]) -> bool {
        // Culled only if every corner is outside the same plane.
        let tests: [fn(&Frustum, Vec3) -> bool; 5] = [
            |f, d| d.dot(f.forward) < 0.15,
            |f, d| d.dot(f.right) + f.half_w * d.dot(f.forward) < 0.0,
            |f, d| d.dot(f.right) - f.half_w * d.dot(f.forward) > 0.0,
            |f, d| d.dot(f.up) + f.half_h * d.dot(f.forward) < 0.0,
            |f, d| d.dot(f.up) - f.half_h * d.dot(f.forward) > 0.0,
        ];
        tests.iter().any(|t| corners.iter().all(|c| t(self, *c - self.cam)))
    }
}

/// Collects draw triangles (frustum-culled per node) and shadow
/// triangles (everything, so off-screen casters still shadow).
fn collect(node: &Node, parent: Mat4, frustum: &Frustum,
           draw: &mut Vec<Tri>, shadow: &mut Vec<Tri>,
           caustics: &mut Vec<Caustic>, stats: &mut RenderStats,
           joints: &std::collections::HashMap<String, Mat4>) {
    if !node.visible { return; }
    let world = parent * node.transform.matrix();
    if let (Some(mesh), Some(material)) = (&node.mesh, &node.material) {
        stats.triangles_total += mesh.indices.len();
        let (mut lo, mut hi) = mesh.bounds();
        if node.skin.is_some() {
            // Bent limbs leave rest bounds; don't frustum-cull.
            let pad = (hi - lo) * 0.55;
            lo = lo - pad; hi = hi + pad;
        }
        let corners: Vec<Vec3> = (0..8).map(|i| world.transform_point(Vec3::new(
            if i & 1 == 0 { lo.x } else { hi.x },
            if i & 2 == 0 { lo.y } else { hi.y },
            if i & 4 == 0 { lo.z } else { hi.z }))).collect();
        let culled = frustum.culls(&corners);
        if culled {
            stats.nodes_culled_frustum += 1;
            stats.triangles_culled_frustum += mesh.indices.len();
        }
        // Pass 3: large transmissive parts cast a caustic pool.
        // Small facet chips are excluded — dozens of overlapping
        // pools read as blotches, one pool per gem mass reads
        // as focused light.
        if material.transmission > 0.3 && material.internal > 0.01
            && material.alpha < 0.99 && caustics.len() < 24 {
            let (mut lo_w, mut hi_w) = (corners[0], corners[0]);
            for c in &corners {
                lo_w = Vec3::new(lo_w.x.min(c.x), lo_w.y.min(c.y), lo_w.z.min(c.z));
                hi_w = Vec3::new(hi_w.x.max(c.x), hi_w.y.max(c.y), hi_w.z.max(c.z));
            }
            let radius = ((hi_w.x - lo_w.x).max(hi_w.z - lo_w.z)) * 0.5;
            if radius >= 0.38 {
                caustics.push(Caustic {
                    center: (lo_w + hi_w) * 0.5,
                    radius,
                    tint: material.color,
                    strength: material.transmission * material.internal
                        * (1.0 + 0.30 * material.layer.clamp(0.0, 2.0)),
                });
            }
        }
        // Carve volumes follow the node's world transform, so a
        // mouth carved into an animated body stays in the face.
        let carves: Option<std::sync::Arc<[WorldCarve]>> = if node.carves.is_empty() {
            None
        } else {
            Some(node.carves.iter().map(|c| WorldCarve {
                shape: c.shape,
                center: world.transform_point(c.center),
                axes: [
                    world.transform_dir(Vec3::new(c.radii.x, 0.0, 0.0)),
                    world.transform_dir(Vec3::new(0.0, c.radii.y, 0.0)),
                    world.transform_dir(Vec3::new(0.0, 0.0, c.radii.z)),
                ],
                softness: c.softness,
                interior: c.interior,
            }).collect::<Vec<_>>().into())
        };
        // Transform each vertex once (shared by ~6 triangles).
        // Phase 3: skinned meshes deform by LBS in local space
        // first (rest pose = identity, byte-identical).
        let (local_pts, local_normals) = match &node.skin {
            Some(skin) => killer_core::rig::skin_deform(
                skin, mesh, world, joints),
            None => (mesh.positions.clone(), mesh.normals.clone()),
        };
        let pts: Vec<Vec3> = local_pts.iter()
            .map(|p| world.transform_point(*p)).collect();
        let normals: Vec<Vec3> = local_normals.iter()
            .map(|n| world.transform_normal(*n).normalize()).collect();
        for tri in &mesh.indices {
            let t = Tri {
                pts: [pts[tri[0] as usize], pts[tri[1] as usize], pts[tri[2] as usize]],
                normals: [normals[tri[0] as usize], normals[tri[1] as usize], normals[tri[2] as usize]],
                uvs: [mesh.uv(tri[0] as usize), mesh.uv(tri[1] as usize), mesh.uv(tri[2] as usize)],
                material: *material,
                carves: carves.clone(),
                texture: node.texture.clone(),
                backface: false,
            };
            // Visual Quality 2.0 root-cause fix: emissive geometry
            // (VFX particles/rings, rain streaks, glowing windows)
            // must not cast shadows — it fragmented the ground with
            // dark acne-like patterns in Benchmark 01.
            let em = material.emissive;
            let em_lum = 0.2126 * em.r + 0.7152 * em.g + 0.0722 * em.b;
            if em_lum < 0.16 && material.alpha >= 0.99 { shadow.push(t.clone()); }
            if !culled { draw.push(t); }
        }
    }
    for child in &node.children {
        collect(child, world, frustum, draw, shadow, caustics, stats, joints);
    }
}

// ------------------------------------------------------------- shadows

struct ShadowMap {
    size: usize,
    depth: Vec<f32>,
    right: Vec3,
    up: Vec3,
    forward: Vec3,
    extent: f32,
}

impl ShadowMap {
    fn build(tris: &[Tri], light_dir: Vec3) -> ShadowMap {
        let size = 1024usize;
        let forward = light_dir.normalize();
        let right = forward.cross(Vec3::Y).normalize();
        let up = right.cross(forward).normalize();
        let mut extent = 8.0f32;
        for tri in tris { for p in &tri.pts {
            extent = extent.max(p.dot(right).abs()).max(p.dot(up).abs());
        }}
        // Focus the map on the battle area: fitting the whole
        // city/terrain (extent 40) made texels ~8cm and shadows
        // blocky/fragmented. Casters outside simply don't shadow.
        let extent = (extent * 1.05).clamp(8.0, 17.0);
        let mut depth = vec![f32::INFINITY; size * size];
        let proj = |p: Vec3| {
            (
                (p.dot(right) / extent * 0.5 + 0.5) * size as f32,
                (0.5 - p.dot(up) / extent * 0.5) * size as f32,
                p.dot(forward),
            )
        };
        for tri in tris {
            let s = [proj(tri.pts[0]), proj(tri.pts[1]), proj(tri.pts[2])];
            let min_x = s.iter().map(|p| p.0).fold(f32::INFINITY, f32::min).floor() as i32;
            let max_x = s.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max).ceil() as i32;
            let min_y = s.iter().map(|p| p.1).fold(f32::INFINITY, f32::min).floor() as i32;
            let max_y = s.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max).ceil() as i32;
            let (x0, x1) = (min_x.clamp(0, size as i32 - 1), max_x.clamp(0, size as i32 - 1));
            let (y0, y1) = (min_y.clamp(0, size as i32 - 1), max_y.clamp(0, size as i32 - 1));
            if x0 > x1 || y0 > y1 {
                continue;
            }
            let (a, b, c) = (s[0], s[1], s[2]);
            let denom = (b.1 - c.1) * (a.0 - c.0) + (c.0 - b.0) * (a.1 - c.1);
            if denom.abs() < 1e-9 {
                continue;
            }
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let w0 = ((b.1 - c.1) * (px - c.0) + (c.0 - b.0) * (py - c.1)) / denom;
                    let w1 = ((c.1 - a.1) * (px - c.0) + (a.0 - c.0) * (py - c.1)) / denom;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }
                    let d = w0 * a.2 + w1 * b.2 + w2 * c.2;
                    let idx = y as usize * size + x as usize;
                    if d < depth[idx] {
                        depth[idx] = d;
                    }
                }
            }
        }
        ShadowMap { size, depth, right, up, forward, extent }
    }

    /// 1.0 = fully lit, 0.0 = full shadow. Fractional 4x4 PCF
    /// (Visual Quality 2.0: the old rounded 3x3 taps produced
    /// blocky, fragmented shadow edges; bias now scales with
    /// shadow texel size and surface slope to stop acne without
    /// peter-panning). Roadmap step 7: `softness` 0..1 spreads
    /// the same 16 taps over a wider penumbra (softbox shadow);
    /// 0 reproduces the pre-step-7 tap layout exactly.
    fn sample(&self, world: Vec3, normal: Vec3, softness: f32) -> f32 {
        let slope = 1.0 - normal.dot(self.forward * -1.0).abs().clamp(0.0, 1.0);
        let texel = 2.0 * self.extent / self.size as f32;
        let biased = world + normal * texel * (1.2 + 3.0 * slope);
        let u = (biased.dot(self.right) / self.extent * 0.5 + 0.5) * self.size as f32;
        let v = (0.5 - biased.dot(self.up) / self.extent * 0.5) * self.size as f32;
        let d = biased.dot(self.forward);
        let bias = texel * (0.6 + 1.8 * slope);
        let (mut lit, mut count) = (0.0f32, 0.0f32);
        // Penumbra spread in shadow texels: softness 0 = old
        // 4-texel kernel, 1 = ~13 texels (big softbox pool).
        let spread = 1.0 + softness.clamp(0.0, 1.0) * 2.2;
        for dy in -1..=2 {
            for dx in -1..=2 {
                // Fractional tap position -> smooth PCF weights.
                let (fx, fy) = (u + (dx as f32 - 0.5) * spread,
                                v + (dy as f32 - 0.5) * spread);
                let (x, y) = (fx.floor() as i32, fy.floor() as i32);
                let w = (1.0 - (fx - x as f32 - 0.5).abs())
                    * (1.0 - (fy - y as f32 - 0.5).abs());
                if x < 0 || y < 0 || x >= self.size as i32 || y >= self.size as i32 {
                    lit += w;
                } else {
                    let stored = self.depth[y as usize * self.size + x as usize];
                    if d <= stored + bias { lit += w; }
                }
                count += w;
            }
        }
        (lit / count.max(1e-6)).clamp(0.0, 1.0)
    }
}

// ------------------------------------------------------------- grading

/// Authored colors are sRGB; lighting math is linear (review fix:
/// previously sRGB values were shaded as linear, then ACES output was
/// written without sRGB encoding — double error, washed/dark result).
/// Fast positive pow for per-fragment shading: libm powf was
/// called ~10x per shaded pixel (sRGB, fresnel, diffuse) and
/// dominated CPU frame time. exp2/log2 are single instructions
/// on most targets; accuracy <0.1% (unit-tested vs powf).
#[inline]
pub fn fast_pow_pos(x: f32, y: f32) -> f32 {
    if x <= 0.0 { return 0.0; }
    (y * x.log2()).exp2()
}

pub fn srgb_to_linear(c: Color) -> Color {
    let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { fast_pow_pos((v + 0.055) / 1.055, 2.4) };
    Color::rgb(f(c.r.clamp(0.0,1.0)), f(c.g.clamp(0.0,1.0)), f(c.b.clamp(0.0,1.0)))
}
fn linear_to_srgb(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.0031308 { v * 12.92 } else { 1.055 * fast_pow_pos(v, 1.0/2.4) - 0.055 }
}
/// ACES filmic approximation with exposure + highlight roll-off
/// (Visual Quality 2.0). The shoulder compresses HDR magic
/// highlights toward white gradually instead of clipping large
/// white patches; saturation/contrast boosts were reduced
/// because they pushed bright colors into clipping.
pub fn grade_exposed(c: Color, exposure: f32) -> [u8; 3] {
    let tonemap = |v: f32| {
        let v = v.max(0.0) * exposure;
        ((v * (2.51 * v + 0.03)) / (v * (2.43 * v + 0.59) + 0.14)).clamp(0.0, 1.0)
    };
    let (mut r, mut g, mut b) = (tonemap(c.r), tonemap(c.g), tonemap(c.b));
    let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let sat = 1.02;
    r = luma + (r - luma) * sat;
    g = luma + (g - luma) * sat;
    b = luma + (b - luma) * sat;
    let contrast = |v: f32| ((v - 0.5) * 1.02 + 0.5).clamp(0.0, 1.0);
    Color::rgb(linear_to_srgb(contrast(r)), linear_to_srgb(contrast(g)), linear_to_srgb(contrast(b))).to_u8()
}
fn grade(c: Color) -> [u8; 3] { grade_exposed(c, 0.82) }

/// AgX-like tone mapping approximation (native reimplementation):
/// inset matrix -> log2 encode -> sigmoid contrast -> outset
/// matrix -> medium-high-contrast look. Unlike per-channel ACES,
/// saturated colors desaturate as they brighten instead of
/// clipping one channel into neon.
pub fn grade_agx(c: Color, exposure: f32) -> [u8; 3] {
    let e = exposure;
    let (r, g, b) = (c.r.max(0.0) * e, c.g.max(0.0) * e, c.b.max(0.0) * e);
    // AgX inset (rotates primaries toward the achromatic axis).
    let inset = [
        0.84247906 * r + 0.07843360 * g + 0.07922375 * b,
        0.04232824 * r + 0.87846864 * g + 0.07916613 * b,
        0.04237565 * r + 0.07843360 * g + 0.87914297 * b,
    ];
    let sigmoid = |v: f32| {
        let x = ((v.max(1e-10).log2() + 12.47393) / 16.5).clamp(0.0, 1.0);
        let x2 = x * x;
        let x4 = x2 * x2;
        (15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4
            - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232)
            .clamp(0.0, 1.0)
    };
    let (r, g, b) = (sigmoid(inset[0]), sigmoid(inset[1]), sigmoid(inset[2]));
    // AgX outset (inverse inset).
    let out = [
        1.19687901 * r - 0.09802088 * g - 0.09902974 * b,
        -0.05289685 * r + 1.15190313 * g - 0.09896118 * b,
        -0.05297164 * r - 0.09804345 * g + 1.15107363 * b,
    ];
    // Medium-high-contrast look: gentle slope + saturation restore
    // (AgX alone reads flat on fruit colors).
    let luma = 0.2126 * out[0] + 0.7152 * out[1] + 0.0722 * out[2];
    let look = |v: f32| {
        let v = luma + (v - luma) * 1.00;
        ((v - 0.5) * 1.09 + 0.5).clamp(0.0, 1.0)
    };
    // AgX sigmoid output is already display-referred code value
    // (0.18 scene grey -> ~0.52); applying sRGB OETF again would
    // double-brighten shadows (verified: 0.05 -> 148/255).
    Color::rgb(look(out[0]), look(out[1]), look(out[2])).to_u8()
}

/// Grade with the selected native tone curve.
pub fn grade_tone(c: Color, exposure: f32, tone: ToneCurve) -> [u8; 3] {
    match tone {
        ToneCurve::Aces => grade_exposed(c, exposure),
        ToneCurve::AgxLike => grade_agx(c, exposure),
    }
}

/// Studio cyclorama gradient at a screen position. One function for
/// backdrop AND floor so the horizon melts (seamless). Display-exact
/// backdrops (hex / "white") skip the low-frame darkening so the
/// authored color reaches the frame unchanged.
fn backdrop_color(scene: &Scene, u: f32, v: f32) -> Color {
    let dx = (u - 0.5) * 1.25;
    let dy = (v - 0.46) * 0.82;
    let d = (dx * dx + dy * dy).sqrt();
    let t = (d * 1.55).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    let mut base = Color::rgb(
        scene.backdrop_center.r + (scene.backdrop_edge.r - scene.backdrop_center.r) * t,
        scene.backdrop_center.g + (scene.backdrop_edge.g - scene.backdrop_center.g) * t,
        scene.backdrop_center.b + (scene.backdrop_edge.b - scene.backdrop_center.b) * t,
    );
    // Rich cyclorama: bright glowing centre behind the hero,
    // deeper saturated edges (reference posters), floor melts
    // into the same gradient so no horizon appears.
    if let Some(rich) = &scene.rich {
        let glow = rich.backdrop_glow * (-(d * d) / 0.16).exp();
        // Lift toward a lightened version of the centre hue
        // (white stays white, green/purple glow in-hue).
        let lift = |c: f32| c + (1.0 - c) * glow * 0.42;
        base = Color::rgb(lift(base.r), lift(base.g), lift(base.b));
        let edge_deep = 1.0 - rich.backdrop_glow * 0.10 * t;
        base = base.scaled(edge_deep);
    }
    if scene.backdrop_display_exact {
        base
    } else {
        let f = ((v - 0.55) / 0.45).clamp(0.0, 1.0);
        let f = f * f * (3.0 - 2.0 * f);
        base.scaled(1.0 - f * 0.16)
    }
}

impl Renderer for SoftwareRenderer {
    fn render(&mut self, scene: &Scene, width: u32, height: u32) -> Frame {
        let ss = self.supersample.max(1);
        let frame = self.render_native(scene, width * ss, height * ss);
        let out = if ss == 1 && self.fxaa { frame.fxaa() } else { frame.downscale_tent(ss) };
        if self.capture_passes {
            if let Some(p) = &mut self.passes {
                p.beauty = out.clone();
                p.depth = p.depth.downscale(ss);
                p.normal = p.normal.downscale(ss);
                p.emission = p.emission.downscale(ss);
                p.albedo = p.albedo.downscale(ss);
                p.shadow = p.shadow.downscale(ss);
                p.clay = p.clay.downscale(ss);
                p.rig = p.rig.downscale(ss);
                p.texture = p.texture.downscale(ss);
                p.uv = p.uv.downscale(ss);
                p.width = width; p.height = height;
            }
        }
        out
    }
}

impl SoftwareRenderer {
    /// Temporal motion blur: average renders of the scene sampled
    /// across the shutter interval (caller supplies time samples).
    pub fn render_motion_blur(&mut self, scenes: &[Scene], width: u32, height: u32) -> Frame {
        assert!(!scenes.is_empty());
        let mut acc = vec![0u32; (width * height * 3) as usize];
        for scene in scenes {
            let frame = self.render(scene, width, height);
            for (a, p) in acc.iter_mut().zip(&frame.pixels) { *a += *p as u32; }
        }
        let n = scenes.len() as u32;
        Frame { width, height,
                pixels: acc.iter().map(|v| ((v + n / 2) / n) as u8).collect() }
    }
}

impl SoftwareRenderer {
    fn render_native(&mut self, scene: &Scene, width: u32, height: u32) -> Frame {
        let frame_start = std::time::Instant::now();
        let (tone, softbox, denoise) = self.quality_for(scene);
        let mut frame = Frame::new(width, height);
        // Background: radial studio gradient or sky gradient.
        // Parallel row bands (was single-thread full frame —
        // at 1080p that alone cost tens of ms before any geometry).
        {
            let band_rows = (height as usize).div_ceil(render_threads() * 2).max(1);
            let scene_ref = scene;
            std::thread::scope(|scope| {
                for (band, rows) in frame.pixels
                    .chunks_mut(width as usize * 3 * band_rows).enumerate() {
                    scope.spawn(move || {
                        let y0 = band * band_rows;
                        for (i, px) in rows.chunks_exact_mut(3).enumerate() {
                            let (x, y) = (i % width as usize, y0 + i / width as usize);
                            let u = x as f32 / width.max(1) as f32;
                            let v = y as f32 / height.max(1) as f32;
                            let c = if scene_ref.studio_backdrop {
                                backdrop_color(scene_ref, u, v)
                            } else {
                                Color::rgb(
                                    scene_ref.sky_top.r + (scene_ref.sky_bottom.r - scene_ref.sky_top.r) * v,
                                    scene_ref.sky_top.g + (scene_ref.sky_bottom.g - scene_ref.sky_top.g) * v,
                                    scene_ref.sky_top.b + (scene_ref.sky_bottom.b - scene_ref.sky_top.b) * v,
                                )
                            };
                            let out = if scene_ref.studio_backdrop
                                && scene_ref.backdrop_display_exact {
                                c.to_u8()
                            } else {
                                grade_tone(srgb_to_linear(c).scaled(0.85), 0.82, tone)
                            };
                            px.copy_from_slice(&out);
                        }
                    });
                }
            });
        }
        self.zbuffer = vec![f32::INFINITY; (width * height) as usize];
        self.normal_buffer = vec![128u8; (width * height * 3) as usize];
        self.emission_buffer = vec![0u8; (width * height * 3) as usize];
        self.albedo_buffer = vec![0u8; (width * height * 3) as usize];
        self.shadow_buffer = vec![255u8; (width * height * 3) as usize];
        self.uv_buffer = vec![0u8; (width * height * 3) as usize];

        let cam = &scene.camera;
        let forward = (cam.target - cam.position).normalize();
        let right = forward.cross(Vec3::Y).normalize();
        let up = right.cross(forward).normalize();
        let focal = 1.0 / (cam.fov_degrees.to_radians() * 0.5).tan();
        let aspect = width as f32 / height as f32;
        let project = |p: Vec3| -> Option<(f32, f32, f32)> {
            let d = p - cam.position;
            let z = d.dot(forward);
            if z < 0.15 {
                return None;
            }
            let x = d.dot(right) / z * focal / aspect;
            let y = d.dot(up) / z * focal;
            Some(((x * 0.5 + 0.5) * width as f32, (0.5 - y * 0.5) * height as f32, z))
        };

        self.stats = RenderStats::default();
        let half_h = 1.0 / focal;
        let frustum = Frustum { cam: cam.position, forward, right, up,
                                half_w: half_h * aspect, half_h };
        let (mut tris, mut shadow_tris) = (Vec::new(), Vec::new());
        let mut caustics: Vec<Caustic> = Vec::new();
        let joints = killer_core::rig::joint_world_matrices(&scene.root);
        collect(&scene.root, Mat4::IDENTITY, &frustum, &mut tris,
                &mut shadow_tris, &mut caustics, &mut self.stats, &joints);
        let shadow = scene.lights.first().map(|l| ShadowMap::build(&shadow_tris, l.direction));

        // Pre-project + near-clip triangles once, cull backfaces and
        // off-screen triangles, sort front-to-back (early-z rejects
        // occluded shading), then rasterize in parallel row bands.
        let mut projected: Vec<(Tri, [(f32, f32, f32); 3])> = Vec::new();
        for tri in &tris {
            // Skip non-finite geometry: a NaN vertex passes every
            // barycentric comparison and rasterizes as black
            // squares (curl taper powf bug, step 5).
            if tri.pts.iter().any(|p| !(p.x.is_finite()
                && p.y.is_finite() && p.z.is_finite())) {
                continue;
            }
            // Backface culling: closed primitives are outward-wound;
            // the open disc faces up. Halves raster work.
            let face_n = (tri.pts[1] - tri.pts[0]).cross(tri.pts[2] - tri.pts[0]);
            // Pass 3: far-side facets of transmissive parts with
            // internal reflections survive culling — they render
            // in the transparent pass (back-to-front sort puts
            // them under the front surface) as the gem interior.
            let backface = face_n.dot(cam.position - tri.pts[0]) <= 0.0;
            if backface && !(tri.material.transmission > 0.01
                && tri.material.internal > 0.01
                && tri.material.alpha < 0.99) {
                self.stats.triangles_culled_backface += 1;
                continue;
            }
            let mut poly: Vec<(Vec3, Vec3, [f32; 2])> = (0..3)
                .map(|i| (tri.pts[i], tri.normals[i], tri.uvs[i])).collect();
            let dist = |p: Vec3| (p - cam.position).dot(forward) - 0.20;
            let mut clipped: Vec<(Vec3, Vec3, [f32; 2])> = Vec::new();
            for i in 0..poly.len() {
                let (cur, cn, cu) = poly[i];
                let (prev, pn, pu) = poly[(i + poly.len() - 1) % poly.len()];
                let (dc, dp) = (dist(cur), dist(prev));
                let lerp_uv = |t: f32| [pu[0] + (cu[0] - pu[0]) * t, pu[1] + (cu[1] - pu[1]) * t];
                if dc >= 0.0 {
                    if dp < 0.0 {
                        let t = dp / (dp - dc);
                        clipped.push((prev + (cur - prev) * t, (pn + (cn - pn) * t).normalize(), lerp_uv(t)));
                    }
                    clipped.push((cur, cn, cu));
                } else if dp >= 0.0 {
                    let t = dp / (dp - dc);
                    clipped.push((prev + (cur - prev) * t, (pn + (cn - pn) * t).normalize(), lerp_uv(t)));
                }
            }
            poly = clipped;
            if poly.len() < 3 {
                self.stats.triangles_culled_frustum += 1;
                continue;
            }
            for i in 1..poly.len() - 1 {
                let sub = Tri {
                    pts: [poly[0].0, poly[i].0, poly[i + 1].0],
                    normals: [poly[0].1, poly[i].1, poly[i + 1].1],
                    uvs: [poly[0].2, poly[i].2, poly[i + 1].2],
                    material: tri.material,
                    carves: tri.carves.clone(),
                    texture: tri.texture.clone(),
                    backface,
                };
                let (Some(a), Some(b), Some(c)) =
                    (project(sub.pts[0]), project(sub.pts[1]), project(sub.pts[2]))
                else { self.stats.triangles_culled_frustum += 1; continue };
                // Screen-space frustum cull.
                let (min_x, max_x) = (a.0.min(b.0).min(c.0), a.0.max(b.0).max(c.0));
                let (min_y, max_y) = (a.1.min(b.1).min(c.1), a.1.max(b.1).max(c.1));
                if max_x < 0.0 || min_x > width as f32 || max_y < 0.0 || min_y > height as f32 {
                    self.stats.triangles_culled_frustum += 1;
                    continue;
                }
                projected.push((sub, [a, b, c]));
            }
        }
        // VQ3.9 transparent pass: opaque front-to-back (early-z),
        // then alpha<1 back-to-front so VFX/rain/hair blend over
        // the finished opaque image instead of occluding it.
        projected.sort_by(|a, b| {
            let za = (a.1[0].2 + a.1[1].2 + a.1[2].2) / 3.0;
            let zb = (b.1[0].2 + b.1[1].2 + b.1[2].2) / 3.0;
            match (a.0.material.alpha < 0.99, b.0.material.alpha < 0.99) {
                (false, true) => std::cmp::Ordering::Less,
                (true, false) => std::cmp::Ordering::Greater,
                // Pass 7: lower transmission layers first
                // (inner core), higher later (outer shell);
                // back-to-front depth inside each layer.
                (true, true) => a.0.material.layer
                    .partial_cmp(&b.0.material.layer)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| zb.partial_cmp(&za)
                        .unwrap_or(std::cmp::Ordering::Equal)),
                (false, false) => za.partial_cmp(&zb).unwrap_or(std::cmp::Ordering::Equal),
            }
        });
        self.stats.triangles_drawn = projected.len();
        // ---- Track 2: raster path (legacy bands | tiled GPU-ready) ----
        // Both paths visit, for any pixel, its triangles in the
        // same projected order and run the same shading math, so
        // output is pixel-identical; the tiled path additionally
        // bins triangles into screen tiles (empty tiles culled),
        // runs a depth prepass, rejects occluded opaque fragments
        // with early-z before shading, and records the command
        // buffer a GPU backend would replay. CPU fallback only —
        // no GPU device is claimed (see raster.rs).
        let profile = self.raster_profile;
        let tiled = profile.path == RenderPath::TiledGpuReady;
        let tile = profile.tile_size.clamp(8, 256);
        let (bands, band_h) = if tiled {
            // Band height aligned to whole tile rows so each band
            // thread owns complete tiles (disjoint pixels).
            let raw = (height as usize).div_ceil(render_threads() * 2).max(1);
            let bh = raw.div_ceil(tile as usize) * tile as usize;
            ((height as usize).div_ceil(bh).max(1), bh)
        } else {
            let b = (render_threads() * 2).min(height as usize).max(1);
            (b, (height as usize).div_ceil(b))
        };
        let bboxes: Vec<(f32, f32, f32, f32)> = projected.iter().map(|(_, sc)| {
            (sc.iter().map(|p| p.0).fold(f32::INFINITY, f32::min),
             sc.iter().map(|p| p.1).fold(f32::INFINITY, f32::min),
             sc.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max),
             sc.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max))
        }).collect();
        let mut layers: Vec<f32> = projected.iter()
            .filter(|(t, _)| t.material.alpha < 0.99)
            .map(|(t, _)| t.material.layer).collect();
        layers.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        layers.dedup();
        let phases: Vec<Option<f32>> = std::iter::once(None)
            .chain(layers.iter().map(|l| Some(*l))).collect();
        let phase_indices = |phase: Option<f32>| -> Vec<usize> {
            projected.iter().enumerate().filter(|(_, (tri, _))| match phase {
                None => tri.material.alpha >= 0.99,
                Some(l) => tri.material.alpha < 0.99 && tri.material.layer == l,
            }).map(|(i, _)| i).collect()
        };
        // Record the command buffer / draw list for this frame.
        {
            let mut cb = CommandBuffer::new();
            let opaque = phase_indices(None);
            let prepass_tris = opaque.iter()
                .filter(|&&i| projected[i].0.carves.is_none()).count();
            if tiled && profile.depth_prepass {
                cb.push(Command::BeginRenderPass {
                    label: "depth_prepass".into(), color: None,
                    depth: Some(FramebufferFormat::Depth32Float),
                    clear_depth: Some(1.0) });
                cb.push(Command::SetPipeline("depth_only"));
                cb.push(Command::SetBindGroup { group: 0, label: "frame_uniforms" });
                cb.push(Command::DrawIndexed(DrawCall {
                    label: "opaque_noncarve".into(), pipeline: "depth_only",
                    index_count: (prepass_tris * 3) as u32,
                    first_index: 0, vertex_offset: 0 }));
                cb.push(Command::EndRenderPass);
            }
            cb.push(Command::BeginRenderPass {
                label: "opaque".into(),
                color: Some(FramebufferFormat::Rgba8UnormSrgb),
                depth: Some(FramebufferFormat::Depth32Float),
                clear_depth: if tiled && profile.depth_prepass { None }
                             else { Some(1.0) } });
            cb.push(Command::SetPipeline("opaque_pbr"));
            cb.push(Command::SetBindGroup { group: 0, label: "frame_uniforms" });
            cb.push(Command::DrawIndexed(DrawCall {
                label: "opaque".into(), pipeline: "opaque_pbr",
                index_count: (opaque.len() * 3) as u32,
                first_index: 0, vertex_offset: 0 }));
            cb.push(Command::EndRenderPass);
            for layer in &layers {
                let n = phase_indices(Some(*layer)).len();
                cb.push(Command::BeginRenderPass {
                    label: format!("transparent_layer_{layer}"),
                    color: Some(FramebufferFormat::Rgba8UnormSrgb),
                    depth: Some(FramebufferFormat::Depth32Float),
                    clear_depth: None });
                cb.push(Command::SetPipeline("transparent_blend"));
                cb.push(Command::SetBindGroup { group: 0, label: "frame_uniforms" });
                cb.push(Command::DrawIndexed(DrawCall {
                    label: format!("transparent_layer_{layer}"),
                    pipeline: "transparent_blend",
                    index_count: (n * 3) as u32,
                    first_index: 0, vertex_offset: 0 }));
                cb.push(Command::EndRenderPass);
            }
            if tiled {
                let bins = TileBins::build(width, height, tile, &bboxes,
                                           opaque.iter().copied());
                cb.push(Command::DispatchTiles {
                    tiles_total: bins.tiles_total(),
                    tiles_touched: bins.tiles_touched(),
                    bin_entries: bins.bin_entries(), tile_size: tile });
            }
            cb.push(Command::DispatchPost {
                label: "ssao_bloom_grade", width, height });
            cb.push(Command::Submit);
            debug_assert!(cb.validate().is_ok(), "{:?}", cb.validate());
            self.last_command_buffer = Some(cb);
        }
        let mut counters = raster::FragmentCounters::default();
        let mut raster_stats = RasterStats {
            path: profile.path, tile_size: if tiled { tile } else { 0 },
            width, height, triangles_submitted: projected.len(),
            ..RasterStats::default() };
        // Depth prepass (tiled opaque): nearest non-carve depth
        // per pixel. Carve triangles are excluded — their
        // effective depth is the cavity wall — and bypass
        // early-z in the shading pass, keeping output identical.
        // Per-tile farthest prepass depth (Hi-Z analogue): a
        // non-carve triangle whose nearest vertex is behind it
        // is occluded at every pixel of the tile and its whole
        // tile-draw is culled without scanning its bbox.
        let mut tile_depth_max: Vec<f32> = Vec::new();
        let prepass_depth: Option<Vec<f32>> =
            if tiled && profile.depth_prepass && profile.early_z {
                let opaque = phase_indices(None);
                let bins = TileBins::build(width, height, tile, &bboxes,
                    opaque.iter().copied()
                        .filter(|&i| projected[i].0.carves.is_none()));
                raster_stats.tiles_total = bins.tiles_total();
                raster_stats.tiles_touched = bins.tiles_touched();
                raster_stats.tiles_culled_empty = bins.tiles_culled_empty();
                raster_stats.bin_entries = bins.bin_entries();
                raster_stats.max_bin = bins.max_bin();
                let mut depth = vec![f32::INFINITY;
                                      (width * height) as usize];
                let projected_ref = &projected;
                let bins_ref = &bins;
                let pre_counters: Vec<raster::FragmentCounters> =
                    std::thread::scope(|scope| {
                        let handles: Vec<_> = depth
                            .chunks_mut(width as usize * band_h)
                            .enumerate().map(|(band_idx, band_depth)| {
                                scope.spawn(move || {
                                    let mut c = raster::FragmentCounters::default();
                                    let y_offset = (band_idx * band_h) as i32;
                                    let ty0 = band_idx * band_h / tile as usize;
                                    let ty1 = ((band_idx + 1) * band_h)
                                        .div_ceil(tile as usize)
                                        .min(bins_ref.tiles_y);
                                    for ty in ty0..ty1 {
                                        for tx in 0..bins_ref.tiles_x {
                                            let clip = bins_ref.tile_rect(
                                                tx, ty, width, height);
                                            for &idx in &bins_ref.bins[
                                                ty * bins_ref.tiles_x + tx] {
                                                rasterize_depth(
                                                    band_depth, width,
                                                    y_offset, clip,
                                                    projected_ref[idx].1,
                                                    &mut c);
                                            }
                                        }
                                    }
                                    c
                                })
                            }).collect();
                        handles.into_iter().map(|h| h.join().unwrap()).collect()
                    });
                for c in pre_counters { counters.add(c); }
                tile_depth_max = vec![0.0f32; bins.tiles_total()];
                for ty in 0..bins.tiles_y {
                    for tx in 0..bins.tiles_x {
                        let (x0, y0, x1, y1) =
                            bins.tile_rect(tx, ty, width, height);
                        let mut mx = 0.0f32;
                        for y in y0..=y1 {
                            for x in x0..=x1 {
                                let d = depth[(y as u32 * width
                                               + x as u32) as usize];
                                if d > mx { mx = d; }
                            }
                        }
                        tile_depth_max[ty * bins.tiles_x + tx] = mx;
                    }
                }
                Some(depth)
            } else { None };
        for phase in phases {
            let want_transparent = phase.is_some();
            let background: Option<Vec<u8>> = if want_transparent {
                Some(frame.pixels.clone())
            } else { None };
            let indices = phase_indices(phase);
            // Legacy: bin triangles into row bands. Tiled: bin
            // into screen tiles (empty tiles culled/scheduled
            // never); band threads own whole tile rows.
            let band_tris: Vec<Vec<usize>> = if tiled {
                Vec::new()
            } else {
                let mut bt: Vec<Vec<usize>> = vec![Vec::new(); bands];
                for &idx in &indices {
                    let screen = projected[idx].1;
                    let min_y = screen.iter().map(|p| p.1)
                        .fold(f32::INFINITY, f32::min).floor() as i32;
                    let max_y = screen.iter().map(|p| p.1)
                        .fold(f32::NEG_INFINITY, f32::max).ceil() as i32;
                    let b0 = (min_y.max(0) as usize / band_h).min(bands - 1);
                    let b1 = (max_y.max(0) as usize / band_h).min(bands - 1);
                    for b in b0..=b1 { bt[b].push(idx); }
                }
                bt
            };
            let tile_bins: Option<TileBins> = if tiled {
                let bins = TileBins::build(width, height, tile, &bboxes,
                                           indices.iter().copied());
                if want_transparent {
                    raster_stats.bin_entries += bins.bin_entries();
                    raster_stats.max_bin =
                        raster_stats.max_bin.max(bins.max_bin());
                }
                Some(bins)
            } else { None };
            let shadow_ref = shadow.as_ref();
            let caustics = &caustics;
            let cam_pos = cam.position;
            let (cam_right, cam_up) = (right, up);
            let bg_ref = background.as_deref();
            let env_ref = self.env_texture.as_deref().map(|t| (t, self.env_intensity));
            // Early-z depth only for the opaque phase.
            let prepass_ref: Option<&[f32]> = if want_transparent {
                None
            } else { prepass_depth.as_deref() };
            let tile_depth_ref: &[f32] = if want_transparent {
                &[]
            } else { &tile_depth_max };
            let phase_counters: Vec<raster::FragmentCounters> =
                std::thread::scope(|scope| {
                let pixel_bands: Vec<&mut [u8]> = frame.pixels.chunks_mut(width as usize * 3 * band_h).collect();
                let z_bands: Vec<&mut [f32]> = self.zbuffer.chunks_mut(width as usize * band_h).collect();
                let n_bands: Vec<&mut [u8]> = self.normal_buffer.chunks_mut(width as usize * 3 * band_h).collect();
                let e_bands: Vec<&mut [u8]> = self.emission_buffer.chunks_mut(width as usize * 3 * band_h).collect();
                let a_bands: Vec<&mut [u8]> = self.albedo_buffer.chunks_mut(width as usize * 3 * band_h).collect();
                let s_bands: Vec<&mut [u8]> = self.shadow_buffer.chunks_mut(width as usize * 3 * band_h).collect();
                let uv_bands: Vec<&mut [u8]> = self.uv_buffer.chunks_mut(width as usize * 3 * band_h).collect();
                let pre_bands: Vec<Option<&[f32]>> = match prepass_ref {
                    Some(pre) => pre.chunks(width as usize * band_h)
                        .map(Some).collect(),
                    None => vec![None; bands],
                };
                let exposure = self.exposure;
                let (tone, softbox) = (tone, softbox);
                let projected_ref = &projected;
                let band_tris_ref = &band_tris;
                let tile_bins_ref = &tile_bins;
                let handles: Vec<_> = pixel_bands.into_iter()
                    .zip(z_bands).zip(n_bands).zip(e_bands).zip(a_bands)
                    .zip(s_bands).zip(uv_bands).zip(pre_bands).enumerate()
                    .map(|(band_idx, (((((((pixels, zbuf), nbuf), ebuf),
                            abuf), sbuf), uvbuf), pre))| {
                    scope.spawn(move || {
                        let mut c = raster::FragmentCounters::default();
                        let y_offset = (band_idx * band_h) as i32;
                        if let Some(bins) = tile_bins_ref {
                            let ty0 = band_idx * band_h / tile as usize;
                            let ty1 = ((band_idx + 1) * band_h)
                                .div_ceil(tile as usize).min(bins.tiles_y);
                            for ty in ty0..ty1 {
                                for tx in 0..bins.tiles_x {
                                    let clip = bins.tile_rect(tx, ty, width, height);
                                    for &idx in &bins.bins[ty * bins.tiles_x + tx] {
                                        let (tri, screen) = &projected_ref[idx];
                                        // Hi-Z tile cull (opaque
                                        // non-carve only): nearest
                                        // vertex behind the tile's
                                        // farthest prepass depth =>
                                        // every fragment occluded.
                                        if !tile_depth_ref.is_empty()
                                            && tri.carves.is_none()
                                            && tri.material.alpha >= 0.99 {
                                            let nearest = screen.iter()
                                                .map(|p| p.2)
                                                .fold(f32::INFINITY, f32::min);
                                            if nearest > tile_depth_ref[
                                                ty * bins.tiles_x + tx] {
                                                c.tile_culled += 1;
                                                continue;
                                            }
                                        }
                                        rasterize(pixels, width, height, y_offset,
                                                  clip, pre, &mut c,
                                                  zbuf, nbuf, ebuf,
                                                  abuf, sbuf, uvbuf, exposure,
                                                  tone, softbox,
                                                  scene, tri, *screen, cam_pos,
                                                  shadow_ref, bg_ref, cam_right,
                                                  cam_up, caustics, env_ref);
                                    }
                                }
                            }
                        } else {
                            let clip = (0, y_offset, width as i32 - 1,
                                        (y_offset + band_h as i32 - 1)
                                            .min(height as i32 - 1));
                            for &idx in &band_tris_ref[band_idx] {
                                let (tri, screen) = &projected_ref[idx];
                                rasterize(pixels, width, height, y_offset,
                                          clip, pre, &mut c,
                                          zbuf, nbuf, ebuf,
                                          abuf, sbuf, uvbuf, exposure, tone,
                                          softbox, scene, tri, *screen, cam_pos,
                                          shadow_ref, bg_ref, cam_right, cam_up,
                                          caustics, env_ref);
                            }
                        }
                        c
                    })
                }).collect();
                handles.into_iter().map(|h| h.join().unwrap()).collect()
            });
            for c in phase_counters { counters.add(c); }
        }
        raster_stats.raster_ms =
            frame_start.elapsed().as_secs_f32() * 1000.0;
        raster_stats.depth_prepass_fragments = counters.prepass;
        raster_stats.fragments_tested = counters.tested;
        raster_stats.early_z_rejected = counters.early_z_rejected;
        raster_stats.tile_culled_draws = counters.tile_culled;
        raster_stats.pixels_shaded = counters.shaded;
        raster_stats.covered_pixels = self.zbuffer.iter()
            .filter(|z| z.is_finite()).count() as u64;
        self.raster_stats = raster_stats;
        // Native denoise approximation (ULTRA): edge-aware 3x3
        // bilateral filter — luminance + depth edges stop the
        // blur so micro-detail speckle smooths without melting
        // silhouettes/eyes. Not a learned denoiser; honest approx.
        if denoise > 0.01 {
            let src = frame.clone();
            let sigma_l = 0.10 + denoise * 0.10;
            for y in 0..height as i32 {
                for x in 0..width as i32 {
                    let c = src.pixel(x as u32, y as u32);
                    let cl = (c[0] as f32 + c[1] as f32 + c[2] as f32) / 765.0;
                    let cz = self.zbuffer[(y as u32 * width + x as u32) as usize];
                    let (mut acc, mut wsum) = ([0f32; 3], 0f32);
                    for dy in -1i32..=1 { for dx in -1i32..=1 {
                        let (nx, ny) = (x + dx, y + dy);
                        if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 { continue; }
                        let q = src.pixel(nx as u32, ny as u32);
                        let ql = (q[0] as f32 + q[1] as f32 + q[2] as f32) / 765.0;
                        let qz = self.zbuffer[(ny as u32 * width + nx as u32) as usize];
                        let dl = (cl - ql) / sigma_l;
                        let dz = if cz.is_finite() && qz.is_finite() {
                            ((cz - qz) * 2.5).clamp(-4.0, 4.0)
                        } else if cz.is_finite() != qz.is_finite() { 4.0 } else { 0.0 };
                        let w = (-(dl * dl) - dz * dz).exp()
                            / (1.0 + (dx * dx + dy * dy) as f32);
                        for ch in 0..3 { acc[ch] += q[ch] as f32 * w; }
                        wsum += w;
                    }}
                    if wsum > 0.0 {
                        let k = denoise * 0.85;
                        frame.set(x as u32, y as u32, [
                            (c[0] as f32 * (1.0 - k) + acc[0] / wsum * k) as u8,
                            (c[1] as f32 * (1.0 - k) + acc[1] / wsum * k) as u8,
                            (c[2] as f32 * (1.0 - k) + acc[2] / wsum * k) as u8,
                        ]);
                    }
                }
            }
        }
        // Roadmap step 7 post: screen-space AO, then emission
        // bloom. Radii are authored in px at 1080p output
        // height; native (supersampled) height scales them.
        // FAST profile spec disables bloom; a zero composite
        // bloom (comp-graph owns the look) also disables it.
        let post_scale = height as f32 / 1080.0;
        apply_ssao(&mut frame, &self.zbuffer, &self.normal_buffer,
                   &self.emission_buffer, right, up, forward, focal,
                   scene.post.ao_strength,
                   scene.post.ao_radius * post_scale);
        if scene.profile.spec().bloom && self.composite.bloom > 0.001 {
            // Legacy composite.bloom (studio.composite / CLI
            // gates) scales the authored post strength around
            // the old 0.22 poster default, so existing scripts
            // keep their relative glow level.
            let legacy = (self.composite.bloom / 0.22).sqrt().clamp(0.0, 1.5);
            apply_bloom(&mut frame, &self.emission_buffer,
                        &self.zbuffer,
                        scene.post.bloom_strength * legacy,
                        scene.post.bloom_radius * post_scale);
        }
        // Depth-of-field approximation: soften far background using
        // the depth buffer (focus at camera target distance).
        // Studio cyclorama: DOF blurred backdrop but not floor,
        // re-creating the horizon edge — skip DOF there.
        if !scene.studio_backdrop {
            let focus = scene.camera.focus_distance();
            let src = frame.clone();
            for y in 1..height.saturating_sub(1) {
                for x in 1..width.saturating_sub(1) {
                    let z = self.zbuffer[(y * width + x) as usize];
                    let dof_range = 2.2 / (0.25 + scene.camera.aperture);
                    if !z.is_finite() || (z - focus).abs() < dof_range { continue; }
                    // VQ3.9 smooth DOF ramp (hard onset haloed/
                    // flickered at depth edges during camera move).
                    let ramp = (((z - focus).abs() - dof_range) / 6.0).clamp(0.0, 1.0);
                    let ramp = ramp * ramp * (3.0 - 2.0 * ramp);
                    let blur = (ramp * (0.3 + scene.camera.aperture)).clamp(0.0, 0.65);
                    let mut acc = [0f32; 3];
                    for dy in -1i32..=1 { for dx in -1i32..=1 {
                        let q = src.pixel((x as i32 + dx) as u32, (y as i32 + dy) as u32);
                        for c in 0..3 { acc[c] += q[c] as f32 / 9.0; }
                    }}
                    let p = src.pixel(x, y);
                    frame.set(x, y, [
                        (p[0] as f32 * (1.0-blur) + acc[0] * blur) as u8,
                        (p[1] as f32 * (1.0-blur) + acc[1] * blur) as u8,
                        (p[2] as f32 * (1.0-blur) + acc[2] * blur) as u8,
                    ]);
                }
            }
        }
        // Gentle vignette for cinematic focus. Display-exact
        // backdrops skip it: vignette would grey the white corners.
        let vignette = if scene.backdrop_display_exact { 0.0 }
            else if scene.rich.is_some() { self.composite.vignette * 0.4 }
            else { self.composite.vignette };
        for y in 0..height {
            for x in 0..width {
                let u = x as f32 / width.max(1) as f32 - 0.5;
                let v = y as f32 / height.max(1) as f32 - 0.5;
                let d = (u * u + v * v).sqrt();
                let shade = 1.0 - vignette * 0.36 * ((d - 0.42).max(0.0) / 0.35).clamp(0.0, 1.0);
                if shade < 0.999 {
                    let p = frame.pixel(x, y);
                    frame.set(x, y, [
                        (p[0] as f32 * shade) as u8,
                        (p[1] as f32 * shade) as u8,
                        (p[2] as f32 * shade) as u8,
                    ]);
                }
            }
        }
        // ---- Compositor: glare, depth fog, color grade, grain ----
        let mut comp = self.composite;
        // Visual Quality 3.0 volumetric atmosphere: scene density
        // drives depth fog (light-shaft haze) unless the caller
        // set a stronger fog explicitly.
        if scene.volumetric_density > comp.fog_density {
            comp.fog_density = scene.volumetric_density;
            comp.fog_color = scene.volumetric_color.to_u8();
        }
        // Studio cyclorama: depth fog fogged the floor but not the
        // backdrop, drawing the horizon line back in. No fog here.
        if scene.studio_backdrop { comp.fog_density = 0.0; }
        // Display-exact backdrop: no temperature tint on the white.
        if scene.backdrop_display_exact { comp.temperature = 0.0; }
        if comp.glare > 0.01 {
            // Anamorphic horizontal streak from bright pixels.
            let src = frame.clone();
            let streak = (width / 28).max(6) as i32;
            for y in 0..height as i32 {
                for x in 0..width as i32 {
                    let p = src.pixel(x as u32, y as u32);
                    let lum = (p[0] as f32 + p[1] as f32 + p[2] as f32) / 765.0;
                    // Step 7 + equal pass 1: glare only from
                    // EMISSIVE pixels — bright opaque surfaces
                    // (studio floor, cream cloth) accumulated
                    // streaks into a clipped white ellipse.
                    let idx = (y as u32 * width + x as u32) as usize;
                    let em = (self.emission_buffer[idx * 3] as f32
                        + self.emission_buffer[idx * 3 + 1] as f32
                        + self.emission_buffer[idx * 3 + 2] as f32) / 765.0;
                    if lum < 0.88 || em < 0.05 {
                        continue;
                    }
                    for dx in -streak..=streak {
                        let nx = x + dx;
                        if nx < 0 || nx >= width as i32 { continue; }
                        let fall = 1.0 - dx.abs() as f32 / (streak as f32 + 1.0);
                        let q = frame.pixel(nx as u32, y as u32);
                        let add = |v: u8, c: u8| (v as f32
                            + c as f32 * comp.glare * fall * 0.16).min(255.0) as u8;
                        frame.set(nx as u32, y as u32,
                                  [add(q[0], p[0]), add(q[1], p[1]), add(q[2], p[2])]);
                    }
                }
            }
        }
        for y in 0..height {
            for x in 0..width {
                let idx = (y * width + x) as usize;
                let mut p = frame.pixel(x, y);
                // Depth fog (atmospheric perspective).
                if comp.fog_density > 0.001 {
                    let z = self.zbuffer[idx];
                    if z.is_finite() {
                        let f = (1.0 - (-comp.fog_density * 0.055 * (z - 6.0).max(0.0)).exp())
                            .clamp(0.0, 0.92);
                        for c in 0..3 {
                            p[c] = (p[c] as f32 * (1.0 - f)
                                + comp.fog_color[c] as f32 * f) as u8;
                        }
                    }
                }
                // Color grade: exposure, temperature, saturation.
                let luma = 0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32;
                let gains = [comp.exposure * (1.0 + comp.temperature * 0.10),
                             comp.exposure,
                             comp.exposure * (1.0 - comp.temperature * 0.12)];
                for c in 0..3 {
                    let v = luma + (p[c] as f32 - luma) * comp.saturation;
                    p[c] = (v * gains[c]).clamp(0.0, 255.0) as u8;
                }
                // Deterministic film grain.
                if comp.grain > 0.001 {
                    let mut h = (x as u64).wrapping_mul(0x9E3779B97F4A7C15)
                        ^ (y as u64).wrapping_mul(0xC2B2AE3D27D4EB4F)
                        ^ comp.seed.wrapping_mul(0x165667B19E3779F9);
                    h ^= h >> 29; h = h.wrapping_mul(0xBF58476D1CE4E5B9); h ^= h >> 32;
                    let noise = ((h & 0xffff) as f32 / 65535.0 - 0.5) * comp.grain * 36.0;
                    for c in 0..3 {
                        p[c] = (p[c] as f32 + noise).clamp(0.0, 255.0) as u8;
                    }
                }
                frame.set(x, y, p);
            }
        }
        // ---- Render passes capture (depth/normal/emission) ----
        if self.capture_passes {
            // Fixed near/far so depth passes are comparable across
            // frames (not per-frame auto-ranged).
            let (zmin, zmax) = (3.0f32, 34.0f32);
            let mut depth = Frame::new(width, height);
            for (i, &z) in self.zbuffer.iter().enumerate() {
                let v = if z.is_finite() && zmax > zmin {
                    (255.0 * (1.0 - (z - zmin) / (zmax - zmin))) as u8
                } else { 0 };
                depth.pixels[i * 3] = v;
                depth.pixels[i * 3 + 1] = v;
                depth.pixels[i * 3 + 2] = v;
            }
            // Breakdown passes derived from the captured buffers
            // (no extra raster): clay = grey lambert form check,
            // texture = unlit albedo + UV checker proof, rig =
            // dark clay + depth/normal wireframe edges + bones.
            let (mut clay, mut rig, mut texture) =
                (Frame::new(width, height), Frame::new(width, height),
                 Frame::new(width, height));
            for y in 0..height { for x in 0..width {
                let i = (y * width + x) as usize;
                if !self.zbuffer[i].is_finite() {
                    let bg = [34u8, 36, 42];
                    clay.set(x, y, bg); rig.set(x, y, [24, 26, 32]);
                    texture.set(x, y, bg);
                    continue;
                }
                let n = Vec3::new(
                    self.normal_buffer[i * 3] as f32 / 127.5 - 1.0,
                    self.normal_buffer[i * 3 + 1] as f32 / 127.5 - 1.0,
                    self.normal_buffer[i * 3 + 2] as f32 / 127.5 - 1.0)
                    .normalize();
                let diff = n.dot(Vec3::new(-0.38, 0.71, 0.52)).max(0.0);
                let shadow = self.shadow_buffer[i * 3] as f32 / 255.0;
                let shade = (0.30 + 0.70 * diff) * (0.55 + 0.45 * shadow);
                let v = (238.0 * shade).clamp(0.0, 255.0) as u8;
                clay.set(x, y, [v, (v as f32 * 0.99) as u8,
                                (v as f32 * 0.96) as u8]);
                // Studio floor (up normal) keeps plain albedo:
                // its screen-space UV would checker the whole set.
                // Step4 texture.checker=false: plain albedo,
                // UV proof stays in the separate uv pass.
                let f = 1.0;
                texture.set(x, y, [
                    (self.albedo_buffer[i * 3] as f32 * f) as u8,
                    (self.albedo_buffer[i * 3 + 1] as f32 * f) as u8,
                    (self.albedo_buffer[i * 3 + 2] as f32 * f) as u8]);
                // Wireframe edge: depth or normal discontinuity.
                let mut edge = false;
                // Floor pixels never edge (horizon band artifact).
                for (nx, ny) in [(x + 1, y), (x, y + 1)] {
                    if n.y > 0.92 { break; }
                    if nx >= width || ny >= height { continue; }
                    let j = (ny * width + nx) as usize;
                    if !self.zbuffer[j].is_finite()
                        || (self.zbuffer[i] - self.zbuffer[j]).abs() > 0.30
                        || (0..3).any(|c| (self.normal_buffer[i * 3 + c] as i32
                            - self.normal_buffer[j * 3 + c] as i32).abs() > 44) {
                        edge = true;
                    }
                }
                rig.set(x, y, if edge { [80, 230, 255] } else {
                    [(v as f32 * 0.42) as u8, (v as f32 * 0.45) as u8,
                     (v as f32 * 0.52) as u8] });
            }}
            // Bone overlay: authored `bone:<name>` hierarchy
            // projected over the wireframe (yellow segments,
            // white joints). No rig authored = wireframe only.
            fn bones(node: &Node, parent: Mat4,
                     parent_bone: Option<(bool, Vec3)>,
                     out: &mut Vec<(Vec3, Vec3)>, joints: &mut Vec<Vec3>) {
                let world = parent * node.transform.matrix();
                let pos = world.transform_point(Vec3::ZERO);
                let is_bone = node.name.starts_with("bone:");
                // The root bone is an origin marker at ground
                // level, not a limb: drawing root->pelvis reads
                // as a third leg down the middle of the hero.
                let is_root = node.name == "bone:root";
                if is_bone && !is_root {
                    joints.push(pos);
                    if let Some((parent_is_root, p)) = parent_bone {
                        if !parent_is_root { out.push((p, pos)); }
                    }
                }
                let next = if is_bone {
                    Some((is_root, pos))
                } else { parent_bone };
                for c in &node.children { bones(c, world, next, out, joints); }
            }
            let (mut segs, mut joints) = (Vec::new(), Vec::new());
            bones(&scene.root, Mat4::IDENTITY, None, &mut segs, &mut joints);
            for (a, b) in &segs {
                if let (Some(pa), Some(pb)) = (project(*a), project(*b)) {
                    draw_line(&mut rig, pa.0, pa.1, pb.0, pb.1,
                              [255, 205, 40], 1);
                }
            }
            for j in &joints {
                if let Some(p) = project(*j) {
                    draw_line(&mut rig, p.0, p.1, p.0, p.1,
                              [255, 255, 255], 2);
                }
            }
            self.passes = Some(RenderPasses {
                width, height,
                beauty: frame.clone(),
                depth,
                normal: Frame { width, height, pixels: self.normal_buffer.clone() },
                emission: Frame { width, height, pixels: self.emission_buffer.clone() },
                albedo: Frame { width, height, pixels: self.albedo_buffer.clone() },
                shadow: Frame { width, height, pixels: self.shadow_buffer.clone() },
                clay, rig, texture,
                uv: Frame { width, height, pixels: self.uv_buffer.clone() },
            });
        }
        self.raster_stats.frame_ms =
            frame_start.elapsed().as_secs_f32() * 1000.0;
        frame
    }
}

/// Depth-only rasterization for the tiled path's depth prepass.
/// Same coverage test and depth interpolation as [`rasterize`],
/// so prepass depth is exactly the shading pass's nearest depth.
fn rasterize_depth(depth: &mut [f32], frame_w: u32, y_offset: i32,
                   clip: (i32, i32, i32, i32),
                   screen: [(f32, f32, f32); 3],
                   counters: &mut raster::FragmentCounters) {
    let width = frame_w as i32;
    let min_x = screen.iter().map(|p| p.0).fold(f32::INFINITY, f32::min).floor() as i32;
    let max_x = screen.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max).ceil() as i32;
    let min_y = screen.iter().map(|p| p.1).fold(f32::INFINITY, f32::min).floor() as i32;
    let max_y = screen.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max).ceil() as i32;
    let (x0, x1) = (min_x.clamp(clip.0, clip.2), max_x.clamp(clip.0, clip.2));
    let (y0, y1) = (min_y.clamp(clip.1, clip.3), max_y.clamp(clip.1, clip.3));
    if x0 > x1 || y0 > y1 { return; }
    let (a, b, c) = (screen[0], screen[1], screen[2]);
    let denom = (b.1 - c.1) * (a.0 - c.0) + (c.0 - b.0) * (a.1 - c.1);
    if denom.abs() < 1e-9 { return; }
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let w0 = ((b.1 - c.1) * (px - c.0) + (c.0 - b.0) * (py - c.1)) / denom;
            let w1 = ((c.1 - a.1) * (px - c.0) + (a.0 - c.0) * (py - c.1)) / denom;
            let w2 = 1.0 - w0 - w1;
            if w0 < -0.001 || w1 < -0.001 || w2 < -0.001 { continue; }
            let iz = w0 / a.2 + w1 / b.2 + w2 / c.2;
            if iz <= 0.0 { continue; }
            counters.prepass += 1;
            let z = 1.0 / iz;
            let idx = ((y - y_offset) * width + x) as usize;
            if z < depth[idx] { depth[idx] = z; }
        }
    }
}

// --------------------------------------- post quality (step 7)
/// Separable box blur over a single-channel f32 buffer
/// (3 passes approximate a gaussian). Radius in buffer pixels.
fn blur_f32(src: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    if radius == 0 || w == 0 || h == 0 { return src.to_vec(); }
    let mut cur = src.to_vec();
    let mut tmp = vec![0f32; w * h];
    for _ in 0..3 {
        // Horizontal, sliding window.
        for y in 0..h {
            let row = y * w;
            let mut acc = 0f32;
            for x in 0..=radius.min(w - 1) { acc += cur[row + x]; }
            for x in 0..w {
                let lo = x.saturating_sub(radius);
                let hi = (x + radius).min(w - 1);
                tmp[row + x] = acc / (hi - lo + 1) as f32;
                if x >= radius { acc -= cur[row + x - radius]; }
                if x + radius + 1 < w { acc += cur[row + x + radius + 1]; }
            }
        }
        // Vertical, sliding window.
        for x in 0..w {
            let mut acc = 0f32;
            for y in 0..=radius.min(h - 1) { acc += tmp[y * w + x]; }
            for y in 0..h {
                let lo = y.saturating_sub(radius);
                let hi = (y + radius).min(h - 1);
                cur[y * w + x] = acc / (hi - lo + 1) as f32;
                if y >= radius { acc -= tmp[(y - radius) * w + x]; }
                if y + radius + 1 < h { acc += tmp[(y + radius + 1) * w + x]; }
            }
        }
    }
    cur
}

/// Bilinear sample of a single-channel buffer at normalized uv.
fn sample_bilinear(buf: &[f32], w: usize, h: usize, u: f32, v: f32) -> f32 {
    if w == 0 || h == 0 { return 0.0; }
    let x = (u * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
    let y = (v * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let top = buf[y0 * w + x0] * (1.0 - fx) + buf[y0 * w + x1] * fx;
    let bot = buf[y1 * w + x0] * (1.0 - fx) + buf[y1 * w + x1] * fx;
    top * (1.0 - fy) + bot * fy
}

/// Screen-space AO (roadmap step 7): half-resolution obscurance
/// from the depth + normal buffers. A neighbour occludes only
/// when it sits in front of the pixel's tangent plane, so flat
/// slanted surfaces (mech panels, floor) do not self-darken,
/// while contact zones (feet on floor, arm against body,
/// beard over chest, mech joints) do. Honest approximation:
/// screen-space only — off-screen occluders contribute nothing.
/// Backdrop pixels (infinite depth) are never darkened, which
/// keeps display-exact white corners at #FFFFFF.
#[allow(clippy::too_many_arguments)]
fn apply_ssao(frame: &mut Frame, zbuffer: &[f32], normal_buffer: &[u8],
              emission_buffer: &[u8], right: Vec3, up: Vec3,
              forward: Vec3, focal: f32, strength: f32, radius_px: f32) {
    let (w, h) = (frame.width as usize, frame.height as usize);
    if strength <= 0.001 || radius_px < 1.0 || w < 8 || h < 8 { return; }
    let (hw, hh) = (w.div_ceil(2), h.div_ceil(2));
    let aspect = w as f32 / h as f32;
    let radius_half = (radius_px * 0.5).clamp(2.0, 64.0);
    // Deterministic golden-spiral tap disc.
    let taps: Vec<(f32, f32, f32)> = (0..12).map(|i| {
        let a = i as f32 * 2.399_963;
        let r = radius_half * (0.22 + 0.78 * ((i as f32 + 0.5) / 12.0).sqrt());
        (a.cos() * r, a.sin() * r, 1.0 - (r / radius_half).powi(2) * 0.55)
    }).collect();
    let cam_pos = |px: usize, py: usize, z: f32| -> Vec3 {
        let u = (px as f32 + 0.5) / w as f32;
        let v = (py as f32 + 0.5) / h as f32;
        Vec3::new((2.0 * u - 1.0) * aspect / focal * z,
                  (1.0 - 2.0 * v) / focal * z, z)
    };
    let mut ao = vec![0f32; hw * hh];
    for hy in 0..hh {
        for hx in 0..hw {
            let (px, py) = ((hx * 2).min(w - 1), (hy * 2).min(h - 1));
            let idx = py * w + px;
            let z = zbuffer[idx];
            if !z.is_finite() { continue; }
            let n_raw = Vec3::new(
                normal_buffer[idx * 3] as f32 / 255.0 * 2.0 - 1.0,
                normal_buffer[idx * 3 + 1] as f32 / 255.0 * 2.0 - 1.0,
                normal_buffer[idx * 3 + 2] as f32 / 255.0 * 2.0 - 1.0,
            );
            // Unwritten normal buffer (128 grey) decodes near
            // zero length — skip instead of inventing a normal.
            if n_raw.length() < 0.2 { continue; }
            let n = n_raw.normalize();
            // World normal -> camera space (x right, y up, z fwd).
            let nc = Vec3::new(n.dot(right), n.dot(up), n.dot(forward));
            let p = cam_pos(px, py, z);
            let bias = 0.015 + z * 0.002;
            let range = 0.85f32;
            let mut occ = 0f32;
            for &(dx, dy, fall) in &taps {
                let nx = (px as f32 + dx * 2.0).round() as i32;
                let ny = (py as f32 + dy * 2.0).round() as i32;
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    continue;
                }
                let zn = zbuffer[ny as usize * w + nx as usize];
                if !zn.is_finite() { continue; }
                let d = cam_pos(nx as usize, ny as usize, zn) - p;
                let plane = nc.dot(d);
                if plane > bias && plane < range {
                    occ += (1.0 - plane / range) * fall;
                }
            }
            ao[hy * hw + hx] = (occ / taps.len() as f32 * 2.2).clamp(0.0, 1.0);
        }
    }
    let ao = blur_f32(&ao, hw, hh, 2);
    let k = strength.clamp(0.0, 1.0) * 0.55;
    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            if !zbuffer[idx].is_finite() { continue; }
            let a = sample_bilinear(&ao, hw, hh,
                (x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            if a <= 0.003 { continue; }
            // Emissive surfaces (mech eye, energy core) keep
            // their glow: AO mostly skips them.
            let em = (emission_buffer[idx * 3] as f32
                + emission_buffer[idx * 3 + 1] as f32
                + emission_buffer[idx * 3 + 2] as f32) / 765.0;
            let protect = 1.0 - ((em - 0.10) / 0.30).clamp(0.0, 1.0) * 0.85;
            let f = 1.0 - k * a * protect;
            for c in 0..3 {
                frame.pixels[idx * 3 + c] =
                    (frame.pixels[idx * 3 + c] as f32 * f) as u8;
            }
        }
    }
}

/// Emission bloom (roadmap step 7): bright-pass from the
/// emission buffer (mech eye, TitanX core, magic) plus a very
/// high luminance threshold on opaque surfaces only (specular
/// sparkle). The old luminance-only bloom also bloomed the
/// white cyclorama and cream cloth, washing silhouettes out;
/// backdrop pixels have no emission and infinite depth, so
/// they contribute nothing and exact-white corners stay exact.
/// Two blur scales (quarter + eighth res) for a tight core
/// with a wide soft halo.
fn apply_bloom(frame: &mut Frame, emission_buffer: &[u8],
               zbuffer: &[f32], strength: f32, radius_px: f32) {
    let (w, h) = (frame.width as usize, frame.height as usize);
    if strength <= 0.001 || w < 16 || h < 16 { return; }
    // Bright-pass at quarter resolution; block-max emission so
    // small glowing parts (eyes, sparkles) survive downsampling.
    let (qw, qh) = (w.div_ceil(4), h.div_ceil(4));
    let mut bright = vec![[0f32; 3]; qw * qh];
    for qy in 0..qh {
        for qx in 0..qw {
            let mut em = [0f32; 3];
            let mut hi = [0f32; 3];
            for dy in 0..4 { for dx in 0..4 {
                let (x, y) = ((qx * 4 + dx).min(w - 1), (qy * 4 + dy).min(h - 1));
                let idx = y * w + x;
                for c in 0..3 {
                    em[c] = em[c].max(emission_buffer[idx * 3 + c] as f32 / 255.0);
                }
                if zbuffer[idx].is_finite() {
                    let p = frame.pixel(x as u32, y as u32);
                    let lum = (p[0] as f32 + p[1] as f32 + p[2] as f32) / 765.0;
                    if lum > 0.97 {
                        let s = (lum - 0.97) / 0.03 * 0.18;
                        for c in 0..3 {
                            hi[c] = hi[c].max(p[c] as f32 / 255.0 * s);
                        }
                    }
                }
            }}
            let em_lum = (em[0] + em[1] + em[2]) / 3.0;
            let knee = ((em_lum - 0.04) / 0.30).clamp(0.0, 1.0);
            let knee = knee * knee * (3.0 - 2.0 * knee);
            for c in 0..3 {
                bright[qy * qw + qx][c] = em[c] * knee * 0.90 + hi[c];
            }
        }
    }
    let blur_rgb = |src: &[[f32; 3]], bw: usize, bh: usize, r: usize|
        -> [Vec<f32>; 3] {
        [0, 1, 2].map(|c| {
            let ch: Vec<f32> = src.iter().map(|p| p[c]).collect();
            blur_f32(&ch, bw, bh, r)
        })
    };
    let rq = ((radius_px / 4.0).round() as usize).clamp(1, 32);
    let near = blur_rgb(&bright, qw, qh, rq);
    // Wide halo at eighth resolution.
    let (ew, eh) = (qw.div_ceil(2), qh.div_ceil(2));
    let mut eighth = vec![[0f32; 3]; ew * eh];
    for ey in 0..eh { for ex in 0..ew {
        let mut acc = [0f32; 3];
        let mut n = 0f32;
        for dy in 0..2 { for dx in 0..2 {
            let (x, y) = ((ex * 2 + dx).min(qw - 1), (ey * 2 + dy).min(qh - 1));
            for c in 0..3 { acc[c] += bright[y * qw + x][c]; }
            n += 1.0;
        }}
        for c in 0..3 { eighth[ey * ew + ex][c] = acc[c] / n; }
    }}
    let wide = blur_rgb(&eighth, ew, eh, (rq / 2).max(1));
    let k = strength.clamp(0.0, 1.0) * 0.62;
    for y in 0..h {
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32;
            let v = (y as f32 + 0.5) / h as f32;
            let idx = y * w + x;
            for c in 0..3 {
                let glow = sample_bilinear(&near[c], qw, qh, u, v) * 0.65
                    + sample_bilinear(&wide[c], ew, eh, u, v) * 0.45;
                if glow > 0.001 {
                    frame.pixels[idx * 3 + c] = (frame.pixels[idx * 3 + c] as f32
                        + glow * k * 255.0).min(255.0) as u8;
                }
            }
        }
    }
}

// Procedural material detail: value-noise in world space drives
// color variation (natural bloom on grape skin), normal perturbation
// (pores / normal-map approximation) and roughness variation.
fn hash3(x: i32, y: i32, z: i32, seed: f32) -> f32 {
    let mut h = (x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263) ^ z.wrapping_mul(2147483647 % 65521)) as u32;
    h ^= (seed * 1000.0) as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}
fn value_noise(p: Vec3, seed: f32) -> f32 {
    let (x0,y0,z0) = (p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
    let (fx,fy,fz) = (p.x - x0 as f32, p.y - y0 as f32, p.z - z0 as f32);
    let smooth = |t: f32| t*t*(3.0-2.0*t);
    let (sx,sy,sz) = (smooth(fx),smooth(fy),smooth(fz));
    let mut acc = 0.0;
    for dz in 0..2 { for dy in 0..2 { for dx in 0..2 {
        let w = (if dx==1 {sx} else {1.0-sx}) * (if dy==1 {sy} else {1.0-sy}) * (if dz==1 {sz} else {1.0-sz});
        acc += w * hash3(x0+dx, y0+dy, z0+dz, seed);
    }}}
    acc
}
fn fbm(p: Vec3, seed: f32) -> f32 {
    value_noise(p, seed) * 0.62 + value_noise(p * 2.7, seed + 7.0) * 0.38
}
/// Procedural texture sampled in UV space (albedo/roughness maps).
/// The U axis is embedded on a cylinder (cos/sin) so the texture is
/// seamless across the UV seam; V runs along the cylinder axis.
fn sample_uv_texture(uv: [f32; 2], scale: f32, seed: f32) -> f32 {
    let a = uv[0] * std::f32::consts::TAU;
    let p = Vec3::new(a.cos(), a.sin(), uv[1] * 2.0 - 1.0) * (scale * 0.55);
    fbm(p + Vec3::new(seed * 0.37, seed * 0.11, 0.0), seed)
}

// --------------------------------------- weathering (step 3)
/// Deterministic 2D value noise in face-UV space. Unlike
/// sample_uv_texture this does not wrap U on a cylinder: armor
/// faces are flat panels with their own 0..1 UVs, and scratches
/// must be straight lines across the panel.
fn hash2(x: i32, y: i32, seed: f32) -> f32 {
    let mut h = (x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263)) as u32;
    h ^= (seed * 1000.0) as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}
fn value_noise2(u: f32, v: f32, seed: f32) -> f32 {
    let (x0, y0) = (u.floor() as i32, v.floor() as i32);
    let (fx, fy) = (u - x0 as f32, v - y0 as f32);
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let (sx, sy) = (smooth(fx), smooth(fy));
    let a = hash2(x0, y0, seed) * (1.0 - sx) + hash2(x0 + 1, y0, seed) * sx;
    let b = hash2(x0, y0 + 1, seed) * (1.0 - sx) + hash2(x0 + 1, y0 + 1, seed) * sx;
    a * (1.0 - sy) + b * sy
}
fn fbm2(u: f32, v: f32, seed: f32) -> f32 {
    value_noise2(u, v, seed) * 0.62
        + value_noise2(u * 2.7, v * 2.7, seed + 7.0) * 0.38
}
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Weathered-armor sample in face UV space (roadmap step 3).
/// Returns (bare-metal mask, albedo shade multiplier, roughness
/// add). Edge wear follows distance to the UV border — on a
/// beveled box that is exactly the chamfers — broken up by
/// noise so paint chips irregularly instead of a clean stripe.
/// Scratches are seeded straight segments; chips are noise
/// blobs biased to edges; grime is low-frequency darkening;
/// a panel groove + rivet row runs inset from the border.
/// Fully deterministic from `seed` (part name + face orientation
/// in the caller), so every render is identical.
fn weathering(uv: [f32; 2], seed: f32, wear: f32) -> (f32, f32, f32) {
    let wear = wear.clamp(0.0, 1.0);
    let (u, v) = (uv[0], uv[1]);
    let edge_dist = u.min(1.0 - u).min(v).min(1.0 - v).max(0.0);
    let breakup = fbm2(u * 13.0, v * 13.0, seed + 31.0);
    // Edge wear: wider + more complete as wear rises, threshold
    // wobbles with noise so the paint line is chipped, not ruled.
    let reach = 0.012 + 0.062 * wear;
    let mut metal = (1.0 - smoothstep(reach * 0.25, reach,
        edge_dist + (breakup - 0.5) * 0.045 * wear))
        * (0.45 + 0.55 * smoothstep(0.25, 0.75, breakup + wear * 0.35));
    // Paint chips: sparse noise blobs, denser near edges.
    let chip_n = fbm2(u * 8.0, v * 8.0, seed + 57.0);
    let chip = smoothstep(0.78 - wear * 0.08, 0.84 - wear * 0.08, chip_n)
        * (0.25 + 0.75 * (1.0 - smoothstep(0.0, 0.30, edge_dist)));
    metal = metal.max(chip * wear);
    // Scratches: seeded thin segments revealing bright metal.
    let mut scratch = 0.0f32;
    for k in 0..16 {
        let ks = seed + k as f32 * 13.73;
        if hash2(k, 91, ks) > wear * 1.15 { continue; }
        let (cx, cy) = (hash2(k, 7, ks), hash2(k, 17, ks));
        let ang = hash2(k, 27, ks) * std::f32::consts::TAU;
        let half_len = 0.06 + hash2(k, 37, ks) * 0.30;
        let (dx, dy) = (ang.cos(), ang.sin());
        let t = ((u - cx) * dx + (v - cy) * dy).clamp(-half_len, half_len);
        let (px, py) = (cx + dx * t, cy + dy * t);
        let dist = ((u - px) * (u - px) + (v - py) * (v - py)).sqrt();
        let width = 0.0022 + hash2(k, 47, ks) * 0.0034;
        let fade = 1.0 - (t / half_len).abs().powf(3.0);
        scratch = scratch.max((1.0 - smoothstep(width, width * 2.6, dist))
            * fade * (0.38 + 0.34 * hash2(k, 67, ks)));
    }
    metal = metal.max(scratch * wear.min(1.0));
    // Panel groove inset from the border: dark line with a
    // highlight just inside it, so the panel reads recessed.
    let groove = (-((edge_dist - 0.075) / 0.0075).powi(2)).exp();
    let lip = (-((edge_dist - 0.092) / 0.006).powi(2)).exp();
    // Scratch gouges read deep/black at the core (paint torn
    // through to dark undercoat), not only bright bare metal:
    // darken albedo along the scratch in proportion to wear.
    let mut shade = (1.0 - groove * 0.34 + lip * 0.08)
        * (1.0 - scratch * wear * 0.62);
    // Rivets on the groove line: shaded dome + dark ring.
    for &(ru, rv) in &[(0.075f32, 0.075f32), (0.5, 0.075), (0.925, 0.075),
                       (0.075, 0.925), (0.5, 0.925), (0.925, 0.925),
                       (0.075, 0.5), (0.925, 0.5)] {
        let d = ((u - ru) * (u - ru) + (v - rv) * (v - rv)).sqrt();
        if d < 0.030 {
            let dome = (1.0 - smoothstep(0.010, 0.017, d))
                * (0.82 + 0.45 * ((rv - v) / 0.017).clamp(-1.0, 1.0));
            let ring = smoothstep(0.017, 0.021, d)
                * (1.0 - smoothstep(0.021, 0.030, d));
            shade = shade * (1.0 - ring * 0.45) + dome * 0.30;
            metal = metal.max((1.0 - smoothstep(0.010, 0.017, d)) * 0.7);
        }
    }
    // Grime: low-frequency blotches + heavier near panel border.
    let grime = fbm2(u * 3.2, v * 3.2, seed + 83.0);
    shade *= 1.0 - wear * (0.10 + 0.22 * smoothstep(0.45, 0.85, grime))
        - wear * 0.10 * (1.0 - smoothstep(0.0, 0.16, edge_dist));
    let rough_add = wear * 0.16 * grime - metal * 0.14;
    (metal.clamp(0.0, 1.0), shade.clamp(0.25, 1.25), rough_add)
}

/// Woven trim band sample (roadmap step 5 cloth): returns the
/// trim-color mask 0..1 at this UV. Bands sit in the v-edges
/// (v near 0 = top edge, v near 1 = hem) with a solid border
/// line, then the pattern (Greek-key meander / double stripe /
/// checker) repeating `repeats` times around u. Crisp edges
/// (narrow smoothstep) so the meander reads woven, not blurred.
/// On sphere/capsule UVs v is pole-to-pole, so trim lands as
/// top/bottom bands; on drape/box/cylinder it is the hem.
fn trim_sample(trim: u8, uv: [f32; 2], repeats: f32) -> f32 {
    if trim == TRIM_NONE { return 0.0; }
    let v = uv[1].clamp(0.0, 1.0);
    // Distance into the nearest v-edge band (band height 0.16).
    let band = v.min(1.0 - v);
    if band > 0.16 { return 0.0; }
    let t = band / 0.16; // 0 at edge, 1 at band inner limit
    // Solid border lines at the very edge and band inner limit.
    let border = (1.0 - smoothstep(0.05, 0.09, t))
        .max(smoothstep(0.90, 0.94, t));
    let u = uv[0] * repeats.max(1.0);
    let fu = u - u.floor();
    // Pattern field inside the band (t 0.12..0.88 remapped).
    let pt = ((t - 0.12) / 0.76).clamp(0.0, 1.0);
    let inside = smoothstep(0.08, 0.14, t)
        * (1.0 - smoothstep(0.86, 0.92, t));
    let pat = match trim {
        TRIM_MEANDER => {
            // Greek key: squared spiral stroke in each cell.
            // Cell coords x 0..1 (along band), y 0..1 (across).
            // Stroke = union of axis-aligned bars forming the
            // classic meander hook, continuous across cells.
            let (x, y) = (fu, pt);
            let bar = |d: f32| 1.0 - smoothstep(0.055, 0.085, d);
            let seg = |x0: f32, x1: f32, y0: f32, y1: f32| -> f32 {
                let dx = (x0 - x).max(x - x1).max(0.0);
                let dy = (y0 - y).max(y - y1).max(0.0);
                bar((dx * dx + dy * dy).sqrt())
            };
            // Outer hook: bottom run, right rise, top run back,
            // inner drop, inner run — one meander unit.
            seg(0.02, 0.98, 0.10, 0.10)          // bottom bar
                .max(seg(0.90, 0.90, 0.10, 0.90)) // right rise
                .max(seg(0.22, 0.90, 0.90, 0.90)) // top bar
                .max(seg(0.22, 0.22, 0.34, 0.90)) // inner drop
                .max(seg(0.22, 0.66, 0.34, 0.34)) // inner run
                .max(seg(0.66, 0.66, 0.34, 0.62)) // inner rise
                .max(seg(0.44, 0.66, 0.62, 0.62)) // spiral end
        }
        TRIM_STRIPE => {
            // Double woven stripe across the band.
            let s1 = 1.0 - smoothstep(0.10, 0.16, (pt - 0.32).abs());
            let s2 = 1.0 - smoothstep(0.05, 0.09, (pt - 0.68).abs());
            s1.max(s2)
        }
        TRIM_CHECKER => {
            let cx = (u * 2.0).floor() as i32;
            let cy = (pt * 2.0).floor() as i32;
            if (cx + cy) % 2 == 0 { 1.0 } else { 0.0 }
        }
        _ => 0.0,
    };
    border.max(pat * inside).clamp(0.0, 1.0)
}

/// Gradient environment probe sample (linear color).
fn sample_env(scene: &Scene,
              env_tex: Option<(&killer_core::texture::Texture, f32)>,
              dir: Vec3, roughness: f32) -> Color {
    if let Some((tex, intensity)) = env_tex {
        // Equirect HDRI sample; roughness -> mip (prefiltered env).
        let d = dir.normalize();
        let u = 0.5 + d.z.atan2(d.x) / (2.0 * std::f32::consts::PI);
        let v = d.y.clamp(-1.0, 1.0).acos() / std::f32::consts::PI;
        let lod = roughness.clamp(0.0, 1.0) * tex.mips.len() as f32;
        // Linear HDR: do NOT sRGB-decode/clamp — sun texels
        // above 1.0 are the whole point of an HDRI.
        let c = tex.sample_lod(u, v, lod);
        let k = intensity.max(0.0);
        return Color::rgb(c.r * k, c.g * k, c.b * k);
    }
    let t = (dir.y * 0.5 + 0.5).clamp(0.0, 1.0);
    let (top, hor, bot) = (srgb_to_linear(scene.env_top),
                           srgb_to_linear(scene.env_horizon),
                           srgb_to_linear(scene.env_bottom));
    let sharp = if t > 0.5 {
        let u = (t - 0.5) * 2.0;
        Color::rgb(hor.r + (top.r - hor.r) * u, hor.g + (top.g - hor.g) * u,
                   hor.b + (top.b - hor.b) * u)
    } else {
        let u = t * 2.0;
        Color::rgb(bot.r + (hor.r - bot.r) * u, bot.g + (hor.g - bot.g) * u,
                   bot.b + (hor.b - bot.b) * u)
    };
    // Rough surfaces see a blurred (horizon-averaged) environment.
    let blur = roughness * 0.75;
    Color::rgb(sharp.r * (1.0 - blur) + hor.r * blur,
               sharp.g * (1.0 - blur) + hor.g * blur,
               sharp.b * (1.0 - blur) + hor.b * blur)
}

/// Visual Quality 3.0 fruit-surface pattern sample in UV space.
/// Returns (albedo multiplier, roughness add, height 0..1).
/// Multi-scale: coarse noise (n1) + micro noise (n3) + analytic
/// pattern (pores / seeds / scales / blocks / ridges / rays).
fn pattern_sample(pattern: u8, uv: [f32; 2], n1: f32, n3: f32, detail: f32, base: Color)
    -> (Color, f32, f32) {
    let d = detail.clamp(0.0, 1.0);
    let frac = |v: f32| v - v.floor();
    // Offset dot grid (pores / seeds): distance to nearest dot.
    let dots = |u: f32, v: f32, cols: f32, rows: f32| -> f32 {
        let row = (v * rows).floor();
        let off = if (row as i32) % 2 == 0 { 0.0 } else { 0.5 };
        let gu = frac(u * cols + off) - 0.5;
        let gv = frac(v * rows) - 0.5;
        (gu * gu + gv * gv).sqrt()
    };
    match pattern {
        PATTERN_APPLE_SPECKLE => {
            // VQ3.6: pale cream lenticel dots (dot grid, not coarse
            // noise blotches) + faint vertical blush streaks + micro
            // pores. Green/blue multipliers are large because a red
            // apple's g/b albedo is tiny — equal multipliers were
            // invisible and the skin read as flat red plastic.
            let dist = dots(uv[0], uv[1], 30.0, 24.0);
            let lent = ((0.17 - dist) * 7.0).clamp(0.0, 1.0) * d;
            let streak = (uv[0] * std::f32::consts::TAU * 34.0
                + (n1 - 0.5) * 5.0).sin() * 0.5 + 0.5;
            let blush = 0.94 + streak * 0.10 * d + (n1 - 0.5) * 0.10 * d;
            let pore = ((n3 - 0.82) * 5.0).clamp(0.0, 1.0) * d;
            (Color::rgb(blush * (1.0 + lent * 0.35 - pore * 0.18),
                        blush * (1.0 + lent * 2.0 - pore * 0.10),
                        blush * (1.0 + lent * 1.5 - pore * 0.10)),
             lent * 0.10 + pore * 0.12 - streak * 0.04 * d,
             0.5 + lent * 0.18 - pore * 0.25 + (n3 - 0.5) * 0.15 * d)
        }
        PATTERN_GRAPE_BLOOM => {
            // Powdery bloom: pale matte patches, roughness up.
            let bloom = ((n1 - 0.45) * 1.8).clamp(0.0, 1.0) * d;
            (Color::rgb(1.0 + bloom * 0.52, 1.0 + bloom * 0.48, 1.0 + bloom * 0.66),
             bloom * 0.28, 0.5 + (n3 - 0.5) * 0.2 * d)
        }
        PATTERN_DRAGON_SCALES => {
            // VQ3.6: domed scale cells — bright waxy center, dark
            // seam, and the green tint real dragon-fruit scale tips
            // carry (subtle, identity stays pink). Per-cell tone
            // from coarse noise so scales are not identical stamps.
            let cell = dots(uv[0], uv[1], 14.0, 10.0);
            let seam = ((cell - 0.28) * 5.5).clamp(0.0, 1.0) * d;
            let dome = (1.0 - cell * 2.0).clamp(0.0, 1.0);
            let m = 0.92 + dome * 0.20 * d - seam * 0.38
                + (n1 - 0.5) * 0.14 * d + (n3 - 0.5) * 0.10 * d;
            (Color::rgb(m * (1.0 - seam * 0.25),
                        m * (0.96 + seam * 0.85),
                        m * (1.02 - seam * 0.10)),
             seam * 0.22 - dome * 0.08 * d, 0.25 + dome * 0.75)
        }
        PATTERN_ORANGE_PORES => {
            // Deep oil-gland pores: dark dots, rough inside.
            let dist = dots(uv[0], uv[1], 18.0, 14.0);
            let pore = ((0.26 - dist) * 5.0).clamp(0.0, 1.0) * d;
            let m = 1.0 - pore * 0.38 + (n3 - 0.5) * 0.08 * d;
            (Color::rgb(m, m * 0.94, m * 0.88), pore * 0.30, 0.55 - pore * 0.55)
        }
        PATTERN_BANANA_RIDGES => {
            // Longitudinal ridges + faint brown sugar spots.
            let ridge = (uv[0] * std::f32::consts::TAU * 5.0).sin() * 0.5 + 0.5;
            let spot = ((n3 - 0.80) * 5.0).clamp(0.0, 1.0) * d;
            let m = 0.84 + ridge * 0.26 * d;
            (Color::rgb(m * (1.0 - spot * 0.45), m * (1.0 - spot * 0.55),
                        m * (1.0 - spot * 0.70)),
             (1.0 - ridge) * 0.10 * d + spot * 0.15, ridge)
        }
        PATTERN_STRAWBERRY_SEEDS => {
            // Pale achenes in dimples on glossy red skin.
            let dist = dots(uv[0], uv[1], 14.0, 12.0);
            let seed = ((0.22 - dist) * 6.0).clamp(0.0, 1.0) * d;
            let dimple = ((0.30 - dist) * 3.5).clamp(0.0, 1.0) * d;
            (Color::rgb(1.0 + seed * 0.85 - dimple * 0.10,
                        1.0 + seed * 1.15 - dimple * 0.16,
                        1.0 + seed * 0.55 - dimple * 0.16),
             seed * 0.22 - dimple * 0.05, 0.6 - dimple * 0.45 + seed * 0.25)
        }
        PATTERN_MELON_STRIPES => {
            // VQ3.6: wavy dark stripes (edge wobbles with v + noise,
            // not ruler-straight) over pale rind, plus fine raised
            // netting lines between stripes like real melon skin.
            // Bold rind bands (reference range): sharpened stripe
            // mask with wavy edges, pale yellow-green rind between,
            // no netting grid (it read as graph paper at poster size).
            // Iter3: irregular rind — per-stripe width/phase jitter
            // (hash by stripe index), stronger edge wobble, pale
            // groove highlight beside each dark band, fine pores.
            let su = uv[0] * 11.0 + 0.19;
            let idx = su.floor();
            let jitter = hash3(idx as i32, 7, 3, 1.3) - 0.5;
            let wobble = (uv[1] * std::f32::consts::TAU * 2.0
                    + jitter * 2.4).sin() * 0.75
                + (n1 - 0.5) * 0.85;
            let raw = ((su + jitter * 0.55) * std::f32::consts::TAU
                + wobble).sin() * 0.5 + 0.5;
            let width = 0.42 + jitter * 0.08; // 0.55x stripe width
            let t = ((raw - width) / 0.34).clamp(0.0, 1.0);
            let stripe = t * t * (3.0 - 2.0 * t);
            let groove = ((raw - width + 0.16) / 0.16).clamp(0.0, 1.0)
                * (1.0 - stripe);
            let pore_dist = dots(uv[0], uv[1], 48.0, 36.0);
            let pore = ((0.15 - pore_dist) * 7.0).clamp(0.0, 1.0) * d;
            let m = 1.0 - stripe * 0.80 * d + groove * 0.10 * d
                - pore * 0.08 + (n3 - 0.5) * 0.07 * d;
            (Color::rgb(m * (0.92 - stripe * 0.80),
                        m * (0.98 - stripe * 0.55),
                        m * (0.72 - stripe * 0.48)),
             stripe * 0.05 * d + pore * 0.14,
             0.45 + stripe * 0.15 + groove * 0.10 - pore * 0.22)
        }
        PATTERN_STONE_BLOCKS => {
            // Ashlar blocks: mortar seams + per-block tone shift.
            let rows = 7.0;
            let row = (uv[1] * rows).floor();
            let off = if (row as i32) % 2 == 0 { 0.0 } else { 0.5 };
            let bu = frac(uv[0] * 5.0 + off);
            let bv = frac(uv[1] * rows);
            let seam_u = (bu.min(1.0 - bu) * 14.0).clamp(0.0, 1.0);
            let seam_v = (bv.min(1.0 - bv) * 14.0).clamp(0.0, 1.0);
            let mortar = (1.0 - seam_u.min(seam_v)) * d;
            // VQ3.8 masonry: wider per-block tone + warm/cool hue
            // shift + chisel grain so walls read as individual
            // stones, not one muddy purple surface.
            let bh = hash3((uv[0] * 5.0 + off).floor() as i32,
                row as i32, 3, 1.7);
            let block_tone = 0.74 + bh * 0.52;
            let m = (block_tone + (n3 - 0.5) * 0.38 * d) * (1.0 - mortar * 0.62);
            let warm = 0.94 + bh * 0.12;
            (Color::rgb(m * warm, m * 0.99, m * (1.08 - bh * 0.10)),
             mortar * 0.24, seam_u.min(seam_v))
        }
        PATTERN_ROOF_TILES => {
            // Overlapping tile rows with scalloped shadow line.
            let rows = 9.0;
            let bv = frac(uv[1] * rows);
            let scallop = (uv[0] * std::f32::consts::TAU * 12.0).sin() * 0.06;
            let lip = ((bv + scallop - 0.82) * 8.0).clamp(0.0, 1.0) * d;
            // VQ3.8 roof: vertical tile columns + per-tile tone so
            // cones read as tiled roofs, not smooth purple plastic.
            let col = (uv[0] * 18.0 + (uv[1] * rows).floor() * 0.5).floor();
            let cu = frac(uv[0] * 18.0 + (uv[1] * rows).floor() * 0.5);
            let col_seam = (1.0 - (cu.min(1.0 - cu) * 9.0).clamp(0.0, 1.0)) * d;
            let tile_tone = 0.82 + hash3(col as i32, (uv[1] * rows).floor() as i32, 7, 2.3) * 0.36;
            let m = (tile_tone * (0.88 + bv * 0.20) + (n3 - 0.5) * 0.22 * d)
                * (1.0 - lip * 0.50) * (1.0 - col_seam * 0.38);
            (Color::rgb(m, m * 0.97, m * 1.04), lip * 0.14 + col_seam * 0.08, bv)
        }
        PATTERN_IRIS_RAYS => {
            // Radial iris fibres (UV u wraps around the iris disc).
            let ray = (uv[0] * std::f32::consts::TAU * 28.0).sin() * 0.5 + 0.5;
            let m = 0.78 + ray * 0.45 * d + (n3 - 0.5) * 0.15 * d;
            (Color::rgb(m, m, m * 1.06), 0.0, 0.5)
        }
        PATTERN_SKIN_PORES => {
            // Fine pores + warm micro variation, stylized not gritty.
            let dist = dots(uv[0], uv[1], 64.0, 52.0);
            let pore = ((0.20 - dist) * 7.0).clamp(0.0, 1.0) * d;
            let m = 1.0 - pore * 0.16 + (n3 - 0.5) * 0.07 * d
                + (n1 - 0.5) * 0.05 * d;
            (Color::rgb(m * (1.0 + pore * 0.05), m * 0.97,
                        m * 0.94), pore * 0.20,
             0.55 - pore * 0.38 + (n3 - 0.5) * 0.12 * d)
        }
        PATTERN_FABRIC_WEAVE => {
            // Crossed warp/weft threads: cape reads woven cloth.
            let warp = (uv[0] * std::f32::consts::TAU * 72.0).sin() * 0.5 + 0.5;
            let weft = (uv[1] * std::f32::consts::TAU * 72.0).sin() * 0.5 + 0.5;
            let weave = (warp * weft).sqrt();
            let m = 0.88 + weave * 0.22 * d + (n3 - 0.5) * 0.06 * d;
            (Color::rgb(m, m * 0.99, m * 1.02),
             (1.0 - weave) * 0.18 * d, 0.30 + weave * 0.55)
        }
        PATTERN_SUIT_SEAMS => {
            // Panel seams (dark grooves) + stitch dashes beside
            // them + fine weave under: tailored superhero suit.
            let su = frac(uv[0] * 6.0);
            let sv = frac(uv[1] * 5.0);
            let seam_u = (1.0 - (su.min(1.0 - su) * 18.0).clamp(0.0, 1.0)) * d;
            let seam_v = (1.0 - (sv.min(1.0 - sv) * 18.0).clamp(0.0, 1.0)) * d;
            let seam = seam_u.max(seam_v);
            let dash = if frac(uv[1] * 44.0) < 0.55 { 1.0 } else { 0.0 };
            let stitch = 0.0; let _ = dash; // FIX V4 no dashed sticks in texture
            let weave = ((uv[0] * std::f32::consts::TAU * 64.0).sin()
                * (uv[1] * std::f32::consts::TAU * 64.0).sin()) * 0.5 + 0.5;
            // FIX V4 stripe = texture only (geometry deleted):
            // two gold lines on front (u~0.75 = +Z on SDF UVs),
            // flush with suit, emissive-look bright multiplier.
            let stripe = (((uv[0] - 0.685).abs() < 0.006)
                || ((uv[0] - 0.815).abs() < 0.006)) as i32 as f32
                * if uv[1] > 0.08 && uv[1] < 0.92 { 1.0 } else { 0.0 };
            let m = (0.96 + weave * 0.06 * d) * (1.0 - seam * 0.26)
                + stitch * 0.55;
            // Gold stripe: multiplier = gold / base albedo,
            // so navy and purple suits both get gold lines.
            (Color::rgb(m * (1.0 - stripe) + stripe * 0.52 / base.r.powf(2.2).max(0.004),
                        m * (1.0 - stripe) + stripe * 0.32 / base.g.powf(2.2).max(0.004),
                        m * (1.0 - stripe) + stripe * 0.04 / base.b.powf(2.2).max(0.004)),
             seam * 0.16 - stitch * 0.05,
             0.55 - seam * 0.40 + stitch * 0.25)
        }
        PATTERN_PLAID => {
            // Open-shirt checks: wide dark bands + thin white
            // pinstripes over the base color, woven under.
            // FIX V4 plaid: 4 lines total, opacity 0.35
            // (was 10+ black barcode dashes).
            let bu = frac(uv[0] * 2.0); let bv = frac(uv[1] * 2.0);
            let dark = ((bu < 0.22) as i32 + (bv < 0.22) as i32) as f32;
            let pin = (((bu - 0.40).abs() < 0.018)
                || ((bv - 0.40).abs() < 0.018)) as i32 as f32;
            let weave = ((uv[0] * 160.0).sin()
                * (uv[1] * 160.0).sin()) * 0.5 + 0.5;
            let m = (1.0 - dark * 0.35 + weave * 0.04 * d)
                * (1.0 - pin * 0.35) + pin * 0.35;
            (Color::rgb(m, m * (0.92 + pin * 0.20),
                        m * (0.92 + pin * 0.20)),
             dark * 0.05, 0.45 + weave * 0.2)
        }
        PATTERN_KNIT => {
            // Chunky knit: V-stitch ribs for beanies/sweaters.
            let col = frac(uv[0] * 26.0);
            let row = frac(uv[1] * 18.0 + (col - 0.5).abs() * 0.8);
            let stitch = ((col - 0.5).abs() * 2.0).min(row * 2.0);
            let m = 0.78 + stitch * 0.34 * d
                + (n3 - 0.5) * 0.08 * d;
            (Color::rgb(m, m, m * 1.02),
             (1.0 - stitch) * 0.22 * d, 0.25 + stitch * 0.6)
        }
        PATTERN_DENIM => {
            // Diagonal twill + faded patches (knees/thighs).
            let twill = (frac((uv[0] + uv[1]) * 42.0) - 0.5).abs();
            let fade = ((uv[1] - 0.45).abs() < 0.16) as i32 as f32
                * (0.5 + n1 * 0.5);
            let m = 0.86 + twill * 0.28 * d + fade * 0.42 * d;
            (Color::rgb(m * (0.92 + fade * 0.25), m,
                        m * (1.05 + fade * 0.18)),
             twill * 0.10, 0.40 + twill * 0.3)
        }
        PATTERN_PINEAPPLE_DIAMOND => {
            // Crossed diagonal grooves = diamond scales, raised
            // golden centre with a darker eye dot per cell.
            let a = frac(uv[0] * 14.0 + uv[1] * 9.0);
            let b = frac(uv[0] * 14.0 - uv[1] * 9.0);
            let groove = (1.0 - (a.min(1.0-a).min(b.min(1.0-b)) * 7.0).clamp(0.0,1.0)) * d;
            let eye = dots(uv[0], uv[1], 14.0, 9.0);
            let dot = ((0.16 - eye) * 6.0).clamp(0.0,1.0) * d;
            let m = (1.02 - groove * 0.48 - dot * 0.30 + (n3-0.5)*0.10*d).max(0.2);
            (Color::rgb(m, m*(0.92-groove*0.25), m*(0.72-groove*0.35)),
             groove*0.30+dot*0.15, 0.85-groove*0.65-dot*0.2)
        }
        PATTERN_CITRUS_SLICE => {
            // Slice face in disc UV: pale membranes radiating
            // from centre, juicy vesicles between, rind ring.
            let dx = uv[0]-0.5; let dy = uv[1]-0.5;
            let r = (dx*dx+dy*dy).sqrt()*2.0;
            let ang = dy.atan2(dx);
            let seg = frac(ang / std::f32::consts::TAU * 10.0 + 0.5);
            let membrane = (1.0-(seg.min(1.0-seg)*10.0).clamp(0.0,1.0))*d;
            let rind = ((r-0.86)*8.0).clamp(0.0,1.0)*d;
            let pith = ((0.14-r)*8.0).clamp(0.0,1.0)*d;
            let juice = ((n3-0.55)*1.4).clamp(0.0,1.0)*d;
            let pale = membrane.max(rind).max(pith);
            let m = 1.0 + pale*0.55 + juice*0.12;
            (Color::rgb(m, m*(0.82+pale*0.55), m*(0.55+pale*1.05)),
             pale*0.18-juice*0.06, 0.55+pale*0.25-juice*0.15)
        }
        PATTERN_FIBER_FUZZ => {
            // Short directional fibres (kiwi fuzz / coconut husk):
            // streak noise, matte, broken highlight.
            let streak = (uv[0]*std::f32::consts::TAU*90.0 + (n1-0.5)*9.0).sin()*0.5+0.5;
            let m = 0.78 + streak*0.38*d + (n3-0.5)*0.22*d;
            (Color::rgb(m, m*0.96, m*0.88), 0.25*d+(1.0-streak)*0.18*d, 0.35+streak*0.5)
        }
        PATTERN_MANGO_BLUSH => {
            // Yellow belly to orange-red blush gradient + pores.
            let blush = ((uv[1]-0.35)*1.6).clamp(0.0,1.0)*d;
            let dist = dots(uv[0], uv[1], 36.0, 28.0);
            let pore = ((0.18-dist)*6.0).clamp(0.0,1.0)*d;
            let m = 1.02 - pore*0.18 + (n3-0.5)*0.06*d;
            (Color::rgb(m, m*(1.0-blush*0.38), m*(0.82-blush*0.55)),
             pore*0.15, 0.55-pore*0.3)
        }
        _ => (Color::rgb(1.0, 1.0, 1.0), 0.0, 0.5),
    }
}

// ------------------------------------------------------ carve (step 4)
/// Result of evaluating carve volumes at one surface fragment.
/// blend 1 = full cavity interior (world/normal moved to the
/// far wall), blend <1 = soft rim shading on the surface.
struct CarveHit {
    world: Vec3,
    normal: Vec3,
    /// Camera-forward depth scale vs the surface fragment
    /// (interior wall is farther along the same ray).
    z_scale: f32,
    blend: f32,
    ao: f32,
    interior: Option<Color>,
}

/// Analytic carve/subtract (roadmap step 4): if the surface
/// point lies inside a carve volume, the fragment becomes the
/// cavity's far wall — ray from the camera intersected with
/// the carve shape (ellipsoid quadratic / box slabs, exact in
/// carve-local coordinates), shaded with the inward normal,
/// interior color and depth AO. Near the rim (SDF within the
/// softness band outside the volume) the surface normal bends
/// into the cavity and darkens, so lips read rounded instead
/// of a hard boolean edge. Deepest carve wins.
fn carve_eval(carves: &[WorldCarve], cam_pos: Vec3, surf: Vec3,
              surf_normal: Vec3) -> Option<CarveHit> {
    let ray = surf - cam_pos;
    let t_surf = ray.length();
    if t_surf < 1e-6 { return None; }
    let dir = ray * (1.0 / t_surf);
    let mut best: Option<(f32, CarveHit)> = None;
    for carve in carves {
        let lens = [carve.axes[0].length(), carve.axes[1].length(),
                    carve.axes[2].length()];
        if lens.iter().any(|l| *l < 1e-8) { continue; }
        // Carve-local normalized coords: p = center + Σ u_i·axis_i.
        let rel = surf - carve.center;
        let u = [rel.dot(carve.axes[0]) / (lens[0] * lens[0]),
                 rel.dot(carve.axes[1]) / (lens[1] * lens[1]),
                 rel.dot(carve.axes[2]) / (lens[2] * lens[2])];
        // Signed distance in world units (ellipsoid approx).
        let sdf = match carve.shape {
            CarveShape::Ellipsoid => {
                let k0 = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
                if k0 < 1e-8 { -lens[0].min(lens[1]).min(lens[2]) } else {
                    let k1 = ((u[0] / lens[0]).powi(2) + (u[1] / lens[1]).powi(2)
                        + (u[2] / lens[2]).powi(2)).sqrt();
                    k0 * (k0 - 1.0) / k1.max(1e-8)
                }
            }
            CarveShape::DSmile => {
                // Ellipsoid SDF clipped by flat-top plane
                // u_y <= 0.32 (fruit pass 2 D-smile mouth).
                let k0 = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
                let ell = if k0 < 1e-8 { -lens[0].min(lens[1]).min(lens[2]) } else {
                    let k1 = ((u[0] / lens[0]).powi(2) + (u[1] / lens[1]).powi(2)
                        + (u[2] / lens[2]).powi(2)).sqrt();
                    k0 * (k0 - 1.0) / k1.max(1e-8)
                };
                ell.max((u[1] - 0.32) * lens[1])
            }
            CarveShape::Box => {
                let d = [(u[0].abs() - 1.0) * lens[0],
                         (u[1].abs() - 1.0) * lens[1],
                         (u[2].abs() - 1.0) * lens[2]];
                let outside = (d[0].max(0.0).powi(2) + d[1].max(0.0).powi(2)
                    + d[2].max(0.0).powi(2)).sqrt();
                outside + d[0].max(d[1]).max(d[2]).min(0.0)
            }
        };
        let band = carve.softness.clamp(0.0, 1.0)
            * lens[0].min(lens[1]).min(lens[2]);
        if sdf > band { continue; }
        // Outward gradient direction at the surface point.
        let grad = match carve.shape {
            CarveShape::DSmile if u[1] > 0.10 => {
                (carve.axes[1] * (1.0 / lens[1])).normalize()
            }
            CarveShape::Ellipsoid | CarveShape::DSmile => (carve.axes[0] * (u[0] / (lens[0] * lens[0]))
                + carve.axes[1] * (u[1] / (lens[1] * lens[1]))
                + carve.axes[2] * (u[2] / (lens[2] * lens[2]))).normalize(),
            CarveShape::Box => {
                let i = (0..3).max_by(|&a, &b| u[a].abs()
                    .partial_cmp(&u[b].abs()).unwrap_or(std::cmp::Ordering::Equal))
                    .unwrap_or(2);
                carve.axes[i] * (u[i].signum() / lens[i])
            }
        };
        let hit = if sdf <= 0.0 {
            // Full interior: far wall along the camera ray.
            let o_rel = cam_pos - carve.center;
            let uo = [o_rel.dot(carve.axes[0]) / (lens[0] * lens[0]),
                      o_rel.dot(carve.axes[1]) / (lens[1] * lens[1]),
                      o_rel.dot(carve.axes[2]) / (lens[2] * lens[2])];
            let ud = [dir.dot(carve.axes[0]) / (lens[0] * lens[0]),
                      dir.dot(carve.axes[1]) / (lens[1] * lens[1]),
                      dir.dot(carve.axes[2]) / (lens[2] * lens[2])];
            let far = match carve.shape {
                CarveShape::DSmile => {
                    let a = ud[0] * ud[0] + ud[1] * ud[1] + ud[2] * ud[2];
                    let b = 2.0 * (uo[0] * ud[0] + uo[1] * ud[1] + uo[2] * ud[2]);
                    let c = uo[0] * uo[0] + uo[1] * uo[1] + uo[2] * uo[2] - 1.0;
                    let disc = b * b - 4.0 * a * c;
                    if a < 1e-12 || disc < 0.0 { None } else {
                        let mut t_far = (-b + disc.sqrt()) / (2.0 * a);
                        let mut axis = usize::MAX;
                        // Flat top: ray may exit through the
                        // clipping plane before the ellipsoid —
                        // only when travelling upward through it
                        // (ud[1] > 0); a downward ray crosses the
                        // plane on entry, which is not an exit.
                        if ud[1] > 1e-12 {
                            let t_plane = (0.32 - uo[1]) / ud[1];
                            if t_plane > 0.0 && t_plane < t_far {
                                t_far = t_plane; axis = 1;
                            }
                        }
                        Some((t_far, axis))
                    }
                }
                CarveShape::Ellipsoid => {
                    let a = ud[0] * ud[0] + ud[1] * ud[1] + ud[2] * ud[2];
                    let b = 2.0 * (uo[0] * ud[0] + uo[1] * ud[1] + uo[2] * ud[2]);
                    let c = uo[0] * uo[0] + uo[1] * uo[1] + uo[2] * uo[2] - 1.0;
                    let disc = b * b - 4.0 * a * c;
                    if a < 1e-12 || disc < 0.0 { None }
                    else { Some(((-b + disc.sqrt()) / (2.0 * a), usize::MAX)) }
                }
                CarveShape::Box => {
                    let (mut t_far, mut axis) = (f32::INFINITY, usize::MAX);
                    for i in 0..3 {
                        if ud[i].abs() < 1e-12 {
                            if uo[i].abs() > 1.0 { t_far = f32::NEG_INFINITY; }
                            continue;
                        }
                        let t1 = (-1.0 - uo[i]) / ud[i];
                        let t2 = (1.0 - uo[i]) / ud[i];
                        let exit = t1.max(t2);
                        if exit < t_far { t_far = exit; axis = i; }
                    }
                    if t_far.is_finite() { Some((t_far, axis)) } else { None }
                }
            };
            let Some((t_far, exit_axis)) = far else { continue };
            if t_far <= t_surf { continue; }
            let wall = cam_pos + dir * t_far;
            let w_rel = wall - carve.center;
            let wu = [w_rel.dot(carve.axes[0]) / (lens[0] * lens[0]),
                      w_rel.dot(carve.axes[1]) / (lens[1] * lens[1]),
                      w_rel.dot(carve.axes[2]) / (lens[2] * lens[2])];
            let outward = if exit_axis != usize::MAX {
                carve.axes[exit_axis]
                    * (wu[exit_axis].signum() / lens[exit_axis])
            } else {
                (carve.axes[0] * (wu[0] / (lens[0] * lens[0]))
                    + carve.axes[1] * (wu[1] / (lens[1] * lens[1]))
                    + carve.axes[2] * (wu[2] / (lens[2] * lens[2]))).normalize()
            };
            let depth = t_far - t_surf;
            CarveHit {
                world: wall,
                normal: outward * -1.0,
                z_scale: t_far / t_surf,
                blend: 1.0,
                // Deeper cavity = darker (contact AO gradient).
                ao: (1.0 - 0.72 * depth / (depth + 0.30)).clamp(0.28, 1.0),
                interior: carve.interior,
            }
        } else {
            // Soft rim: bend the normal into the cavity and
            // darken toward the interior color.
            let blend = 1.0 - smoothstep(0.0, band.max(1e-6), sdf);
            if blend <= 0.01 { continue; }
            CarveHit {
                world: surf,
                normal: (surf_normal * (1.0 - blend * 0.75)
                    + grad * (-blend * 0.75)).normalize(),
                z_scale: 1.0,
                blend: blend * 0.85,
                ao: 1.0 - blend * 0.42,
                interior: carve.interior,
            }
        };
        if best.as_ref().map(|(d, _)| sdf < *d).unwrap_or(true) {
            best = Some((sdf, hit));
        }
    }
    best.map(|(_, hit)| hit)
}

#[allow(clippy::too_many_arguments)]
// ------------------------------------------------- transmission (step 2)
/// Schlick fresnel with the true dielectric F0 from IOR:
/// head-on glass reflects ~4%, grazing angles approach 100%.
fn fresnel_schlick(ndv: f32, ior: f32) -> f32 {
    let f0 = ((ior - 1.0) / (ior + 1.0)).powi(2);
    f0 + (1.0 - f0) * { let t = 1.0 - ndv.clamp(0.0, 1.0); let t2 = t*t; t2*t2*t }
}

/// Screen-space refraction offset in pixels: the view-space
/// normal bends the background sample, scaled by (ior-1),
/// transmission strength and an approximate thickness
/// (thick through the middle of a gem, thin at the rim).
fn refraction_offset_px(normal: Vec3, cam_right: Vec3, cam_up: Vec3,
                        ior: f32, transmission: f32, thickness: f32,
                        frame_h: u32) -> (f32, f32) {
    let k = (ior - 1.0).max(0.0) * transmission.clamp(0.0, 1.0)
        * (0.35 + 0.65 * thickness.clamp(0.0, 1.0))
        * frame_h as f32 * 0.055;
    (normal.dot(cam_right) * k, -normal.dot(cam_up) * k)
}

/// Beer-Lambert absorption: light through a tinted gem loses
/// the channels the tint lacks, more through thicker parts.
fn beer_transmittance(tint: Color, thickness: f32, density: f32) -> Color {
    let d = density * thickness.clamp(0.0, 1.0);
    Color::rgb((-(1.0 - tint.r.clamp(0.0, 1.0)) * d).exp(),
               (-(1.0 - tint.g.clamp(0.0, 1.0)) * d).exp(),
               (-(1.0 - tint.b.clamp(0.0, 1.0)) * d).exp())
}

/// Thin-film iridescence approximation: cosine palette whose
/// phase shifts with view angle and facet orientation, so
/// neighbouring facets flash different rainbow hues.
fn iridescence_color(phase: f32) -> Color {
    let ch = |off: f32| 0.5 + 0.5
        * (std::f32::consts::TAU * (phase + off)).cos();
    Color::rgb(ch(0.0), ch(0.33), ch(0.67))
}

/// Bilinear sample of one channel of the opaque-scene snapshot.
fn sample_background(bg: &[u8], width: u32, height: u32,
                     x: f32, y: f32, ch: usize) -> f32 {
    let (w, h) = (width as f32 - 1.0, height as f32 - 1.0);
    let (x, y) = (x.clamp(0.0, w), y.clamp(0.0, h));
    let (x0, y0) = (x.floor() as u32, y.floor() as u32);
    let (x1, y1) = ((x0 + 1).min(width - 1), (y0 + 1).min(height - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let at = |px: u32, py: u32| bg[((py * width + px) * 3) as usize + ch] as f32;
    (at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx) * (1.0 - fy)
        + (at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx) * fy
}

/// Pass 3 caustic pool: deterministic tinted light patch a
/// transmissive part throws on the studio floor — gaussian
/// falloff, interference rings, rainbow hue rotating with
/// angle, pool offset along the key light's travel. Returns
/// (pastel tint, mix strength 0..~0.5). Not a caustic solve;
/// a focused-light approximation that grounds the gem.
fn caustic_pool(world: Vec3, caustics: &[Caustic],
                light_dir: Vec3) -> (Color, f32) {
    let (mut tint, mut total) = (Color::rgb(1.0, 1.0, 1.0), 0.0f32);
    for c in caustics {
        let cx = c.center.x + light_dir.x * c.center.y.max(0.0) * 0.30;
        let cz = c.center.z + light_dir.z * c.center.y.max(0.0) * 0.30;
        let (dx, dz) = (world.x - cx, world.z - cz);
        let dist = (dx * dx + dz * dz).sqrt();
        let r = (c.radius * 1.45).max(0.05);
        if dist > r * 2.2 { continue; }
        let fall = (-(dist / r) * (dist / r) * 1.55).exp();
        let angle = dz.atan2(dx);
        let rings = 0.60 + 0.40 * (dist * 15.0 - angle * 3.0).sin();
        let k = fall * rings * c.strength;
        if k <= 0.001 { continue; }
        let rainbow = iridescence_color(
            angle / std::f32::consts::TAU + dist * 0.20);
        // Pastel: rainbow lifted toward white, nudged by the
        // gem's own tint so blue gems pool blue-violet.
        let pool_tint = Color::rgb(
            0.52 + 0.34 * rainbow.r + 0.14 * c.tint.r,
            0.52 + 0.34 * rainbow.g + 0.14 * c.tint.g,
            0.52 + 0.34 * rainbow.b + 0.14 * c.tint.b);
        let w = k / (total + k);
        tint = Color::rgb(
            tint.r * (1.0 - w) + pool_tint.r * w,
            tint.g * (1.0 - w) + pool_tint.g * w,
            tint.b * (1.0 - w) + pool_tint.b * w);
        total += k;
    }
    (tint, (total * 0.50).clamp(0.0, 0.60))
}

#[allow(clippy::too_many_arguments)]
fn rasterize(
    pixels: &mut [u8],
    frame_w: u32,
    frame_h: u32,
    y_offset: i32,
    // Inclusive pixel clip rect: full band (legacy) or one tile.
    clip: (i32, i32, i32, i32),
    // Depth-prepass band slice for early-z (tiled opaque only).
    prepass: Option<&[f32]>,
    counters: &mut raster::FragmentCounters,
    zbuffer: &mut [f32],
    normal_buffer: &mut [u8],
    emission_buffer: &mut [u8],
    albedo_buffer: &mut [u8],
    shadow_buffer: &mut [u8],
    uv_buffer: &mut [u8],
    exposure: f32,
    tone: ToneCurve,
    softbox: f32,
    scene: &Scene,
    tri: &Tri,
    screen: [(f32, f32, f32); 3],
    cam_pos: Vec3,
    shadow: Option<&ShadowMap>,
    background: Option<&[u8]>,
    cam_right: Vec3,
    cam_up: Vec3,
    caustics: &[Caustic],
    env_tex: Option<(&killer_core::texture::Texture, f32)>,
) {
    let (width, height) = (frame_w as i32, frame_h as i32);
    let min_x = screen.iter().map(|p| p.0).fold(f32::INFINITY, f32::min).floor() as i32;
    let max_x = screen.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max).ceil() as i32;
    let min_y = screen.iter().map(|p| p.1).fold(f32::INFINITY, f32::min).floor() as i32;
    let max_y = screen.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max).ceil() as i32;
    let (x0, x1) = (min_x.clamp(clip.0.max(0), clip.2.min(width - 1)),
                    max_x.clamp(clip.0.max(0), clip.2.min(width - 1)));
    let (y0, y1) = (min_y.clamp(clip.1, clip.3), max_y.clamp(clip.1, clip.3));
    let _ = height;
    if x0 > x1 || y0 > y1 {
        return;
    }
    let (a, b, c) = (screen[0], screen[1], screen[2]);
    // Pass 3 facet-edge distance: barycentric w_i * altitude_i
    // is the pixel distance to the opposite edge.
    let edge_len = |p: (f32, f32, f32), q: (f32, f32, f32)|
        ((p.0 - q.0).powi(2) + (p.1 - q.1).powi(2)).sqrt().max(1e-6);
    let area2 = ((b.0 - a.0) * (c.1 - a.1)
        - (c.0 - a.0) * (b.1 - a.1)).abs();
    let altitudes = [area2 / edge_len(b, c),
                     area2 / edge_len(c, a),
                     area2 / edge_len(a, b)];
    let denom = (b.1 - c.1) * (a.0 - c.0) + (c.0 - b.0) * (a.1 - c.1);
    if denom.abs() < 1e-9 {
        return;
    }
    // UV tangent frame (for normal-map perturbation direction).
    let (e1, e2) = (tri.pts[1] - tri.pts[0], tri.pts[2] - tri.pts[0]);
    // Per-face normal for flat-shaded (faceted gem) materials.
    let face_normal = e1.cross(e2).normalize();
    let (du1, dv1) = (tri.uvs[1][0] - tri.uvs[0][0], tri.uvs[1][1] - tri.uvs[0][1]);
    let (du2, dv2) = (tri.uvs[2][0] - tri.uvs[0][0], tri.uvs[2][1] - tri.uvs[0][1]);
    let det = du1 * dv2 - du2 * dv1;
    let (tangent, bitangent) = if det.abs() > 1e-8 {
        ((e1 * dv2 - e2 * dv1).normalize(), (e2 * du1 - e1 * du2).normalize())
    } else { (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)) };
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let w0 = ((b.1 - c.1) * (px - c.0) + (c.0 - b.0) * (py - c.1)) / denom;
            let w1 = ((c.1 - a.1) * (px - c.0) + (a.0 - c.0) * (py - c.1)) / denom;
            let w2 = 1.0 - w0 - w1;
            if w0 < -0.001 || w1 < -0.001 || w2 < -0.001 {
                continue;
            }
            let iz = w0 / a.2 + w1 / b.2 + w2 / c.2;
            if iz <= 0.0 {
                continue;
            }
            let mut z = 1.0 / iz;
            let idx = ((y - y_offset) * width + x) as usize;
            counters.tested += 1;
            // Early-z (tiled path): occluded opaque fragments are
            // rejected before normal interpolation / shading.
            // Carve triangles bypass: their effective depth is
            // the cavity wall, deeper than the prepass surface.
            if let Some(pre) = prepass {
                if tri.carves.is_none() && tri.material.alpha >= 0.99
                    && z > pre[idx] {
                    counters.early_z_rejected += 1;
                    continue;
                }
            }
            let (pw0, pw1, pw2) = (w0 / a.2 * z, w1 / b.2 * z, w2 / c.2 * z);
            let mut base_normal = if tri.material.flat_shading {
                face_normal
            } else {
                (tri.normals[0] * pw0 + tri.normals[1] * pw1 + tri.normals[2] * pw2).normalize()
            };
            // Pass 3 interior facet: shade with the inward
            // normal so the far wall lights like a surface seen
            // through the gem, not a black silhouette.
            if tri.backface { base_normal = base_normal * -1.0; }
            let mut world = tri.pts[0] * pw0 + tri.pts[1] * pw1 + tri.pts[2] * pw2;
            // Roadmap step 4 carve: fragments inside a carve
            // volume become the cavity far wall (farther z, so
            // teeth/tongue parts inside the mouth still win the
            // depth test); rim fragments bend/darken. Opaque
            // parts only — transmissive crystal keeps its smile
            // part instead of a carved one.
            let carve_hit = if tri.material.alpha >= 0.99 {
                tri.carves.as_deref()
                    .and_then(|cs| carve_eval(cs, cam_pos, world, base_normal))
            } else { None };
            if let Some(hit) = &carve_hit {
                world = hit.world;
                base_normal = hit.normal;
                z *= hit.z_scale;
            }
            if z >= zbuffer[idx] {
                continue;
            }
            counters.shaded += 1;
            // Seamless cyclorama (heroes jump): the studio floor is
            // shaded with the EXACT backdrop gradient function at
            // this screen pixel, so floor and backdrop are one
            // continuous surface — no horizon line at any camera.
            // Only the soft contact blob darkens it under the hero.
            if scene.studio_backdrop && base_normal.y > 0.9 && world.y < 0.05 {
                let u = x as f32 / width.max(1) as f32;
                let v = y as f32 / frame_h.max(1) as f32;
                let mut c = backdrop_color(scene, u, v);
                // Roadmap step 7: contact blob widens/softens
                // with shadow_softness, and the real shadow-map
                // term pools under EVERY character (the blob
                // alone only grounded the origin; side heroes
                // floated). Softness 0 = old blob exactly.
                let soft = scene.post.shadow_softness.clamp(0.0, 1.0);
                let bd = (world.x * world.x + (world.z * 1.35) * (world.z * 1.35)).sqrt();
                let blob = (1.0 - (bd / (1.85 + soft * 1.1)).clamp(0.0, 1.0)).powf(1.6);
                c = c.scaled(1.0 - blob * (0.30 - soft * 0.14));
                // Rich floor pool: soft light ellipse under the
                // cast (reference floor glow), shadow still pools
                // on top of it via the shadow term below.
                if let Some(rich) = &scene.rich {
                    let pd = ((world.x / 4.6).powi(2)
                        + ((world.z - 0.4) / 2.4).powi(2)).sqrt();
                    let pool = rich.floor_pool
                        * (1.0 - pd.clamp(0.0, 1.0)).powf(1.7);
                    let lift = |ch: f32| ch + (1.0 - ch) * pool * 0.38;
                    c = Color::rgb(lift(c.r), lift(c.g), lift(c.b));
                }
                let shadow_lit = shadow
                    .map(|s| s.sample(world, base_normal, soft))
                    .unwrap_or(1.0);
                c = c.scaled(1.0 - (1.0 - shadow_lit) * soft * 0.30);
                // Pass 3: crystal caustic pool on the floor.
                if !caustics.is_empty() {
                    let light_dir = scene.lights.first()
                        .map(|l| l.direction)
                        .unwrap_or(Vec3::new(0.3, -1.0, 0.2));
                    let (tint, k) = caustic_pool(world, caustics, light_dir);
                    if k > 0.001 {
                        c = Color::rgb(
                            c.r * (1.0 - k) + tint.r * k,
                            c.g * (1.0 - k) + tint.g * k,
                            c.b * (1.0 - k) + tint.b * k);
                    }
                }
                let px = if scene.backdrop_display_exact {
                    c.to_u8()
                } else {
                    grade_tone(srgb_to_linear(c).scaled(0.85), 0.82, tone)
                };
                zbuffer[idx] = z;
                pixels[idx * 3..idx * 3 + 3].copy_from_slice(&px);
                // Step 7: write diagnostic/post buffers too —
                // SSAO reads depth+normal, and the unwritten
                // 128-grey default decoded as a diagonal normal
                // that AO-darkened the whole floor.
                normal_buffer[idx * 3] = ((base_normal.x * 0.5 + 0.5) * 255.0) as u8;
                normal_buffer[idx * 3 + 1] = ((base_normal.y * 0.5 + 0.5) * 255.0) as u8;
                normal_buffer[idx * 3 + 2] = ((base_normal.z * 0.5 + 0.5) * 255.0) as u8;
                emission_buffer[idx * 3..idx * 3 + 3].copy_from_slice(&[0, 0, 0]);
                albedo_buffer[idx * 3..idx * 3 + 3].copy_from_slice(&px);
                let sv = (shadow_lit * 255.0) as u8;
                shadow_buffer[idx * 3..idx * 3 + 3].copy_from_slice(&[sv, sv, sv]);
                uv_buffer[idx * 3..idx * 3 + 3].copy_from_slice(&[
                    (u.clamp(0.0, 1.0) * 255.0) as u8,
                    (v.clamp(0.0, 1.0) * 255.0) as u8, 0]);
                continue;
            }
            let view = (cam_pos - world).normalize();
            let mat = &tri.material;
            // Procedural PBR texture detail sampled via UV:
            // albedo variation (natural bloom on grape skin),
            // roughness variation, normal-map perturbation (pores).
            let uv = [
                tri.uvs[0][0] * pw0 + tri.uvs[1][0] * pw1 + tri.uvs[2][0] * pw2,
                tri.uvs[0][1] * pw0 + tri.uvs[1][1] * pw1 + tri.uvs[2][1] * pw2,
            ];
            let n1 = sample_uv_texture(uv, mat.noise_scale, mat.seed);
            let n2 = sample_uv_texture(uv, mat.noise_scale * 2.7, mat.seed + 3.0);
            // Visual Quality 3.0: micro scale (pores/speckle) +
            // analytic fruit/stone pattern. CINEMATIC profile uses
            // full detail, STYLIZED softens it — same assets.
            // VQ3.9: fade micro-detail with distance — ultra-micro
            // noise/patterns alias and shimmer in motion when a
            // texel is sub-pixel (castle/ground at wide shot).
            let cam_dist0 = (cam_pos - world).length();
            let dist_fade = (1.15 - (cam_dist0 - 7.0).max(0.0) * 0.055).clamp(0.35, 1.0);
            let detail = mat.detail * scene.profile.detail_scale() * dist_fade;
            let n3 = if detail > 0.01 {
                sample_uv_texture(uv, mat.noise_scale * 6.0, mat.seed + 11.0)
            } else { 0.5 };
            let (pat_mul, pat_rough, pat_height) =
                pattern_sample(mat.pattern, uv, n1, n3, detail, mat.color);
            // VQ3.6 ultra-micro scale (fine grain / imperfections).
            let n4 = if detail > 0.01 {
                sample_uv_texture(uv, mat.noise_scale * 15.0, mat.seed + 23.0)
            } else { 0.5 };
            let variation = 1.0 + (n1 - 0.5) * mat.variation + (n2 - 0.5) * mat.variation * 0.7;
            let lin = srgb_to_linear(mat.color);
            let mut base_color = Color::rgb(
                (lin.r * variation * pat_mul.r).clamp(0.0, 1.2),
                (lin.g * (1.0 + (n2 - 0.5) * mat.variation * 0.8) * pat_mul.g).clamp(0.0, 1.2),
                (lin.b * (1.0 + (n1 - 0.5) * mat.variation * 1.15) * pat_mul.b).clamp(0.0, 1.2),
            );
            // Rich saturation: push albedo away from luma so
            // vinyl colors read saturated, not washed (whites
            // and greys barely move).
            if let Some(rich) = &scene.rich {
                if (rich.saturation - 1.0).abs() > 0.001 {
                    let luma = 0.2126 * base_color.r
                        + 0.7152 * base_color.g + 0.0722 * base_color.b;
                    let sat = |c: f32| (luma + (c - luma)
                        * rich.saturation).clamp(0.0, 1.25);
                    base_color = Color::rgb(sat(base_color.r),
                        sat(base_color.g), sat(base_color.b));
                }
            }
            // Real image texture: trilinear (mip) sample replaces
            // most of the procedural albedo; pattern/variation
            // already applied above stay as surface breakup.
            // LOD from camera distance (footprint approx): near =
            // full detail, far = prefiltered, no shimmer.
            if let Some(tex) = &tri.texture {
                let lod = ((cam_dist0 - 3.0).max(0.0) * 0.45).clamp(0.0, 6.0);
                let t = srgb_to_linear(tex.sample_lod(uv[0], uv[1], lod));
                let k = 0.88f32;
                base_color = Color::rgb(
                    base_color.r * (1.0-k) + t.r * k,
                    base_color.g * (1.0-k) + t.g * k,
                    base_color.b * (1.0-k) + t.b * k);
            }
            // Roadmap step 3 weathering: edge wear / scratches /
            // chips reveal bare metal (albedo + metallic rise),
            // panel groove + rivets + grime shade the paint.
            // Seed mixes part seed with face orientation so each
            // panel face weathers differently but deterministically.
            let mut metallic = mat.metallic;
            let mut wear_rough = 0.0f32;
            if mat.wear > 0.01 {
                let face_seed = mat.seed
                    + (face_normal.x * 3.0).round() * 7.0
                    + (face_normal.y * 3.0).round() * 17.0
                    + (face_normal.z * 3.0).round() * 29.0;
                let (metal_mask, shade, rough_add) =
                    weathering(uv, face_seed, mat.wear);
                let bare = Color::rgb(0.21, 0.22, 0.23);
                let k = metal_mask * 0.88;
                base_color = Color::rgb(
                    (base_color.r * (1.0 - k) + bare.r * k) * shade,
                    (base_color.g * (1.0 - k) + bare.g * k) * shade,
                    (base_color.b * (1.0 - k) + bare.b * k) * shade);
                metallic = metallic + (0.90 - metallic) * metal_mask;
                wear_rough = rough_add;
            }
            // Roadmap step 4 carve interior: cavity wall takes
            // the interior color (or part color darkened), matte
            // and non-metallic; rim fragments blend toward it.
            // Full interior replaces pattern/weathering entirely.
            if let Some(hit) = &carve_hit {
                let interior = hit.interior
                    .unwrap_or_else(|| mat.color.scaled(0.32));
                let ilin = srgb_to_linear(interior);
                let k = hit.blend;
                base_color = Color::rgb(
                    base_color.r * (1.0 - k) + ilin.r * k,
                    base_color.g * (1.0 - k) + ilin.g * k,
                    base_color.b * (1.0 - k) + ilin.b * k);
                metallic *= 1.0 - k;
            }
            // Roadmap step 5 cloth: woven trim band (Greek-key /
            // stripe / checker) in the UV v-edges, two-tone in
            // trim_color; fold-valley AO keyed to the drape fold
            // wave phase (geometry normals carry the fold shape,
            // this darkens valleys like cloth self-shadowing).
            if mat.trim != TRIM_NONE {
                let mask = trim_sample(mat.trim, uv, mat.trim_repeats);
                if mask > 0.001 {
                    let tc = srgb_to_linear(mat.trim_color);
                    base_color = Color::rgb(
                        base_color.r * (1.0 - mask) + tc.r * mask,
                        base_color.g * (1.0 - mask) + tc.g * mask,
                        base_color.b * (1.0 - mask) + tc.b * mask);
                }
            }
            if mat.fold_shade > 0.01 {
                let phase = uv[0] * mat.fold_freq.max(1.0)
                    * std::f32::consts::TAU;
                let valley = 0.5 - 0.5 * phase.sin();
                let ao = 1.0 - mat.fold_shade * 0.30 * valley * valley
                    * (0.35 + 0.65 * uv[1].clamp(0.0, 1.0));
                base_color = base_color.scaled(ao);
            }
            // Pass 3 curl groove AO: curl UV v is the tube
            // angle. In ringlet orientation (axis outward) the
            // tube front is v=0.25 (crest, lightens), the inner
            // edge toward the coil axis is v=0.5 (groove shadow
            // between windings), outer edge v=0 and underside
            // v=0.75 darken — a gradient across the tube width
            // so each winding reads round with depth.
            if mat.curl_shade > 0.01 {
                let v = uv[1].fract();
                let pulse = |center: f32, width: f32| {
                    let d = (v - center).abs();
                    let d = d.min(1.0 - d);
                    (-(d / width) * (d / width)).exp()
                };
                let groove = pulse(0.5, 0.13) * 0.48
                    + pulse(0.0, 0.13) * 0.20
                    + pulse(0.75, 0.16) * 0.24;
                let crest = pulse(0.25, 0.14) * 0.16;
                let strand = 0.05 * (uv[0] * std::f32::consts::TAU).sin();
                let k = (1.0 + mat.curl_shade
                    * (crest - groove + strand)).clamp(0.35, 1.25);
                base_color = base_color.scaled(k);
            }
            // Normal-map approximation: UV-space noise gradient
            // projected onto the surface tangent frame.
            let e = 0.012;
            let gx = sample_uv_texture([uv[0] + e, uv[1]], mat.noise_scale * 2.2, mat.seed) - n1;
            let gy = sample_uv_texture([uv[0], uv[1] + e], mat.noise_scale * 2.2, mat.seed) - n1;
            // VQ3.6 micro-normal: gradient of the analytic pattern
            // height (lenticels / scale domes / melon netting catch
            // light) plus stronger noise gradient. Capped so skin
            // dimples instead of turning to gravel.
            let pe = 0.004;
            let (_, _, h_u) = pattern_sample(mat.pattern,
                [uv[0] + pe, uv[1]], n1, n3, detail, mat.color);
            let (_, _, h_v) = pattern_sample(mat.pattern,
                [uv[0], uv[1] + pe], n1, n3, detail, mat.color);
            let ph = Vec3::new((h_u - pat_height) / pe * 0.012,
                               (h_v - pat_height) / pe * 0.012, 0.0);
            let mut perturb = (tangent * (gx * 2.2 + ph.x)
                + bitangent * (gy * 2.2 + ph.y)) * mat.normal_strength
                * (0.9 + mat.height * 2.7)
                * (0.65 + mat.pore * detail + (pat_height - 0.5).abs() * detail);
            // Image-texture detail density: luminance gradient of
            // the real texture perturbs the normal (painted pores /
            // scales / brushwork catch light, not just albedo).
            if let Some(tex) = &tri.texture {
                let lum = |c: Color| 0.2126*c.r + 0.7152*c.g + 0.0722*c.b;
                let te = 1.5 / tex.w.max(1) as f32;
                let lod = ((cam_dist0 - 3.0).max(0.0) * 0.45).clamp(0.0, 6.0);
                let c0 = lum(tex.sample_lod(uv[0], uv[1], lod));
                let tx = lum(tex.sample_lod(uv[0] + te, uv[1], lod)) - c0;
                let ty = lum(tex.sample_lod(uv[0], uv[1] + te, lod)) - c0;
                perturb = perturb + (tangent * tx + bitangent * ty)
                    * mat.normal_strength * 1.6;
            }
            let plen = perturb.length();
            if plen > 0.38 { perturb = perturb * (0.38 / plen); }
            let normal = if mat.flat_shading
                || carve_hit.as_ref().map(|h| h.blend > 0.5).unwrap_or(false) {
                base_normal // facets / cavity walls stay crisp
            } else {
                (base_normal + perturb - base_normal * perturb.dot(base_normal)).normalize()
            };
            // Roughness variation (micro surface detail): without
            // it fruit skin reads as uniform glossy plastic.
            let mut roughness = (mat.roughness + (n2 - 0.5) * 0.22
                + (n1 - 0.5) * 0.12 * mat.variation * 2.0
                + pat_rough + (n3 - 0.5) * 0.14 * detail
                + (n4 - 0.5) * 0.12 * detail
                + (0.5 - pat_height) * 0.16 * detail + wear_rough).clamp(0.08, 1.0);
            if let Some(hit) = &carve_hit {
                // Cavity walls are matte (mouth interior, socket).
                roughness = roughness * (1.0 - hit.blend) + 0.85 * hit.blend;
            }
            // Rich gloss: tighter specular lobe on glossy
            // materials only (matte cloth/skin keep their read).
            let rich_gloss = scene.rich.map(|r| r.gloss).unwrap_or(1.0);
            let eff_coat = effective_clearcoat(&mat, rich_gloss);
            if rich_gloss > 1.001 && eff_coat > 0.15 {
                roughness = (roughness / rich_gloss).clamp(0.06, 1.0);
            }
            if scene.profile == killer_core::QualityProfile::Ultra {
                // Native PBR roughness remap: compress toward a
                // 0.32-centred range with a floor for dielectrics —
                // authored near-zero roughness gave hard plastic
                // glints; metals keep their authored response.
                roughness = if metallic > 0.5 { roughness } else {
                    (0.32 + (roughness - 0.32) * 0.78).clamp(0.26, 1.0)
                };
            }

            // Hemisphere ambient + AO approximation (down-facing and
            // near-ground surfaces receive less ambient).
            let hemi = 0.55 + 0.45 * normal.y;
            // VQ3.5: upward-facing receivers (ground/platform top)
            // must not be AO-darkened like undersides — that double
            // darkening made the arena read as a black patch.
            let up_face = normal.y.clamp(0.0, 1.0);
            let ground_ao = ((world.y / 1.6).clamp(0.45, 1.0))
                .max(0.45 + 0.50 * up_face);
            let ambient = scene.ambient * hemi * ground_ao * (1.0 - mat.ao * 0.45 * (1.0 - ground_ao));
            let mut lit = base_color.scaled(ambient);
            // Visual Quality 3.0 lighting: one-bounce GI irradiance
            // probe (sky above / ground bounce below, tinted by the
            // scene env) + contact-shadow darkening near the ground
            // so feet/props sit in the scene instead of floating.
            {
                let gi = scene.gi_strength;
                if gi > 0.01 {
                    let up = (normal.y * 0.5 + 0.5).clamp(0.0, 1.0);
                    let sky = srgb_to_linear(scene.env_top);
                    let gnd = srgb_to_linear(scene.env_bottom);
                    let probe = Color::rgb(
                        gnd.r + (sky.r - gnd.r) * up,
                        gnd.g + (sky.g - gnd.g) * up,
                        gnd.b + (sky.b - gnd.b) * up);
                    let bounce = gi * 0.30 * ground_ao;
                    lit.r += base_color.r * probe.r * bounce;
                    lit.g += base_color.g * probe.g * bounce;
                    lit.b += base_color.b * probe.b * bounce;
                }
                // Contact darkening belongs on vertical/crevice
                // surfaces near the ground, not on the ground top
                // itself (VQ3.5 black-patch root cause).
                let contact = scene.contact_shadow
                    * (-world.y.max(0.0) * 1.15).exp()
                    * (0.06 + 0.94 * (1.0 - normal.y.abs()));
                if contact > 0.01 {
                    let k = 1.0 - contact * 0.38;
                    lit = lit.scaled(k);
                }
            }

            // Shadow applies at all heights (review fix: old y<1.35
            // hack left upper-body self-shadowing missing).
            let shadow_lit = shadow
                .map(|s| s.sample(world, normal, scene.post.shadow_softness))
                .unwrap_or(1.0);
            let shadow_factor = 0.30 + 0.70 * shadow_lit;

            let fresnel = { let t = 1.0 - normal.dot(view).max(0.0); t*t*t };
            // GGX microfacet PBR (Killer 3.0): D (GGX) * G (Smith)
            // * F (Schlick), area-light widened roughness, wrap +
            // transmission subsurface, env-probe reflections.
            let ndv = normal.dot(view).max(0.001);
            let f0 = Color::rgb(
                0.04 * mat.specular * 2.0 * (1.0 - metallic) + base_color.r * metallic,
                0.04 * mat.specular * 2.0 * (1.0 - metallic) + base_color.g * metallic,
                0.04 * mat.specular * 2.0 * (1.0 - metallic) + base_color.b * metallic);
            for (i, light) in scene.lights.iter().enumerate() {
                // Point/area lights: direction + distance falloff.
                let (l, falloff) = match light.position {
                    Some(lp) => {
                        let to_light = lp - world;
                        let dist = to_light.length().max(0.001);
                        (to_light * (1.0 / dist), 1.0 / (1.0 + 0.06 * dist * dist))
                    }
                    None => (light.direction * -1.0, 1.0),
                };
                let ndl = normal.dot(l);
                // Wrap diffuse: soft terminator, subsurface fruit feel.
                // Area softbox: a large emitter wraps light further
                // around the terminator (key light only).
                let wrap = mat.subsurface * 0.85
                    + if i == 0 { softbox * 0.30 } else { 0.0 };
                let diffuse = fast_pow_pos(((ndl + wrap) / (1.0 + wrap)).clamp(0.0, 1.0), 1.25);
                // Subsurface transmission: light shining through the
                // fruit toward camera (backlit glow), thickness approx
                // by fresnel (thin at silhouette edges).
                let transmission = fast_pow_pos(view.dot(l * -1.0).max(0.0), 2.5)
                    * mat.subsurface * 1.15 * scene.rich.map(|r| r.sss).unwrap_or(1.0)
                    * (0.35 + 0.65 * fresnel);
                let half = (l + view).normalize();
                let ndh = normal.dot(half).max(0.0);
                let vdh = view.dot(half).max(0.0);
                // Area light: emitter angular size widens the lobe.
                let alpha = (roughness * roughness).max(0.004);
                let emitter = light.area_radius
                    + if i == 0 { softbox * 0.38 } else { 0.0 };
                let alpha_area = (alpha * alpha + emitter * emitter).sqrt();
                let (spec, coat) = if i == 1 {
                    (Color::rgb(0.0, 0.0, 0.0), 0.0) // fill: diffuse only
                } else {
                    let ggx = |alpha: f32, f0: Color| -> Color {
                        let a2 = alpha * alpha;
                        let denom_d = ndh * ndh * (a2 - 1.0) + 1.0;
                        let d = a2 / (std::f32::consts::PI * denom_d * denom_d);
                        let g1 = |ndx: f32| {
                            let k = alpha * 0.5;
                            ndx / (ndx * (1.0 - k) + k)
                        };
                        let g = g1(ndl.max(0.001)) * g1(ndv);
                        let fres = { let t = 1.0 - vdh; let t2 = t*t; t2*t2*t };
                        let f = Color::rgb(
                            f0.r + (1.0 - f0.r) * fres,
                            f0.g + (1.0 - f0.g) * fres,
                            f0.b + (1.0 - f0.b) * fres);
                        // Energy normalization for area widening.
                        let norm = alpha / alpha_area;
                        let brdf = d * g * norm / (4.0 * ndl.max(0.001) * ndv);
                        Color::rgb(f.r * brdf, f.g * brdf, f.b * brdf)
                    };
                    (ggx(alpha_area, f0),
                     // VQ3.6 waxy coat: lobe widens with skin
                     // roughness (was fixed 0.14 = hard plastic glint).
                     if i == 0 { ggx(0.22 + roughness * 0.35,
                                     Color::rgb(0.04, 0.04, 0.04)).r
                                 * eff_coat * 0.9 * rich_gloss
                                 * (1.0 - roughness * 0.35) } else { 0.0 })
                };
                let shadowed = if i == 0 { shadow_factor } else { 1.0 };
                let amount = diffuse * light.intensity * shadowed * falloff;
                let diff = amount * (1.0 - metallic * 0.85);
                let trans = transmission * light.intensity * shadowed * falloff;
                // SSS tint: transmitted light takes the fruit's
                // subsurface color (apple red-orange, grape violet).
                let sss = srgb_to_linear(mat.sss_color);
                // VQ3.6 SSS terminator tint: near the light/shadow
                // boundary diffuse shifts toward the fruit's
                // subsurface color (red-orange apple glow) instead
                // of a hard plastic terminator.
                let sss_band = mat.subsurface * 0.38
                    * (1.0 - (ndl.abs()).clamp(0.0, 1.0));
                let diff_col = Color::rgb(
                    base_color.r * (1.0 - sss_band) + sss.r * sss_band * 0.55,
                    base_color.g * (1.0 - sss_band) + sss.g * sss_band * 0.55,
                    base_color.b * (1.0 - sss_band) + sss.b * sss_band * 0.55);
                let spec_scale = ndl.max(0.0) * light.intensity * shadowed * falloff;
                // Energy clamp: unbounded GGX peaks at grazing
                // angles blew castle roofs / character highlights
                // into featureless white patches.
                let spec = Color::rgb(spec.r.min(1.1), spec.g.min(1.1), spec.b.min(1.1));
                let coat = coat.min(0.8);
                lit.r += diff_col.r * light.color.r * diff
                    + sss.r * light.color.r * trans
                    + (spec.r + coat) * light.color.r * spec_scale;
                lit.g += diff_col.g * light.color.g * diff
                    + sss.g * light.color.g * trans
                    + (spec.g + coat) * light.color.g * spec_scale;
                lit.b += diff_col.b * light.color.b * diff
                    + sss.b * light.color.b * trans
                    + (spec.b + coat) * light.color.b * spec_scale;
            }
            // Environment reflection probe approx: gradient env by
            // reflection direction, fresnel-weighted, roughness-blurred
            // toward horizon color. FAST spec disables reflections.
            if scene.profile.spec().reflections {
                let refl = normal * (2.0 * ndv) - view;
                let env = sample_env(scene, env_tex, refl, roughness);
                let env_fres = 0.04 + 0.96 * { let t = 1.0 - ndv; let t2 = t*t; t2*t2*t };
                let strength = env_fres * (1.0 - roughness * 0.82)
                    * scene.env_intensity * rich_gloss
                    * (0.22 + 0.78 * eff_coat.max(metallic));
                // COSTUME pass shoe-tint fix: saturated vinyl
                // clearcoat reflects the cyclorama color (green
                // backdrop turned red shoes salmon, yellow turned
                // black shoes grey). Tint the env term toward
                // the albedo by clearcoat so shoes keep their
                // authored color; whites stay white.
                let coat_tint = eff_coat * 0.85;
                let tint = Color::rgb(
                    1.0 - metallic + metallic * base_color.r * 1.8
                        - coat_tint * (1.0 - base_color.r),
                    1.0 - metallic + metallic * base_color.g * 1.8
                        - coat_tint * (1.0 - base_color.g),
                    1.0 - metallic + metallic * base_color.b * 1.8
                        - coat_tint * (1.0 - base_color.b));
                lit.r += env.r * strength * tint.r;
                lit.g += env.g * strength * tint.g;
                lit.b += env.b * strength * tint.b;
            }
            // Fresnel rim light: separates hero from backdrop.
            // VQ3.6 rim tinted by subsurface color on fruit (white
            // rim read as plastic edge); metals/eyes keep neutral.
            let rim = fresnel * (0.035 + 0.09 * eff_coat)
                * scene.rich.map(|r| 0.7 + 0.45 * r.rim).unwrap_or(1.0)
                * (1.0 - mat.subsurface * 0.35);
            let rim_tint = srgb_to_linear(mat.sss_color);
            let rk = mat.subsurface.clamp(0.0, 1.0) * 0.6;
            lit.r += rim * (0.95 * (1.0 - rk) + rim_tint.r * rk);
            lit.g += rim * (0.98 * (1.0 - rk) + rim_tint.g * rk);
            lit.b += rim * (1.05 * (1.0 - rk) + rim_tint.b * rk);
            // Roadmap step 5 fabric/hair sheen: fresnel rim in
            // the material's own color (woven cloth / curl edges
            // catch light), stronger and warmer than the generic
            // rim above. Zero for pre-step-5 materials.
            if mat.sheen > 0.01 {
                let sheen = fresnel * mat.sheen * 0.35;
                lit.r += base_color.r * sheen + sheen * 0.10;
                lit.g += base_color.g * sheen + sheen * 0.10;
                lit.b += base_color.b * sheen + sheen * 0.11;
            }
            // Emissive intensity separated from surface brightness
            // (0.55x): magic glows without washing out the surface.
            // VQ3.5 VFX depth integration: emissive fades gently
            // with camera distance so background magic stops
            // competing with faces; near effects keep presence.
            let cam_dist = (cam_pos - world).length();
            let depth_fade = (1.0 - (cam_dist - 7.0).max(0.0) * 0.035).clamp(0.55, 1.0);
            let em = srgb_to_linear(mat.emissive).scaled(0.55 * depth_fade
                * carve_hit.as_ref().map(|h| 1.0 - h.blend).unwrap_or(1.0));
            lit.r += em.r; lit.g += em.g; lit.b += em.b;

            // Studio-floor contact pool lives in the cyclorama
            // early-out above (step 7 shadow-map pool + blob).
            // Carve cavity AO: depth gradient + rim contact darkening.
            if let Some(hit) = &carve_hit {
                lit = lit.scaled(hit.ao);
            }
            let c = grade_tone(lit, exposure, tone);
            let alpha = mat.alpha.clamp(0.0, 1.0);
            if alpha < 0.99 {
                // VQ3.9 transparent: depth-test only, blend over
                // opaque result, diagnostic passes untouched.
                let mut out = c;
                if mat.transmission > 0.01 {
                    if let Some(bg) = background {
                        // Roadmap step 2 transmission: refract the
                        // opaque scene behind the part (normal-
                        // offset sample, per-channel dispersion),
                        // absorb through the tint (Beer-Lambert),
                        // then mix surface reflection back in by
                        // fresnel + thin-film iridescence.
                        let fres = fresnel_schlick(ndv, mat.ior);
                        let thickness = 0.25 + 0.75 * ndv.clamp(0.0, 1.0);
                        let (ox, oy) = refraction_offset_px(
                            normal, cam_right, cam_up, mat.ior,
                            mat.transmission, thickness, frame_h);
                        let beer = beer_transmittance(
                            mat.color, thickness, 1.05 * mat.transmission);
                        let beer_ch = [beer.r, beer.g, beer.b];
                        // Dispersion: red bends most, blue least.
                        // Pass 3: stronger split so facet edges
                        // fringe rainbow like the target gem.
                        let disp = 0.17 * mat.iridescence;
                        let scales = [1.0 + disp, 1.0, 1.0 - disp];
                        let phase = (1.0 - ndv) * 1.4
                            + face_normal.x * 0.35 + face_normal.y * 0.55
                            + face_normal.z * 0.20;
                        let irid = iridescence_color(phase);
                        let irid_ch = [irid.r, irid.g, irid.b];
                        let irid_strength = mat.iridescence
                            * (0.20 + 0.62 * fres) * mat.transmission;
                        let surface_w = ((1.0 - mat.transmission)
                            + mat.transmission * fres * 0.85).clamp(0.22, 1.0);
                        // Pass 3 facet-edge rainbow line: large
                        // facets catch a bright iridescent edge
                        // (small triangles are excluded so sphere
                        // gems do not turn into wireframe).
                        let edge_dist = (w0 * altitudes[0])
                            .min(w1 * altitudes[1])
                            .min(w2 * altitudes[2]);
                        let min_alt = altitudes[0]
                            .min(altitudes[1]).min(altitudes[2]);
                        // UV-border distance is the real facet
                        // boundary on box/beveled parts (their
                        // UVs inset the face inside a border
                        // strip); triangle-edge distance alone
                        // also lights quad diagonals, so it only
                        // contributes weakly.
                        let uv_edge = uv[0].min(1.0 - uv[0])
                            .min(uv[1].min(1.0 - uv[1]));
                        let edge = ((-uv_edge / 0.028).exp()
                            + 0.15 * (-edge_dist / 1.7).exp()
                                * ((min_alt - 16.0) / 42.0).clamp(0.0, 1.0))
                            * mat.internal.clamp(0.0, 1.5);
                        for ch in 0..3 {
                            let refr = sample_background(
                                bg, frame_w, frame_h,
                                x as f32 + ox * scales[ch],
                                y as f32 + oy * scales[ch], ch)
                                * beer_ch[ch];
                            out[ch] = (refr * (1.0 - surface_w)
                                + c[ch] as f32 * surface_w
                                + irid_ch[ch] * 255.0 * irid_strength
                                + irid_ch[ch] * 255.0 * edge * 0.36
                                    * mat.iridescence
                                + edge * edge * 34.0)
                                .clamp(0.0, 255.0) as u8;
                        }
                        // Pass 3 interior facet: tint toward its
                        // own iridescent hue so far-side facets
                        // read as rainbow interior structure.
                        if tri.backface {
                            for ch in 0..3 {
                                out[ch] = (out[ch] as f32 * 0.62
                                    + irid_ch[ch] * 255.0 * 0.38
                                        * mat.iridescence.max(0.25))
                                    .clamp(0.0, 255.0) as u8;
                            }
                        }
                    }
                }
                // Interior facets blend weaker head-on and
                // stronger at grazing angles (fresnel), like
                // total-internal-reflection flashes.
                let alpha = if tri.backface {
                    let fres_b = fresnel_schlick(ndv, mat.ior);
                    alpha * mat.internal.clamp(0.0, 1.5)
                        * (0.34 + 0.66 * fres_b) * 0.9
                } else { alpha };
                for ch in 0..3 {
                    let dst = pixels[idx * 3 + ch] as f32;
                    pixels[idx * 3 + ch] =
                        (out[ch] as f32 * alpha + dst * (1.0 - alpha)) as u8;
                }
                // Pass 7: layered inner cores feed bloom like
                // opaque emissive parts (max, never overwrite a
                // brighter core already written this frame).
                if mat.layer > 0.0 {
                    let ec = grade(em.scaled(1.6));
                    for ch in 0..3 {
                        let e = (ec[ch] as f32 * alpha) as u8;
                        if e > emission_buffer[idx * 3 + ch] {
                            emission_buffer[idx * 3 + ch] = e;
                        }
                    }
                }
                continue;
            }
            zbuffer[idx] = z;
            pixels[idx * 3..idx * 3 + 3].copy_from_slice(&c);
            normal_buffer[idx * 3] = ((normal.x * 0.5 + 0.5) * 255.0) as u8;
            normal_buffer[idx * 3 + 1] = ((normal.y * 0.5 + 0.5) * 255.0) as u8;
            normal_buffer[idx * 3 + 2] = ((normal.z * 0.5 + 0.5) * 255.0) as u8;
            let ec = grade(em.scaled(1.6));
            emission_buffer[idx * 3..idx * 3 + 3].copy_from_slice(&ec);
            // Diagnostic passes: unlit albedo + shadow factor.
            let ac = Color::rgb(linear_to_srgb(base_color.r.clamp(0.0, 1.0)),
                                linear_to_srgb(base_color.g.clamp(0.0, 1.0)),
                                linear_to_srgb(base_color.b.clamp(0.0, 1.0))).to_u8();
            albedo_buffer[idx * 3..idx * 3 + 3].copy_from_slice(&ac);
            let sv = (shadow_factor.clamp(0.0, 1.0) * 255.0) as u8;
            shadow_buffer[idx * 3] = sv;
            shadow_buffer[idx * 3 + 1] = sv;
            shadow_buffer[idx * 3 + 2] = sv;
            uv_buffer[idx * 3] = (uv[0].rem_euclid(1.0) * 255.0) as u8;
            uv_buffer[idx * 3 + 1] = (uv[1].rem_euclid(1.0) * 255.0) as u8;
            uv_buffer[idx * 3 + 2] = 0;
        }
    }
}

impl Frame {
    pub fn read_png(path: &Path) -> Result<Frame, Box<dyn std::error::Error>> {
        let file = std::fs::File::open(path)?;
        let mut reader = png::Decoder::new(std::io::BufReader::new(file)).read_info()?;
        let mut buf = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf)?;
        let (w, h) = (info.width, info.height);
        let mut pixels = vec![0u8; (w * h * 3) as usize];
        match info.color_type {
            png::ColorType::Rgb => { let n = pixels.len(); pixels.copy_from_slice(&buf[..n]); }
            png::ColorType::Rgba => for i in 0..(w*h) as usize {
                pixels[i*3..i*3+3].copy_from_slice(&buf[i*4..i*4+3]);
            },
            other => return Err(format!("unsupported PNG color type {other:?}").into()),
        }
        Ok(Frame { width: w, height: h, pixels })
    }
    /// Read PNG or JPEG (Sai reference images are JPEG data with
    /// .png names) by magic bytes, not extension.
    /// Load a PNG/JPEG file as a mipmapped albedo texture —
    /// the real-image-texture path (Sai's painted/original art
    /// can now skin a hero, not only procedural patterns).
    pub fn load_texture(path: &Path)
        -> Result<killer_core::texture::Texture, Box<dyn std::error::Error>> {
        Self::read_image(path)?.to_texture()
            .ok_or_else(|| "texture: bad dimensions".into())
    }
    pub fn read_image(path: &Path) -> Result<Frame, Box<dyn std::error::Error>> {
        let bytes = std::fs::read(path)?;
        if bytes.starts_with(&[0xFF, 0xD8]) {
            let mut dec = jpeg_decoder::Decoder::new(std::io::Cursor::new(bytes));
            let pixels = dec.decode()?;
            let info = dec.info().ok_or("jpeg: no info")?;
            let (w, h) = (info.width as u32, info.height as u32);
            let mut out = vec![0u8; (w * h * 3) as usize];
            match info.pixel_format {
                jpeg_decoder::PixelFormat::RGB24 => { let n = out.len(); out.copy_from_slice(&pixels[..n]); }
                jpeg_decoder::PixelFormat::L8 => for i in 0..(w*h) as usize { out[i*3]=pixels[i]; out[i*3+1]=pixels[i]; out[i*3+2]=pixels[i]; },
                jpeg_decoder::PixelFormat::L16 => for i in 0..(w*h) as usize { let v=pixels[i*2]; out[i*3]=v; out[i*3+1]=v; out[i*3+2]=v; },
                jpeg_decoder::PixelFormat::CMYK32 => for i in 0..(w*h) as usize {
                    let (c,m,y,k)=(pixels[i*4] as u32,pixels[i*4+1] as u32,pixels[i*4+2] as u32,pixels[i*4+3] as u32);
                    out[i*3]=((255-c)*(255-k)/255) as u8; out[i*3+1]=((255-m)*(255-k)/255) as u8; out[i*3+2]=((255-y)*(255-k)/255) as u8;
                },
            }
            return Ok(Frame { width: w, height: h, pixels: out });
        }
        Frame::read_png(path)
    }
    pub fn downscale_to(&self, w: u32, h: u32) -> Frame {
        let mut out = Frame::new(w, h);
        for y in 0..h { for x in 0..w {
            let px = self.pixel(x * self.width / w, y * self.height / h); out.set(x, y, px);
        }}
        out
    }
}
/// Image comparison metrics for visual regression (scientific benchmark).
pub fn psnr(a: &Frame, b: &Frame) -> f64 {
    assert_eq!((a.width, a.height), (b.width, b.height));
    let mse: f64 = a.pixels.iter().zip(&b.pixels)
        .map(|(x, y)| { let d = *x as f64 - *y as f64; d * d }).sum::<f64>() / a.pixels.len() as f64;
    if mse == 0.0 { f64::INFINITY } else { 10.0 * (255.0f64.powi(2) / mse).log10() }
}
/// Global SSIM approximation (single-window; complement with PSNR).
pub fn ssim_approx(a: &Frame, b: &Frame) -> f64 {
    assert_eq!((a.width, a.height), (b.width, b.height));
    let n = a.pixels.len() as f64;
    let (ma, mb) = (a.pixels.iter().map(|&v| v as f64).sum::<f64>() / n,
                    b.pixels.iter().map(|&v| v as f64).sum::<f64>() / n);
    let (mut va, mut vb, mut cov) = (0.0, 0.0, 0.0);
    for (x, y) in a.pixels.iter().zip(&b.pixels) {
        va += (*x as f64 - ma).powi(2); vb += (*y as f64 - mb).powi(2);
        cov += (*x as f64 - ma) * (*y as f64 - mb);
    }
    let (va, vb, cov) = (va / n, vb / n, cov / n);
    let (c1, c2) = ((0.01 * 255.0f64).powi(2), (0.03 * 255.0f64).powi(2));
    ((2.0 * ma * mb + c1) * (2.0 * cov + c2)) / ((ma*ma + mb*mb + c1) * (va + vb + c2))
}


/// Visual-quality metrics for before/after regression reports.
/// These measure clipping/luminance, NOT artistic quality.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameMetrics {
    pub mean_luma: f64,        // 0..1
    pub clipped_white_pct: f64, // % pixels with all channels >= 250
    pub near_black_pct: f64,    // % pixels with luma <= 8/255
}
pub fn frame_metrics(f: &Frame) -> FrameMetrics {
    let n = (f.width * f.height).max(1) as f64;
    let (mut luma, mut clip, mut dark) = (0.0f64, 0u64, 0u64);
    for px in f.pixels.chunks_exact(3) {
        let l = 0.2126 * px[0] as f64 + 0.7152 * px[1] as f64 + 0.0722 * px[2] as f64;
        luma += l / 255.0;
        if px[0] >= 250 && px[1] >= 250 && px[2] >= 250 { clip += 1; }
        if l <= 8.0 { dark += 1; }
    }
    FrameMetrics { mean_luma: luma / n,
                   clipped_white_pct: clip as f64 / n * 100.0,
                   near_black_pct: dark as f64 / n * 100.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use killer_core::scene::Color as C;
    use killer_core::watermelon_superhero;

    #[test]
    fn carve_cavity_renders_interior_and_depth() {
        use killer_core::scene::{Carve, Mesh, Node};
        // Green sphere head, with and without a carved mouth.
        let scene_with = |carved: bool| {
            let mut scene = Scene::studio(C::rgb(1.0, 1.0, 1.0),
                C::rgb(1.0, 1.0, 1.0), C::rgb(1.0, 1.0, 1.0));
            scene.backdrop_display_exact = true;
            let mut head = Node::new("Head")
                .with_mesh(Mesh::sphere(1.05, 48, 36),
                           Material::shiny(C::rgb(0.24, 0.61, 0.31)))
                .at(Vec3::new(0.0, 1.8, 0.0));
            if carved {
                head.carves.push(Carve { shape: CarveShape::Ellipsoid,
                    center: Vec3::new(0.0, -0.34, 0.72),
                    radii: Vec3::new(0.46, 0.34, 0.34), softness: 0.4,
                    interior: Some(C::rgb(0.29, 0.05, 0.09)) });
                // Tongue child inside the cavity stays solid.
                head.children.push(Node::new("Tongue")
                    .with_mesh(Mesh::sphere(0.20, 24, 18),
                               Material::shiny(C::rgb(0.94, 0.30, 0.32)))
                    .at(Vec3::new(0.0, -0.52, 0.82))
                    .scaled(Vec3::new(1.05, 0.55, 0.30)));
            }
            scene.root.children.push(head);
            scene.camera.target = Vec3::new(0.0, 1.8, 0.0);
            scene.camera.orbit(0.0, 6.5, 0.15);
            scene
        };
        let mut r = SoftwareRenderer::with_quality(1);
        let plain = r.render(&scene_with(false), 240, 240);
        let carved = r.render(&scene_with(true), 240, 240);
        // Mouth area: many pixels changed, interior dark red
        // (red > green, much darker than the green surface).
        let mut changed = 0usize;
        let mut dark_red = 0usize;
        let mut tongue_px = 0usize;
        for i in (0..plain.pixels.len()).step_by(3) {
            let (a, b) = (&plain.pixels[i..i + 3], &carved.pixels[i..i + 3]);
            if a.iter().zip(b).any(|(x, y)| (*x as i32 - *y as i32).abs() > 24) {
                changed += 1;
            }
            if b[0] as u16 > b[1] as u16 + 12 && b[0] < 130 && b[1] < 70 { dark_red += 1; }
            if b[0] > 150 && b[1] < 130 && b[0] as u16 > b[1] as u16 + 60 { tongue_px += 1; }
        }
        assert!(changed > 800, "carve changed px {changed}");
        assert!(dark_red > 300, "dark red interior px {dark_red}");
        assert!(tongue_px > 60, "tongue inside cavity px {tongue_px}");
        // Deterministic: same scene renders byte-identical.
        let again = r.render(&scene_with(true), 240, 240);
        assert_eq!(carved.pixels, again.pixels);
    }

    #[test]
    fn tiled_path_pixel_identical_to_legacy_with_early_z() {
        use killer_core::scene::{Mesh, Node};
        // Overlapping opaque spheres (real overdraw), a carved
        // hero (carve bypass), and a transparent shell layer.
        let mut scene = Scene::studio(C::rgb(0.55, 0.35, 0.85),
            C::rgb(0.20, 0.08, 0.40), C::rgb(0.30, 0.15, 0.50));
        scene.root.children.push(watermelon_superhero());
        for (i, (x, y, z, r)) in [(-1.1, 1.5, 0.9, 0.85),
                                  (1.15, 1.9, 0.7, 0.75),
                                  (0.0, 1.2, -1.2, 1.1)].iter().enumerate() {
            scene.root.children.push(Node::new(&format!("Ball{i}"))
                .with_mesh(Mesh::sphere(*r, 36, 26),
                    Material::shiny(C::rgb(0.85, 0.25 + 0.2 * i as f32, 0.30)))
                .at(Vec3::new(*x, *y, *z)));
        }
        let mut shell_mat = Material::shiny(C::rgb(0.35, 0.75, 0.95));
        shell_mat.alpha = 0.45;
        scene.root.children.push(Node::new("Shell")
            .with_mesh(Mesh::sphere(1.45, 36, 26), shell_mat)
            .at(Vec3::new(0.0, 1.8, 0.4)));
        scene.camera.target = Vec3::new(0.0, 1.7, 0.0);
        scene.camera.orbit(0.25, 8.5, 0.18);

        let mut legacy = SoftwareRenderer::with_quality(1);
        legacy.raster_profile = RasterProfile::legacy();
        let legacy_frame = legacy.render(&scene, 320, 240);
        let legacy_stats = legacy.raster_stats;
        assert_eq!(legacy_stats.path, RenderPath::LegacyBands);
        assert_eq!(legacy_stats.early_z_rejected, 0);
        assert!(legacy_stats.pixels_shaded > legacy_stats.covered_pixels,
                "scene must have shading overdraw: {}", legacy_stats.summary());

        for tile in [16u32, 32, 64] {
            let mut tiled = SoftwareRenderer::with_quality(1);
            tiled.raster_profile = RasterProfile::tiled(tile);
            let frame = tiled.render(&scene, 320, 240);
            assert_eq!(frame.pixels, legacy_frame.pixels,
                       "tiled({tile}) must be pixel-identical to legacy");
            let st = tiled.raster_stats;
            assert_eq!(st.path, RenderPath::TiledGpuReady);
            assert!(st.tiles_total > 0 && st.tiles_touched > 0);
            assert!(st.bin_entries >= st.triangles_submitted);
            assert!(st.depth_prepass_fragments > 0);
            assert!(st.early_z_rejected > 0,
                    "early-z must reject occluded fragments: {}", st.summary());
            assert!(st.pixels_shaded < legacy_stats.pixels_shaded,
                    "early-z must cut shading work: tiled {} vs legacy {}",
                    st.pixels_shaded, legacy_stats.pixels_shaded);
            assert!(st.overdraw() < legacy_stats.overdraw());
            assert!(st.frame_ms > 0.0 && st.raster_ms > 0.0);
            let cb = tiled.last_command_buffer.as_ref().expect("command buffer");
            assert!(cb.validate().is_ok(), "{:?}", cb.validate());
            let trace = cb.trace();
            assert!(trace.contains("depth_prepass"), "{trace}");
            assert!(trace.contains("DispatchTiles"), "{trace}");
            assert!(cb.triangles_submitted() >= st.triangles_submitted);
        }
    }

    #[test]
    fn pattern_sample_fruit_vq36() {
        // Apple lenticel dot centre: green multiplier strongly up
        // (cream dot on red skin), height raised.
        let (lent, _, h_lent) = pattern_sample(
            PATTERN_APPLE_SPECKLE, [0.5 / 30.0, 0.5 / 24.0], 0.5, 0.5, 0.9, Color::rgb(1.0,1.0,1.0));
        assert!(lent.g > 1.8, "lenticel g {}", lent.g);
        assert!(h_lent > 0.55, "lenticel height {h_lent}");
        // Dragon seam greener + rougher than scale centre.
        let (seam, rough_seam, h_seam) = pattern_sample(
            PATTERN_DRAGON_SCALES, [0.0, 0.0], 0.5, 0.5, 0.95, Color::rgb(1.0,1.0,1.0));
        let (centre, rough_centre, h_centre) = pattern_sample(
            PATTERN_DRAGON_SCALES, [0.5 / 14.0, 0.5 / 10.0], 0.5, 0.5, 0.95, Color::rgb(1.0,1.0,1.0));
        assert!(seam.g / seam.r > centre.g / centre.r, "seam green tint");
        assert!(rough_seam > rough_centre && h_centre > h_seam);
        // Melon stripe darker than pale rind between stripes.
        let (stripe, _, _) = pattern_sample(
            PATTERN_MELON_STRIPES, [0.0066, 0.5], 0.5, 0.5, 0.9, Color::rgb(1.0,1.0,1.0));
        let (rind, _, _) = pattern_sample(
            PATTERN_MELON_STRIPES, [0.0621, 0.5], 0.5, 0.5, 0.9, Color::rgb(1.0,1.0,1.0));
        assert!(stripe.g < rind.g, "stripe {} rind {}", stripe.g, rind.g);
    }

    #[test]
    fn pattern_sample_fruit_and_stone() {
        // Orange pore center darker + rougher than between pores.
        let (dark, rough_dark, _) = pattern_sample(
            PATTERN_ORANGE_PORES, [0.5 / 18.0, 0.5 / 14.0], 0.5, 0.5, 1.0, Color::rgb(1.0,1.0,1.0));
        let (light, rough_light, _) = pattern_sample(
            PATTERN_ORANGE_PORES, [0.0, 0.0], 0.5, 0.5, 1.0, Color::rgb(1.0,1.0,1.0));
        assert!(dark.r < light.r && rough_dark > rough_light);
        // Stone mortar seam darker than block center.
        let (seam, _, _) = pattern_sample(
            PATTERN_STONE_BLOCKS, [0.0, 0.5 / 7.0], 0.5, 0.5, 1.0, Color::rgb(1.0,1.0,1.0));
        let (block, _, _) = pattern_sample(
            PATTERN_STONE_BLOCKS, [0.5 / 5.0, 0.5 / 7.0], 0.5, 0.5, 1.0, Color::rgb(1.0,1.0,1.0));
        assert!(seam.r < block.r, "seam {} block {}", seam.r, block.r);
        // Strawberry seed paler than skin; detail 0 = neutral-ish.
        let (seed, _, _) = pattern_sample(
            PATTERN_STRAWBERRY_SEEDS, [0.5 / 14.0, 0.5 / 12.0], 0.5, 0.5, 1.0, Color::rgb(1.0,1.0,1.0));
        assert!(seed.g > 1.2, "seed {seed:?}");
        // 17-warrior identity skins: pineapple groove darker
        // than cell centre; citrus membrane paler than vesicle.
        let (groove, _, _) = pattern_sample(
            PATTERN_PINEAPPLE_DIAMOND, [0.0, 0.0], 0.5, 0.5, 1.0, Color::rgb(1.0,1.0,1.0));
        let (cell, _, _) = pattern_sample(
            PATTERN_PINEAPPLE_DIAMOND, [0.5/14.0, 0.0], 0.5, 0.5, 1.0, Color::rgb(1.0,1.0,1.0));
        assert!(groove.r < cell.r, "groove {} cell {}", groove.r, cell.r);
        let (membrane, _, _) = pattern_sample(
            PATTERN_CITRUS_SLICE, [0.75, 0.419], 0.5, 0.5, 1.0, Color::rgb(1.0,1.0,1.0));
        let (vesicle, _, _) = pattern_sample(
            PATTERN_CITRUS_SLICE, [0.75, 0.5], 0.5, 0.5, 1.0, Color::rgb(1.0,1.0,1.0));
        assert!(membrane.b > vesicle.b, "membrane {membrane:?} vesicle {vesicle:?}");
        let (neutral, _, _) = pattern_sample(
            PATTERN_ORANGE_PORES, [0.5 / 18.0, 0.5 / 14.0], 0.5, 0.5, 0.0, Color::rgb(1.0,1.0,1.0));
        assert!((neutral.r - 1.0).abs() < 0.01);
    }

    #[test]
    fn fast_pow_matches_powf() {
        for x in [0.01f32, 0.1, 0.25, 0.5, 0.8, 1.0] {
            for y in [0.4167f32, 1.25, 2.4, 2.5] {
                let (a, b) = (fast_pow_pos(x, y), x.powf(y));
                assert!((a - b).abs() <= b * 0.002 + 1e-6, "{x}^{y}: {a} vs {b}");
            }
        }
        assert_eq!(fast_pow_pos(0.0, 2.4), 0.0);
    }

    #[test]
    fn fxaa_smooths_diagonal_keeps_flat_exact() {
        // Hard diagonal black/white: FXAA must create intermediate
        // edge values (less stair) and leave flat areas exact.
        let mut f = Frame::new(64, 64);
        for y in 0..64 { for x in 0..64 {
            f.set(x, y, if x + y > 64 { [240,240,240] } else { [10,10,10] });
        }}
        let out = f.fxaa();
        let intermediate = out.pixels.chunks_exact(3)
            .filter(|p| p[0] > 40 && p[0] < 210).count();
        assert!(intermediate > 20, "intermediate edge px {intermediate}");
        assert_eq!(out.pixel(2, 2), [10,10,10]);
        assert_eq!(out.pixel(61, 61), [240,240,240]);
        let flat = Frame { width: 16, height: 16, pixels: vec![77u8; 16*16*3] };
        assert_eq!(flat.fxaa().pixels, flat.pixels);
    }

    #[test]
    fn image_texture_skins_node() {
        // White material + solid red image texture must render red;
        // same node without texture stays pale. Proves node ->
        // triangle -> shading texture wiring end to end.
        let make = |textured: bool| {
            let mut scene = Scene::studio(Color::rgb(0.9,0.9,0.95), Color::rgb(0.4,0.4,0.55), Color::rgb(0.5,0.5,0.6));
            let mut node = Node::new("ball")
                .with_mesh(killer_core::scene::Mesh::sphere(1.0, 24, 18),
                           Material::matte(Color::rgb(0.95, 0.95, 0.95)))
                .at(killer_core::math::Vec3::new(0.0, 1.4, 0.0));
            if textured {
                node = node.with_texture(
                    killer_core::texture::Texture::from_rgb8(4, 4,
                        &[220u8, 20, 20].repeat(16)).unwrap());
            }
            scene.root.children.push(node);
            scene.camera.target = killer_core::math::Vec3::new(0.0, 1.4, 0.0);
            scene.camera.orbit(0.0, 6.0, 0.3);
            scene
        };
        let mut r = SoftwareRenderer::with_quality(1);
        let red_px = |f: &Frame| f.pixels.chunks_exact(3)
            .filter(|p| p[0] as u16 > p[1] as u16 + 60 && p[0] > 90).count();
        let plain = r.render(&make(false), 200, 200);
        let textured = r.render(&make(true), 200, 200);
        assert!(red_px(&textured) > red_px(&plain) + 500,
            "textured red {} vs plain {}", red_px(&textured), red_px(&plain));
    }

    #[test]
    fn cinematic_profile_changes_render_same_assets() {
        let (mut scene, _) = killer_core::build_benchmark02(
            killer_core::QualityProfile::Stylized).unwrap();
        let nodes = scene.root.count_nodes();
        let mut r = SoftwareRenderer::with_quality(1);
        r.exposure = 0.88;
        let stylized = r.render(&scene, 320, 180);
        scene.apply_profile(killer_core::QualityProfile::Cinematic);
        assert_eq!(scene.root.count_nodes(), nodes);
        let cinematic = r.render(&scene, 320, 180);
        // Same assets, visibly different profile render, no clipping blowout.
        assert!(psnr(&stylized, &cinematic) < 45.0);
        assert!(frame_metrics(&cinematic).clipped_white_pct < 1.0,
            "clip {}", frame_metrics(&cinematic).clipped_white_pct);
        assert!(frame_metrics(&cinematic).mean_luma > 0.05);
    }

    #[test]
    fn renders_hero_frame() {
        let mut scene = Scene::magic_forest();
        scene.root.children.push(watermelon_superhero());
        let mut renderer = SoftwareRenderer::with_quality(1);
        let frame = renderer.render(&scene, 180, 320);
        assert_eq!(frame.pixels.len(), 180 * 320 * 3);
        let center = frame.pixel(90, 170);
        let sky = frame.pixel(90, 8);
        assert_ne!(center, sky, "center {center:?} sky {sky:?}");
        let green_pixels = frame
            .pixels
            .chunks_exact(3)
            .filter(|p| p[1] > 90 && p[1] > p[0] && p[1] > p[2])
            .count();
        assert!(green_pixels > 500, "green pixels: {green_pixels}");
    }

    #[test]
    fn studio_backdrop_is_radial_gradient() {
        let scene = Scene::studio(C::rgb(0.75, 0.45, 1.0), C::rgb(0.30, 0.05, 0.60), C::rgb(0.40, 0.12, 0.72));
        let mut renderer = SoftwareRenderer::with_quality(1);
        let frame = renderer.render(&scene, 200, 250);
        let center = frame.pixel(100, 100);
        let corner = frame.pixel(4, 4);
        // Center brighter than corner, both purple-dominant.
        assert!(center[0] > corner[0] && center[2] > corner[2], "{center:?} vs {corner:?}");
        assert!(center[2] > center[1] && corner[2] > corner[1]);
        // Seamless cyclorama: no horizon step where floor meets
        // backdrop (edge column, adjacent-row difference small).
        let mut max_step = 0i32;
        for y in 1..250u32 {
            let a = frame.pixel(10, y - 1);
            let b = frame.pixel(10, y);
            for ch in 0..3 {
                max_step = max_step.max((a[ch] as i32 - b[ch] as i32).abs());
            }
        }
        assert!(max_step < 14, "horizon step {max_step}");
    }

    #[test]
    fn ggx_metal_and_skin_render_differently() {
        // Gold metal sphere vs matte cloth sphere under same light:
        // metal shows tight bright highlight + dark diffuse body.
        let scene_with = |mat: killer_core::scene::Material| {
            let mut scene = Scene::studio(C::rgb(0.5,0.5,0.6), C::rgb(0.15,0.15,0.25), C::rgb(0.2,0.2,0.3));
            scene.root.children.push(killer_core::scene::Node::new("Ball")
                .with_mesh(killer_core::scene::Mesh::sphere(1.1, 40, 28), mat)
                .at(killer_core::math::Vec3::new(0.0, 1.8, 0.0)));
            scene.camera.target = killer_core::math::Vec3::new(0.0, 1.8, 0.0);
            scene.camera.orbit(0.0, 7.0, 0.4);
            scene
        };
        let mut r = SoftwareRenderer::with_quality(1);
        let gold = r.render(&scene_with(killer_core::scene::Material::preset(
            "gold_metal", C::rgb(1.0, 0.72, 0.18))), 240, 240);
        let cloth = r.render(&scene_with(killer_core::scene::Material::preset(
            "cloth", C::rgb(1.0, 0.72, 0.18))), 240, 240);
        let max_lum = |f: &Frame| f.pixels.chunks_exact(3)
            .map(|p| p[0] as u32 + p[1] as u32 + p[2] as u32).max().unwrap();
        assert!(max_lum(&gold) > max_lum(&cloth) + 60,
            "GGX metal highlight {} vs cloth {}", max_lum(&gold), max_lum(&cloth));
        assert!(psnr(&gold, &cloth) < 30.0, "materials visibly differ");
    }

    #[test]
    fn render_passes_and_compositor() {
        let mut scene = Scene::dark_castle();
        scene.root.children.push(watermelon_superhero());
        let mut r = SoftwareRenderer::with_quality(1);
        r.capture_passes = true;
        r.composite.fog_density = 0.7;
        r.composite.grain = 0.5;
        r.composite.seed = 3;
        let frame = r.render(&scene, 320, 240);
        let passes = r.passes.as_ref().expect("passes captured");
        assert_eq!((passes.width, passes.height), (320, 240));
        // Depth: hero (near) brighter than castle/sky (far).
        let near = passes.depth.pixel(160, 140)[0];
        let far = passes.depth.pixel(160, 30)[0];
        assert!(near > far, "depth near {near} far {far}");
        // Normal pass has real variation; emission has glow pixels.
        let normals: std::collections::HashSet<u8> =
            passes.normal.pixels.iter().step_by(37).copied().collect();
        assert!(normals.len() > 12, "normal variation {}", normals.len());
        assert!(passes.emission.pixels.iter().any(|&v| v > 90), "emission glow");
        // Grain is deterministic for same seed, changes with seed.
        let again = r.render(&scene, 320, 240);
        assert_eq!(frame.pixels, again.pixels);
        r.composite.seed = 4;
        let other = r.render(&scene, 320, 240);
        assert_ne!(frame.pixels, other.pixels);
        // Fog changes the image vs no fog.
        r.composite.fog_density = 0.0; r.composite.grain = 0.0;
        let clear = r.render(&scene, 320, 240);
        assert!(psnr(&frame, &clear) < 40.0);
    }

    #[test]
    fn motion_blur_averages_samples() {
        let mut scenes = Vec::new();
        for x in [-1.2f32, 0.0, 1.2] {
            let mut scene = Scene::magic_forest();
            let mut hero = watermelon_superhero();
            hero.transform.position.x = x;
            scene.root.children.push(hero);
            scenes.push(scene);
        }
        let mut r = SoftwareRenderer::with_quality(1);
        let blurred = r.render_motion_blur(&scenes, 240, 320);
        let sharp = r.render(&scenes[1], 240, 320);
        assert_eq!((blurred.width, blurred.height), (240, 320));
        assert_ne!(blurred.pixels, sharp.pixels, "blur spreads the hero");
        // Blurred frame is between samples: closer to sharp than a
        // fully displaced frame is.
        let displaced = r.render(&scenes[0], 240, 320);
        assert!(psnr(&blurred, &sharp) > psnr(&displaced, &sharp));
    }

    #[test]
    fn tent_resolve_smooths_step_edge_and_keeps_flat_exact() {
        // Vertical step edge at native res, downscale 2x.
        let mut src = Frame::new(16, 4);
        for y in 0..4 { for x in 0..16 {
            let v = if x < 8 { 0 } else { 255 };
            src.set(x, y, [v, v, v]);
        } }
        let tent = src.downscale_tent(2);
        let bx = src.downscale(2);
        assert_eq!((tent.width, tent.height), (8, 2));
        let row: Vec<i32> = (0..8).map(|x| tent.pixel(x, 0)[0] as i32).collect();
        let brow: Vec<i32> = (0..8).map(|x| bx.pixel(x, 0)[0] as i32).collect();
        // Box: one hard 0 -> 255 jump (stair aliasing).
        let box_jump = brow.windows(2).map(|w| w[1] - w[0]).max().unwrap();
        let tent_jump = row.windows(2).map(|w| w[1] - w[0]).max().unwrap();
        assert_eq!(box_jump, 255, "{brow:?}");
        assert!(tent_jump * 4 <= box_jump * 3, "tent {row:?} vs box {brow:?}");
        // Monotonic with intermediate edge values, ends exact.
        assert!(row.windows(2).all(|w| w[1] >= w[0]), "{row:?}");
        assert_eq!((row[0], row[7]), (0, 255));
        assert!(row.iter().any(|v| *v > 20 && *v < 235), "{row:?}");
        // Flat field resolves exactly at any factor.
        let mut flat = Frame::new(12, 12);
        for y in 0..12 { for x in 0..12 { flat.set(x, y, [90, 140, 200]); } }
        for f in [2, 3] {
            let out = flat.downscale_tent(f);
            assert!(out.pixels.chunks_exact(3)
                .all(|p| p == [90, 140, 200]), "factor {f}");
        }
    }

    #[test]
    fn rich_gloss_lifts_fruit_skin_clearcoat_and_highlight() {
        // Preset-level: apple/melon/banana skins were below
        // the old 0.15 gloss gate; vinyl gloss (1.40) now
        // lifts them, cloth/metal/no-rich stay authored.
        let apple = Material::preset("apple_skin", C::rgb(0.9, 0.1, 0.1));
        let melon = Material::preset("melon_rind", C::rgb(0.1, 0.7, 0.2));
        let cloth = Material::preset("cloth", C::rgb(0.5, 0.5, 0.9));
        let metal = Material::preset("metal", C::rgb(0.8, 0.8, 0.85));
        assert!(apple.clearcoat < 0.15 && melon.clearcoat < 0.15);
        assert!(effective_clearcoat(&apple, 1.40) > 0.20);
        assert!(effective_clearcoat(&melon, 1.40) > 0.18);
        assert_eq!(effective_clearcoat(&apple, 1.0), apple.clearcoat);
        assert_eq!(effective_clearcoat(&cloth, 1.40), cloth.clearcoat);
        assert_eq!(effective_clearcoat(&metal, 1.40), metal.clearcoat);
        // Render-level: same scene/lights, only rich gloss
        // differs; glossy highlight pixels must measurably grow.
        use killer_core::scene::{Mesh, Node, RichSettings};
        let scene_with_gloss = |gloss: f32| {
            let mut scene = Scene::studio(C::rgb(0.62, 0.35, 0.95),
                C::rgb(0.32, 0.08, 0.62), C::rgb(0.40, 0.14, 0.72));
            scene.apply_rich(RichSettings::preset("vinyl", Some(1.0)).unwrap());
            if let Some(r) = &mut scene.rich { r.gloss = gloss; }
            scene.root.children.push(Node::new("Apple")
                .with_mesh(Mesh::sphere(1.05, 48, 36),
                    Material::preset("apple_skin", C::rgb(0.92, 0.12, 0.10)))
                .at(Vec3::new(0.0, 1.8, 0.0)));
            scene.camera.target = Vec3::new(0.0, 1.8, 0.0);
            scene.camera.orbit(0.0, 5.2, 0.15);
            scene
        };
        let highlight_px = |f: &Frame| f.pixels.chunks_exact(3)
            .filter(|p| {
                let luma = 0.2126 * p[0] as f32 + 0.7152 * p[1] as f32
                    + 0.0722 * p[2] as f32;
                luma > 190.0
            }).count();
        let mut r = SoftwareRenderer::with_quality(1);
        let plain = r.render(&scene_with_gloss(1.0), 240, 240);
        let glossy = r.render(&scene_with_gloss(1.40), 240, 240);
        let (a, b) = (highlight_px(&plain), highlight_px(&glossy));
        assert!(b * 3 > a * 4, "highlight px gloss1.0={a} gloss1.4={b}");
    }

    #[test]
    fn supersampling_downscales_to_requested_size() {
        let scene = Scene::studio(C::rgb(0.7, 0.4, 1.0), C::rgb(0.3, 0.1, 0.6), C::rgb(0.4, 0.15, 0.7));
        let mut renderer = SoftwareRenderer::with_quality(2);
        let frame = renderer.render(&scene, 120, 150);
        assert_eq!((frame.width, frame.height), (120, 150));
        assert_eq!(frame.pixels.len(), 120 * 150 * 3);
    }

    #[test]
    fn aces_highlight_rolloff_no_hard_clip() {
        // HDR magic highlight: brighter input still changes output
        // (roll-off) and moderate HDR does not clip to pure white.
        let mid = grade_exposed(Color::rgb(1.2, 0.9, 1.4), 0.82);
        let hot = grade_exposed(Color::rgb(4.0, 3.0, 5.0), 0.82);
        assert!(mid.iter().any(|&v| v < 245), "mid HDR clipped: {mid:?}");
        assert!(hot[0] >= mid[0] && hot[2] >= mid[2], "{mid:?} {hot:?}");
        // Exposure control actually darkens.
        let dark = grade_exposed(Color::rgb(0.8, 0.6, 0.4), 0.4);
        let bright = grade_exposed(Color::rgb(0.8, 0.6, 0.4), 1.2);
        assert!(dark[0] < bright[0], "{dark:?} {bright:?}");
    }

    #[test]
    fn agx_like_desaturates_saturated_highlights() {
        // Saturated HDR red: AgX-like must lift the weak channels
        // (pastel roll-off) more than per-channel ACES, and neither
        // may hard-clip moderate HDR to pure white.
        // Scene-referred saturated fruit red (lit values ~1):
        // ACES keeps it neon, AgX-like rolls it toward pastel.
        let hdr = Color::rgb(0.9, 0.08, 0.12);
        let aces = grade_exposed(hdr, 0.88);
        let agx = grade_agx(hdr, 0.88);
        assert!(agx[1] > aces[1] + 8, "aces {aces:?} agx {agx:?}");
        assert!(agx.iter().any(|&v| v < 250), "agx clipped {agx:?}");
        // Mid grey stays mid (exposure sanity), black stays black.
        let grey = grade_agx(Color::rgb(0.18, 0.18, 0.18), 0.88);
        assert!((70..=190).contains(&grey[0]), "grey {grey:?}");
        assert!(grade_agx(Color::rgb(0.0, 0.0, 0.0), 0.88)[0] < 12);
        // Monotonic: brighter input -> brighter output.
        let dim = grade_agx(Color::rgb(0.3, 0.3, 0.3), 0.88);
        let bright = grade_agx(Color::rgb(0.9, 0.9, 0.9), 0.88);
        assert!(bright[0] > dim[0]);
    }

    #[test]
    fn ultra_profile_changes_render_same_assets() {
        // Same benchmark assets: ULTRA (AgX + softbox + roughness
        // remap + denoise) must visibly differ from CINEMATIC
        // without blowing out to white.
        let (mut scene, report) =
            killer_core::build_benchmark02(killer_core::QualityProfile::Cinematic).unwrap();
        scene.camera = report.shots.iter().find(|(n, _)| n == "medium").unwrap().1;
        let mut r = SoftwareRenderer::with_quality(1);
        r.exposure = 0.88;
        let cine = r.render(&scene, 320, 180);
        scene.apply_profile(killer_core::QualityProfile::Ultra);
        let ultra = r.render(&scene, 320, 180);
        let diff: f64 = cine.pixels.iter().zip(&ultra.pixels)
            .map(|(a, b)| (*a as f64 - *b as f64).abs()).sum::<f64>()
            / cine.pixels.len() as f64;
        assert!(diff > 2.0, "ultra barely differs, mean abs diff {diff}");
        let m = frame_metrics(&ultra);
        assert!(m.clipped_white_pct < 2.0, "ultra clip {}", m.clipped_white_pct);
        assert!((0.15..0.65).contains(&m.mean_luma), "ultra luma {}", m.mean_luma);
    }

    #[test]
    fn emissive_geometry_casts_no_shadow() {
        // Glowing sphere above ground: shadow pass under it stays
        // lit (VFX/rain must not fragment the ground), while an
        // opaque sphere casts a real shadow.
        let scene_with = |mat: killer_core::scene::Material| {
            let mut scene = Scene::new();
            scene.root.children.push(killer_core::scene::Node::new("Ground")
                .with_mesh(killer_core::scene::Mesh::disc(14.0, 48),
                           killer_core::scene::Material::matte(C::rgb(0.6, 0.6, 0.6))));
            scene.root.children.push(killer_core::scene::Node::new("Ball")
                .with_mesh(killer_core::scene::Mesh::sphere(1.0, 32, 24), mat)
                .at(killer_core::math::Vec3::new(0.0, 2.2, 0.0)));
            scene.camera.position = killer_core::math::Vec3::new(0.0, 4.5, 9.0);
            scene.camera.target = killer_core::math::Vec3::new(0.0, 0.6, 0.0);
            scene
        };
        let shadow_dark_pct = |mat: killer_core::scene::Material| {
            let mut r = SoftwareRenderer::with_quality(1);
            r.capture_passes = true;
            r.render(&scene_with(mat), 320, 240);
            let s = &r.passes.as_ref().unwrap().shadow;
            // Lower-center region = ground under the ball.
            let (mut dark, mut n) = (0u32, 0u32);
            for y in 140..225 { for x in 70..200 {
                if s.pixel(x, y)[0] < 200 { dark += 1; }
                n += 1;
            }}
            dark as f32 / n as f32
        };
        let glow = shadow_dark_pct(killer_core::scene::Material::glowing(
            C::rgb(0.8, 0.4, 1.0), C::rgb(0.7, 0.35, 0.95)));
        let solid = shadow_dark_pct(killer_core::scene::Material::matte(C::rgb(0.5, 0.5, 0.5)));
        assert!(glow < 0.001 && solid > glow + 0.002, "solid shadow {solid} vs glow {glow}");
    }

    #[test]
    fn transparent_material_blends_over_opaque_vq39() {
        // VQ3.9: alpha<1 VFX must blend over the opaque scene
        // (depth-tested, no depth write), not occlude it solid.
        let scene_with = |alpha: f32| {
            let mut scene = Scene::studio(C::rgb(0.5,0.5,0.6), C::rgb(0.15,0.15,0.25), C::rgb(0.2,0.2,0.3));
            scene.root.children.push(killer_core::scene::Node::new("Back")
                .with_mesh(killer_core::scene::Mesh::sphere(1.2, 40, 28),
                    killer_core::scene::Material::matte(C::rgb(0.9, 0.1, 0.1)))
                .at(killer_core::math::Vec3::new(0.0, 1.8, 0.0)));
            let mut front = killer_core::scene::Material::glowing(
                C::rgb(0.1, 0.3, 1.0), C::rgb(0.05, 0.15, 0.6));
            front.alpha = alpha;
            scene.root.children.push(killer_core::scene::Node::new("Front")
                .with_mesh(killer_core::scene::Mesh::sphere(0.9, 40, 28), front)
                .at(killer_core::math::Vec3::new(0.0, 1.8, 1.6)));
            scene.camera.target = killer_core::math::Vec3::new(0.0, 1.8, 0.0);
            scene.camera.orbit(0.0, 7.0, 0.4);
            scene
        };
        let mut r = SoftwareRenderer::with_quality(1);
        let opaque = r.render(&scene_with(1.0), 240, 240).pixel(120, 120);
        let blended = r.render(&scene_with(0.4), 240, 240).pixel(120, 120);
        // Blended center keeps red from behind + blue from front.
        assert!(blended[0] > opaque[0] + 25 && blended[2] > 60,
            "opaque {opaque:?} blended {blended:?}");
    }

    #[test]
    fn diagnostic_passes_albedo_shadow() {
        let mut scene = Scene::dark_castle();
        scene.root.children.push(watermelon_superhero());
        let mut r = SoftwareRenderer::with_quality(1);
        r.capture_passes = true;
        r.render(&scene, 320, 240);
        let p = r.passes.as_ref().unwrap();
        for f in [&p.beauty, &p.albedo, &p.normal, &p.depth, &p.shadow, &p.emission] {
            assert_eq!((f.width, f.height), (320, 240));
        }
        // Albedo has real color variation; shadow is not all-white
        // (castle/hero cast) and not all-black.
        let alb: std::collections::HashSet<u8> =
            p.albedo.pixels.iter().step_by(29).copied().collect();
        assert!(alb.len() > 16, "albedo variation {}", alb.len());
        let dark = p.shadow.pixels.iter().step_by(3).filter(|&&v| v < 200).count();
        let total = (p.shadow.width * p.shadow.height) as usize;
        assert!(dark > total / 200 && dark < total * 2 / 3, "shadow dark {dark}/{total}");
        let m = frame_metrics(&p.beauty);
        assert!(m.mean_luma > 0.02 && m.mean_luma < 0.9, "{m:?}");
        assert!(m.clipped_white_pct < 5.0, "clipping {m:?}");
    }

#[test]
    fn breakdown_passes_clay_rig_texture_onion_sheet() {
        // Reel breakdown order: rig / animation / clay /
        // normals / textures / final. Clay+rig+texture+uv are
        // captured with the existing passes; animation is the
        // onion-skin of three clip samples.
        let scene_at = |x: f32| {
            let mut scene = Scene::studio(C::rgb(0.5, 0.2, 0.8),
                C::rgb(0.15, 0.1, 0.3), C::rgb(0.2, 0.15, 0.35));
            let ball = killer_core::scene::Node::new("Ball")
                .with_mesh(killer_core::scene::Mesh::sphere(1.0, 40, 28),
                    killer_core::scene::Material::matte(C::rgb(0.9, 0.2, 0.2)))
                .at(killer_core::math::Vec3::new(x, 1.8, 0.0));
            // Authored bone chain over the ball (rig overlay).
            let spine = killer_core::scene::Node::new("bone:spine")
                .at(killer_core::math::Vec3::new(x, 1.0, 0.6));
            let head = killer_core::scene::Node::new("bone:head")
                .at(killer_core::math::Vec3::new(0.0, 1.4, 0.0));
            let root_bone = killer_core::scene::Node::new("bone:root")
                .at(killer_core::math::Vec3::new(x, 0.4, 0.6))
                .add(spine.add(head));
            scene.root.children.push(ball);
            scene.root.children.push(root_bone);
            scene.camera.target = killer_core::math::Vec3::new(0.0, 1.7, 0.0);
            scene.camera.orbit(0.0, 7.0, 0.35);
            scene
        };
        let mut r = SoftwareRenderer::with_quality(1);
        r.capture_passes = true;
        r.render(&scene_at(-0.7), 240, 300);
        let prev = r.passes.clone().unwrap();
        r.render(&scene_at(0.0), 240, 300);
        let cur = r.passes.clone().unwrap();
        r.render(&scene_at(0.7), 240, 300);
        let next = r.passes.clone().unwrap();
        for f in [&cur.clay, &cur.rig, &cur.texture, &cur.uv] {
            assert_eq!((f.width, f.height), (240, 300));
        }
        // Clay is grey (channels near-equal) with real shading.
        let c = cur.clay.pixel(120, 130);
        assert!((c[0] as i32 - c[2] as i32).abs() < 14, "clay grey {c:?}");
        let clay_vals: std::collections::HashSet<u8> =
            cur.clay.pixels.iter().step_by(37).copied().collect();
        assert!(clay_vals.len() > 12, "clay shading variation");
        // Rig: cyan wireframe edges + yellow bone segments.
        let cyan = cur.rig.pixels.chunks_exact(3)
            .filter(|p| p[1] > 200 && p[2] > 220).count();
        let yellow = cur.rig.pixels.chunks_exact(3)
            .filter(|p| p[0] > 230 && p[1] > 170 && p[2] < 90).count();
        assert!(cyan > 40 && yellow > 20, "rig cyan {cyan} bone {yellow}");
        // Step4 texture.checker=false: texture = plain albedo
        // on the hero (bg differs), UV pass still varies.
        assert_eq!(cur.texture.pixel(120, 130), cur.albedo.pixel(120, 130));
        let uvs: std::collections::HashSet<u8> =
            cur.uv.pixels.iter().step_by(29).copied().collect();
        assert!(uvs.len() > 12, "uv variation {}", uvs.len());
        // Onion skin: red prev trail + cyan next trail appear.
        let onion = onion_skin(&prev, &cur, &next);
        let red = onion.pixels.chunks_exact(3)
            .filter(|p| p[0] > 150 && p[1] < 110).count();
        let cy = onion.pixels.chunks_exact(3)
            .filter(|p| p[2] > 150 && p[0] < 110).count();
        assert!(red > 30 && cy > 30, "onion red {red} cyan {cy}");
        // Sheet: 3x2 labelled panels at cell size.
        let sheet = breakdown_sheet(&cur, &onion, 160, 200);
        assert_eq!((sheet.width, sheet.height), (480, 452));
        assert_eq!(sheet.pixel(2, 2), [18, 18, 22], "label bar");
    }

    #[test]
    fn display_exact_white_backdrop_stays_white() {
        // Hex/white backdrop: authored white reaches the frame
        // (previously filmic grade + vignette made it grey).
        let scene = Scene::studio_display_exact(
            C::rgb(1.0, 1.0, 1.0), C::rgb(0.94, 0.95, 0.97), C::rgb(0.97, 0.97, 0.98));
        let mut r = SoftwareRenderer::with_quality(1);
        let f = r.render(&scene, 320, 240);
        for (x, y) in [(2, 2), (160, 8), (317, 2), (160, 120)] {
            let px = f.pixel(x, y);
            assert!(px[0] >= 238 && px[1] >= 238 && px[2] >= 240,
                "exact white at {x},{y} = {px:?}");
        }
        // Same colors through the graded path render visibly grey,
        // proving the exact path is what fixes the white.
        let graded = Scene::studio(
            C::rgb(1.0, 1.0, 1.0), C::rgb(0.94, 0.95, 0.97), C::rgb(0.97, 0.97, 0.98));
        let g = r.render(&graded, 320, 240).pixel(160, 8);
        assert!(g[0] < 235, "graded white should be grey-ish {g:?}");
        // Named-color backdrop unchanged: still graded, still purple.
        let purple = Scene::studio(
            C::rgb(0.72, 0.38, 1.0), C::rgb(0.34, 0.06, 0.68), C::rgb(0.44, 0.14, 0.80));
        assert!(!purple.backdrop_display_exact);
        let px = r.render(&purple, 320, 240).pixel(160, 60);
        assert!(px[2] > px[0] && px[0] > px[1], "purple backdrop {px:?}");
    }

    #[test]
    fn transmission_math_fresnel_iridescence_beer() {
        // Fresnel: ~4% head-on for glass, ~100% at grazing,
        // higher IOR reflects more head-on.
        let head = fresnel_schlick(1.0, 1.5);
        assert!((head - 0.04).abs() < 0.005, "head {head}");
        assert!(fresnel_schlick(0.0, 1.5) > 0.99);
        assert!(fresnel_schlick(0.5, 1.5) > head);
        assert!(fresnel_schlick(1.0, 2.0) > head);
        assert!(fresnel_schlick(1.0, 1.0) < 0.001);
        // Refraction offset: zero for air / no transmission,
        // grows with IOR and thickness, follows normal direction.
        let right = Vec3::new(1.0, 0.0, 0.0);
        let up = Vec3::Y;
        let n = Vec3::new(0.6, 0.0, 0.8).normalize();
        assert_eq!(refraction_offset_px(n, right, up, 1.0, 1.0, 1.0, 1080).0, 0.0);
        assert_eq!(refraction_offset_px(n, right, up, 1.5, 0.0, 1.0, 1080).0, 0.0);
        let lo = refraction_offset_px(n, right, up, 1.33, 1.0, 1.0, 1080).0;
        let hi = refraction_offset_px(n, right, up, 1.55, 1.0, 1.0, 1080).0;
        assert!(hi > lo && lo > 1.0, "lo {lo} hi {hi}");
        let thin = refraction_offset_px(n, right, up, 1.55, 1.0, 0.0, 1080).0;
        assert!(hi > thin);
        // Beer: blue tint absorbs red most; thicker = darker.
        let tint = C::rgb(0.56, 0.76, 0.93);
        let thin_b = beer_transmittance(tint, 0.2, 1.0);
        let thick_b = beer_transmittance(tint, 1.0, 1.0);
        assert!(thick_b.r < thick_b.g && thick_b.g < thick_b.b);
        assert!(thick_b.r < thin_b.r && thick_b.b < thin_b.b);
        let clear = beer_transmittance(C::rgb(1.0, 1.0, 1.0), 1.0, 1.0);
        assert_eq!((clear.r, clear.g, clear.b), (1.0, 1.0, 1.0));
        // Iridescence: channels differ and hue rotates with phase.
        let a = iridescence_color(0.0);
        let b = iridescence_color(0.4);
        assert!((a.r - a.g).abs() > 0.3, "{a:?}");
        assert!((a.r - b.r).abs() + (a.g - b.g).abs() + (a.b - b.b).abs() > 0.5);
        for c in [a, b] {
            assert!([c.r, c.g, c.b].iter().all(|v| (0.0..=1.0).contains(v)));
        }
    }

    #[test]
    fn weathering_edge_wear_scratches_and_panel_detail() {
        // Edge wear: border UV reveals far more bare metal than
        // panel center; more wear = more metal; deterministic.
        let edge = weathering([0.01, 0.5], 42.0, 0.85).0;
        let center = weathering([0.5, 0.5], 42.0, 0.85).0;
        assert!(edge > 0.45 && edge > center + 0.3, "edge {edge} center {center}");
        assert_eq!(weathering([0.01, 0.5], 42.0, 0.85),
                   weathering([0.01, 0.5], 42.0, 0.85));
        // Different seed = different scratch/chip layout.
        let mut diff = 0;
        for i in 0..20 {
            let uv = [i as f32 / 20.0, (i * 7 % 20) as f32 / 20.0];
            if (weathering(uv, 1.0, 0.9).0 - weathering(uv, 999.0, 0.9).0).abs() > 0.05 {
                diff += 1;
            }
        }
        assert!(diff > 3, "seed diff {diff}");
        // Panel groove darkens at the inset line; rivet dome is
        // metal at its center; grime keeps shade in range.
        let groove = weathering([0.075, 0.5], 5.0, 0.65).1;
        let plain = weathering([0.30, 0.5], 5.0, 0.65).1;
        assert!(groove < plain, "groove {groove} plain {plain}");
        assert!(weathering([0.5, 0.075], 5.0, 0.65).0 > 0.5);
        for i in 0..50 {
            let uv = [(i * 37 % 50) as f32 / 50.0, (i * 23 % 50) as f32 / 50.0];
            let (metal, shade, rough) = weathering(uv, 3.0, 1.0);
            assert!((0.0..=1.0).contains(&metal));
            assert!((0.25..=1.25).contains(&shade));
            assert!(rough.abs() < 0.4);
        }
        // Render proof: weathered beveled armor panel differs
        // from clean paint — grey metal pixels appear (low
        // saturation, mid brightness) where paint was green.
        let scene_with = |wear: f32| {
            let mut scene = Scene::studio_display_exact(
                C::rgb(1.0, 1.0, 1.0), C::rgb(0.94, 0.95, 0.97),
                C::rgb(0.97, 0.97, 0.98));
            let mut armor = killer_core::scene::Material::preset(
                "armor", C::rgb(0.20, 0.45, 0.20));
            armor.wear = wear; armor.seed = 123.0;
            scene.root.children.push(killer_core::scene::Node::new("Panel")
                .with_mesh(killer_core::scene::Mesh::beveled_box(
                    killer_core::math::Vec3::new(2.4, 2.4, 0.8), 0.18), armor)
                .at(killer_core::math::Vec3::new(0.0, 1.8, 0.0)));
            scene.camera.target = killer_core::math::Vec3::new(0.0, 1.8, 0.0);
            scene.camera.orbit(0.35, 6.0, 0.35);
            scene
        };
        let mut r = SoftwareRenderer::with_quality(1);
        let clean = r.render(&scene_with(0.0), 320, 320);
        let worn = r.render(&scene_with(0.9), 320, 320);
        let (mut changed, mut grey_metal) = (0, 0);
        for y in 40..280 { for x in 40..280 {
            let a = clean.pixel(x, y); let b = worn.pixel(x, y);
            let d = (a[0] as i32 - b[0] as i32).abs()
                + (a[1] as i32 - b[1] as i32).abs()
                + (a[2] as i32 - b[2] as i32).abs();
            if d > 30 { changed += 1; }
            let (mx, mn) = (b.iter().max().unwrap(), b.iter().min().unwrap());
            if *mx - *mn < 28 && *mx > 70 && *mx < 225 { grey_metal += 1; }
        } }
        // Deep gouges: some interior UVs get a dark shade core
        // at high wear that clean paint never reaches.
        let mut dark_gouge = 0;
        for i in 0..80 { for j in 0..80 {
            let uv = [0.15 + 0.7 * i as f32 / 80.0,
                      0.15 + 0.7 * j as f32 / 80.0];
            if weathering(uv, 123.0, 0.95).1 < 0.62 { dark_gouge += 1; }
        } }
        assert!(dark_gouge > 20, "dark gouge samples {dark_gouge}");
        assert!(changed > 800, "changed {changed}");
        assert!(grey_metal > 150, "grey metal px {grey_metal}");
    }

    #[test]
    fn crystal_refracts_background_behind_it() {
        // Red/blue blocks behind a crystal sphere: with
        // transmission the background inside the sphere is
        // displaced/tinted vs the same material alpha-only.
        let scene_with = |transmission: f32| {
            let mut scene = Scene::studio_display_exact(
                C::rgb(1.0, 1.0, 1.0), C::rgb(0.94, 0.95, 0.97),
                C::rgb(0.97, 0.97, 0.98));
            for (x, col) in [(-1.15, C::rgb(0.9, 0.08, 0.08)),
                             (1.15, C::rgb(0.08, 0.15, 0.95))] {
                scene.root.children.push(killer_core::scene::Node::new("Block")
                    .with_mesh(killer_core::scene::Mesh::box_mesh(
                        killer_core::math::Vec3::new(1.5, 3.4, 0.2)),
                        killer_core::scene::Material::matte(col))
                    .at(killer_core::math::Vec3::new(x, 1.8, -1.6)));
            }
            let mut gem = killer_core::scene::Material::preset(
                "crystal", C::rgb(0.56, 0.76, 0.93));
            gem.transmission = transmission;
            scene.root.children.push(killer_core::scene::Node::new("Gem")
                .with_mesh(killer_core::scene::Mesh::sphere(0.95, 40, 28), gem)
                .at(killer_core::math::Vec3::new(0.0, 1.8, 0.0)));
            scene.camera.target = killer_core::math::Vec3::new(0.0, 1.8, 0.0);
            scene.camera.orbit(0.0, 7.0, 0.4);
            scene
        };
        let mut r = SoftwareRenderer::with_quality(1);
        let alpha_only = r.render(&scene_with(0.0), 320, 320);
        let refracted = r.render(&scene_with(0.95), 320, 320);
        // Many pixels inside the gem must change (displaced
        // background), and refracted red/blue from the blocks
        // must appear inside the gem silhouette.
        let (mut changed, mut red_in, mut blue_in) = (0, 0, 0);
        for y in 70..250 {
            for x in 70..250 {
                let a = alpha_only.pixel(x, y);
                let b = refracted.pixel(x, y);
                let d = (a[0] as i32 - b[0] as i32).abs()
                    + (a[1] as i32 - b[1] as i32).abs()
                    + (a[2] as i32 - b[2] as i32).abs();
                if d > 36 { changed += 1; }
                if b[0] > 110 && b[0] as u16 > b[2] as u16 + 25 { red_in += 1; }
                if b[2] > 110 && b[2] as u16 > b[0] as u16 + 25 { blue_in += 1; }
            }
        }
        assert!(changed > 400, "changed {changed}");
        assert!(red_in > 40 && blue_in > 40, "red {red_in} blue {blue_in}");
    }

    #[test]
    fn crystal_internal_facets_caustic_and_curl_groove() {
        // Pass 3: internal=0 is step-2 refraction only;
        // internal>0 adds far-side facets through the front,
        // facet-edge rainbow and a caustic pool on the floor.
        // Curl groove shading darkens winding grooves.
        let scene_with = |internal: f32| {
            let mut scene = Scene::studio_display_exact(
                C::rgb(0.93, 0.93, 0.93), C::rgb(0.94, 0.95, 0.97),
                C::rgb(0.97, 0.97, 0.98));
            let mut gem = killer_core::scene::Material::preset(
                "iridescent", C::rgb(0.85, 0.93, 0.98));
            gem.internal = internal;
            scene.root.children.push(killer_core::scene::Node::new("Gem")
                .with_mesh(killer_core::scene::Mesh::beveled_box(
                    killer_core::math::Vec3::new(1.5, 1.9, 1.1), 0.18), gem)
                .at(killer_core::math::Vec3::new(0.0, 1.55, 0.0)));
            scene.camera.target = killer_core::math::Vec3::new(0.0, 1.0, 0.0);
            scene.camera.orbit(0.0, 7.0, 0.55);
            scene
        };
        let mut r = SoftwareRenderer::with_quality(1);
        let plain = r.render(&scene_with(0.0), 320, 320);
        let inner = r.render(&scene_with(1.2), 320, 320);
        let (mut gem_changed, mut floor_tinted) = (0, 0);
        for y in 60..300 { for x in 60..260 {
            let a = plain.pixel(x, y);
            let b = inner.pixel(x, y);
            let d = (a[0] as i32 - b[0] as i32).abs()
                + (a[1] as i32 - b[1] as i32).abs()
                + (a[2] as i32 - b[2] as i32).abs();
            if y < 230 && d > 24 { gem_changed += 1; }
            // Floor pool: rainbow tint = channel spread grows.
            let spread = |p: [u8; 3]| *p.iter().max().unwrap() as i32
                - *p.iter().min().unwrap() as i32;
            if y >= 225 && spread(b) > spread(a) + 10 { floor_tinted += 1; }
        } }
        assert!(gem_changed > 300, "internal facet px {gem_changed}");
        assert!(floor_tinted > 25, "caustic floor px {floor_tinted}");
        // Caustic math: strongest under the gem, zero far away,
        // zero with no casters.
        let casters = [Caustic { center: Vec3::new(0.0, 1.25, 0.0),
            radius: 0.8, tint: C::rgb(0.85, 0.93, 0.98), strength: 1.0 }];
        let (_, near) = caustic_pool(Vec3::new(0.1, 0.0, 0.1),
            &casters, Vec3::new(0.3, -1.0, 0.2));
        let (_, far) = caustic_pool(Vec3::new(9.0, 0.0, 9.0),
            &casters, Vec3::new(0.3, -1.0, 0.2));
        assert!(near > 0.08 && far == 0.0, "near {near} far {far}");
        assert_eq!(caustic_pool(Vec3::ZERO, &[], Vec3::Y).1, 0.0);
        // Curl groove: shade on vs off changes winding pixels
        // and darkens the mean (grooves), no black NaN px.
        let curl_scene = |shade: f32| {
            let mut scene = Scene::studio_display_exact(
                C::rgb(1.0, 1.0, 1.0), C::rgb(0.94, 0.95, 0.97),
                C::rgb(0.97, 0.97, 0.98));
            let mut hair = killer_core::scene::Material::preset(
                "curls", C::rgb(0.70, 0.72, 0.76));
            hair.curl_shade = shade;
            // Ringlet orientation: axis toward the camera, as
            // hero.curls instances them on a beard/hair row.
            let mut node = killer_core::scene::Node::new("Curl")
                .with_mesh(killer_core::scene::Mesh::curl(0.8, 2.75), hair)
                .at(killer_core::math::Vec3::new(0.0, 1.6, 0.0));
            node.transform.rotation = killer_core::math::Quat::from_euler(
                std::f32::consts::FRAC_PI_2, 0.0, 0.0);
            scene.root.children.push(node);
            scene.camera.target = killer_core::math::Vec3::new(0.0, 1.6, 0.0);
            scene.camera.orbit(0.0, 5.0, 0.3);
            scene
        };
        let flat = r.render(&curl_scene(0.0), 240, 240);
        let grooved = r.render(&curl_scene(0.9), 240, 240);
        let (mut changed, mut darkened, mut black) = (0, 0, 0);
        for y in 40..200 { for x in 40..200 {
            let a = flat.pixel(x, y);
            let b = grooved.pixel(x, y);
            let la = a[0] as i32 + a[1] as i32 + a[2] as i32;
            let lb = b[0] as i32 + b[1] as i32 + b[2] as i32;
            if (la - lb).abs() > 24 { changed += 1; }
            if lb < la - 24 { darkened += 1; }
            if b == [0, 0, 0] { black += 1; }
        } }
assert!(changed > 200 && darkened > 80,
            "groove changed {changed} darkened {darkened}");
        assert_eq!(black, 0);
    }

    #[test]
    fn trim_meander_band_and_cloth_render() {
        // Meander mask: border lines solid, pattern strokes in
        // band, empty in panel middle, repeats around u.
        assert!(trim_sample(TRIM_MEANDER, [0.5, 0.005], 7.0) > 0.9);
        assert_eq!(trim_sample(TRIM_MEANDER, [0.5, 0.5], 7.0), 0.0);
        assert_eq!(trim_sample(TRIM_NONE, [0.5, 0.0], 7.0), 0.0);
        let mut on = 0;
        for i in 0..200 {
            let uv = [i as f32 / 200.0, 0.08];
            if trim_sample(TRIM_MEANDER, uv, 7.0) > 0.5 { on += 1; }
        }
        assert!(on > 30 && on < 170, "meander coverage {on}");
        // Stripe + checker differ from meander and each other.
        assert!(trim_sample(TRIM_STRIPE, [0.5, 0.16 * 0.44], 6.0) > 0.5);
        assert_ne!(trim_sample(TRIM_CHECKER, [0.01, 0.04], 8.0),
                   trim_sample(TRIM_CHECKER, [0.10, 0.04], 8.0));
        // Render proof: drape panel with meander trim shows
        // blue trim pixels on cream cloth, no pure-black NaN px.
        let mut scene = Scene::studio_display_exact(
            C::rgb(1.0, 1.0, 1.0), C::rgb(0.94, 0.95, 0.97),
            C::rgb(0.97, 0.97, 0.98));
        let mut cloth = killer_core::scene::Material::preset(
            "drape", C::rgb(0.91, 0.85, 0.71));
        cloth.trim = TRIM_MEANDER;
        cloth.trim_color = C::rgb(0.15, 0.30, 0.75);
        cloth.trim_repeats = 7.0;
        scene.root.children.push(killer_core::scene::Node::new("Toga")
            .with_mesh(killer_core::scene::Mesh::drape(2.2, 2.6, 6.0, 0.055),
                       cloth)
            .at(killer_core::math::Vec3::new(0.0, 1.8, 0.0)));
        let mut hair = killer_core::scene::Material::preset(
            "curls", C::rgb(0.70, 0.72, 0.76));
        hair.trim = TRIM_NONE;
        scene.root.children.push(killer_core::scene::Node::new("Curl")
            .with_mesh(killer_core::scene::Mesh::curl(0.45, 2.0), hair)
            .at(killer_core::math::Vec3::new(0.0, 3.6, 0.0)));
        scene.camera.target = killer_core::math::Vec3::new(0.0, 2.0, 0.0);
        scene.camera.orbit(0.0, 7.0, 0.35);
        let mut r = SoftwareRenderer::with_quality(1);
        let frame = r.render(&scene, 320, 320);
        let (mut blue_trim, mut black) = (0, 0);
        for y in 20..300 { for x in 20..300 {
            let p = frame.pixel(x, y);
            if p[2] > 90 && p[2] as u16 > p[0] as u16 + 40 { blue_trim += 1; }
            if p == [0, 0, 0] { black += 1; }
        } }
        assert!(blue_trim > 120, "blue trim px {blue_trim}");
        assert_eq!(black, 0, "pure-black NaN px");
    }

    #[test]
    fn post_shadow_ao_bloom_render_proof() {
        // Step 7: white cyclorama, matte sphere hero + emissive
        // cyan core. Post ON must (a) pool a soft shadow under
        // the sphere, (b) halo the emissive core, (c) leave the
        // authored backdrop corner pixel untouched; post OFF
        // restores the flatter pre-step-7 look.
        use killer_core::scene::{Material, Mesh, Node, PostSettings};
        let scene_with = |post: PostSettings| {
            let mut scene = Scene::studio_display_exact(
                C::rgb(1.0, 1.0, 1.0), C::rgb(0.94, 0.95, 0.97),
                C::rgb(0.97, 0.97, 0.98));
            scene.post = post;
            scene.root.children.push(Node::new("Hero")
                .with_mesh(Mesh::sphere(1.0, 48, 36),
                           Material::matte(C::rgb(0.25, 0.55, 0.30)))
                .at(Vec3::new(0.0, 1.05, 0.0)));
            scene.root.children.push(Node::new("Core")
                .with_mesh(Mesh::sphere(0.20, 32, 24),
                           Material::glowing(C::rgb(0.0, 0.85, 1.0),
                                             C::rgb(0.0, 0.90, 1.0)))
                .at(Vec3::new(0.0, 1.35, 0.92)));
            scene.camera.target = Vec3::new(0.0, 1.25, 0.0);
            scene.camera.orbit(0.0, 6.5, 0.30);
            scene
        };
        let mut r = SoftwareRenderer::with_quality(1);
        let off = r.render(&scene_with(PostSettings::off()), 320, 320);
        let on = r.render(&scene_with(PostSettings::default()), 320, 320);
        // (c) Corner = authored backdrop, identical on/off.
        assert_eq!(off.pixel(4, 4), on.pixel(4, 4),
                   "backdrop corner changed by post");
        // (a) Floor pool: mean luminance in a strip under the
        // sphere drops with post on; far floor stays white-ish.
        // Shadow falls back-left of the sphere (key light dir),
        // so scan the floor region left/under the hero.
        let region_mean = |f: &Frame, x0: u32, x1: u32,
                           y0: u32, y1: u32| -> f32 {
            let mut acc = 0f32;
            for y in y0..y1 { for x in x0..x1 {
                let p = f.pixel(x, y);
                acc += (p[0] as f32 + p[1] as f32 + p[2] as f32) / 3.0;
            } }
            acc / ((x1 - x0) * (y1 - y0)) as f32
        };
        let (pool_off, pool_on) = (region_mean(&off, 55, 150, 218, 262),
                                   region_mean(&on, 55, 150, 218, 262));
        assert!(pool_on < pool_off - 4.0,
                "shadow pool off {pool_off} on {pool_on}");
        let far = region_mean(&on, 8, 48, 292, 312);
        assert!(far > 225.0, "far floor darkened {far}");
        // (b) Bloom halo: cyan-ish glow pixels around the core
        // (outside the core disc itself) increase with post on.
        // Cyan excess summed over an annulus around the core:
        // bloom adds blue/green there, backdrop/sphere don't.
        let halo = |f: &Frame| -> i64 {
            let mut n = 0i64;
            for y in 60..230 { for x in 80..240 {
                let (dx, dy) = (x as i32 - 160, y as i32 - 140);
                let d2 = dx * dx + dy * dy;
                if d2 < 24 * 24 || d2 > 78 * 78 { continue; }
                let p = f.pixel(x, y);
                n += (p[2] as i64 - p[0] as i64).max(0);
            } }
            n
        };
        assert!(halo(&on) > halo(&off) + 2500,
                "bloom halo off {} on {}", halo(&off), halo(&on));
        // Blur helper sanity: constant field stays constant,
        // impulse spreads but conserves roughly.
        let flat = blur_f32(&vec![0.5f32; 64 * 64], 64, 64, 4);
        assert!(flat.iter().all(|v| (v - 0.5).abs() < 1e-5));
        let mut impulse = vec![0f32; 64 * 64];
        impulse[32 * 64 + 32] = 1.0;
        let spread = blur_f32(&impulse, 64, 64, 4);
        assert!(spread[32 * 64 + 36] > 0.0 && spread[32 * 64 + 32] < 0.2);
    }

    #[test]
    fn crystal_multi_layer_inner_core_visible_through_shell() {
        // Pass 7: inner magenta core inside a clear shell.
        // Unlayered (both layer 0, one snapshot) the shell
        // refracts the opaque scene only and overwrites the
        // core; layered (core 1, shell 2) the snapshot refresh
        // puts the core behind the shell's refraction.
        let scene_with = |core_layer: f32, shell_layer: f32| {
            let mut scene = Scene::studio_display_exact(
                C::rgb(0.95, 0.95, 0.96), C::rgb(0.94, 0.95, 0.97),
                C::rgb(0.97, 0.97, 0.98));
            let mut core = killer_core::scene::Material::preset(
                "iridescent", C::rgb(0.95, 0.10, 0.85));
            core.layer = core_layer;
            core.emissive = C::rgb(0.45, 0.02, 0.40);
            scene.root.children.push(killer_core::scene::Node::new("Core")
                .with_mesh(killer_core::scene::Mesh::sphere(0.55, 32, 22), core)
                .at(killer_core::math::Vec3::new(0.0, 1.45, 0.0)));
            let mut shell = killer_core::scene::Material::preset(
                "crystal", C::rgb(0.88, 0.95, 0.99));
            shell.layer = shell_layer;
            scene.root.children.push(killer_core::scene::Node::new("Shell")
                .with_mesh(killer_core::scene::Mesh::sphere(1.05, 40, 28), shell)
                .at(killer_core::math::Vec3::new(0.0, 1.55, 0.0)));
            scene.camera.target = killer_core::math::Vec3::new(0.0, 1.35, 0.0);
            scene.camera.orbit(0.0, 7.0, 0.4);
            scene
        };
        let mut r = SoftwareRenderer::with_quality(1);
        let flat = r.render(&scene_with(0.0, 0.0), 320, 320);
        let layered = r.render(&scene_with(1.0, 2.0), 320, 320);
        // Magenta excess (red+blue over green) in the core zone.
        let magenta = |f: &Frame| -> i64 {
            let mut n = 0i64;
            for y in 110..230 { for x in 110..210 {
                let p = f.pixel(x, y);
                n += ((p[0] as i64 + p[2] as i64) / 2
                    - p[1] as i64).max(0);
            } }
            n
        };
        assert!(magenta(&layered) > magenta(&flat) + 4000,
            "layered {} flat {}", magenta(&layered), magenta(&flat));
        // Layer order matters: shell first, core after puts the
        // core OVER the shell (more magenta still), proving the
        // groups really render in layer order.
        let reversed = r.render(&scene_with(2.0, 1.0), 320, 320);
        assert!(magenta(&reversed) > magenta(&layered),
            "reversed {} layered {}", magenta(&reversed), magenta(&layered));
    }
}
