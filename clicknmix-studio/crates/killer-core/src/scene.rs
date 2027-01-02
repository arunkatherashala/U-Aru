//! Scene graph: nodes with transforms, meshes, materials, camera, lights.

use crate::math::{Mat4, Quat, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl Color {
    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b }
    }
    pub fn scaled(self, s: f32) -> Color {
        Color::rgb(self.r * s, self.g * s, self.b * s)
    }
    pub fn to_u8(self) -> [u8; 3] {
        [
            (self.r.clamp(0.0, 1.0) * 255.0) as u8,
            (self.g.clamp(0.0, 1.0) * 255.0) as u8,
            (self.b.clamp(0.0, 1.0) * 255.0) as u8,
        ]
    }
}

/// Procedural surface pattern kinds (Visual Quality 3.0 fruit
/// surface engine). Renderer interprets these in UV space:
/// multi-scale albedo / roughness / micro-normal detail.
pub const PATTERN_NONE: u8 = 0;
pub const PATTERN_APPLE_SPECKLE: u8 = 1;
pub const PATTERN_GRAPE_BLOOM: u8 = 2;
pub const PATTERN_DRAGON_SCALES: u8 = 3;
pub const PATTERN_ORANGE_PORES: u8 = 4;
pub const PATTERN_BANANA_RIDGES: u8 = 5;
pub const PATTERN_STRAWBERRY_SEEDS: u8 = 6;
pub const PATTERN_STONE_BLOCKS: u8 = 7;
pub const PATTERN_ROOF_TILES: u8 = 8;
pub const PATTERN_IRIS_RAYS: u8 = 9;
pub const PATTERN_MELON_STRIPES: u8 = 10;
pub const PATTERN_SKIN_PORES: u8 = 11;
pub const PATTERN_FABRIC_WEAVE: u8 = 12;
pub const PATTERN_SUIT_SEAMS: u8 = 13;
pub const PATTERN_PLAID: u8 = 14;
pub const PATTERN_KNIT: u8 = 15;
pub const PATTERN_DENIM: u8 = 16;
pub const PATTERN_PINEAPPLE_DIAMOND: u8 = 17;
pub const PATTERN_CITRUS_SLICE: u8 = 18;
pub const PATTERN_FIBER_FUZZ: u8 = 19;
pub const PATTERN_MANGO_BLUSH: u8 = 20;
/// A floor that is one with the painted backdrop, as a studio with a round wall:
/// it only shows shadows and, by `detail`, a pool of light. Needs fine light.
pub const PATTERN_STUDIO_FLOOR: u8 = 21;
/// Watermelon: torn light stripes with veins on a dark rind of the own colour.
pub const PATTERN_MELON_RIND: u8 = 22;
/// Names of the patterns, by number.
pub const PATTERN_NAMES: [&str; 23] = [
    "none", "apple_speckle", "grape_bloom", "dragon_scales", "orange_pores", "banana_ridges",
    "strawberry_seeds", "stone_blocks", "roof_tiles", "iris_rays", "melon_stripes", "skin_pores",
    "fabric_weave", "suit_seams", "plaid", "knit", "denim", "pineapple_diamond", "citrus_slice",
    "fiber_fuzz", "mango_blush", "studio_floor", "melon_rind",
];

/// Procedural trim-band kinds (roadmap step 5 cloth): woven
/// border patterns drawn in the v-edges of UV space (hem /
/// cuff / drape edge bands), two-tone in `trim_color`.
pub const TRIM_NONE: u8 = 0;
pub const TRIM_MEANDER: u8 = 1; // Greek-key border
pub const TRIM_STRIPE: u8 = 2;  // double woven stripe
pub const TRIM_CHECKER: u8 = 3; // checker band

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub color: Color,
    /// 0 = matte, 1 = shiny highlight.
    pub shininess: f32,
    /// Clearcoat layer strength (glossy fruit skin / sunglasses).
    pub clearcoat: f32,
    /// Soft wrap-lighting amount (subsurface feel for fruit bodies).
    pub subsurface: f32,
    /// Self-illumination added after lighting (magic glow).
    pub emissive: Color,
    // --- Killer 2.0 PBR material engine ---
    pub roughness: f32,
    pub metallic: f32,
    pub specular: f32,
    /// Procedural normal-map strength (pores / micro detail).
    pub normal_strength: f32,
    /// Procedural height/bump amount.
    pub height: f32,
    /// Baked ambient-occlusion amount (contact darkness).
    pub ao: f32,
    /// Per-surface color variation amount (natural fruit skin).
    pub variation: f32,
    pub noise_scale: f32,
    pub seed: f32,
    // --- Visual Quality 3.0 fruit surface engine ---
    /// Procedural pattern kind (PATTERN_* constants).
    pub pattern: u8,
    /// Micro-detail strength (pores / speckle / seed contrast).
    pub detail: f32,
    /// Pore depth: normal perturbation + roughness in pores.
    pub pore: f32,
    /// Subsurface scattering tint (transmitted light color).
    pub sss_color: Color,
    /// VQ3.9 transparency: 1 = opaque. <1 renders in the
    /// transparent pass (depth-tested, no depth write, blended)
    /// so VFX/rain/hair stop occluding faces as solid geometry.
    pub alpha: f32,
    // --- Roadmap step 2: transmission material ---
    /// 0 = opaque surface shading only. >0 = transmissive:
    /// the poster renderer samples the finished opaque scene
    /// behind the part with a normal-offset (screen-space
    /// refraction), tinted by Beer-Lambert absorption.
    pub transmission: f32,
    /// Index of refraction (1.0 air, ~1.5 glass, ~1.55 gem).
    /// Drives fresnel F0 and refraction offset strength.
    pub ior: f32,
    /// Thin-film iridescence strength 0..1: rainbow hue shift
    /// by view angle + facet normal, plus chromatic dispersion
    /// of the refracted sample.
    pub iridescence: f32,
    /// Shade with the per-face normal instead of interpolated
    /// vertex normals — faceted gem look on smooth meshes.
    pub flat_shading: bool,
    // --- Roadmap step 3: hard-surface weathering ---
    /// 0 = clean paint. >0 = weathered armor: edge wear to bare
    /// metal, scratches, paint chips, grime and panel grooves,
    /// procedural in face UV space (box / beveled-box parts),
    /// deterministic from `seed`.
    pub wear: f32,
    // --- Roadmap step 5: cloth + hair/beard ---
    /// Trim band kind (TRIM_* constants); 0 = none. Drawn by
    /// the renderer in the v-edges of UV space so a drape/box/
    /// cylinder part gets a woven hem border in `trim_color`,
    /// repeating `trim_repeats` times around u.
    pub trim: u8,
    pub trim_color: Color,
    pub trim_repeats: f32,
    /// Fabric sheen 0..1: fresnel rim in the cloth's own color
    /// (toga/tunic/sash edges catch light like woven cloth,
    /// not plastic). 0 = off (all pre-step-5 materials).
    pub sheen: f32,
    /// Cloth fold shading 0..1: authored-fold AO — valleys of
    /// the drape fold wave (u) darken, crests lighten. Pairs
    /// with the `drape` shape geometry; 0 = off.
    pub fold_shade: f32,
    /// Drape fold frequency (folds across u) matching the
    /// `drape` shape geometry, for fold-valley AO phase.
    pub fold_freq: f32,
    // --- Equal pass 3: curl groove shading + crystal interior ---
    /// Curl groove AO 0..1.5: darkens the inner/under side of
    /// each spiral winding (curl-geometry UV v) and lightens the
    /// outer crest, so ringlets read with depth instead of rope.
    /// Only meaningful on `curl` geometry / hero.curls parts;
    /// 0 = off (every pre-pass-3 material, incl. beard bases).
    pub curl_shade: f32,
    /// Internal facet reflections 0..1.5 for transmissive
    /// materials: far-side (back-face) facets render through
    /// the front surface fresnel-weighted, facet edges catch a
    /// rainbow line, and a tinted caustic pool lands on the
    /// studio floor. 0 = step-2 screen-space refraction only.
    pub internal: f32,
    /// Multi-layer transmission order (equal pass 7): transparent
    /// parts render in ascending layer groups, and the refraction
    /// snapshot refreshes between groups — so an inner core on
    /// layer 1 is visible (refracted) through an outer shell on
    /// layer 2 instead of being overwritten by it. 0 = the single
    /// legacy transparent pass (every pre-pass-7 material).
    pub layer: f32,
}

impl Material {
    pub fn matte(color: Color) -> Self {
        Self { color, shininess: 0.18, clearcoat: 0.08, subsurface: 0.25, emissive: Color::rgb(0.0, 0.0, 0.0), roughness: 0.72, metallic: 0.0, specular: 0.28, normal_strength: 0.15, height: 0.10, ao: 0.35, variation: 0.10, noise_scale: 6.0, seed: 0.0, pattern: PATTERN_NONE, detail: 0.25, pore: 0.15, sss_color: color, alpha: 1.0, transmission: 0.0, ior: 1.5, iridescence: 0.0, flat_shading: false, wear: 0.0, trim: TRIM_NONE, trim_color: color, trim_repeats: 8.0, sheen: 0.0, fold_shade: 0.0, fold_freq: 6.0, curl_shade: 0.0, internal: 0.0, layer: 0.0 }
    }
    pub fn shiny(color: Color) -> Self {
        // Visual Quality 2.0: was roughness 0.30 / clearcoat 0.9
        // (glossy plastic toy look, blown highlights).
        Self { color, shininess: 0.6, clearcoat: 0.45, subsurface: 0.45, emissive: Color::rgb(0.0, 0.0, 0.0), roughness: 0.42, metallic: 0.0, specular: 0.42, normal_strength: 0.22, height: 0.14, ao: 0.30, variation: 0.16, noise_scale: 7.0, seed: 0.0, pattern: PATTERN_NONE, detail: 0.35, pore: 0.20, sss_color: color, alpha: 1.0, transmission: 0.0, ior: 1.5, iridescence: 0.0, flat_shading: false, wear: 0.0, trim: TRIM_NONE, trim_color: color, trim_repeats: 8.0, sheen: 0.0, fold_shade: 0.0, fold_freq: 6.0, curl_shade: 0.0, internal: 0.0, layer: 0.0 }
    }
    /// The high-gloss toy finish `shiny` had before Visual Quality 2.0.
    /// KORE Studio films are made with it, so it keeps those numbers.
    pub fn glossy(color: Color) -> Self {
        Self { shininess: 0.85, clearcoat: 0.9, roughness: 0.30, specular: 0.55, ..Self::shiny(color) }
    }
    pub fn glowing(color: Color, glow: Color) -> Self {
        Self { color, shininess: 0.4, clearcoat: 0.35, subsurface: 0.3, emissive: glow, roughness: 0.45, metallic: 0.0, specular: 0.4, normal_strength: 0.1, height: 0.05, ao: 0.2, variation: 0.08, noise_scale: 5.0, seed: 0.0, pattern: PATTERN_NONE, detail: 0.15, pore: 0.08, sss_color: color, alpha: 1.0, transmission: 0.0, ior: 1.5, iridescence: 0.0, flat_shading: false, wear: 0.0, trim: TRIM_NONE, trim_color: color, trim_repeats: 8.0, sheen: 0.0, fold_shade: 0.0, fold_freq: 6.0, curl_shade: 0.0, internal: 0.0, layer: 0.0 }
    }
    /// Killer 2.0 PBR constructor: base_color/roughness/metallic/
    /// specular/subsurface/clearcoat (Sai's material table).
    pub fn pbr(color: Color, roughness: f32, metallic: f32, specular: f32, subsurface: f32, clearcoat: f32) -> Self {
        Self { color, shininess: (1.0 - roughness).clamp(0.05, 1.0), clearcoat, subsurface,
               emissive: Color::rgb(0.0,0.0,0.0), roughness, metallic, specular,
               normal_strength: 0.25, height: 0.15, ao: 0.35, variation: 0.15, noise_scale: 7.0, seed: 0.0, pattern: PATTERN_NONE, detail: 0.4, pore: 0.25, sss_color: color, alpha: 1.0, transmission: 0.0, ior: 1.5, iridescence: 0.0, flat_shading: false, wear: 0.0, trim: TRIM_NONE, trim_color: color, trim_repeats: 8.0, sheen: 0.0, fold_shade: 0.0, fold_freq: 6.0, curl_shade: 0.0, internal: 0.0, layer: 0.0 }
    }
    /// Named physical presets (fruit skins differ per fruit).
    pub fn preset(name: &str, color: Color) -> Self {
        // Visual Engine 4.0 sample presets (quality.rs).
        match name {
            "fruit_skin" => return Self::fruit_skin(color),
            "polished_metal" => return Self::polished_metal(color),
            "castle_stone" => return Self::castle_stone(color),
            _ => {}
        }
        let mut m = match name {
            // Fruit skin: higher roughness + real subsurface so
            // heroes read as fruit, not glossy plastic.
            "grape_skin" => Self::pbr(color, 0.44, 0.0, 0.38, 0.60, 0.28),
            "apple_skin" => Self::pbr(color, 0.54, 0.0, 0.24, 0.62, 0.08),
            "dragon_skin" => Self::pbr(color, 0.60, 0.0, 0.26, 0.58, 0.08),
            "melon_rind" => Self::pbr(color, 0.66, 0.0, 0.22, 0.52, 0.06),
            "orange_skin" => Self::pbr(color, 0.52, 0.0, 0.30, 0.42, 0.10),
            "banana_skin" => Self::pbr(color, 0.50, 0.0, 0.30, 0.40, 0.12),
            "strawberry_skin" => Self::pbr(color, 0.48, 0.0, 0.34, 0.46, 0.18),
            "stone" => Self::pbr(color, 0.82, 0.0, 0.16, 0.02, 0.0),
            "roof_tile" => Self::pbr(color, 0.62, 0.0, 0.26, 0.04, 0.22),
            "ground_rock" => Self::pbr(color, 0.88, 0.0, 0.14, 0.02, 0.0),
            "leaf" => Self::pbr(color, 0.58, 0.0, 0.28, 0.35, 0.12),
            "cloth" => Self::pbr(color, 0.88, 0.0, 0.12, 0.05, 0.0),
            "leather" => Self::pbr(color, 0.66, 0.0, 0.30, 0.05, 0.18),
            "metal" => Self::pbr(color, 0.28, 1.0, 0.90, 0.0, 0.4),
            "gold_metal" => Self::pbr(color, 0.24, 1.0, 0.95, 0.0, 0.5),
            "eye_white" => Self::pbr(color, 0.16, 0.0, 0.65, 0.30, 0.85),
            "iris" => Self::pbr(color, 0.22, 0.0, 0.60, 0.20, 0.9),
            "cornea" => Self::pbr(color, 0.05, 0.0, 0.95, 0.10, 1.0),
            "sunglass" => Self::pbr(color, 0.34, 0.05, 0.28, 0.0, 0.55),
            // Roadmap step 2 transmission presets.
            "glass" => Self::pbr(color, 0.05, 0.0, 0.95, 0.0, 1.0),
            "crystal" => Self::pbr(color, 0.08, 0.0, 0.95, 0.0, 1.0),
            "iridescent" => Self::pbr(color, 0.10, 0.0, 0.95, 0.0, 1.0),
            // Roadmap step 3 hard-surface armor presets.
            "armor" => Self::pbr(color, 0.46, 0.55, 0.55, 0.0, 0.25),
            "weathered" => Self::pbr(color, 0.52, 0.65, 0.55, 0.0, 0.25),
            // Roadmap step 5 cloth + hair presets.
            "drape" => Self::pbr(color, 0.86, 0.0, 0.14, 0.10, 0.0),
            // Fruit pass 2 rich vinyl toy: clearcoat gloss +
            // saturated clean surface, soft subsurface body.
            "vinyl" => Self::pbr(color, 0.25, 0.0, 0.66, 0.42, 0.74),
            "curls" => Self::pbr(color, 0.78, 0.0, 0.18, 0.38, 0.0),
            // HUMAN GENERATOR skin: SSS wrap + pore microdetail,
            // low clearcoat so faces read skin, not vinyl toy.
            "skin" => Self::pbr(color, 0.55, 0.0, 0.34, 0.72, 0.06),
            "hair" => Self::pbr(color, 0.58, 0.0, 0.30, 0.14, 0.18),
            // HUMAN FINISH stylized premium: metallic scratched
            // armor, woven cape, seamed suit fabric (not vinyl).
            "hero_armor" => Self::pbr(color, 0.35, 0.85, 0.72, 0.0, 0.32),
            "cape_fabric" => Self::pbr(color, 0.80, 0.0, 0.16, 0.08, 0.0),
            "suit_fabric" => Self::pbr(color, 0.62, 0.08, 0.30, 0.10, 0.12),
            _ => Self::shiny(color),
        };
        match name {
            "cloth" => { m.normal_strength=0.4; m.noise_scale=14.0; m.variation=0.12; }
            "sunglass" | "cornea" | "eye_white" => { m.normal_strength=0.0; m.height=0.0; m.variation=0.0; }
            "leaf" => { m.normal_strength=0.16; m.noise_scale=6.0; m.variation=0.09; m.sheen=0.35; }
            // Visual Quality 3.0: fruit-specific multi-scale detail.
            "apple_skin" => { m.normal_strength=0.48; m.variation=0.12; m.noise_scale=14.0;
                m.pattern=PATTERN_APPLE_SPECKLE; m.detail=0.88; m.pore=0.52;
                m.sss_color=Color::rgb(1.0,0.42,0.30); }
            "grape_skin" => { m.normal_strength=0.10; m.height=0.05; m.variation=0.06; m.noise_scale=5.5; m.ao=0.40; // Step2 clay: displacement 0.05, normal 0.40 scale, smooth 0.65
                m.pattern=PATTERN_GRAPE_BLOOM; m.detail=0.12; m.pore=0.03;
                m.sss_color=Color::rgb(0.72,0.42,1.0); }
            "dragon_skin" => { m.normal_strength=0.85; m.height=0.55; m.variation=0.18; m.noise_scale=9.0;
                m.pattern=PATTERN_DRAGON_SCALES; m.detail=0.95; m.pore=0.58;
                m.sss_color=Color::rgb(1.0,0.36,0.72); }
            "orange_skin" => { m.pattern=PATTERN_ORANGE_PORES; m.detail=0.80; m.pore=0.75;
                m.normal_strength=0.55; m.noise_scale=13.0; m.variation=0.12;
                m.sss_color=Color::rgb(1.0,0.62,0.18); }
            "banana_skin" => { m.pattern=PATTERN_BANANA_RIDGES; m.detail=0.26; m.pore=0.10;
                m.normal_strength=0.22; m.noise_scale=9.0; m.variation=0.06;
                m.sss_color=Color::rgb(1.0,0.88,0.38); }
            "strawberry_skin" => { m.pattern=PATTERN_STRAWBERRY_SEEDS; m.detail=0.48; m.pore=0.22;
                m.normal_strength=0.30; m.noise_scale=12.0; m.variation=0.07;
                m.sss_color=Color::rgb(1.0,0.34,0.42); }
            "melon_rind" => { m.pattern=PATTERN_MELON_STRIPES; m.detail=0.86; m.pore=0.20;
                m.normal_strength=0.34; m.noise_scale=9.0; m.variation=0.09;
                m.sss_color=Color::rgb(0.55,1.0,0.55); }
            // 17-warrior identity skins: diamond pineapple,
            // citrus slice face, kiwi/coconut fiber, mango blush.
            "pineapple_skin" => { m.pattern=PATTERN_PINEAPPLE_DIAMOND; m.detail=0.95; m.pore=0.45;
                m.normal_strength=0.75; m.height=0.45; m.noise_scale=10.0; m.variation=0.14;
                m.sss_color=Color::rgb(1.0,0.78,0.25); }
            "citrus_slice" => { m.pattern=PATTERN_CITRUS_SLICE; m.detail=0.95; m.pore=0.25;
                m.normal_strength=0.35; m.noise_scale=10.0; m.variation=0.08;
                m.sss_color=Color::rgb(1.0,0.66,0.22); }
            "fiber_skin" => { m.pattern=PATTERN_FIBER_FUZZ; m.detail=0.85; m.pore=0.55;
                m.normal_strength=0.65; m.height=0.35; m.noise_scale=16.0; m.variation=0.20;
                m.roughness=0.72; m.clearcoat=0.12; }
            "mango_skin" => { m.pattern=PATTERN_MANGO_BLUSH; m.detail=0.85; m.pore=0.18;
                m.normal_strength=0.30; m.noise_scale=8.0; m.variation=0.10;
                m.sss_color=Color::rgb(1.0,0.55,0.20); }
            "cherry_skin" => { m.pattern=PATTERN_APPLE_SPECKLE; m.detail=0.35; m.pore=0.15;
                m.normal_strength=0.18; m.noise_scale=12.0; m.variation=0.05; m.clearcoat=0.85;
                m.sss_color=Color::rgb(1.0,0.25,0.35); }
            "stone" => { m.pattern=PATTERN_STONE_BLOCKS; m.detail=0.85; m.pore=0.70;
                m.normal_strength=0.80; m.height=0.55; m.noise_scale=6.0; m.variation=0.30; m.ao=0.55; }
            "roof_tile" => { m.pattern=PATTERN_ROOF_TILES; m.detail=0.70; m.pore=0.40;
                m.normal_strength=0.60; m.height=0.40; m.noise_scale=7.0; m.variation=0.26; }
            "ground_rock" => { m.pattern=PATTERN_STONE_BLOCKS; m.detail=0.60; m.pore=0.65;
                m.normal_strength=0.70; m.height=0.45; m.noise_scale=4.0; m.variation=0.34; m.ao=0.60; }
            "iris" => { m.pattern=PATTERN_IRIS_RAYS; m.detail=0.80; m.pore=0.0;
                m.normal_strength=0.05; m.variation=0.30; }
            "glass" => { m.transmission=0.92; m.ior=1.50; m.iridescence=0.15; m.internal=0.35;
                m.alpha=0.88; m.normal_strength=0.0; m.variation=0.0; m.detail=0.0; }
            "crystal" => { m.transmission=0.95; m.ior=1.55; m.iridescence=0.55; m.internal=0.75;
                m.alpha=0.92; m.flat_shading=true;
                m.normal_strength=0.0; m.variation=0.0; m.detail=0.0; }
            "iridescent" => { m.transmission=0.90; m.ior=1.45; m.iridescence=1.0; m.internal=0.90;
                m.alpha=0.90; m.flat_shading=true;
                m.normal_strength=0.0; m.variation=0.0; m.detail=0.0; }
            // Painted metal armor: low noise (the old high-detail
            // noise read grassy), weathering carries the detail.
            "armor" => { m.wear=0.65; m.shininess=0.55;
                m.normal_strength=0.10; m.variation=0.05; m.detail=0.35; }
            "weathered" => { m.wear=0.85; m.shininess=0.55;
                m.normal_strength=0.12; m.variation=0.06; m.detail=0.40; }
            // Woven cloth: sheen rim + fold-valley AO, fine weave
            // noise, no plastic glare. Trim stays off until the
            // script asks (part_finish trim params).
            "drape" => { m.sheen=0.55; m.fold_shade=0.8; m.fold_freq=6.0;
                m.shininess=0.16; m.normal_strength=0.30;
                m.noise_scale=18.0; m.variation=0.08; m.detail=0.30; }
            "vinyl" => { m.shininess=0.84; m.sheen=0.14;
                m.normal_strength=0.08; m.variation=0.04;
                m.detail=0.12; m.pore=0.05; m.ao=0.28; }
            // Hair/beard curls: strand-ish sheen, grey variation
            // so clumps do not read as one grey blob.
            "curls" => { m.sheen=0.35; m.shininess=0.22;
                m.normal_strength=0.25; m.noise_scale=22.0;
                m.variation=0.20; m.detail=0.25; m.curl_shade=0.9; }
            "skin" => { m.sss_color=Color::rgb(1.0,0.42,0.30);
                m.pattern=PATTERN_SKIN_PORES;
                m.normal_strength=0.17; m.noise_scale=34.0;
                m.variation=0.06; m.detail=0.46; m.pore=0.50; m.subsurface=0.72;
                m.sheen=0.18; m.ao=0.36; m.shininess=0.34; }
            "hair" => { m.sheen=0.42; m.shininess=0.42;
                m.normal_strength=0.42; m.noise_scale=30.0;
                m.variation=0.16; m.detail=0.52; m.curl_shade=0.55; }
            "hero_armor" => { m.wear=0.42; m.shininess=0.68;
                m.normal_strength=0.16; m.variation=0.07;
                m.detail=0.48; m.pore=0.18; m.ao=0.42; }
            "cape_fabric" => { m.pattern=PATTERN_FABRIC_WEAVE;
                m.sheen=0.62; m.fold_shade=0.9; m.fold_freq=7.0;
                m.shininess=0.12; m.normal_strength=0.46;
                m.noise_scale=26.0; m.variation=0.10;
                m.detail=0.40; m.pore=0.20; }
            "suit_fabric" => { m.pattern=PATTERN_SUIT_SEAMS;
                m.sheen=0.28; m.shininess=0.36;
                m.normal_strength=0.34; m.noise_scale=24.0;
                m.variation=0.06; m.detail=0.40; m.pore=0.22;
                m.ao=0.40; }
            "plaid" => { m.pattern=PATTERN_PLAID;
                m.sheen=0.30; m.shininess=0.14; m.roughness=0.85;
                m.normal_strength=0.34; m.noise_scale=24.0;
                m.variation=0.05; m.detail=0.85; m.pore=0.18; }
            "knit" => { m.pattern=PATTERN_KNIT;
                m.sheen=0.48; m.shininess=0.08; m.roughness=0.92;
                m.normal_strength=0.55; m.noise_scale=28.0;
                m.variation=0.08; m.detail=0.80; m.pore=0.25; }
            "denim" => { m.pattern=PATTERN_DENIM;
                m.sheen=0.22; m.shininess=0.16; m.roughness=0.82;
                m.normal_strength=0.42; m.noise_scale=30.0;
                m.variation=0.10; m.detail=0.75; m.pore=0.22; }
            _ => {}
        }
        m
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    /// UV channel (0..1) for every vertex — procedural texture
    /// sampling (albedo/roughness variation) in the renderer.
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<[u32; 3]>,
}

impl Mesh {
    fn push(&mut self, p: Vec3, n: Vec3, uv: [f32; 2]) -> u32 {
        self.positions.push(p); self.normals.push(n); self.uvs.push(uv);
        self.positions.len() as u32 - 1
    }
    /// Axis-aligned bounds (frustum culling / LOD screen-size).
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut lo = Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
        let mut hi = Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        for p in &self.positions {
            lo = Vec3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
            hi = Vec3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
        }
        if self.positions.is_empty() { (Vec3::ZERO, Vec3::ZERO) } else { (lo, hi) }
    }
    pub fn uv(&self, i: usize) -> [f32; 2] { self.uvs.get(i).copied().unwrap_or([0.5, 0.5]) }

    pub fn sphere(radius: f32, segments: u32, rings: u32) -> Mesh {
        // Single pole vertices + fans (no degenerate pole triangles);
        // duplicated UV seam column so texture sampling never smears.
        let segments = segments.max(3); let rings = rings.max(2);
        let mut mesh = Mesh::default();
        mesh.push(Vec3::new(0.0, radius, 0.0), Vec3::Y, [0.5, 0.0]);
        for ring in 1..rings {
            let phi = ring as f32 / rings as f32 * std::f32::consts::PI;
            for seg in 0..=segments {
                let theta = if seg == segments { 0.0 } else { seg as f32 / segments as f32 * std::f32::consts::TAU };
                let n = Vec3::new(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin());
                mesh.push(n * radius, n, [seg as f32 / segments as f32, ring as f32 / rings as f32]);
            }
        }
        let bottom = mesh.push(Vec3::new(0.0, -radius, 0.0), Vec3::new(0.0,-1.0,0.0), [0.5, 1.0]);
        let row = |ring: u32, seg: u32| 1 + (ring - 1) * (segments + 1) + seg;
        for seg in 0..segments { mesh.indices.push([0, row(1, seg + 1), row(1, seg)]); }
        for ring in 1..rings - 1 {
            for seg in 0..segments {
                let (a, b) = (row(ring, seg), row(ring + 1, seg));
                let (a1, b1) = (row(ring, seg + 1), row(ring + 1, seg + 1));
                mesh.indices.push([a, b1, b]); mesh.indices.push([a, a1, b1]);
            }
        }
        if rings > 1 { for seg in 0..segments { mesh.indices.push([bottom, row(rings - 1, seg), row(rings - 1, seg + 1)]); } }
        mesh
    }

    pub fn box_mesh(size: Vec3) -> Mesh {
        let h = size * 0.5;
        let faces: [(Vec3, [Vec3; 4]); 6] = [
            (Vec3::new(0.0, 0.0, 1.0), [Vec3::new(-h.x, -h.y, h.z), Vec3::new(h.x, -h.y, h.z), Vec3::new(h.x, h.y, h.z), Vec3::new(-h.x, h.y, h.z)]),
            (Vec3::new(0.0, 0.0, -1.0), [Vec3::new(h.x, -h.y, -h.z), Vec3::new(-h.x, -h.y, -h.z), Vec3::new(-h.x, h.y, -h.z), Vec3::new(h.x, h.y, -h.z)]),
            (Vec3::new(1.0, 0.0, 0.0), [Vec3::new(h.x, -h.y, h.z), Vec3::new(h.x, -h.y, -h.z), Vec3::new(h.x, h.y, -h.z), Vec3::new(h.x, h.y, h.z)]),
            (Vec3::new(-1.0, 0.0, 0.0), [Vec3::new(-h.x, -h.y, -h.z), Vec3::new(-h.x, -h.y, h.z), Vec3::new(-h.x, h.y, h.z), Vec3::new(-h.x, h.y, -h.z)]),
            (Vec3::Y, [Vec3::new(-h.x, h.y, h.z), Vec3::new(h.x, h.y, h.z), Vec3::new(h.x, h.y, -h.z), Vec3::new(-h.x, h.y, -h.z)]),
            (Vec3::new(0.0, -1.0, 0.0), [Vec3::new(-h.x, -h.y, -h.z), Vec3::new(h.x, -h.y, -h.z), Vec3::new(h.x, -h.y, h.z), Vec3::new(-h.x, -h.y, h.z)]),
        ];
        let mut mesh = Mesh::default();
        for (normal, corners) in faces {
            let base = mesh.positions.len() as u32;
            for (c, uv) in corners.iter().zip([[0.0,0.0],[1.0,0.0],[1.0,1.0],[0.0,1.0]]) {
                mesh.push(*c, normal, uv);
            }
            mesh.indices.push([base, base + 1, base + 2]);
            mesh.indices.push([base, base + 2, base + 3]);
        }
        mesh
    }

    /// Chamfered box (roadmap step 3 hard-surface armor): flat
    /// inset faces, 45-degree chamfer strips on every edge and
    /// triangular corner facets — real geometry, so edges catch
    /// a highlight line like machined armor instead of the sharp
    /// primitive corner of `box_mesh` or the pillow softness of
    /// `rounded_box`. `bevel` is the chamfer width as a fraction
    /// of the smallest half-extent (0.18 default in Killer).
    /// UVs: inset faces map inside a border strip, chamfers and
    /// corners map into the strip, so face-UV weathering (edge
    /// wear) lands exactly on the chamfers.
    pub fn beveled_box(size: Vec3, bevel: f32) -> Mesh {
        let h = Vec3::new(size.x.abs() * 0.5, size.y.abs() * 0.5,
                          size.z.abs() * 0.5);
        let c = (bevel.clamp(0.02, 0.45) * h.x.min(h.y).min(h.z))
            .min(h.x * 0.9).min(h.y * 0.9).min(h.z * 0.9);
        let bu = (c / (2.0 * h.x.min(h.y).min(h.z))).clamp(0.02, 0.3);
        // Vertex for corner signs s, pulled in along every axis
        // except `axis` (the face it belongs to stays at full h).
        let vert = |s: [f32; 3], axis: usize| -> Vec3 {
            let hs = [h.x, h.y, h.z];
            let mut v = [0.0f32; 3];
            for a in 0..3 {
                v[a] = s[a] * if a == axis { hs[a] } else { hs[a] - c };
            }
            Vec3::new(v[0], v[1], v[2])
        };
        let mut mesh = Mesh::default();
        // One convex polygon, auto-oriented outward (centroid dot
        // normal), flat normal, fan triangulation.
        let poly = |mesh: &mut Mesh, pts: Vec<(Vec3, [f32; 2])>| {
            let centroid = pts.iter().fold(Vec3::ZERO, |a, p| a + p.0)
                * (1.0 / pts.len() as f32);
            let mut n = Vec3::ZERO;
            for i in 0..pts.len() {
                n = n + pts[i].0.cross(pts[(i + 1) % pts.len()].0);
            }
            let mut pts = pts;
            if n.dot(centroid) < 0.0 { pts.reverse(); n = n * -1.0; }
            let normal = n.normalize();
            let base = mesh.positions.len() as u32;
            for (p, uv) in &pts { mesh.push(*p, normal, *uv); }
            for i in 1..pts.len() - 1 {
                mesh.indices.push([base, base + i as u32, base + i as u32 + 1]);
            }
        };
        let signs = [-1.0f32, 1.0];
        // 6 inset faces.
        for axis in 0..3 {
            let (b, d) = ((axis + 1) % 3, (axis + 2) % 3);
            for &sa in &signs {
                let mut pts = Vec::new();
                for &(sb, sd) in &[(-1.0f32, -1.0f32), (1.0, -1.0),
                                   (1.0, 1.0), (-1.0, 1.0)] {
                    let mut s = [0.0f32; 3];
                    s[axis] = sa; s[b] = sb; s[d] = sd;
                    let uv = [bu + (sb * 0.5 + 0.5) * (1.0 - 2.0 * bu),
                              bu + (sd * 0.5 + 0.5) * (1.0 - 2.0 * bu)];
                    pts.push((vert(s, axis), uv));
                }
                poly(&mut mesh, pts);
            }
        }
        // 12 chamfer strips: edge between faces axis a and b,
        // running along axis e.
        for &(a, b, e) in &[(0usize, 1usize, 2usize), (0, 2, 1), (1, 2, 0)] {
            for &sa in &signs { for &sb in &signs {
                let mut pts = Vec::new();
                for &(se, axis) in &[(-1.0f32, a), (1.0, a), (1.0, b), (-1.0, b)] {
                    let mut s = [0.0f32; 3];
                    s[a] = sa; s[b] = sb; s[e] = se;
                    let u = bu + (se * 0.5 + 0.5) * (1.0 - 2.0 * bu);
                    let v = if axis == a { bu } else { 0.0 };
                    pts.push((vert(s, axis), [u, v]));
                }
                poly(&mut mesh, pts);
            } }
        }
        // 8 corner triangles.
        for &sx in &signs { for &sy in &signs { for &sz in &signs {
            let s = [sx, sy, sz];
            let pts = vec![
                (vert(s, 0), [0.0, bu]),
                (vert(s, 1), [bu, bu]),
                (vert(s, 2), [bu, 0.0]),
            ];
            poly(&mut mesh, pts);
        } } }
        mesh
    }

    /// Emerald-cut gem (Equal Pass 4): octagonal cross-section
    /// with a flat table on top, crown facets sloping out to the
    /// widest girdle, straight side facets and pavilion facets
    /// sloping in to a flat base — the silhouette a beveled box
    /// (square section) cannot give a crystal/gem character.
    /// Flat facet normals; every facet maps UV 0..1 so the
    /// renderer's UV-border facet-edge rainbow lands on every
    /// real facet boundary. A flat facet faces +Z (front).
    pub fn gem(size: Vec3) -> Mesh {
        let h = Vec3::new(size.x.abs() * 0.5, size.y.abs() * 0.5,
                          size.z.abs() * 0.5);
        // (y as fraction of half-height, ring radius scale):
        // base, pavilion girdle, crown girdle, table.
        let rings = [(-1.0f32, 0.64f32), (-0.42, 1.0),
                     (0.42, 1.0), (1.0, 0.70)];
        // Octagon vertices, rotated half a step so a flat facet
        // (not a vertex) faces +Z. Radius scaled so the flat
        // front facet sits at z = h.z * ring scale.
        let flat = (std::f32::consts::PI / 8.0).cos();
        let ring_pt = |ring: usize, k: usize| -> Vec3 {
            let (yf, rs) = rings[ring];
            let a = (k as f32 + 0.5) * std::f32::consts::PI / 4.0;
            Vec3::new(a.sin() * h.x * rs / flat, yf * h.y,
                      a.cos() * h.z * rs / flat)
        };
        let mut mesh = Mesh::default();
        // One convex polygon, auto-oriented outward, flat normal.
        let poly = |mesh: &mut Mesh, pts: Vec<(Vec3, [f32; 2])>| {
            let centroid = pts.iter().fold(Vec3::ZERO, |a, p| a + p.0)
                * (1.0 / pts.len() as f32);
            let mut n = Vec3::ZERO;
            for i in 0..pts.len() {
                n = n + pts[i].0.cross(pts[(i + 1) % pts.len()].0);
            }
            let mut pts = pts;
            if n.dot(centroid) < 0.0 { pts.reverse(); n = n * -1.0; }
            let normal = n.normalize();
            let base = mesh.positions.len() as u32;
            for (p, uv) in &pts { mesh.push(*p, normal, *uv); }
            for i in 1..pts.len() - 1 {
                mesh.indices.push([base, base + i as u32, base + i as u32 + 1]);
            }
        };
        // Side facets between consecutive rings (8 per band).
        for band in 0..rings.len() - 1 {
            for k in 0..8 {
                let k1 = (k + 1) % 8;
                poly(&mut mesh, vec![
                    (ring_pt(band, k), [0.0, 0.0]),
                    (ring_pt(band, k1), [1.0, 0.0]),
                    (ring_pt(band + 1, k1), [1.0, 1.0]),
                    (ring_pt(band + 1, k), [0.0, 1.0]),
                ]);
            }
        }
        // Table + base caps (octagon fans via poly).
        for ring in [0usize, rings.len() - 1] {
            let pts = (0..8).map(|k| {
                let p = ring_pt(ring, k);
                (p, [p.x / (2.0 * h.x) + 0.5, p.z / (2.0 * h.z) + 0.5])
            }).collect();
            poly(&mut mesh, pts);
        }
        mesh
    }

    pub fn cone(radius: f32, height: f32, segments: u32) -> Mesh {
        let mut mesh = Mesh::default();
        let apex = Vec3::new(0.0, height * 0.5, 0.0);
        for seg in 0..segments {
            let a0 = seg as f32 / segments as f32 * std::f32::consts::TAU;
            let a1 = (seg + 1) as f32 / segments as f32 * std::f32::consts::TAU;
            let p0 = Vec3::new(a0.cos() * radius, -height * 0.5, a0.sin() * radius);
            let p1 = Vec3::new(a1.cos() * radius, -height * 0.5, a1.sin() * radius);
            let slope = radius / height.max(0.001);
            let n0 = Vec3::new(a0.cos(), slope, a0.sin()).normalize();
            let n1 = Vec3::new(a1.cos(), slope, a1.sin()).normalize();
            let (u0, u1) = (seg as f32 / segments as f32, (seg + 1) as f32 / segments as f32);
            let base = mesh.positions.len() as u32;
            mesh.push(p0, n0, [u0, 1.0]); mesh.push(p1, n1, [u1, 1.0]);
            mesh.push(apex, (n0 + n1).normalize(), [(u0 + u1) * 0.5, 0.0]);
            mesh.indices.push([base, base + 1, base + 2]);
            let base = mesh.positions.len() as u32;
            mesh.push(p1, Vec3::new(0.0,-1.0,0.0), [0.5 + 0.5 * a1.cos(), 0.5 + 0.5 * a1.sin()]);
            mesh.push(p0, Vec3::new(0.0,-1.0,0.0), [0.5 + 0.5 * a0.cos(), 0.5 + 0.5 * a0.sin()]);
            mesh.push(Vec3::new(0.0, -height * 0.5, 0.0), Vec3::new(0.0,-1.0,0.0), [0.5, 0.5]);
            mesh.indices.push([base, base + 1, base + 2]);
        }
        mesh
    }

    /// Capsule along Y: cylinder with spherical caps (lathe profile).
    pub fn capsule(radius: f32, length: f32, segments: u32) -> Mesh {
        let half = length * 0.5;
        let mut profile: Vec<(f32, f32)> = Vec::new();
        let cap_steps = 6;
        for i in 0..=cap_steps {
            let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / cap_steps as f32) * std::f32::consts::FRAC_PI_2;
            profile.push((radius * a.cos(), -half + radius * a.sin()));
        }
        for i in 1..=cap_steps {
            let a = (i as f32 / cap_steps as f32) * std::f32::consts::FRAC_PI_2;
            profile.push((radius * a.cos(), half + radius * a.sin()));
        }
        let mut mesh = Mesh::default();
        let rows = profile.len();
        for (ri, (r, y)) in profile.iter().enumerate() {
            for seg in 0..=segments {
                let theta = if seg == segments { 0.0 } else { seg as f32 / segments as f32 * std::f32::consts::TAU };
                let p = Vec3::new(r * theta.cos(), *y, r * theta.sin());
                let axis_y = y.clamp(-half, half);
                let n = (p - Vec3::new(0.0, axis_y, 0.0)).normalize();
                mesh.push(p, if n.length() < 0.5 { Vec3::Y } else { n },
                          [seg as f32 / segments as f32, ri as f32 / (rows - 1) as f32]);
            }
        }
        let stride = segments + 1;
        for row in 0..rows - 1 {
            for seg in 0..segments {
                let a = (row as u32) * stride + seg;
                let (a1, b, b1) = (a + 1, a + stride, a + stride + 1);
                for tri in [[a, b, a1], [b, b1, a1]] {
                    let (p0,p1,p2) = (mesh.positions[tri[0] as usize], mesh.positions[tri[1] as usize], mesh.positions[tri[2] as usize]);
                    if (p1-p0).cross(p2-p0).length() > 1e-8 { mesh.indices.push(tri); }
                }
            }
        }
        mesh
    }

    /// Torus in XZ plane (belts, wristbands, headbands, rings).
    pub fn torus(radius: f32, tube: f32, segments: u32, sides: u32) -> Mesh {
        let mut mesh = Mesh::default();
        for i in 0..=segments {
            let a = if i == segments { 0.0 } else { i as f32 / segments as f32 * std::f32::consts::TAU };
            let center = Vec3::new(a.cos() * radius, 0.0, a.sin() * radius);
            for j in 0..=sides {
                let b = if j == sides { 0.0 } else { j as f32 / sides as f32 * std::f32::consts::TAU };
                let radial = Vec3::new(a.cos(), 0.0, a.sin());
                let n = radial * b.cos() + Vec3::Y * b.sin();
                mesh.push(center + n * tube, n.normalize(),
                          [i as f32 / segments as f32, j as f32 / sides as f32]);
            }
        }
        let stride = sides + 1;
        for i in 0..segments {
            for j in 0..sides {
                let a = i * stride + j;
                let (a1, b, b1) = (a + 1, a + stride, a + stride + 1);
                mesh.indices.push([a, b, a1]);
                mesh.indices.push([b, b1, a1]);
            }
        }
        mesh
    }

    /// Cylinder along Y (towers, staffs, pillars).
    pub fn cylinder(radius: f32, height: f32, segments: u32) -> Mesh {
        let mut mesh = Mesh::default();
        for seg in 0..segments {
            let a0 = seg as f32 / segments as f32 * std::f32::consts::TAU;
            let a1 = (seg + 1) as f32 / segments as f32 * std::f32::consts::TAU;
            let (c0, s0, c1, s1) = (a0.cos(), a0.sin(), a1.cos(), a1.sin());
            let hh = height * 0.5;
            let (u0, u1) = (seg as f32 / segments as f32, (seg + 1) as f32 / segments as f32);
            let base = mesh.positions.len() as u32;
            mesh.push(Vec3::new(c0*radius,-hh,s0*radius), Vec3::new(c0,0.0,s0), [u0,0.0]);
            mesh.push(Vec3::new(c1*radius,-hh,s1*radius), Vec3::new(c1,0.0,s1), [u1,0.0]);
            mesh.push(Vec3::new(c1*radius, hh,s1*radius), Vec3::new(c1,0.0,s1), [u1,1.0]);
            mesh.push(Vec3::new(c0*radius, hh,s0*radius), Vec3::new(c0,0.0,s0), [u0,1.0]);
            mesh.indices.push([base, base + 1, base + 2]);
            mesh.indices.push([base, base + 2, base + 3]);
            let base = mesh.positions.len() as u32;
            mesh.push(Vec3::new(0.0,hh,0.0), Vec3::Y, [0.5,0.5]);
            mesh.push(Vec3::new(c0*radius,hh,s0*radius), Vec3::Y, [0.5+0.5*c0,0.5+0.5*s0]);
            mesh.push(Vec3::new(c1*radius,hh,s1*radius), Vec3::Y, [0.5+0.5*c1,0.5+0.5*s1]);
            mesh.push(Vec3::new(0.0,-hh,0.0), Vec3::new(0.0,-1.0,0.0), [0.5,0.5]);
            mesh.push(Vec3::new(c1*radius,-hh,s1*radius), Vec3::new(0.0,-1.0,0.0), [0.5+0.5*c1,0.5+0.5*s1]);
            mesh.push(Vec3::new(c0*radius,-hh,s0*radius), Vec3::new(0.0,-1.0,0.0), [0.5+0.5*c0,0.5+0.5*s0]);
            mesh.indices.push([base, base + 1, base + 2]);
            mesh.indices.push([base + 3, base + 4, base + 5]);
        }
        mesh
    }

    /// Loop subdivision (Charles Loop 1987 — the scheme Blender's
    /// Subdivision Surface and Pixar/OpenSubdiv implement):
    /// odd (edge) vertices 3/8+3/8 endpoints + 1/8+1/8 opposite
    /// corners, even (original) vertices relaxed by valence beta,
    /// boundary edges use the 3/4+1/8+1/8 boundary rule so open
    /// sheets (capes, leaves) keep their silhouette instead of
    /// shrinking. Replaces the old midpoint+0.06-bulge hack, which
    /// inflated curved parts and never relaxed original vertices,
    /// so heroes kept a faceted/lumpy read at any level.
    /// UVs: odd = endpoint average, even = unchanged (seams stay).
    pub fn subdivided(&self, levels: u32) -> Mesh {
        let mut mesh = self.clone();
        for _ in 0..levels.min(3) {
            if mesh.indices.is_empty() || mesh.positions.is_empty() { break; }
            let n = mesh.positions.len();
            // Neighbours + opposite corners per undirected edge.
            let mut neighbours: Vec<Vec<u32>> = vec![Vec::new(); n];
            let mut edge_opp: std::collections::HashMap<(u32,u32), Vec<u32>> = Default::default();
            for tri in &mesh.indices {
                for (a, b, c) in [(tri[0],tri[1],tri[2]),(tri[1],tri[2],tri[0]),(tri[2],tri[0],tri[1])] {
                    if !neighbours[a as usize].contains(&b) { neighbours[a as usize].push(b); }
                    let key = if a < b { (a,b) } else { (b,a) };
                    edge_opp.entry(key).or_default().push(c);
                }
            }
            let is_boundary_edge = |a: u32, b: u32| {
                let key = if a < b { (a,b) } else { (b,a) };
                edge_opp.get(&key).map(|v| v.len() < 2).unwrap_or(true)
            };
            // Even vertices.
            let mut positions: Vec<Vec3> = Vec::with_capacity(n);
            for i in 0..n {
                let p = mesh.positions[i];
                let bnd: Vec<u32> = neighbours[i].iter().copied()
                    .filter(|&j| is_boundary_edge(i as u32, j)).collect();
                let pos = if bnd.len() == 2 {
                    p * 0.75 + (mesh.positions[bnd[0] as usize]
                        + mesh.positions[bnd[1] as usize]) * 0.125
                } else if neighbours[i].is_empty() {
                    p
                } else {
                    let valence = neighbours[i].len() as f32;
                    let beta = (1.0 / valence)
                        * (0.625 - (0.375 + 0.25 * (2.0 * std::f32::consts::PI / valence).cos()).powi(2));
                    let sum = neighbours[i].iter()
                        .fold(Vec3::ZERO, |acc, &j| acc + mesh.positions[j as usize]);
                    p * (1.0 - valence * beta) + sum * beta
                };
                positions.push(pos);
            }
            let mut uvs: Vec<[f32;2]> = (0..n).map(|i| mesh.uv(i)).collect();
            // Odd vertices, cached per edge.
            let mut cache: std::collections::HashMap<(u32,u32),u32> = Default::default();
            let mut odd = |a: u32, b: u32,
                           positions: &mut Vec<Vec3>, uvs: &mut Vec<[f32;2]>| -> u32 {
                let key = if a < b { (a,b) } else { (b,a) };
                if let Some(&i) = cache.get(&key) { return i; }
                let (pa, pb) = (mesh.positions[a as usize], mesh.positions[b as usize]);
                let opps = edge_opp.get(&key).cloned().unwrap_or_default();
                let pos = if opps.len() >= 2 {
                    (pa + pb) * 0.375
                        + (mesh.positions[opps[0] as usize]
                           + mesh.positions[opps[1] as usize]) * 0.125
                } else {
                    (pa + pb) * 0.5 // boundary edge: midpoint
                };
                positions.push(pos);
                let (ua, ub) = (mesh.uv(a as usize), mesh.uv(b as usize));
                uvs.push([(ua[0]+ub[0])*0.5, (ua[1]+ub[1])*0.5]);
                let idx = positions.len() as u32 - 1;
                cache.insert(key, idx);
                idx
            };
            let mut indices = Vec::with_capacity(mesh.indices.len() * 4);
            for tri in &mesh.indices {
                let (a, b, c) = (tri[0], tri[1], tri[2]);
                let ab = odd(a, b, &mut positions, &mut uvs);
                let bc = odd(b, c, &mut positions, &mut uvs);
                let ca = odd(c, a, &mut positions, &mut uvs);
                indices.push([a,ab,ca]); indices.push([ab,b,bc]);
                indices.push([ca,bc,c]); indices.push([ab,bc,ca]);
            }
            let normals = vec![Vec3::Y; positions.len()];
            mesh = Mesh { positions, normals, uvs, indices };
            mesh.recompute_smooth_normals();
        }
        mesh
    }

    /// Beveled/rounded box (costume armor, shoes): box inflated
    /// toward a sphere — soft edges, no sharp primitive corners.
    pub fn rounded_box(size: Vec3, bevel: f32) -> Mesh {
        Self::rounded_box_lod(size, bevel, 28, 20)
    }
    pub fn rounded_box_lod(size: Vec3, bevel: f32, segments: u32, rings: u32) -> Mesh {
        let mut mesh = Mesh::sphere(0.5, segments, rings);
        for p in &mut mesh.positions {
            let q = Vec3::new(p.x*2.0, p.y*2.0, p.z*2.0);
            let e = bevel.clamp(0.05, 0.9);
            let shaped = Vec3::new(
                q.x.signum() * q.x.abs().powf(1.0 - e*0.55),
                q.y.signum() * q.y.abs().powf(1.0 - e*0.55),
                q.z.signum() * q.z.abs().powf(1.0 - e*0.55),
            );
            *p = Vec3::new(shaped.x*size.x*0.5, shaped.y*size.y*0.5, shaped.z*size.z*0.5);
        }
        mesh.recompute_smooth_normals();
        for (p, n) in mesh.positions.iter().zip(mesh.normals.iter_mut()) {
            if p.dot(*n) < 0.0 { *n = *n * -1.0; }
        }
        mesh
    }

    /// Weighted smooth vertex normals from face areas.
    pub fn recompute_smooth_normals(&mut self) {
        let mut acc = vec![Vec3::ZERO; self.positions.len()];
        for tri in &self.indices {
            let (a,b,c) = (self.positions[tri[0] as usize], self.positions[tri[1] as usize], self.positions[tri[2] as usize]);
            let n = (b-a).cross(c-a);
            for &i in tri { acc[i as usize] = acc[i as usize] + n; }
        }
        for (i,n) in acc.iter().enumerate() {
            if n.length() > 1e-6 { self.normals[i] = n.normalize(); }
        }
    }

    /// PHASE 4 vertex welding: quantize positions to tolerance,
    /// merge duplicates (averaged normal/uv), drop degenerate
    /// triangles. Closes seam cracks from merged/SDF parts.
    pub fn weld(&mut self, tol: f32) {
        let tol = tol.max(1e-6);
        let mut map: std::collections::HashMap<(i64,i64,i64), u32> = Default::default();
        let (mut pos, mut nor, mut uv) = (Vec::new(), Vec::new(), Vec::new());
        let mut remap = vec![0u32; self.positions.len()];
        for i in 0..self.positions.len() {
            let q = self.positions[i];
            let key = ((q.x/tol).round() as i64,(q.y/tol).round() as i64,(q.z/tol).round() as i64);
            if let Some(&j) = map.get(&key) {
                remap[i]=j; nor[j as usize]=nor[j as usize]+self.normals[i];
            } else {
                let j=pos.len() as u32; map.insert(key,j); remap[i]=j;
                pos.push(q); nor.push(self.normals[i]); uv.push(self.uv(i));
            }
        }
        for n in &mut nor { if n.length()>1e-6 { *n=n.normalize(); } }
        let mut idx=Vec::new();
        for t in &self.indices { let a=[remap[t[0] as usize],remap[t[1] as usize],remap[t[2] as usize]];
            if a[0]!=a[1]&&a[1]!=a[2]&&a[2]!=a[0] { idx.push(a); } }
        self.positions=pos; self.normals=nor; self.uvs=uv; self.indices=idx;
    }
    /// Boundary edges (used by exactly 1 triangle) — topology metric.
    pub fn boundary_edges(&self) -> usize {
        let mut e: std::collections::HashMap<(u32,u32),u32>=Default::default();
        for t in &self.indices { for (a,b) in [(t[0],t[1]),(t[1],t[2]),(t[2],t[0])] {
            *e.entry(if a<b {(a,b)} else {(b,a)}).or_insert(0)+=1; } }
        e.values().filter(|&&c| c==1).count()
    }

    /// MESH FINISH PASS (next lever vs other engines): the gap was
    /// never missing systems, it was finish — procedural meshes read
    /// faceted/lumpy because raw vertices + fully-smoothed normals
    /// blur creases and keep noise. One reusable pass for EVERY
    /// character: weld seams, Taubin lambda/mu smoothing (volume
    /// preserving, no shrink like plain Laplacian), then
    /// crease-aware normals — faces meeting sharper than
    /// `crease_deg` keep a hard edge (armor/gi/sunglasses stay
    /// crisp) while curved skin shades smooth. amount 0..1.
    /// Returns mean vertex movement (proof it did something).
    pub fn finish(&mut self, amount: f32, crease_deg: f32) -> f32 {
        let amount = amount.clamp(0.0, 1.0);
        if amount <= 0.0 || self.indices.is_empty() { return 0.0; }
        // Skip micro parts (eyes/teeth/pupils): smoothing them
        // destroys the feature instead of finishing it.
        let (mut lo, mut hi) = (Vec3::new(f32::MAX, f32::MAX, f32::MAX),
            Vec3::new(f32::MIN, f32::MIN, f32::MIN));
        for p in &self.positions {
            lo = Vec3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
            hi = Vec3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
        }
        let diag = (hi - lo).length();
        if diag < 0.09 { return 0.0; }
        // Thin/spiky parts (leaf spikes, cape, gi panels, shades)
        // must not be smoothed away: skip when the smallest axis
        // is a sliver of the largest.
        let ext = hi - lo;
        let (mn, mx) = (ext.x.min(ext.y).min(ext.z),
            ext.x.max(ext.y).max(ext.z));
        if mn < mx * 0.32 { return 0.0; }
        self.weld(diag * 0.0015);
        let before = self.positions.clone();
        // Adjacency from triangles.
        let n = self.positions.len();
        let mut adj: Vec<Vec<u32>> = vec![Vec::new(); n];
        for t in &self.indices {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                if !adj[a as usize].contains(&b) { adj[a as usize].push(b); }
                if !adj[b as usize].contains(&a) { adj[b as usize].push(a); }
            }
        }
        // Boundary vertices move less: open rims (cape/leaf/gi hem)
        // must not curl inward.
        let mut edge_count: std::collections::HashMap<(u32, u32), u32> = Default::default();
        for t in &self.indices {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *edge_count.entry(if a < b { (a, b) } else { (b, a) }).or_insert(0) += 1;
            }
        }
        let mut boundary = vec![false; n];
        for ((a, b), c) in &edge_count {
            if *c == 1 { boundary[*a as usize] = true; boundary[*b as usize] = true; }
        }
        let iters = (2.0 + amount * 4.0).round() as usize;
        let (lambda, mu) = (0.38 * amount, -0.40 * amount);
        for _ in 0..iters {
            for factor in [lambda, mu] {
                let src = self.positions.clone();
                for i in 0..n {
                    if adj[i].is_empty() { continue; }
                    let mut avg = Vec3::ZERO;
                    for &j in &adj[i] { avg = avg + src[j as usize]; }
                    avg = avg * (1.0 / adj[i].len() as f32);
                    let w = if boundary[i] { factor * 0.25 } else { factor };
                    self.positions[i] = src[i] + (avg - src[i]) * w;
                }
            }
        }
        self.crease_normals(crease_deg);
        let moved: f32 = before.iter().zip(&self.positions)
            .map(|(a, b)| (*b - *a).length()).sum::<f32>()
            / n.max(1) as f32;
        moved
    }

    /// DRAPE + TAPER (Planning P2 heroes lever): vest/armor/
    /// strap/beard/cape slabs read as flat boards because their
    /// mesh is a scaled sphere/box. One reusable pass for every
    /// character: wrap the panel around the torso (edges curve
    /// back in -z), taper it narrower toward the hem, and add a
    /// soft fold wave that grows toward the hem. amount 0..1;
    /// 0 is an exact no-op. Returns mean vertex movement.
    pub fn drape_taper(&mut self, amount: f32) -> f32 {
        let amount = amount.clamp(0.0, 1.0);
        if amount <= 0.0 || self.positions.is_empty() { return 0.0; }
        let (lo, hi) = self.bounds();
        let ext = hi - lo;
        if ext.y < 1e-5 { return 0.0; }
        let cx = (lo.x + hi.x) * 0.5;
        let half_w = (ext.x * 0.5).max(1e-5);
        let before = self.positions.clone();
        for p in &mut self.positions {
            // yn: 0 at hem, 1 at top.
            let yn = ((p.y - lo.y) / ext.y).clamp(0.0, 1.0);
            let hem = 1.0 - yn;
            // Taper: hem narrower than shoulders.
            let taper = 1.0 - amount * 0.34 * hem * hem;
            p.x = cx + (p.x - cx) * taper;
            // Wrap: side edges curve back around the torso.
            let u = ((p.x - cx) / half_w).clamp(-1.2, 1.2);
            p.z -= amount * 0.42 * half_w * u * u;
            // Fold wave, stronger at the free hem.
            p.z += amount * 0.05 * half_w
                * (u * 9.0).sin() * hem;
            // Hem lifts slightly at the sides (cloth, not board).
            p.y += amount * 0.06 * ext.y * u * u * hem;
        }
        self.crease_normals(55.0);
        before.iter().zip(&self.positions)
            .map(|(a, b)| (*b - *a).length()).sum::<f32>()
            / self.positions.len().max(1) as f32
    }

    /// SILHOUETTE TAPER (Planning P2): sphere bodies read as
    /// balls; reference warriors taper toward the waist/hem and
    /// slightly toward the crown. Narrows x/z below centre
    /// (strong) and above centre (gentle), amount 0..1.
    /// Returns mean vertex movement; 0 is an exact no-op.
    pub fn silhouette_taper(&mut self, amount: f32) -> f32 {
        let amount = amount.clamp(0.0, 1.0);
        if amount <= 0.0 || self.positions.is_empty() { return 0.0; }
        let (lo, hi) = self.bounds();
        let ext = hi - lo;
        if ext.y < 1e-5 { return 0.0; }
        let c = Vec3::new((lo.x + hi.x) * 0.5,
                          (lo.y + hi.y) * 0.5,
                          (lo.z + hi.z) * 0.5);
        let before = self.positions.clone();
        for p in &mut self.positions {
            let yn = ((p.y - lo.y) / ext.y).clamp(0.0, 1.0);
            // Below centre: waist taper. Above: crown taper.
            let below = (0.5 - yn).max(0.0) * 2.0;
            let above = (yn - 0.62).max(0.0) / 0.38;
            let f = 1.0 - amount * (0.30 * below * below
                                    + 0.14 * above * above);
            p.x = c.x + (p.x - c.x) * f;
            p.z = c.z + (p.z - c.z) * f;
        }
        self.crease_normals(55.0);
        before.iter().zip(&self.positions)
            .map(|(a, b)| (*b - *a).length()).sum::<f32>()
            / self.positions.len().max(1) as f32
    }

    /// SILHOUETTE PROFILE: per-character body outline from five
    /// width factors (hem, waist, chest, shoulder, crown),
    /// smoothstep-interpolated along height, applied to x/z.
    /// This is how a pineapple oval, kiwi squat round, cherry
    /// bottom-point, coconut egg, mango pear and orange disc
    /// stop sharing one sphere silhouette. Factors clamp to
    /// the studio scale clamp [0.70, 1.30]; all-1.0 is a no-op.
    /// Returns mean vertex movement.
    pub fn silhouette_profile(&mut self, widths: [f32; 5]) -> f32 {
        if self.positions.is_empty()
            || widths.iter().all(|w| (*w - 1.0).abs() < 1e-6) {
            return 0.0;
        }
        let w: [f32; 5] = widths.map(|v| v.clamp(0.70, 1.30));
        let (lo, hi) = self.bounds();
        let ext = hi - lo;
        if ext.y < 1e-5 { return 0.0; }
        let c = Vec3::new((lo.x + hi.x) * 0.5,
                          (lo.y + hi.y) * 0.5,
                          (lo.z + hi.z) * 0.5);
        let before = self.positions.clone();
        for p in &mut self.positions {
            let yn = ((p.y - lo.y) / ext.y).clamp(0.0, 1.0);
            // Control heights: hem .0 waist .28 chest .52
            // shoulder .76 crown 1.0, smoothstep between.
            let stops = [0.0f32, 0.28, 0.52, 0.76, 1.0];
            let mut f = w[4];
            for i in 0..4 {
                if yn <= stops[i + 1] {
                    let t = ((yn - stops[i])
                        / (stops[i + 1] - stops[i])).clamp(0.0, 1.0);
                    let s = t * t * (3.0 - 2.0 * t);
                    f = w[i] + (w[i + 1] - w[i]) * s;
                    break;
                }
            }
            p.x = c.x + (p.x - c.x) * f;
            p.z = c.z + (p.z - c.z) * f;
        }
        self.crease_normals(55.0);
        before.iter().zip(&self.positions)
            .map(|(a, b)| (*b - *a).length()).sum::<f32>()
            / self.positions.len().max(1) as f32
    }

    /// Smooth normals that respect creases: corners at one position
    /// are split into groups whose face normals agree within
    /// `crease_deg`; each group gets its own averaged normal.
    pub fn crease_normals(&mut self, crease_deg: f32) {
        let cos_limit = crease_deg.clamp(1.0, 179.0).to_radians().cos();
        // Face normals (area weighted).
        let face_n: Vec<Vec3> = self.indices.iter().map(|t| {
            let (a, b, c) = (self.positions[t[0] as usize],
                self.positions[t[1] as usize], self.positions[t[2] as usize]);
            (b - a).cross(c - a)
        }).collect();
        // Group corners per vertex.
        let mut groups: Vec<Vec<(Vec3, u32)>> = vec![Vec::new(); self.positions.len()];
        let mut corner_group = vec![[0u32; 3]; self.indices.len()];
        for (fi, t) in self.indices.iter().enumerate() {
            for (ci, &vi) in t.iter().enumerate() {
                let fnorm = face_n[fi].normalize();
                let g = &mut groups[vi as usize];
                let found = g.iter().position(|(acc, _)| {
                    acc.normalize().dot(fnorm) >= cos_limit
                });
                corner_group[fi][ci] = match found {
                    Some(gi) => { g[gi].0 = g[gi].0 + face_n[fi]; gi as u32 }
                    None => { g.push((face_n[fi], 0)); (g.len() - 1) as u32 }
                };
            }
        }
        // Emit split vertices: one per (vertex, group).
        let (mut pos, mut nor, mut uv) = (Vec::new(), Vec::new(), Vec::new());
        let mut remap: Vec<Vec<u32>> = vec![Vec::new(); self.positions.len()];
        for (vi, g) in groups.iter().enumerate() {
            if g.is_empty() {
                remap[vi].push(pos.len() as u32);
                pos.push(self.positions[vi]);
                nor.push(self.normals.get(vi).copied().unwrap_or(Vec3::Y));
                uv.push(self.uv(vi));
                continue;
            }
            for (acc, _) in g {
                remap[vi].push(pos.len() as u32);
                pos.push(self.positions[vi]);
                nor.push(if acc.length() > 1e-6 { acc.normalize() } else { Vec3::Y });
                uv.push(self.uv(vi));
            }
        }
        let mut idx = Vec::with_capacity(self.indices.len());
        for (fi, t) in self.indices.iter().enumerate() {
            idx.push([
                remap[t[0] as usize][corner_group[fi][0] as usize],
                remap[t[1] as usize][corner_group[fi][1] as usize],
                remap[t[2] as usize][corner_group[fi][2] as usize],
            ]);
        }
        self.positions = pos; self.normals = nor; self.uvs = uv; self.indices = idx;
    }
    /// Sculpted smooth-union mesh (heroes quality jump): ellipsoid
    /// blobs fused with polynomial smooth-min SDF, polygonized by
    /// marching tetrahedra. Overlapping muscle masses become ONE
    /// continuous sculpted surface — no sphere-intersection creases,
    /// no balloon segments. Normals from the SDF gradient (true
    /// smooth shading), UVs spherical around Y so fruit patterns
    /// (rind stripes) wrap like on a sphere.
    /// blobs: (center, radii). smooth: smin blend radius.
    pub fn sdf_blobs(blobs: &[(Vec3, Vec3)], smooth: f32, resolution: u32) -> Mesh {
        // Legacy cube grid, byte-identical for existing sculpt
        // content (fruit heroes regression gate).
        Self::sdf_blobs_grid(blobs, smooth,
            Some(resolution.clamp(12, 64) as usize), 0.0)
    }

    /// SDF smooth-union with an explicit near-cubic cell size
    /// (anisotropic grid: a long thin limb does not pay for a
    /// cube of samples — Phase 1 continuous mesh).
    pub fn sdf_blobs_cell(blobs: &[(Vec3, Vec3)], smooth: f32, cell: f32) -> Mesh {
        Self::sdf_blobs_grid(blobs, smooth, None, cell)
    }

    fn sdf_blobs_grid(blobs: &[(Vec3, Vec3)], smooth: f32,
                      cube: Option<usize>, cell: f32) -> Mesh {
        if blobs.is_empty() { return Mesh::default(); }
        let sdf = |p: Vec3| -> f32 {
            let mut d = f32::INFINITY;
            for &(c, r) in blobs {
                let q = p - c;
                let k0 = Vec3::new(q.x / r.x, q.y / r.y, q.z / r.z).length();
                let k1 = Vec3::new(q.x / (r.x * r.x), q.y / (r.y * r.y),
                                   q.z / (r.z * r.z)).length();
                let e = if k1 > 1e-6 { k0 * (k0 - 1.0) / k1 } else { -r.x.min(r.y).min(r.z) };
                // Polynomial smooth-min: fillet where masses merge.
                let k = smooth.max(0.001);
                let h = (0.5 + 0.5 * (d - e) / k).clamp(0.0, 1.0);
                d = if d.is_infinite() { e }
                    else { e * h + d * (1.0 - h) - k * h * (1.0 - h) };
            }
            d
        };
        let pad = smooth + 0.06;
        let (mut lo, mut hi) = (Vec3::new(1e9, 1e9, 1e9), Vec3::new(-1e9, -1e9, -1e9));
        for &(c, r) in blobs {
            lo = Vec3::new(lo.x.min(c.x - r.x), lo.y.min(c.y - r.y), lo.z.min(c.z - r.z));
            hi = Vec3::new(hi.x.max(c.x + r.x), hi.y.max(c.y + r.y), hi.z.max(c.z + r.z));
        }
        lo = lo - Vec3::new(pad, pad, pad);
        hi = hi + Vec3::new(pad, pad, pad);
        let (nx, ny, nz) = match cube {
            Some(n) => (n, n, n),
            None => {
                let cell = cell.clamp(0.004, 0.25);
                let dims = |a: f32, b: f32|
                    (((b - a) / cell).ceil() as usize).clamp(8, 110);
                (dims(lo.x, hi.x), dims(lo.y, hi.y), dims(lo.z, hi.z))
            }
        };
        // PHASE 4 isotropic grid: cubic cells (KHUMAN lesson —
        // stretched cells lose fingers/face detail unevenly).
        if cube.is_none() {
            let cell = cell.clamp(0.004, 0.25);
            hi = Vec3::new(lo.x + nx as f32 * cell,
                           lo.y + ny as f32 * cell,
                           lo.z + nz as f32 * cell);
        }
        let step = Vec3::new((hi.x - lo.x) / nx as f32, (hi.y - lo.y) / ny as f32,
                             (hi.z - lo.z) / nz as f32);
        let gp = |i: usize, j: usize, k: usize| Vec3::new(
            lo.x + step.x * i as f32, lo.y + step.y * j as f32, lo.z + step.z * k as f32);
        // Cache SDF on the grid once.
        let mut vals = vec![0f32; (nx + 1) * (ny + 1) * (nz + 1)];
        for k in 0..=nz { for j in 0..=ny { for i in 0..=nx {
            vals[(k * (ny + 1) + j) * (nx + 1) + i] = sdf(gp(i, j, k));
        }}}
        let val = |i: usize, j: usize, k: usize| vals[(k * (ny + 1) + j) * (nx + 1) + i];
        let mut mesh = Mesh::default();
        // Vertex dedup by grid-edge key so the surface is watertight
        // and smooth normals shade continuously.
        let mut cache: std::collections::HashMap<(u32, u32), u32> = Default::default();
        let gid = |i: usize, j: usize, k: usize| ((k * (ny + 1) + j) * (nx + 1) + i) as u32;
        let mut vert = |mesh: &mut Mesh, a: (usize, usize, usize), b: (usize, usize, usize)| -> u32 {
            let (ga, gb) = (gid(a.0, a.1, a.2), gid(b.0, b.1, b.2));
            let key = if ga < gb { (ga, gb) } else { (gb, ga) };
            if let Some(&idx) = cache.get(&key) { return idx; }
            let (va, vb) = (val(a.0, a.1, a.2), val(b.0, b.1, b.2));
            let t = if (va - vb).abs() > 1e-9 { va / (va - vb) } else { 0.5 };
            let p = gp(a.0, a.1, a.2) + (gp(b.0, b.1, b.2) - gp(a.0, a.1, a.2)) * t.clamp(0.0, 1.0);
            // Gradient normal (central differences on the SDF).
            let e = 0.012;
            let nrm = Vec3::new(
                sdf(p + Vec3::new(e, 0.0, 0.0)) - sdf(p - Vec3::new(e, 0.0, 0.0)),
                sdf(p + Vec3::new(0.0, e, 0.0)) - sdf(p - Vec3::new(0.0, e, 0.0)),
                sdf(p + Vec3::new(0.0, 0.0, e)) - sdf(p - Vec3::new(0.0, 0.0, e)),
            ).normalize();
            let u = 0.5 + p.z.atan2(p.x) / std::f32::consts::TAU;
            let v = ((p.y - lo.y) / (hi.y - lo.y).max(1e-6)).clamp(0.0, 1.0);
            let idx = mesh.push(p, nrm, [u, 1.0 - v]);
            cache.insert(key, idx);
            idx
        };
        // Marching tetrahedra: 6 tets per cell around main diagonal.
        const CORNERS: [(usize, usize, usize); 8] = [
            (0,0,0),(1,0,0),(1,1,0),(0,1,0),(0,0,1),(1,0,1),(1,1,1),(0,1,1)];
        const TETS: [[usize; 4]; 6] = [
            [0,1,2,6],[0,2,3,6],[0,3,7,6],[0,7,4,6],[0,4,5,6],[0,5,1,6]];
        for k in 0..nz { for j in 0..ny { for i in 0..nx {
            let corner = |c: usize| (i + CORNERS[c].0, j + CORNERS[c].1, k + CORNERS[c].2);
            for tet in &TETS {
                let pts: Vec<(usize, usize, usize)> = tet.iter().map(|&c| corner(c)).collect();
                let inside: Vec<usize> = (0..4)
                    .filter(|&m| val(pts[m].0, pts[m].1, pts[m].2) < 0.0).collect();
                let outside: Vec<usize> = (0..4)
                    .filter(|&m| val(pts[m].0, pts[m].1, pts[m].2) >= 0.0).collect();
                let tri = |mesh: &mut Mesh, a: u32, b: u32, c: u32| {
                    // Orient outward using stored gradient normals.
                    let (pa, pb, pc) = (mesh.positions[a as usize],
                                        mesh.positions[b as usize],
                                        mesh.positions[c as usize]);
                    let face = (pb - pa).cross(pc - pa);
                    if face.length() < 1e-9 { return; }
                    if face.dot(mesh.normals[a as usize]) < 0.0 {
                        mesh.indices.push([a, c, b]);
                    } else { mesh.indices.push([a, b, c]); }
                };
                match inside.len() {
                    1 => {
                        let a = inside[0];
                        let v: Vec<u32> = outside.iter()
                            .map(|&o| vert(&mut mesh, pts[a], pts[o])).collect();
                        tri(&mut mesh, v[0], v[1], v[2]);
                    }
                    3 => {
                        let a = outside[0];
                        let v: Vec<u32> = inside.iter()
                            .map(|&o| vert(&mut mesh, pts[a], pts[o])).collect();
                        tri(&mut mesh, v[0], v[1], v[2]);
                    }
                    2 => {
                        let (a, b) = (inside[0], inside[1]);
                        let (c, d) = (outside[0], outside[1]);
                        let ac = vert(&mut mesh, pts[a], pts[c]);
                        let ad = vert(&mut mesh, pts[a], pts[d]);
                        let bc = vert(&mut mesh, pts[b], pts[c]);
                        let bd = vert(&mut mesh, pts[b], pts[d]);
                        tri(&mut mesh, ac, bc, bd);
                        tri(&mut mesh, ac, bd, ad);
                    }
                    _ => {}
                }
            }
        }}}
        if cube.is_none() { mesh.weld(cell.clamp(0.004,0.25) * 0.35); }
        mesh
    }

    /// Flat disc in XZ plane (ground / shadow catcher look).
    pub fn disc(radius: f32, segments: u32) -> Mesh {
        let mut mesh = Mesh::default();
        mesh.push(Vec3::ZERO, Vec3::Y, [0.5, 0.5]);
        for seg in 0..=segments {
            let a = if seg == segments { 0.0 } else { seg as f32 / segments as f32 * std::f32::consts::TAU };
            mesh.push(Vec3::new(a.cos() * radius, 0.0, a.sin() * radius), Vec3::Y,
                      [0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin()]);
        }
        for seg in 0..segments {
            mesh.indices.push([0, seg + 2, seg + 1]);
        }
        mesh
    }

    /// Cloth drape panel (roadmap step 5): a parametric folded
    /// sheet — width x height in XY, fold waves displacing +Z,
    /// with real hem thickness (front + back + edge strips) so
    /// the silhouette reads as cloth, not a paper plane. Folds
    /// deepen toward the free (bottom, v=1) edge and the bottom
    /// hem scallops with the fold phase, like hanging fabric.
    /// This is authored folds, not cloth simulation: the wave
    /// is fixed in the geometry and follows the part transform.
    /// UVs: u across (fold phase = u * folds), v top(0)->bottom(1)
    /// so trim bands land on the hem. Normals are analytic from
    /// the fold derivative, so crests/valleys shade smoothly.
    pub fn drape(width: f32, height: f32, folds: f32, depth: f32) -> Mesh {
        let folds = folds.clamp(1.0, 24.0);
        let depth = depth.clamp(0.0, 0.6);
        let cols = ((folds * 10.0) as u32).clamp(24, 160);
        let rows = 14u32;
        let thick = 0.035 * width.min(height).max(0.2);
        // Fold surface point + analytic normal at (u, v).
        let surf = |u: f32, v: f32| -> (Vec3, Vec3) {
            let phase = u * folds * std::f32::consts::TAU;
            // Folds grow toward the free edge; slight phase drift
            // down the panel so folds lean instead of ruling lines.
            let amp = depth * width * (0.35 + 0.65 * v);
            let z = phase.sin() * amp
                + (phase * 0.5 + v * 2.2).sin() * amp * 0.22;
            let scallop = (phase.cos() * 0.5 + 0.5) * 0.020 * height
                * v * v;
            let x = (u - 0.5) * width;
            let y = (0.5 - v) * height + scallop;
            // dz/dx for the normal (dominant fold term).
            let dzdx = phase.cos() * folds * std::f32::consts::TAU
                * amp / width.max(1e-6);
            let n = Vec3::new(-dzdx, 0.12 * v, 1.0).normalize();
            (Vec3::new(x, y, z), n)
        };
        let mut mesh = Mesh::default();
        // Front (+Z) and back (-Z, offset along -normal) grids.
        let mut grids: Vec<Vec<u32>> = Vec::new();
        for side in 0..2 {
            let mut grid = Vec::new();
            for r in 0..=rows {
                let v = r as f32 / rows as f32;
                for c in 0..=cols {
                    let u = c as f32 / cols as f32;
                    let (p, n) = surf(u, v);
                    let (p, n) = if side == 0 { (p, n) }
                        else { (p - n * thick, n * -1.0) };
                    grid.push(mesh.push(p, n, [u, v]));
                }
            }
            grids.push(grid);
        }
        let at = |grid: &Vec<u32>, r: u32, c: u32|
            grid[(r * (cols + 1) + c) as usize];
        for side in 0..2 {
            let g = &grids[side];
            for r in 0..rows { for c in 0..cols {
                let (a, b) = (at(g, r, c), at(g, r, c + 1));
                let (d, e) = (at(g, r + 1, c), at(g, r + 1, c + 1));
                if side == 0 {
                    mesh.indices.push([a, d, b]);
                    mesh.indices.push([b, d, e]);
                } else {
                    mesh.indices.push([a, b, d]);
                    mesh.indices.push([b, e, d]);
                }
            } }
        }
        // Hem edge strips joining front/back around the border.
        let (f, b) = (&grids[0], &grids[1]);
        let strip = |mesh: &mut Mesh, fa: u32, fb: u32,
                         ba: u32, bb: u32| {
            mesh.indices.push([fa, fb, ba]);
            mesh.indices.push([fb, bb, ba]);
        };
        for c in 0..cols {
            strip(&mut mesh, at(f, 0, c), at(f, 0, c + 1),
                  at(b, 0, c), at(b, 0, c + 1));
            strip(&mut mesh, at(f, rows, c + 1), at(f, rows, c),
                  at(b, rows, c + 1), at(b, rows, c));
        }
        for r in 0..rows {
            strip(&mut mesh, at(f, r + 1, 0), at(f, r, 0),
                  at(b, r + 1, 0), at(b, r, 0));
            strip(&mut mesh, at(f, r, cols), at(f, r + 1, cols),
                  at(b, r, cols), at(b, r + 1, cols));
        }
        mesh
    }

    /// Spiral curl clump (roadmap step 5 hair/beard, tightened
    /// in equal pass 3): a thin tube wound along a helix around
    /// +Y like a sculpted Greek ringlet — more turns, thinner
    /// tube and a flatter coil than the step-5 rope, so when
    /// hero.curls faces the axis outward each clump reads as a
    /// spiral disc with a visible groove between windings.
    /// UV u runs 0..turns along the strand (phase for groove
    /// shading), v around the tube (0 = outer crest, 0.5 =
    /// inner groove side, 0.75 = underside).
    /// `radius` = clump radius, `turns` = helix windings.
    pub fn curl(radius: f32, turns: f32) -> Mesh {
        let turns = turns.clamp(0.5, 5.0);
        let steps = (turns * 26.0).ceil() as u32;
        let sides = 10u32;
        let coil_r = radius * 0.71;
        let tube = radius * 0.29;
        let mut mesh = Mesh::default();
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let ang = t * turns * std::f32::consts::TAU;
            // Helix descends as it winds; ends tuck toward axis.
            // max(0): sin(pi) is slightly negative in f32 and
            // powf(negative) is NaN — that NaN vertex rasterized
            // as black squares under every curl.
            let taper = (t * std::f32::consts::PI).sin().max(0.0).powf(0.5);
            let center = Vec3::new(
                ang.cos() * coil_r * (0.30 + 0.70 * taper),
                (0.5 - t) * radius * 0.92,
                ang.sin() * coil_r * (0.30 + 0.70 * taper));
            let radial = Vec3::new(ang.cos(), 0.0, ang.sin());
            // Ends taper nearly shut (open rings read as
            // black holes; a cap fan winds wrong on the
            // tilted ring plane).
            let tr = tube * (0.06 + 0.94 * taper);
            for j in 0..=sides {
                let b = if j == sides { 0.0 }
                    else { j as f32 / sides as f32 * std::f32::consts::TAU };
                let n = (radial * b.cos() + Vec3::Y * b.sin()).normalize();
                mesh.push(center + n * tr, n,
                          [t * turns, j as f32 / sides as f32]);
            }
        }
        let stride = sides + 1;
        for i in 0..steps { for j in 0..sides {
            let a = i * stride + j;
            let (a1, b, b1) = (a + 1, a + stride, a + stride + 1);
            // Helix descends as it winds: opposite orientation
            // to torus, so winding flips to stay outward.
            mesh.indices.push([a, a1, b]);
            mesh.indices.push([b, a1, b1]);
        } }
        // Small flattened core filling the coil interior so the
        // ringlet reads solid without plugging the groove.
        let core = Mesh::sphere(radius * 0.40, 14, 10);
        mesh.merge(&core, Vec3::ZERO, Vec3::new(1.0, 0.85, 1.0));
        mesh
    }


    /// Fruit pass 2 lathe profile mesh: radius factor control
    /// points (t bottom->top, factor) with smoothstep blends,
    /// optional spine bend toward +X near the top and angular
    /// ridge modulation (banana facets). UV u around, v top=0.
    fn profile_lathe(height: f32, rx: f32, rz: f32,
                     points: &[(f32, f32)], bend: f32,
                     ridges: f32) -> Mesh {
        let rows = 56u32; let segs = 64u32; // smoothness 1.0 subdivision
        let factor = |t: f32| -> f32 {
            if t <= points[0].0 { return points[0].1; }
            for w in points.windows(2) {
                if t <= w[1].0 {
                    let u = ((t - w[0].0) / (w[1].0 - w[0].0).max(1e-6))
                        .clamp(0.0, 1.0);
                    let sm = u * u * (3.0 - 2.0 * u);
                    return w[0].1 + (w[1].1 - w[0].1) * sm;
                }
            }
            points[points.len() - 1].1
        };
        let mut mesh = Mesh::default();
        // Bottom pole (spine at t=0).
        mesh.push(Vec3::new(0.0, -height * 0.5, 0.0),
                  Vec3::new(0.0, -1.0, 0.0), [0.5, 1.0]);
        for row in 1..rows {
            let t = row as f32 / rows as f32;
            let f = factor(t);
            let spine_x = bend * height * t.powf(2.4);
            let y = (t - 0.5) * height;
            // Profile slope for the normal's y component.
            let slope = (factor((t + 0.02).min(1.0))
                - factor((t - 0.02).max(0.0))) * rx / (0.04 * height);
            for seg in 0..=segs {
                let a = if seg == segs { 0.0 }
                    else { seg as f32 / segs as f32 * std::f32::consts::TAU };
                let ridge = 1.0 + ridges * (5.0 * a).cos();
                let (ca, sa) = (a.cos(), a.sin());
                let pos = Vec3::new(
                    spine_x + ca * rx * f * ridge, y,
                    sa * rz * f * ridge);
                let n = Vec3::new(ca / rx.max(1e-6), -slope,
                                  sa / rz.max(1e-6)).normalize();
                mesh.push(pos, n, [seg as f32 / segs as f32, 1.0 - t]);
            }
        }
        let top = mesh.push(
            Vec3::new(bend * height, height * 0.5, 0.0),
            Vec3::Y, [0.5, 0.0]);
        let stride = segs + 1;
        for seg in 0..segs {
            mesh.indices.push([0, 1 + seg, 1 + seg + 1]);
        }
        for row in 0..rows - 2 {
            let base = 1 + row * stride;
            for seg in 0..segs {
                let (a, b) = (base + seg, base + seg + 1);
                let (c, d) = (a + stride, b + stride);
                mesh.indices.push([a, c, b]);
                mesh.indices.push([b, c, d]);
            }
        }
        let last = 1 + (rows - 2) * stride;
        for seg in 0..segs {
            mesh.indices.push([last + seg, top, last + seg + 1]);
        }
        mesh
    }

    /// Curved tapered fruit body (banana): spine bends toward
    /// +X at the tip, radius swells mid-body and tapers to a
    /// near point at both ends, five soft longitudinal ridges.
    /// `size` is the body height; scale x/z for width/depth.
    pub fn curved(size: f32) -> Mesh {
        // Match14 user profile (radius,y): (0,1.00) tip,
        // (0.32,0.88), (0.48,0.62) band, (0.55,0.30) belly,
        // (0.50,0.05), (0.28,-0.08) round bottom. Normalized
        // to belly=1.0, t bottom->top; bend 0.18.
        let mut mesh = Self::profile_lathe(size, size * 0.36, size * 0.31,
            &[(0.0, 0.51), (0.12, 0.91), (0.35, 1.0),
              (0.65, 0.87), (0.89, 0.66), (1.0, 0.42)],
            0.18, 0.003);
        // Tip shape 2027-01-02 (user-approved tip fix): the old
        // compression left a squat blob above the headband. The
        // original tip is a tall curved taper leaning +X, ending
        // in a small flat stem seat. Above the band, taper the
        // radius hard toward the end, keep more height, and bend
        // the spine sideways so the tip reads as banana, not blob.
        // Reusable: any curved fruit body gets the same tip.
        let band_y = size * 0.17;
        for pos in mesh.positions.iter_mut() {
            if pos.y > band_y {
                let dy = pos.y - band_y;
                let u = (dy / (size * 0.33)).clamp(0.0, 1.0);
                let spine = 0.18 * size * ((pos.y / size) + 0.5).powf(2.4);
                // Taper stops near the end and the last stretch
                // compresses vertically: a blunt flat stem seat,
                // not a flame point (original end is cut flat).
                let taper = 1.0 - 0.58 * u.min(0.85).powf(0.9);
                pos.x = spine + (pos.x - spine) * taper
                    + dy * (0.12 + 0.16 * u);
                pos.z *= taper;
                let dy_eff = if u <= 0.8 { dy }
                    else { size * 0.33 * (0.8 + 0.35 * (u - 0.8)) };
                pos.y = band_y - size * 0.01 + dy_eff * 0.80;
            }
        }
        mesh
    }

    /// Teardrop fruit body (strawberry): round wide top,
    /// tapering to a soft point at the bottom. `size` is the
    /// body height; scale x/z for width/depth.
    pub fn teardrop(size: f32) -> Mesh {
        Self::profile_lathe(size, size * 0.50, size * 0.45,
            &[(0.0, 0.06), (0.08, 0.42), (0.22, 0.74), (0.42, 0.98), // match15 taper kindha sannam
              (0.62, 1.02), (0.80, 0.98), (0.92, 0.74), (0.97, 0.48), (1.0, 0.16)], // step1 top_roundness dome, clamp 0.10
            0.0, 0.0) // roundness 0.85 profile
    }

    /// Natural fruit cluster (grapes): `count` spheres of
    /// varying size scattered deterministically (seeded hash,
    /// golden-angle directions) inside a bunch volume that is
    /// wider at the top and narrows toward the bottom — no
    /// square grid. Merged into one part; per-fruit UV offset
    /// so surface variation differs per grape.
    pub fn cluster(count: u32, radius: f32, rx: f32, ry: f32,
                   seed: f32) -> Mesh {
        let mut mesh = Mesh::default();
        let hash = |i: u32, k: f32| -> f32 {
            ((i as f32 + 1.0) * (0.618_034 + k * 0.381_966)
                + seed * 0.173).fract()
        };
        for i in 0..count {
            // Stratified height (top->bottom) + golden angle.
            let t = (i as f32 + 0.5) / count.max(1) as f32;
            let y = ry * (1.0 - 2.0 * t);
            // Clay fix: body.top_width 0.92, bottom_width
            // 0.62 — top row no longer two giant balls.
            let width = 0.60 + 0.32 * (1.0 - t); // bottom_width 0.60
            let ang = i as f32 * 2.399_963 + seed;
            let row = [0.50f32, 0.78, 1.0][(i % 3) as usize];
            let radial = row * (0.76 + 0.24 * hash(i, 1.0)); // grape.spacing 0.70
            let pos = Vec3::new(
                ang.cos() * rx * width * radial
                    + (hash(i, 2.0) - 0.5) * radius * 0.5,
                y + (hash(i, 3.0) - 0.5) * radius * 0.6,
                ang.sin() * rx * 0.80 * width * radial
                    + (hash(i, 4.0) - 0.5) * radius * 0.5);
            // grape_top.scale 0.85: top grapes smaller than
            // the belly row, not bigger.
            // grape_top 0.90 / mid 0.95 / bottom 0.82:
            // kindha ball lu potta la undakudadhu.
            let row_scale = if t < 0.5 { 0.90 + 0.04 * t }
                else { 0.92 - 0.36 * (t - 0.5) }; // bottom 0.78 visual (hash valla 0.74), mid 0.92
            let r = radius * (0.88 + 0.28 * hash(i, 5.0)) * row_scale; // spacing 0.70 tight
            let mut grape = Mesh::sphere(r, 30, 22); // Step2 grape.roundness 1.0
            for uv in grape.uvs.iter_mut() { uv[0] += i as f32 * 3.0; }
            mesh.merge(&grape, pos, Vec3::ONE);
        }
        mesh
    }

    /// FORM SYSTEM smooth tapered limb (one lever for every
    /// character): a single tube along a quadratic-bezier spine
    /// with a muscle profile — deltoid/bicep bulge, elbow dip,
    /// forearm bulge, wrist taper — so arms/legs read as one
    /// sculpted form, never segmented spheres. Origin at the
    /// shoulder/hip, spine runs down -Y; `bend` (signed, -1..1)
    /// bows the elbow/knee sideways, `flex` (0..1) curls the
    /// end back up toward shoulder height (flexed bicep pose:
    /// bend=side, flex~0.9; straight leg: bend small, flex 0).
    /// `bulge` 0..1 scales the muscle peaks. UV u around the
    /// limb (stripes wrap), v along it.
    pub fn limb(length: f32, radius: f32, bulge: f32,
                bend: f32, flex: f32) -> Mesh {
        let bulge = bulge.clamp(0.0, 1.0);
        let flex = flex.clamp(0.0, 1.0);
        // Muscle radius profile (t, factor): cap, upper bulge,
        // joint dip, lower bulge, wrist/ankle taper, cap.
        let peak = 1.0 + 0.42 * bulge;
        let fore = 0.80 + 0.32 * bulge;
        let pts: [(f32, f32); 9] = [
            (0.0, 0.30), (0.05, 0.82), (0.20, peak),
            (0.38, 0.90 + 0.08 * bulge), (0.54, 0.68),
            (0.70, fore), (0.86, 0.66), (0.96, 0.56), (1.0, 0.26),
        ];
        let factor = |t: f32| -> f32 {
            for w in pts.windows(2) {
                if t <= w[1].0 {
                    let u = ((t - w[0].0) / (w[1].0 - w[0].0))
                        .clamp(0.0, 1.0);
                    let sm = u * u * (3.0 - 2.0 * u);
                    return w[0].1 + (w[1].1 - w[0].1) * sm;
                }
            }
            pts[pts.len() - 1].1
        };
        // Bezier spine: shoulder -> elbow (bowed out+down) ->
        // wrist (straight down, or curled up when flexed).
        let p0 = Vec3::ZERO;
        let p1 = Vec3::new(bend * length * 0.68,
                           -length * (0.58 + 0.10 * flex), 0.0);
        let p2 = Vec3::new(bend * length * (0.58 - 0.08 * flex),
                           -length * (1.0 - 0.94 * flex), 0.0);
        let spine = |t: f32| -> Vec3 {
            let a = p0 * ((1.0 - t) * (1.0 - t));
            let b = p1 * (2.0 * (1.0 - t) * t);
            let c = p2 * (t * t);
            a + b + c
        };
        let tangent = |t: f32| -> Vec3 {
            (p1 - p0) * (2.0 * (1.0 - t)) + (p2 - p1) * (2.0 * t)
        };
        let rows = 40u32; let segs = 36u32;
        let mut mesh = Mesh::default();
        // Start pole tucked back along the tangent.
        let t0 = tangent(0.0).normalize();
        mesh.push(p0 - t0 * radius * 0.55, t0 * -1.0, [0.5, 0.0]);
        for row in 0..=rows {
            let t = row as f32 / rows as f32;
            let c = spine(t);
            let tan = tangent(t).normalize();
            // Frame: in-plane normal + Z binormal (spine is XY).
            let nrm = Vec3::new(-tan.y, tan.x, 0.0).normalize();
            let r = radius * factor(t);
            for seg in 0..=segs {
                let a = if seg == segs { 0.0 }
                    else { seg as f32 / segs as f32 * std::f32::consts::TAU };
                let dir = nrm * a.cos() + Vec3::new(0.0, 0.0, 1.0) * a.sin();
                let pos = c + Vec3::new(dir.x * r, dir.y * r,
                                        dir.z * r * 0.94);
                mesh.push(pos, dir.normalize(),
                          [seg as f32 / segs as f32, t]);
            }
        }
        let t1 = tangent(1.0).normalize();
        let end_pole = mesh.push(p2 + t1 * radius * 0.55, t1, [0.5, 1.0]);
        let stride = segs + 1;
        for seg in 0..segs {
            mesh.indices.push([0, 1 + seg + 1, 1 + seg]);
        }
        for row in 0..rows {
            let base = 1 + row * stride;
            for seg in 0..segs {
                let (a, b) = (base + seg, base + seg + 1);
                let (c, d) = (a + stride, b + stride);
                mesh.indices.push([a, b, c]);
                mesh.indices.push([b, d, c]);
            }
        }
        let last = 1 + rows * stride;
        for seg in 0..segs {
            mesh.indices.push([last + seg, last + seg + 1, end_pole]);
        }
        mesh
    }

    /// FACE SYSTEM tapered brow: one smooth tube along a
    /// gently arched spine, thick at the inner (nose) end and
    /// tapering to a soft point at the outer tail — the
    /// reference heroes' sculpted brow, not a uniform capsule
    /// bar. `side` +1 = right brow (inner end at -X), -1 =
    /// left (mirrored); `arch` lifts the middle of the spine.
    /// Flattened in Z so it hugs the face. Origin at center.
    pub fn brow(length: f32, thickness: f32, side: f32,
                arch: f32) -> Mesh {
        let side = if side < 0.0 { -1.0 } else { 1.0 };
        // Radius profile inner->outer: cap, thick inner third,
        // long taper to the tail point.
        let pts: [(f32, f32); 7] = [
            (0.0, 0.30), (0.08, 0.92), (0.28, 1.0),
            (0.52, 0.86), (0.76, 0.62), (0.92, 0.38), (1.0, 0.10),
        ];
        let factor = |t: f32| -> f32 {
            for w in pts.windows(2) {
                if t <= w[1].0 {
                    let u = ((t - w[0].0) / (w[1].0 - w[0].0))
                        .clamp(0.0, 1.0);
                    let sm = u * u * (3.0 - 2.0 * u);
                    return w[0].1 + (w[1].1 - w[0].1) * sm;
                }
            }
            pts[pts.len() - 1].1
        };
        let spine = |t: f32| -> Vec3 {
            Vec3::new(side * (t - 0.5) * length,
                      arch * (std::f32::consts::PI * t).sin(), 0.0)
        };
        let rows = 24u32; let segs = 18u32;
        let mut mesh = Mesh::default();
        let inner = spine(0.0);
        mesh.push(inner + Vec3::new(-side * thickness * 0.5, 0.0, 0.0),
                  Vec3::new(-side, 0.0, 0.0), [0.0, 0.5]);
        for row in 0..=rows {
            let t = row as f32 / rows as f32;
            let c = spine(t);
            let r = thickness * factor(t);
            for seg in 0..=segs {
                let a = if seg == segs { 0.0 }
                    else { seg as f32 / segs as f32 * std::f32::consts::TAU };
                let dir = Vec3::new(0.0, a.cos(), a.sin());
                let pos = c + Vec3::new(0.0, dir.y * r, dir.z * r * 0.62);
                mesh.push(pos, dir, [t, seg as f32 / segs as f32]);
            }
        }
        let outer = spine(1.0);
        let end_pole = mesh.push(
            outer + Vec3::new(side * thickness * 0.5, 0.0, 0.0),
            Vec3::new(side, 0.0, 0.0), [1.0, 0.5]);
        let stride = segs + 1;
        for seg in 0..segs {
            // Winding flips with the mirror so faces stay outward.
            if side < 0.0 {
                mesh.indices.push([0, 1 + seg, 1 + seg + 1]);
            } else {
                mesh.indices.push([0, 1 + seg + 1, 1 + seg]);
            }
        }
        for row in 0..rows {
            let base = 1 + row * stride;
            for seg in 0..segs {
                let (a, b) = (base + seg, base + seg + 1);
                let (c, d) = (a + stride, b + stride);
                if side < 0.0 {
                    mesh.indices.push([a, c, b]);
                    mesh.indices.push([b, c, d]);
                } else {
                    mesh.indices.push([a, b, c]);
                    mesh.indices.push([b, d, c]);
                }
            }
        }
        let last = 1 + rows * stride;
        for seg in 0..segs {
            if side < 0.0 {
                mesh.indices.push([last + seg, end_pole, last + seg + 1]);
            } else {
                mesh.indices.push([last + seg, last + seg + 1, end_pole]);
            }
        }
        mesh
    }

    /// FORM SYSTEM fist: palm mass + four curled finger capsules
    /// with knuckle bumps and groove valleys + thumb wrapped
    /// across the front, merged into ONE part (finish/carve
    /// apply whole). `size` = fist radius; front faces +Z,
    /// knuckles up; `thumb_side` -1/+1 mirrors the thumb.
    pub fn fist(size: f32, thumb_side: f32) -> Mesh {
        let s = size;
        let side = if thumb_side < 0.0 { -1.0 } else { 1.0 };
        let mut mesh = Mesh::default();
        // Palm / back-of-hand mass.
        mesh.merge(&Mesh::sphere(s, 30, 22), Vec3::new(0.0, 0.0, -s * 0.12),
                   Vec3::new(1.02, 0.96, 0.92));
        // Four curled fingers: vertical capsules on the front,
        // spaced so AO carves the grooves between them; knuckle
        // sphere crowning each finger.
        for i in 0..4 {
            let fx = (i as f32 - 1.5) * s * 0.44;
            let arc = 1.0 - (i as f32 - 1.5).abs() * 0.10;
            let finger = Mesh::capsule(s * 0.30, s * 0.52 * arc, 18);
            mesh.merge(&finger, Vec3::new(fx, s * 0.06, s * 0.62),
                       Vec3::new(1.0, 1.0, 0.92));
            mesh.merge(&Mesh::sphere(s * 0.32, 18, 13),
                       Vec3::new(fx, s * (0.40 * arc + 0.08), s * 0.58),
                       Vec3::new(1.0, 0.92, 0.95));
            // Fingertip tuck at the bottom of the curl.
            mesh.merge(&Mesh::sphere(s * 0.25, 16, 12),
                       Vec3::new(fx, -s * 0.40, s * 0.56),
                       Vec3::ONE);
        }
        // Thumb wrapped diagonally across the finger fronts.
        let thumb = Mesh::capsule(s * 0.32, s * 0.58, 18);
        mesh.merge_rot(&thumb,
                       Vec3::new(side * s * 0.38, -s * 0.34, s * 0.68),
                       Vec3::new(1.0, 1.0, 0.9),
                       Vec3::new(0.0, 0.0, side * 0.72));
        mesh
    }

    /// FORM SYSTEM open hand / thumbs-up. `pose` 0 = open palm
    /// (karate chop / wave: four fingers up, thumb out),
    /// 1 = thumbs-up (fist mass + thumb capsule raised).
    /// `size` = palm radius, front faces +Z.
    pub fn hand(size: f32, thumb_side: f32, pose: f32) -> Mesh {
        let s = size;
        let side = if thumb_side < 0.0 { -1.0 } else { 1.0 };
        if pose > 0.5 {
            // Match8 thumbs-up: curled fingers read as a
            // horizontal knuckle row (not vertical sticks),
            // thumb thick/short angled over the fist top so
            // it never reads as a raised middle finger.
            let mut mesh = Mesh::default();
            // PushC finger.merge=true: 4 vellu okka glove
            // mukka — poosalu varusa kaadhu. One merged
            // knuckle bar (finger.count 4 scale 0.80
            // y0.38) + glove palm (hand.shape glove).
            mesh.merge(&Mesh::sphere(s, 30, 22),
                       Vec3::new(0.0, -s * 0.08, -s * 0.10),
                       Vec3::new(1.04, 0.98, 0.92));
            // finger_grooves = 3: four merged knuckle
            // bumps, three valleys between them (mudda
            // meeda geethalu, poosalu kaadhu).
            for i in 0..4 {
                let fx = (i as f32 - 1.5) * s * 0.46;
                mesh.merge(&Mesh::sphere(s * 0.34, 22, 16),
                           Vec3::new(fx, s * 0.34, s * 0.60),
                           Vec3::new(0.92, 0.88, 0.82));
            }
            mesh.merge(&Mesh::sphere(s * 0.62, 24, 18),
                       Vec3::new(0.0, s * 0.02, s * 0.58),
                       Vec3::new(1.18, 0.62, 0.72));
            // thumb.scale 1.20, thumb.y 0.52: clear thumb,
            // fist kanna peddadi kaadhu.
            let thumb = Mesh::capsule(s * 0.36, s * 0.66, 20);
            mesh.merge_rot(&thumb,
                           Vec3::new(-side * s * 0.18, s * 0.74, s * 0.38),
                           Vec3::new(0.95, 1.05, 0.95),
                           Vec3::new(0.0, 0.0, side * 0.10));
            mesh.merge(&Mesh::sphere(s * 0.36, 20, 15),
                       Vec3::new(-side * s * 0.24, s * 1.18, s * 0.38),
                       Vec3::ONE);
            return mesh;
        }
        let mut mesh = Mesh::default();
        mesh.merge(&Mesh::sphere(s, 30, 22), Vec3::ZERO,
                   Vec3::new(1.04, 1.02, 0.42));
        // Four straight fingers, middle longest, slight fan.
        let lens = [0.72f32, 0.92, 0.98, 0.82];
        for i in 0..4 {
            let fx = (i as f32 - 1.5) * s * 0.52;
            let finger = Mesh::capsule(s * 0.24, s * lens[i], 16);
            mesh.merge_rot(&finger,
                           Vec3::new(fx, s * (0.82 + lens[i] * 0.42), 0.0),
                           Vec3::new(1.0, 1.0, 0.85),
                           Vec3::new(0.0, 0.0, (1.5 - i as f32) * 0.07));
        }
        // Thumb angled out from the palm side.
        let thumb = Mesh::capsule(s * 0.30, s * 0.68, 16);
        mesh.merge_rot(&thumb,
                       Vec3::new(side * s * 1.05, s * 0.28, s * 0.05),
                       Vec3::new(1.0, 1.0, 0.85),
                       Vec3::new(0.0, 0.0, -side * 0.85));
        mesh
    }

    /// HUMAN hand (hero glove): flat palm slab longer than
    /// wide (not a ball), knuckle shelf, thenar mound, wrist
    /// taper that buries into the gauntlet, four two-segment
    /// fingers with taper, visible gaps and a slight relaxed
    /// curl, thumb on the correct (index) side reaching
    /// mid-index. `size` ~ palm half-width; fingers +Y,
    /// palm front +Z. Total wrist->middle-tip ~2.96*size
    /// (real hand ~0.19m at hero scale), finger:palm ~0.85.
    pub fn human_hand(size: f32, thumb_side: f32) -> Mesh {
        let s = size;
        let side = if thumb_side < 0.0 { -1.0 } else { 1.0 };
        let mut mesh = Mesh::default();
        // Palm: flattened slab, thin front-to-back.
        mesh.merge(&Mesh::sphere(s, 36, 26), Vec3::ZERO,
                   Vec3::new(0.78, 1.00, 0.38));
        // Knuckle shelf across the finger bases.
        mesh.merge(&Mesh::sphere(s * 0.62, 30, 20),
                   Vec3::new(0.0, s * 0.56, s * 0.04),
                   Vec3::new(1.14, 0.50, 0.50));
        // Thenar (thumb) mound on the thumb side.
        mesh.merge(&Mesh::sphere(s * 0.46, 26, 18),
                   Vec3::new(side * s * 0.46, -s * 0.30, s * 0.14),
                   Vec3::new(0.72, 1.05, 0.55));
        // Wrist taper below the palm, buried in the gauntlet.
        mesh.merge(&Mesh::capsule(s * 0.34, s * 0.55, 20),
                   Vec3::new(0.0, -s * 0.74, 0.0),
                   Vec3::new(0.92, 1.0, 0.70));
        // Fingers index->pinky from the thumb side: middle
        // longest, pinky shortest, gaps between capsules.
        let lens = [1.00f32, 1.12, 1.04, 0.80];
        for i in 0..4 {
            let fx = side * (0.69 - i as f32 * 0.46) * s;
            let l = lens[i];
            let fan = -(fx / s) * 0.055; // tips fan outward
            // Knuckle bump.
            mesh.merge(&Mesh::sphere(s * 0.20, 18, 13),
                       Vec3::new(fx, s * 0.80, s * 0.05),
                       Vec3::new(1.0, 0.90, 0.85));
            // Base segment.
            let base = Mesh::capsule(s * 0.185, s * 0.58 * l, 18);
            mesh.merge_rot(&base,
                           Vec3::new(fx, s * (0.80 + 0.29 * l), 0.0),
                           Vec3::new(1.0, 1.0, 0.88),
                           Vec3::new(0.06, 0.0, fan));
            // Tip segment, thinner, slight relaxed curl
            // toward the palm front (+Z).
            let tip = Mesh::capsule(s * 0.155, s * 0.52 * l, 16);
            mesh.merge_rot(&tip,
                           Vec3::new(fx * 1.04,
                                     s * (0.86 + 0.74 * l), s * 0.09),
                           Vec3::new(1.0, 1.0, 0.88),
                           Vec3::new(0.32, 0.0, fan * 1.3));
        }
        // Thumb: thick base off the thenar mound, tapered
        // tip angled up/out, ending near mid-index height.
        let tbase = Mesh::capsule(s * 0.24, s * 0.60, 18);
        mesh.merge_rot(&tbase,
                       Vec3::new(side * s * 0.78, -s * 0.16, s * 0.14),
                       Vec3::new(1.0, 1.0, 0.88),
                       Vec3::new(0.10, 0.0, -side * 0.68));
        let ttip = Mesh::capsule(s * 0.19, s * 0.50, 16);
        mesh.merge_rot(&ttip,
                       Vec3::new(side * s * 1.05, s * 0.30, s * 0.20),
                       Vec3::new(1.0, 1.0, 0.88),
                       Vec3::new(0.22, 0.0, -side * 0.42));
        mesh
    }

    /// HUMAN gauntlet shell: lofted forearm armor, flared
    /// cuff at the elbow end tapering steadily to a rounded
    /// wrist end, elliptical section (narrower side-to-side,
    /// fuller front plate) so it follows the forearm instead
    /// of reading as a box/dabba. Origin at top centre,
    /// extends down -Y by `len`; UV u around / v along.
    pub fn gauntlet_shell(len: f32, r_top: f32, r_mid: f32,
                          r_wrist: f32) -> Mesh {
        // (t, profile factor): cuff flare -> wrist taper.
        let prof: [(f32, f32); 7] = [
            (0.0, 1.04), (0.07, 1.0), (0.28, 0.98), (0.55, 0.95),
            (0.82, 0.88), (0.96, 0.82), (1.0, 0.72),
        ];
        let radius = |t: f32| -> f32 {
            let base = if t < 0.45 {
                r_top + (r_mid - r_top) * (t / 0.45)
            } else {
                r_mid + (r_wrist - r_mid) * ((t - 0.45) / 0.55)
            };
            for w in prof.windows(2) {
                if t <= w[1].0 {
                    let u = ((t - w[0].0) / (w[1].0 - w[0].0))
                        .clamp(0.0, 1.0);
                    let sm = u * u * (3.0 - 2.0 * u);
                    return base * (w[0].1 + (w[1].1 - w[0].1) * sm);
                }
            }
            base * 0.58
        };
        let rows = 30u32; let segs = 38u32;
        let mut mesh = Mesh::default();
        mesh.push(Vec3::new(0.0, len * 0.02, 0.0), Vec3::Y, [0.5, 0.0]);
        for row in 0..=rows {
            let t = row as f32 / rows as f32;
            let r = radius(t);
            for seg in 0..=segs {
                let a = if seg == segs { 0.0 }
                    else { seg as f32 / segs as f32 * std::f32::consts::TAU };
                let (cx, sz) = (a.cos(), a.sin());
                let zf = if sz > 0.0 { 1.04 } else { 0.86 };
                let pos = Vec3::new(cx * r * 0.98, -t * len, sz * r * zf);
                let n = Vec3::new(cx / 0.98, 0.12, sz / zf).normalize();
                mesh.push(pos, n, [seg as f32 / segs as f32, t]);
            }
        }
        let bot = mesh.push(Vec3::new(0.0, -len * 1.015, 0.0),
                            Vec3::new(0.0, -1.0, 0.0), [0.5, 1.0]);
        let stride = segs + 1;
        for seg in 0..segs {
            mesh.indices.push([0, 1 + seg + 1, 1 + seg]);
        }
        for row in 0..rows {
            let base = 1 + row * stride;
            for seg in 0..segs {
                let (a, b) = (base + seg, base + seg + 1);
                let (c, d) = (a + stride, b + stride);
                mesh.indices.push([a, b, c]);
                mesh.indices.push([b, d, c]);
            }
        }
        let last = 1 + rows * stride;
        for seg in 0..segs {
            mesh.indices.push([last + seg, bot, last + seg + 1]);
        }
        mesh
    }

    /// FORM SYSTEM sneaker upper: lofted profile heel->toe
    /// (ankle collar high at back, vamp sloping down, round
    /// toe), collar torus + heel mass merged in. Origin at
    /// sole-center ground, toe toward +Z; `size` scales all
    /// (length ~2.6*size, width ~1.5*size, height ~1.05*size).
    /// Sole/toe-cap/laces are separate accent parts the VM
    /// helper adds (hero.shoe) so they keep their own color.
    pub fn shoe_upper(size: f32) -> Mesh {
        let s = size;
        // (z, half-width, height) control rings heel -> toe.
        let rings: [(f32, f32, f32); 8] = [
            (-1.18, 0.30, 0.62), (-1.02, 0.56, 1.02),
            (-0.62, 0.64, 1.14), (-0.15, 0.68, 0.92),
            (0.35, 0.72, 0.74), (0.80, 0.71, 0.56),
            (1.18, 0.58, 0.42), (1.42, 0.20, 0.24),
        ];
        let arc = 26u32;
        let mut mesh = Mesh::default();
        for (ri, &(z, w, h)) in rings.iter().enumerate() {
            for a in 0..=arc {
                let t = a as f32 / arc as f32;
                let ang = t * std::f32::consts::PI;
                // Half-ellipse section sitting on the sole line.
                let pos = Vec3::new(ang.cos() * w * s,
                                    0.14 * s + ang.sin() * h * s,
                                    z * s);
                let n = Vec3::new(ang.cos() / w.max(0.05),
                                  ang.sin() / h.max(0.05), 0.0)
                    .normalize();
                mesh.push(pos, n, [t, ri as f32 / (rings.len() - 1) as f32]);
            }
        }
        let stride = arc + 1;
        for ri in 0..rings.len() as u32 - 1 {
            let base = ri * stride;
            for a in 0..arc {
                let (p, q) = (base + a, base + a + 1);
                let (r, u) = (p + stride, q + stride);
                mesh.indices.push([p, q, r]);
                mesh.indices.push([q, u, r]);
            }
            // Bottom strip closing the section underside.
            let (r0, l0) = (base, base + arc);
            let (r1, l1) = (base + stride, base + stride + arc);
            mesh.indices.push([r0, r1, l0]);
            mesh.indices.push([l0, r1, l1]);
        }
        // Ankle collar: flattened torus around the opening.
        let collar = Mesh::torus(s * 0.50, s * 0.17, 30, 12);
        mesh.merge(&collar, Vec3::new(0.0, s * 1.14, -s * 0.66),
                   Vec3::new(1.05, 0.62, 1.30));
        // Heel counter mass.
        mesh.merge(&Mesh::sphere(s * 0.52, 24, 17),
                   Vec3::new(0.0, s * 0.52, -s * 0.92),
                   Vec3::new(1.12, 1.05, 0.72));
        mesh
    }


    /// COSTUME SYSTEM thick cloth sheet from a point grid
    /// (rows x cols): front + back grids offset along the
    /// analytic normal plus hem edge strips, so sashes, cape
    /// panels, gi collars and leaf blades read as sculpted
    /// cloth with a real silhouette, never paper planes or
    /// rounded-box slabs. UV u across, v along the rows.
    fn cloth_sheet(grid: &[Vec<Vec3>], thick: f32) -> Mesh {
        let rows = grid.len();
        let cols = grid[0].len();
        let normal_at = |r: usize, c: usize| -> Vec3 {
            let r0 = r.saturating_sub(1);
            let r1 = (r + 1).min(rows - 1);
            let c0 = c.saturating_sub(1);
            let c1 = (c + 1).min(cols - 1);
            let dr = grid[r1][c] - grid[r0][c];
            let dc = grid[r][c1] - grid[r][c0];
            let n = dr.cross(dc).normalize();
            if n.length() < 0.5 { Vec3::new(0.0, 0.0, 1.0) } else { n }
        };
        let mut mesh = Mesh::default();
        let mut grids: Vec<Vec<u32>> = Vec::new();
        for side in 0..2 {
            let mut ids = Vec::new();
            for r in 0..rows {
                for c in 0..cols {
                    let n = normal_at(r, c);
                    let (p, n) = if side == 0 {
                        (grid[r][c], n)
                    } else {
                        (grid[r][c] - n * thick, n * -1.0)
                    };
                    ids.push(mesh.push(p, n, [
                        c as f32 / (cols - 1) as f32,
                        r as f32 / (rows - 1) as f32,
                    ]));
                }
            }
            grids.push(ids);
        }
        let at = |g: &Vec<u32>, r: usize, c: usize| g[r * cols + c];
        for side in 0..2 {
            let g = &grids[side];
            for r in 0..rows - 1 {
                for c in 0..cols - 1 {
                    let (a, b) = (at(g, r, c), at(g, r, c + 1));
                    let (d, e) = (at(g, r + 1, c), at(g, r + 1, c + 1));
                    if side == 0 {
                        mesh.indices.push([a, d, b]);
                        mesh.indices.push([b, d, e]);
                    } else {
                        mesh.indices.push([a, b, d]);
                        mesh.indices.push([b, e, d]);
                    }
                }
            }
        }
        let (f, b) = (&grids[0], &grids[1]);
        let strip = |mesh: &mut Mesh, fa: u32, fb: u32,
                         ba: u32, bb: u32| {
            mesh.indices.push([fa, fb, ba]);
            mesh.indices.push([fb, bb, ba]);
        };
        for c in 0..cols - 1 {
            strip(&mut mesh, at(f, 0, c), at(f, 0, c + 1),
                  at(b, 0, c), at(b, 0, c + 1));
            strip(&mut mesh, at(f, rows - 1, c + 1),
                  at(f, rows - 1, c), at(b, rows - 1, c + 1),
                  at(b, rows - 1, c));
        }
        for r in 0..rows - 1 {
            strip(&mut mesh, at(f, r + 1, 0), at(f, r, 0),
                  at(b, r + 1, 0), at(b, r, 0));
            strip(&mut mesh, at(f, r, cols - 1),
                  at(f, r + 1, cols - 1), at(b, r, cols - 1),
                  at(b, r + 1, cols - 1));
        }
        mesh
    }

    /// FIX V3 curved cloth plane: grid panel bowed toward
    /// +Z at centre (tee/shirt front hugging the torso),
    /// thick cloth sheet, never a rounded pill/oval.
    /// Origin at panel centre, front +Z.
    pub fn curved_plane(width: f32, height: f32, curve: f32) -> Mesh {
        let (rows, cols) = (9usize, 9usize);
        let mut grid = Vec::new();
        for r in 0..rows {
            let v = r as f32 / (rows - 1) as f32;
            let mut row = Vec::new();
            for c in 0..cols {
                let u = c as f32 / (cols - 1) as f32;
                let x = (u - 0.5) * width;
                let y = (0.5 - v) * height;
                // FIX V4 uniform tee width top=bottom (no
                // bottle pinch): curve across X only.
                let z = curve * (1.0 - (2.0 * u - 1.0).powi(2));
                row.push(Vec3::new(x, y, z));
            }
            grid.push(row);
        }
        Self::cloth_sheet(&grid, width.max(height) * 0.03)
    }

    /// COSTUME SYSTEM elliptical fabric band (sash, headband,
    /// belt, wristband): rounded-rectangle cross-section swept
    /// around an ellipse in XZ, optional fold ripple on the
    /// outer face. Flat-ish top/bottom edges like real cloth
    /// bands, not a torus rope. Origin at band centre.
    pub fn costume_band(rx: f32, rz: f32, width: f32,
                        thick: f32, ripple: f32) -> Mesh {
        let segs = 72u32;
        let sides = 18u32;
        let mut mesh = Mesh::default();
        for i in 0..=segs {
            let a = if i == segs { 0.0 } else {
                i as f32 / segs as f32 * std::f32::consts::TAU
            };
            let radial = Vec3::new(a.cos(), 0.0, a.sin());
            let centre = Vec3::new(a.cos() * rx, 0.0, a.sin() * rz);
            let fold = (a * 18.0).sin() * ripple;
            for j in 0..=sides {
                let b = if j == sides { 0.0 } else {
                    j as f32 / sides as f32 * std::f32::consts::TAU
                };
                // Superellipse cross-section: flat faces,
                // soft corners.
                let sup = |v: f32| v.signum() * v.abs().powf(0.62);
                let ro = sup(b.cos()) * thick
                    + fold * b.cos().max(0.0);
                let yo = sup(b.sin()) * width * 0.5;
                let n = (radial * b.cos() + Vec3::Y * b.sin())
                    .normalize();
                mesh.push(centre + radial * ro + Vec3::Y * yo, n,
                          [i as f32 / segs as f32,
                           j as f32 / sides as f32]);
            }
        }
        let stride = sides + 1;
        for i in 0..segs {
            for j in 0..sides {
                let a = i * stride + j;
                let (a1, b, b1) = (a + 1, a + stride, a + stride + 1);
                mesh.indices.push([a, a1, b]);
                mesh.indices.push([b, a1, b1]);
            }
        }
        mesh
    }

    /// COSTUME SYSTEM fabric knot: centre mass + two loop
    /// wings, the tied-bow read of sash/belt knots.
    pub fn costume_knot(size: f32) -> Mesh {
        let s = size;
        let mut mesh = Mesh::default();
        mesh.merge(&Mesh::sphere(s, 24, 18), Vec3::ZERO,
                   Vec3::new(1.25, 0.92, 0.78));
        for side in [-1.0f32, 1.0] {
            let loop_ = Mesh::capsule(s * 0.42, s * 0.95, 16);
            mesh.merge_rot(&loop_,
                Vec3::new(side * s * 0.95, s * 0.18, -s * 0.05),
                Vec3::new(1.0, 1.0, 0.62),
                Vec3::new(0.0, 0.0, side * 1.15));
        }
        mesh
    }

    /// COSTUME SYSTEM flowing ribbon tail. `fly` 0 = hangs
    /// down -Y (sash/belt tails, width across X, gentle S
    /// curve + fold wave, notched pointed hem); 1 = streams
    /// sideways +X * sign(flow) (headband tails, width across
    /// Y, wave rising then falling, pointed tip). `flow`
    /// -2..2 scales curve/sweep. Origin at the tied end.
    pub fn costume_ribbon(length: f32, width: f32, flow: f32,
                          fly: f32) -> Mesh {
        let rows = 26usize;
        let cols = 9usize;
        let mut grid: Vec<Vec<Vec3>> = Vec::new();
        for r in 0..rows {
            let t = r as f32 / (rows - 1) as f32;
            let taper = 1.0 - 0.38 * t * t;
            let mut row = Vec::new();
            for c in 0..cols {
                let u = c as f32 / (cols - 1) as f32;
                let across = (u - 0.5) * width * taper;
                let fold = ((u * 3.0 + t * 1.6) * std::f32::consts::PI)
                    .sin() * width * 0.10 * (0.3 + 0.7 * t);
                let p = if fly > 0.5 {
                    let dir = if flow < 0.0 { -1.0 } else { 1.0 };
                    let lift = (t * std::f32::consts::PI * 0.85).sin()
                        * length * 0.16 * flow.abs().min(1.5)
                        - t * t * length * 0.22;
                    Vec3::new(dir * t * length,
                              across + lift,
                              fold - t * length * 0.10)
                } else {
                    // Notched hem: centre of the last rows
                    // lifts, edges point down.
                    let notch = if t > 0.82 {
                        (1.0 - (u - 0.5).abs() * 2.0)
                            * length * 0.10 * (t - 0.82) / 0.18
                    } else { 0.0 };
                    Vec3::new(
                        across + flow * (t * std::f32::consts::PI)
                            .sin() * length * 0.14,
                        -t * length + notch,
                        fold + t * t * length * 0.10)
                };
                row.push(p);
            }
            grid.push(row);
        }
        Self::cloth_sheet(&grid, width * 0.10)
    }

    /// COSTUME SYSTEM sculpted cape: folded sheet widening
    /// from the shoulders, sweeping sideways by `flow`
    /// (-2..2, negative = hero's left like the strawberry
    /// reference), fold waves deepening to a scalloped hem
    /// with pointed corners. Origin at top centre (neck),
    /// hangs -Y and drifts -Z. `inner` shrinks + offsets the
    /// accent lining panel.
    pub fn costume_cape(size: f32, flow: f32, inner: f32) -> Mesh {
        let rows = 30usize;
        let cols = 25usize;
        let length = size * 1.48;
        let mut grid: Vec<Vec<Vec3>> = Vec::new();
        for r in 0..rows {
            let t = r as f32 / (rows - 1) as f32;
            let half_w = size * (0.48 + 0.54 * t.powf(0.8))
                * (1.0 - inner * 0.07);
            let sweep = flow * size * 0.62 * t.powf(1.5);
            let mut row = Vec::new();
            for c in 0..cols {
                let u = c as f32 / (cols - 1) as f32;
                let phase = u * 5.0 * std::f32::consts::TAU
                    + t * 1.4;
                let fold = phase.sin() * size * 0.055
                    * (0.25 + 0.75 * t);
                // Hem: scallops + longer pointed corners.
                let corner = ((u - 0.5).abs() * 2.0).powf(3.0)
                    * size * 0.16;
                let scallop = (phase.cos() * 0.5 + 0.5)
                    * size * 0.045;
                let y = -t * length
                    + (corner - scallop) * t * t;
                row.push(Vec3::new(
                    sweep + (u - 0.5) * 2.0 * half_w,
                    y,
                    -size * (0.10 + 0.30 * t) + fold
                        + inner * size * 0.045));
            }
            grid.push(row);
        }
        Self::cloth_sheet(&grid, size * 0.028)
    }

    /// COSTUME SYSTEM gi wrap torso: elliptical cloth shell
    /// with a front V opening (wide at the chest, closing at
    /// the belt) so the wrap reads over the body instead of
    /// a black sphere blob. Origin at wrap centre, +Z front.
    pub fn costume_gi(size: f32) -> Mesh {
        let rows = 24usize;
        let cols = 41usize;
        let mut grid: Vec<Vec<Vec3>> = Vec::new();
        for r in 0..rows {
            let t = r as f32 / (rows - 1) as f32;
            let y = size * (0.66 - 1.32 * t);
            // Tapered wrap: chest -> narrow waist -> slight
            // skirt flare over the belt (not a straight tube).
            let waist = 1.0 - 0.16 * (-((t - 0.78) / 0.22).powi(2)).exp();
            // Match7 wrap fit: shell hugs the body (was a wide
            // black slab), chest fuller, waist tucked, hem flare.
            // Match11: panels 0.68x-ish — narrower shell so
            // yellow body shows, not two black dabbalu.
            // Match13 panel angle 0.12: hem narrows inward,
            // bottom corners lift into a round hem.
            let rx = size * (0.92 - 0.26 * t
                + 0.06 * (t * std::f32::consts::PI).sin()) * waist
                + size * 0.05 * ((t - 0.86) / 0.14).clamp(0.0, 1.0).powi(2);
            let rz = size * (0.85 - 0.13 * t) * waist;
            // Front V half-angle: wide chest V (yellow triangle
            // like reference), closing at belt.
            let wedge = 0.16 * (1.0 - t).powf(1.05) + 0.05; // match17 gi close, chest 15%
            let front = std::f32::consts::FRAC_PI_2;
            let mut row = Vec::new();
            for c in 0..cols {
                let u = c as f32 / (cols - 1) as f32;
                // Walk the long way around the back.
                let a = front + wedge
                    + u * (std::f32::consts::TAU - 2.0 * wedge);
                let fold = (a * 7.0 + t * 2.0).sin()
                    * size * 0.050 * (1.0 - 0.55 * t)
                    + (a * 3.0).sin() * size * 0.035; // match14 curve 0.35 body chuttu
                // Match10: top edge slopes down toward the
                // front V (shoulders high, chest open) — no
                // straight dabba top edge across the chest.
                let frontness = a.sin().max(0.0).powi(2);
                let slope = -size * 0.38 * frontness // match14 top_angle 0.20, bhujam meeda
                    * (1.0 - t).powf(1.6);
                let hem_round = size * 0.24 * t.powi(6) // edge roundness 0.60
                    * ((u - 0.5).abs() * 2.0).powi(3);
                row.push(Vec3::new(
                    a.cos() * (rx + fold), y + slope + hem_round,
                    a.sin() * (rz + fold)));
            }
            grid.push(row);
        }
        Self::cloth_sheet(&grid, size * 0.045)
    }

    /// COSTUME SYSTEM gi collar strip: diagonal folded band
    /// from neck-side down to the belt centre (the wrap V
    /// edge). `side` -1/+1 mirrors. Origin at wrap centre.
    pub fn costume_collar(size: f32, side: f32) -> Mesh {
        let rows = 18usize;
        let cols = 7usize;
        let mut grid: Vec<Vec<Vec3>> = Vec::new();
        for r in 0..rows {
            let t = r as f32 / (rows - 1) as f32;
            let cx = side * size * (0.42 * (1.0 - t) + 0.04); // match12 V edge, angle ~0.32
            let cy = size * (0.42 - 0.88 * t);
            // Match12: strap sannaga (0.55x), body front hug,
            // moggalu gi lopala daagali.
            let cz = size * (0.68 + 0.03 * (t * std::f32::consts::PI).sin());
            let mut row = Vec::new();
            for c in 0..cols {
                let u = c as f32 / (cols - 1) as f32;
                let across = (u - 0.5) * size * 0.24; // match12 thickness 0.55x, kattulu kaadhu
                row.push(Vec3::new(
                    cx + across * 0.82,
                    cy + across * side * 0.55,
                    cz + (u * std::f32::consts::PI).sin()
                        * size * 0.035));
            }
            grid.push(row);
        }
        Self::cloth_sheet(&grid, size * 0.04)
    }

    /// COSTUME SYSTEM leaf blade: pointed oval sheet, cupped
    /// centre ridge, lobed edge ripple, tip curling back.
    /// Origin at leaf base, grows +Y. `lobes` 0 = smooth
    /// crown leaf, 1 = broad grape leaf.
    fn leaf_blade(length: f32, width: f32, lobes: f32) -> Mesh {
        let rows = 24usize;
        let cols = 17usize;
        let mut grid: Vec<Vec<Vec3>> = Vec::new();
        for r in 0..rows {
            let t = r as f32 / (rows - 1) as f32;
            // Match7 round blade: grape leaf (lobes>0.5) has
            // a broad round top, crown blades stay pointed.
            let profile = if lobes > 0.5 {
                // leaf.shape leaf: pointed tip, wide low
                // third — apple/round board kaadhu.
                ((t * 0.92 + 0.04) * std::f32::consts::PI)
                    .sin().max(0.0).powf(0.78) * (1.0 - 0.30 * t)
            } else {
                (t * std::f32::consts::PI).sin()
                    .max(0.0).powf(0.52) * (1.0 - 0.10 * t)
            };
            // Lobed edge: alternating scallop bulges/notches
            // along the blade, strongest mid-leaf.
            let lobe = 1.0 + lobes * 0.015 // PushB smooth edge, sawtooth kaadhu
                * ((t * 6.0 * std::f32::consts::PI).sin()
                   * (t * std::f32::consts::PI).sin());
            let half_w = width * 0.5 * profile * lobe;
            let mut row = Vec::new();
            for c in 0..cols {
                let u = c as f32 / (cols - 1) as f32;
                let across = (u - 0.5) * 2.0;
                // Match3 curl: centre ridge raised, edges cup
                // forward, blade twists gently and tip droops
                // back — soft leaf, never flat panel.
                let ridge = (1.0 - across * across)
                    * length * 0.085;
                let cup = across * across * length * 0.10
                    * (0.35 + 0.65 * t);
                let twist = across * t * length * 0.10;
                // Match4 vein relief: raised centre vein +
                // diagonal side veins branching toward edges,
                // fading at base/tip (two-tone shading reads
                // from the relief, not a flat panel).
                let vein_fade = (t * std::f32::consts::PI).sin();
                // PushB veins=false: relief almost smooth
                // for grape leaf, crown keeps its relief.
                let vein_amt = if lobes > 0.5 { 0.25 } else { 1.0 };
                let centre_vein = (-across * across * 22.0).exp()
                    * length * 0.045 * vein_fade * vein_amt;
                let side_vein = ((across.abs() * 3.2 - t * 5.0)
                    * std::f32::consts::PI).sin().max(0.0).powf(6.0)
                    * length * 0.020 * vein_fade * vein_amt
                    * (1.0 - across.abs());
                // leaf.bend 0.45 for the grape leaf: tip
                // folds back like cloth, not a stiff board.
                let droop = if lobes > 0.5 { 0.45 } else { 0.30 };
                row.push(Vec3::new(
                    across * half_w,
                    t * length - across.abs() * t * length * 0.06,
                    ridge + cup + twist + centre_vein + side_vein
                        - t * t * t * length * droop));
            }
            grid.push(row);
        }
        Self::cloth_sheet(&grid, length * 0.012) // leaf.thickness 0.04 range
    }

    /// COSTUME SYSTEM leaf crown (strawberry / laurel):
    /// seven pointed blades fanned in an arc, centre tallest.
    /// Origin at crown base centre.
    pub fn costume_leaf_crown(size: f32) -> Mesh {
        let mut mesh = Mesh::default();
        for i in 0..6 { // match17 leaf.count 6, gaddi kaadhu
            let f = i as f32 / 5.0 - 0.5;
            // Match7: upright pointed blades with gaps,
            // centre tallest — not a flat green cap.
            let len = size * (0.95 - 0.45 * f.abs());
            let blade = Self::leaf_blade(len, size * 0.70, 0.22); // leaf.width 1.40
            mesh.merge_rot(&blade,
                Vec3::new(f * size * 1.05,
                          -f.abs() * size * 0.45,
                          -f.abs() * size * 0.20),
                Vec3::ONE,
                Vec3::new(-0.80, 0.0, -f * 2.0)); // leaf.angle paiki
        }
        mesh
    }

    /// COSTUME SYSTEM grape leaf cluster: three broad lobed
    /// blades overlapping like the reference bunch topper.
    /// Origin at cluster base centre.
    pub fn costume_leaf(size: f32) -> Mesh {
        let mut mesh = Mesh::default();
        // Drooping pair over the cluster + smaller centre
        // blade behind: tips fall sideways like the reference
        // bunch topper, never upright flags.
        // Squash fix: ONE big leaf offset right, drooping
        // sideways like the reference (not two green lumps).
        let blades = [(-0.12f32, 0.30f32, 0.92f32, -0.25f32)];
        for (x, y, len, rot) in blades {
            let blade = Self::leaf_blade(
                size * len, size * 1.16, 1.0); // leaf scale_x 0.58 x2, scale_y 0.30 range
            mesh.merge_rot(&blade,
                Vec3::new(x * size, y * size, size * 0.06),
                Vec3::ONE,
                Vec3::new(-0.15, 0.0, rot)); // Clay leaf face camera ki
        }
        mesh
    }

    /// COSTUME SYSTEM leaf veins (accent): raised centre vein
    /// tube following the blade ridge curve + diagonal side
    /// veins, transformed with each blade (Match4 relief).
    fn vein_blade(length: f32, width: f32) -> Mesh {
        let mut mesh = Mesh::default();
        // Centre vein: short capsules along ridge z curve.
        for i in 0..9 {
            let t = 0.08 + i as f32 / 9.0 * 0.84;
            let z = length * 0.085 + length * 0.045
                * (t * std::f32::consts::PI).sin()
                - t * t * t * length * 0.45 + length * 0.012; // leaf bend tho paatu
            let seg = Mesh::capsule(length * 0.009,
                length * 0.11, 8); // Clay: vein relief, rampa kaadhu
            mesh.merge_rot(&seg,
                Vec3::new(0.0, t * length, z), Vec3::ONE,
                Vec3::new(-0.30 * t, 0.0, 0.0));
            // Side veins branching diagonally to edges.
            if i % 2 == 0 && t > 0.15 && t < 0.85 {
                for side in [-1.0f32, 1.0] {
                    let branch = Mesh::capsule(
                        length * 0.004, width * 0.20, 6);
                    mesh.merge_rot(&branch,
                        Vec3::new(side * width * 0.14,
                            t * length + width * 0.10, z),
                        Vec3::ONE,
                        Vec3::new(0.0, 0.0, side * 1.05));
                }
            }
        }
        mesh
    }

    pub fn costume_leaf_veins(size: f32, crown: f32) -> Mesh {
        let mut mesh = Mesh::default();
        if crown > 0.5 {
            for i in 0..6 {
                let f = i as f32 / 5.0 - 0.5;
                let len = size * (0.95 - 0.45 * f.abs());
                let vein = Self::vein_blade(len, size * 0.70);
                mesh.merge_rot(&vein,
                    Vec3::new(f * size * 1.05,
                              -f.abs() * size * 0.45,
                              -f.abs() * size * 0.20),
                    Vec3::ONE,
                    Vec3::new(-0.80, 0.0, -f * 2.0));
            }
        } else {
            let blades = [(-0.12f32, 0.30f32, 1.18f32, -0.25f32)];
            for (x, y, len, rot) in blades {
                let vein = Self::vein_blade(
                    size * len, size * 0.90); // Step3 veins leaf lopala
                mesh.merge_rot(&vein,
                    Vec3::new(x * size, y * size, size * 0.06),
                    Vec3::ONE,
                    Vec3::new(-0.15, 0.0, rot));
            }
        }
        mesh
    }

    /// Curled stem tendril (separate so veins can be light
    /// green while stem stays brown).
    pub fn costume_leaf_stem(size: f32) -> Mesh {
        let mut mesh = Mesh::default();
        // PushB stem.visible x0.08 y0.98: clear stem tube
        // paiki, chinna curl knob kaadhu.
        let stem = Mesh::capsule(size * 0.045, size * 0.26, 12);
        mesh.merge_rot(&stem,
            Vec3::new(size * 0.22, size * 0.78, size * 0.02), // stem leaf base ki attach
            Vec3::ONE,
            Vec3::new(0.0, 0.0, -0.35)); // stem.x 0.12 pakkana, angle 0.35
        mesh
    }

    /// COSTUME SYSTEM headband wrap: elliptical band whose
    /// centreline dips at the sides and rises at front/back,
    /// width tapering at sides — cloth wrapped around a
    /// curved head, never a straight bar (Match4).
    pub fn costume_headband_wrap(rx: f32, rz: f32,
                                 width: f32, thick: f32) -> Mesh {
        let segs = 72u32;
        let sides = 18u32;
        let mut mesh = Mesh::default();
        for i in 0..=segs {
            let a = if i == segs { 0.0 } else {
                i as f32 / segs as f32 * std::f32::consts::TAU
            };
            let radial = Vec3::new(a.cos(), 0.0, a.sin());
            // Match7 front panel: forehead sector is a flat,
            // straight, taller panel (reference band), sides
            // dip + taper into the tails — not an arc cap.
            // Match11: uniform cloth wrap hugging the head
            // ellipse; the old flattened/taller front panel
            // read as a straight bar/cap in the render.
            let dip = -width * 0.10 * a.cos().abs();
            let centre = Vec3::new(
                a.cos() * rx, dip, a.sin() * rz);
            let w = width * (1.0 - 0.10 * a.cos().abs());
            let fold = (a * 22.0).sin() * thick * 0.18;
            for j in 0..=sides {
                let b = if j == sides { 0.0 } else {
                    j as f32 / sides as f32
                        * std::f32::consts::TAU
                };
                let sup = |v: f32| v.signum()
                    * v.abs().powf(0.62);
                let ro = sup(b.cos()) * thick
                    + fold * b.cos().max(0.0);
                let yo = sup(b.sin()) * w * 0.5;
                let n = (radial * b.cos()
                    + Vec3::Y * b.sin()).normalize();
                mesh.push(centre + radial * ro
                    + Vec3::Y * yo, n,
                    [i as f32 / segs as f32,
                     j as f32 / sides as f32]);
            }
        }
        let stride = sides + 1;
        for i in 0..segs {
            for j in 0..sides {
                let a = i * stride + j;
                let (a1, b, b1) =
                    (a + 1, a + stride, a + stride + 1);
                mesh.indices.push([a, a1, b]);
                mesh.indices.push([b, a1, b1]);
            }
        }
        mesh
    }

    /// COSTUME SYSTEM sunglasses REBUILD: two small curved
    /// rounded-rect lenses + tiny bridge only. Old temple
    /// sticks, top bar and bridge stick are deleted, not
    /// shrunk. Unit spec (size = overall scale): lens centres
    /// x +/-0.21, lens 0.32 x 0.23, depth 0.06, curve
    /// 0.55, bridge.y +0.04, frame thickness 0.045.
    /// Origin between lenses, front +Z.
    pub fn costume_sunglasses(size: f32) -> Mesh {
        let mut mesh = Mesh::default();
        for side in [-1.0f32, 1.0] {
          // Frame behind lens first (0.35x0.26, z-0.03),
          // then lens (0.32x0.23): frame rim sticks out.
          for (fw, fh, fz, thick) in [
              (0.35f32, 0.26f32, -0.03f32, 0.04f32),
              (0.32, 0.23, 0.0, 0.045)] {
            let (rx, ry) = (size * fw * 0.5, size * fh * 0.5);
            let cx = side * size * 0.21; // lens_x +/-0.21
            // Curved lens sheet over a rounded-rect domain:
            // rows pinch x near top/bottom (corner radius),
            // centre domes forward, outer edge wraps back
            // (curve 0.50) so it hugs the face, plate kaadhu.
            let (rows, cols) = (13usize, 17usize);
            let mut grid: Vec<Vec<Vec3>> = Vec::new();
            for r in 0..rows {
                let v = r as f32 / (rows - 1) as f32 * 2.0 - 1.0;
                // Rounded-rect half-width at this height:
                // corner radius 0.10 of unit spec.
                let corner = (0.10 / 0.17f32).min(1.0);
                let over = ((v.abs() - (1.0 - corner * ry / rx.max(1e-5)))
                    / corner.max(1e-5)).clamp(0.0, 1.0);
                let pinch = (1.0 - over * over * 0.55).sqrt();
                let mut row = Vec::new();
                for c in 0..cols {
                    let u = c as f32 / (cols - 1) as f32 * 2.0 - 1.0;
                    let x = cx + u * rx * pinch;
                    let y = v * ry;
                    // Dome: centre +0.035, rim 0; wrap: outer
                    // side bends back by curve 0.50.
                    let dome = size * 0.015 // lens_depth 0.06 total
                        * (1.0 - u * u).max(0.0)
                        * (1.0 - v * v).max(0.0);
                    let outer = (side * (x / size) - 0.03).max(0.0);
                    let wrap = size * 0.55 * outer * outer; // curve 0.55
                    row.push(Vec3::new(x, y, size * fz + dome - wrap));
                }
                grid.push(row);
            }
            // Frame thickness 0.045: sheet depth, total
            // lens depth inside the 0.06 spec with dome.
            let lens = Self::cloth_sheet(&grid, size * thick);
            mesh.merge(&lens, Vec3::ZERO, Vec3::ONE);
          }
        }
        // Bridge only: 0.16 wide, frame thickness, raised
        // toward the top inner corners (bridge.y +0.04).
        let bridge = Mesh::capsule(size * 0.018, size * 0.08, 10); // frame 0.045, pulla kaadhu
        mesh.merge_rot(&bridge,
            Vec3::new(0.0, size * 0.04, size * 0.02),
            Vec3::ONE,
            Vec3::new(0.0, 0.0, std::f32::consts::FRAC_PI_2));
        mesh
    }

    /// COSTUME SYSTEM sunglasses shine (accent): two short
    /// diagonal gloss streaks flush on the rebuilt lenses.
    pub fn costume_shine(size: f32) -> Mesh {
        let mut mesh = Mesh::default();
        for side in [-1.0f32, 1.0] {
            for (off, len) in [(-0.045f32, 0.10f32), (0.035, 0.06)] {
                let streak = Mesh::capsule(
                    size * 0.004, size * len, 8);
                mesh.merge_rot(&streak,
                    Vec3::new(side * size * 0.21 + off * size,
                              size * 0.015, size * 0.045),
                    Vec3::new(1.0, 1.0, 0.35),
                    Vec3::new(0.0, 0.0, 0.72));
            }
        }
        mesh
    }

    /// FACE SYSTEM mouth bowl REBUILD: concave half-sphere
    /// cavity (guha), rim ellipse rx x ry at z=0, back wall
    /// `depth` behind the rim, tilted by rotation_x 0.20.
    /// Replaces the flat mouth plate: the visible surface
    /// curves away from the viewer on every side.
    pub fn mouth_bowl(rx: f32, ry: f32, depth: f32) -> Mesh {
        let (rings, segs) = (10usize, 36usize);
        let mut mesh = Mesh::default();
        for r in 0..=rings {
            let t = r as f32 / rings as f32;
            for c in 0..=segs {
                let a = c as f32 / segs as f32
                    * std::f32::consts::TAU;
                let x = rx * t * a.cos();
                // D-smile bowl: top flattened (teeth line),
                // round bottom — full ellipse read as plate.
                let y_raw = ry * t * a.sin();
                let y = if y_raw > 0.0 { y_raw * 0.45 } else { y_raw };
                // Half-sphere profile + rim follows face
                // curvature back, so rim never floats in
                // front of the cluster grapes.
                let z = -depth * (1.0 - t * t).sqrt()
                    - depth * 0.45 * t * t
                    + y * 0.20; // rotation_x 0.20
                // True concave normals from the half-sphere
                // slope: walls turn toward the centre, so
                // clay shading falls off into the cavity
                // instead of reading as a flat plate.
                let denom = (1.0 - t * t).max(0.04).sqrt();
                let n = Vec3::new(
                    -depth * x / (rx * rx * denom),
                    -depth * y / (ry * ry * denom),
                    1.0).normalize();
                mesh.push(Vec3::new(x, y, z), n,
                    [0.5 + 0.5 * t * a.cos(),
                     0.5 + 0.5 * t * a.sin()]);
            }
        }
        let stride = (segs + 1) as u32;
        for r in 0..rings as u32 {
            for c in 0..segs as u32 {
                let a = r * stride + c;
                let (a1, b, b1) = (a + 1, a + stride, a + stride + 1);
                mesh.indices.push([a, b, a1]);
                mesh.indices.push([b, b1, a1]);
            }
        }
        mesh
    }

    /// FACE SYSTEM teeth band: white band following the
    /// grin top arc, not a sphere oval. Top edge stays
    /// near-flat (teeth line), bottom edge dips at the
    /// centre, corners taper back around the face curve.
    /// Bounds match the sphere it replaces (half-width
    /// `rx`, half-height `ry`) so existing Killer
    /// part_scale values keep their meaning.
    pub fn teeth_band(rx: f32, ry: f32) -> Mesh {
        let (rows, cols) = (7usize, 25usize);
        let mut grid: Vec<Vec<Vec3>> = Vec::new();
        for r in 0..rows {
            let v = r as f32 / (rows - 1) as f32; // 0 top
            let mut row = Vec::new();
            for c in 0..cols {
                let u = c as f32 / (cols - 1) as f32 * 2.0 - 1.0;
                // Corners pinch in slightly (grin corners).
                let x = u * rx * (1.0 - 0.06 * v * u.abs());
                let top = ry * (1.0 - 0.30 * u * u);
                let bot = -ry * (0.45 + 0.55 * (1.0 - u * u));
                let y = top + (bot - top) * v;
                // Dome forward at centre, wrap back at the
                // corners so the band hugs the cavity.
                let z = ry * 0.30 * (1.0 - u * u)
                    - ry * 0.35 * u * u;
                row.push(Vec3::new(x, y, z));
            }
            grid.push(row);
        }
        Self::cloth_sheet(&grid, ry * 0.22)
    }

    /// Append another mesh transformed by offset + per-axis
    /// scale (curl cores, curl-row instancing in one part).
    /// HUMAN GENERATOR torso: lofted V-taper trunk (pelvis ->
    /// waist -> abs -> chest -> shoulders -> neck) with pec and
    /// ab relief modulated into the front surface by `muscle`.
    /// Origin at pelvis bottom, +Y up, front +Z. `width` is the
    /// chest half-width; depth follows at 0.62x.
    pub fn human_torso(len: f32, width: f32, muscle: f32) -> Mesh {
        let muscle = muscle.clamp(0.0, 1.0);
        // (t, half-width factor, depth factor)
        let prof: [(f32, f32, f32); 10] = [
            (0.00, 0.70, 0.62), (0.08, 0.80, 0.68),
            (0.20, 0.68, 0.60), (0.34, 0.66, 0.58),
            (0.48, 0.74, 0.62), (0.62, 0.88, 0.68),
            (0.76, 1.00, 0.72), (0.88, 0.96, 0.66),
            (0.96, 0.62, 0.52), (1.00, 0.34, 0.40),
        ];
        let sample = |t: f32| -> (f32, f32) {
            for w in prof.windows(2) {
                if t <= w[1].0 {
                    let u = ((t - w[0].0) / (w[1].0 - w[0].0))
                        .clamp(0.0, 1.0);
                    let s = u * u * (3.0 - 2.0 * u);
                    return (w[0].1 + (w[1].1 - w[0].1) * s,
                            w[0].2 + (w[1].2 - w[0].2) * s);
                }
            }
            (0.34, 0.40)
        };
        let rows = 44u32; let segs = 44u32;
        let mut mesh = Mesh::default();
        mesh.push(Vec3::new(0.0, -len * 0.06, 0.0),
                  Vec3::new(0.0, -1.0, 0.0), [0.5, 0.0]);
        for row in 0..=rows {
            let t = row as f32 / rows as f32;
            let (wf, df) = sample(t);
            for seg in 0..=segs {
                let a = if seg == segs { 0.0 }
                    else { seg as f32 / segs as f32
                           * std::f32::consts::TAU };
                let (cx, sz) = (a.cos(), a.sin());
                // Front relief: two pec plates + 3 ab rows,
                // centre groove between them.
                let front = sz.max(0.0).powf(1.6);
                let pec = (-((t - 0.74) / 0.11).powi(2)).exp()
                    * (0.35 + 0.65 * (cx.abs() * 2.2).min(1.0));
                let abs = if (0.30..0.60).contains(&t) {
                    let row_wave = ((t - 0.30) / 0.10
                        * std::f32::consts::PI).sin().abs();
                    row_wave * (0.3 + 0.7 * (cx.abs() * 2.6).min(1.0))
                } else { 0.0 };
                let relief = 1.0 + muscle * front
                    * (0.16 * pec + 0.09 * abs);
                let x = cx * width * wf;
                let z = sz * width * df * relief;
                let n = Vec3::new(cx / wf.max(0.2), 0.12,
                                  sz / df.max(0.2)).normalize();
                mesh.push(Vec3::new(x, t * len, z), n,
                          [seg as f32 / segs as f32, t]);
            }
        }
        let top = mesh.push(Vec3::new(0.0, len * 1.03, 0.0),
                            Vec3::Y, [0.5, 1.0]);
        let stride = segs + 1;
        for seg in 0..segs {
            mesh.indices.push([0, 1 + seg, 1 + seg + 1]);
        }
        for row in 0..rows {
            let base = 1 + row * stride;
            for seg in 0..segs {
                let (a, b) = (base + seg, base + seg + 1);
                let (c, d) = (a + stride, b + stride);
                mesh.indices.push([a, c, b]);
                mesh.indices.push([b, c, d]);
            }
        }
        let last = 1 + rows * stride;
        for seg in 0..segs {
            mesh.indices.push([last + seg, top, last + seg + 1]);
        }
        mesh
    }

    /// HUMAN GENERATOR head: lofted skull with jaw taper,
    /// cheek width and a flattened face plane (not a sphere).
    /// Origin at head centre; `r` = half head height.
    pub fn human_head(r: f32, jaw: f32) -> Mesh {
        let jaw = jaw.clamp(0.0, 1.0);
        // (y factor, width factor, depth factor, z shift)
        let prof: [(f32, f32, f32, f32); 9] = [
            (-1.00, 0.30, 0.34, 0.10), (-0.82, 0.58, 0.58, 0.08),
            (-0.58, 0.72, 0.72, 0.05), (-0.30, 0.84, 0.84, 0.02),
            (0.00, 0.90, 0.92, 0.00), (0.34, 0.92, 0.95, -0.03),
            (0.64, 0.86, 0.90, -0.06), (0.86, 0.66, 0.72, -0.08),
            (1.00, 0.28, 0.34, -0.08),
        ];
        let sample = |y: f32| -> (f32, f32, f32) {
            for w in prof.windows(2) {
                if y <= w[1].0 {
                    let u = ((y - w[0].0) / (w[1].0 - w[0].0))
                        .clamp(0.0, 1.0);
                    let s = u * u * (3.0 - 2.0 * u);
                    return (w[0].1 + (w[1].1 - w[0].1) * s,
                            w[0].2 + (w[1].2 - w[0].2) * s,
                            w[0].3 + (w[1].3 - w[0].3) * s);
                }
            }
            (0.28, 0.34, -0.08)
        };
        let rows = 40u32; let segs = 44u32;
        let mut mesh = Mesh::default();
        mesh.push(Vec3::new(0.0, -r * 1.04, r * 0.10),
                  Vec3::new(0.0, -1.0, 0.0), [0.5, 0.0]);
        for row in 0..=rows {
            let yf = -1.0 + 2.0 * row as f32 / rows as f32;
            let (mut wf, df, zs) = sample(yf);
            // Strong jaw widens the lower third.
            if yf < -0.3 {
                wf *= 1.0 + jaw * 0.16 * ((-yf - 0.3) / 0.7);
            }
            for seg in 0..=segs {
                let a = if seg == segs { 0.0 }
                    else { seg as f32 / segs as f32
                           * std::f32::consts::TAU };
                let (cx, sz) = (a.cos(), a.sin());
                // Flatten the face plane, keep cranium round.
                let flat = if sz > 0.0 {
                    1.0 - 0.16 * sz * sz
                        * (-((yf - 0.05) / 0.75).powi(2)).exp()
                } else { 1.0 };
                // PHASE 2 FACE sculpt: brow ridge, eye-socket
                // hollow, cheekbones, jaw angle and chin relief
                // displaced into the front surface (stylized
                // premium planes, not a plain lofted egg).
                let gauss = |cx0: f32, cy0: f32, sx: f32, sy: f32| {
                    (-(((cx.abs() - cx0) / sx).powi(2)
                       + ((yf - cy0) / sy).powi(2))).exp()
                };
                let front_w = sz.max(0.0).powf(1.5);
                let relief = front_w * (
                    0.055 * gauss(0.42, 0.34, 0.34, 0.13)   // brow
                    - 0.045 * gauss(0.42, 0.10, 0.30, 0.16) // socket
                    + 0.050 * gauss(0.68, -0.20, 0.30, 0.20) // cheek
                    + 0.040 * gauss(0.72, -0.62, 0.28, 0.22) // jaw
                    + 0.045 * (-((cx / 0.30).powi(2)
                        + ((yf + 0.88) / 0.16).powi(2))).exp() // chin
                    - 0.030 * (-((cx / 0.55).powi(2)
                        + ((yf + 0.38) / 0.18).powi(2))).exp() // mouth hollow
                );
                let x = cx * r * 0.80 * wf;
                let z = sz * r * 0.86 * df * flat + zs * r
                    + relief * r;
                let n = Vec3::new(cx / wf.max(0.25),
                                  yf * 0.55,
                                  sz / df.max(0.25)).normalize();
                mesh.push(Vec3::new(x, yf * r, z), n,
                          [seg as f32 / segs as f32,
                           (yf + 1.0) * 0.5]);
            }
        }
        let top = mesh.push(Vec3::new(0.0, r * 1.05, -r * 0.08),
                            Vec3::Y, [0.5, 1.0]);
        let stride = segs + 1;
        for seg in 0..segs {
            mesh.indices.push([0, 1 + seg, 1 + seg + 1]);
        }
        for row in 0..rows {
            let base = 1 + row * stride;
            for seg in 0..segs {
                let (a, b) = (base + seg, base + seg + 1);
                let (c, d) = (a + stride, b + stride);
                mesh.indices.push([a, c, b]);
                mesh.indices.push([b, c, d]);
            }
        }
        let last = 1 + rows * stride;
        for seg in 0..segs {
            mesh.indices.push([last + seg, top, last + seg + 1]);
        }
        mesh
    }


    /// PHASE 2 FACE: almond eye white — sphere tapered to
    /// pointed inner/outer corners (human almond, not a ball).
    /// Origin at eye centre, front +Z, `r` = eye half-width.
    pub fn almond_eye(r: f32) -> Mesh {
        let mut mesh = Mesh::sphere(r, 36, 26);
        for p in mesh.positions.iter_mut() {
            let nx = (p.x / r).clamp(-1.0, 1.0);
            let taper = (1.0 - 0.62 * nx.abs().powf(2.4)).max(0.18);
            p.y *= 0.72 * taper;
            p.z *= 0.52;
            // Outer corner lifts slightly (almond slant).
            p.y += r * 0.10 * nx;
        }
        for n in mesh.normals.iter_mut() {
            *n = Vec3::new(n.x, n.y * 1.35, n.z * 1.9).normalize();
        }
        mesh
    }

    /// FIX V4 eyelid: skin cap covering top ~38% of almond.
    /// Geometry clipped at lid line (not a second eyeball):
    /// vertices below line collapse to the edge, cap sits
    /// in front of eyeball so white top is truly covered.
    pub fn eyelid(r: f32) -> Mesh {
        let mut mesh = Mesh::almond_eye(r * 1.08);
        let line = -r * 0.02; // covers upper 38% of opening
        for p in mesh.positions.iter_mut() {
            if p.y < line { p.y = line; p.z *= 0.55; }
            p.z += r * 0.16;
        }
        mesh
    }

    /// FIX V4 long hair (female): cap + back sheet + side
    /// locks falling to shoulders (~0.28m class), face clear.
    pub fn hair_long(r: f32) -> Mesh {
        let mut mesh = Mesh::default();
        mesh.merge(&Mesh::sphere(r * 0.96, 44, 30),
            Vec3::new(0.0, r * 0.66, -r * 0.34),
            Vec3::new(1.02, 1.00, 0.98)); // FEET girl top_volume 0.030
        // Back sheet down past shoulders.
        mesh.merge(&Mesh::sphere(r * 0.92, 40, 28),
            Vec3::new(0.0, -r * 1.05, -r * 0.66),
            Vec3::new(1.10, 2.00, 0.62)); // BOOTS V2 back volume FULL
        for side in [-1.0f32, 1.0] {
            mesh.merge(&Mesh::capsule(r * 0.48, r * 2.3, 20), // FEET girl side_volume 0.045
                Vec3::new(side * r * 0.95, -r * 1.00, -r * 0.16),
                Vec3::new(1.05, 1.05, 0.92)); // BOOTS V2 side_volume 0.045 FULL, curtains kadu
            mesh.merge(&Mesh::capsule(r * 0.30, r * 1.9, 18),
                Vec3::new(side * r * 0.78, -r * 0.92, r * 0.22),
                Vec3::new(0.90, 1.0, 0.80)); // front strand layer, separation
            mesh.merge(&Mesh::sphere(r * 0.42, 28, 20),
                Vec3::new(side * r * 0.62, r * 0.55, r * 0.10),
                Vec3::new(0.55, 0.75, 0.80));
        }
        mesh.merge_rot(&Mesh::sphere(r * 0.55, 32, 22),
            Vec3::new(r * 0.10, r * 0.96, r * 0.24),
            Vec3::new(1.12, 0.38, 0.60), Vec3::new(0.25, 0.0, -0.20));
        mesh.weld(r * 0.02);
        mesh
    }

    /// NECK FIX tapered neck: elliptical loft, flared base
    /// blending into traps/collar, narrower under the jaw,
    /// slight forward curve. Origin at centre, height along
    /// Y. Ends capped (hidden inside skull / torso). Visible
    /// skin is only the middle band; overlaps bury the rest,
    /// so it never reads as a separate skin cylinder.
    pub fn human_neck(top_r: f32, bottom_r: f32, height: f32) -> Mesh {
        let rows = 18u32; let segs = 36u32;
        let mut mesh = Mesh::default();
        mesh.push(Vec3::new(0.0, -height * 0.52, 0.0),
                  Vec3::new(0.0, -1.0, 0.0), [0.5, 0.0]);
        for row in 0..=rows {
            let t = row as f32 / rows as f32; // 0 base, 1 jaw
            // Flare only near base, gentle taper above.
            let flare = (1.0 - t).powf(2.2);
            let r = top_r + (bottom_r - top_r) * flare;
            let y = (t - 0.5) * height;
            let zc = height * 0.06 * (t * std::f32::consts::PI).sin();
            for seg in 0..=segs {
                let a = if seg == segs { 0.0 }
                    else { seg as f32 / segs as f32 * std::f32::consts::TAU };
                let (cx, sz) = (a.cos(), a.sin());
                // Elliptical: depth slightly less than width,
                // front throat a touch flatter than back.
                let zf = if sz > 0.0 { 0.84 } else { 0.92 };
                let pos = Vec3::new(cx * r, y, zc + sz * r * zf);
                let n = Vec3::new(cx, 0.18 * flare, sz / zf).normalize();
                mesh.push(pos, n, [seg as f32 / segs as f32, t]);
            }
        }
        let top = mesh.push(Vec3::new(0.0, height * 0.52, 0.0),
                            Vec3::Y, [0.5, 1.0]);
        let stride = segs + 1;
        for seg in 0..segs {
            mesh.indices.push([0, 1 + seg + 1, 1 + seg]);
        }
        for row in 0..rows {
            let base = 1 + row * stride;
            for seg in 0..segs {
                let (a, b) = (base + seg, base + seg + 1);
                let (c, d) = (a + stride, b + stride);
                mesh.indices.push([a, b, c]);
                mesh.indices.push([b, d, c]);
            }
        }
        let last = 1 + rows * stride;
        for seg in 0..segs {
            mesh.indices.push([last + seg, top, last + seg + 1]);
        }
        mesh
    }

    /// FIX V4 sharp star emblem: extruded 5-point polygon
    /// prism (not capsule strokes / blob), front +Z.
    pub fn star_emblem(size: f32) -> Mesh {
        let mut pts = Vec::new();
        for i in 0..10 {
            let a = std::f32::consts::FRAC_PI_2
                + i as f32 * std::f32::consts::TAU / 10.0;
            let rad = if i % 2 == 0 { size } else { size * 0.45 };
            pts.push(Vec3::new(a.cos() * rad, a.sin() * rad, 0.0));
        }
        let depth = size * 0.28;
        let mut mesh = Mesh::default();
        for p in &pts { mesh.push(*p + Vec3::new(0.0,0.0,depth), Vec3::new(0.0,0.0,1.0), [0.5,0.5]); }
        for p in &pts { mesh.push(*p, Vec3::new(0.0,0.0,-1.0), [0.5,0.5]); }
        for i in 1..9 { mesh.indices.push([0, i, i + 1]); }
        for i in 1..9 { mesh.indices.push([10, 10 + i + 1, 10 + i]); }
        for i in 0..10 {
            let j = (i + 1) % 10;
            mesh.indices.push([i, 10 + i, j]);
            mesh.indices.push([j, 10 + i, 10 + j]);
        }
        mesh
    }

    /// FIX V4 anatomical boot: tapered shaft + lofted foot
    /// (shoe_upper toe/heel), not a rectangle block.
    /// Origin at ankle, foot extends +Z, sole at y=-shaft.
    pub fn boot(shaft_len: f32, radius: f32) -> Mesh {
        let mut mesh = Mesh::default();
        mesh.merge(&Mesh::armor_shell(shaft_len, radius * 1.02,
            radius * 0.96, radius * 0.82), Vec3::ZERO, Vec3::ONE);
        let foot = Mesh::shoe_upper(radius * 1.38); // BOOTS V2 foot bigger than shaft
        // BOOTS foot_length 0.27 class: longer toe, narrower
        // width — foot reads bigger than the shin shaft.
        mesh.merge(&foot, Vec3::new(0.0, -shaft_len - radius * 0.55,
            -radius * 0.55), Vec3::new(1.05, 1.28, 1.50)); // BOOTS V2 foot 0.27/0.105/0.075 FULL
        // FEET solid toe/vamp mass: toe_roundness 0.65, no
        // wireframe/broken-toe look, foot reads one solid boot.
        mesh.merge(&Mesh::sphere(radius * 0.72, 32, 22),
            Vec3::new(0.0, -shaft_len - radius * 0.62, radius * 1.05),
            Vec3::new(1.15, 0.72, 1.75)); // rounded toe cap 0.65
        mesh.merge(&Mesh::sphere(radius * 0.78, 32, 22),
            Vec3::new(0.0, -shaft_len - radius * 0.42, radius * 0.18),
            Vec3::new(1.08, 0.88, 1.60)); // vamp fills ankle->toe
        mesh.merge(&Mesh::sphere(radius * 0.70, 28, 20),
            Vec3::new(0.0, -shaft_len - radius * 0.58, -radius * 0.95),
            Vec3::new(0.95, 0.85, 0.85)); // heel mass
        mesh.weld(radius * 0.03);
        mesh
    }

    /// PHASE 2 FACE: sculpted nose as ONE SDF surface —
    /// bridge, dorsum, rounded tip, nostril wings (alae) and
    /// columella. Origin at nose centre (between the eyes'
    /// lower line and the tip), `r` = head radius.
    pub fn human_nose(r: f32, width: f32) -> Mesh {
        let w = width.clamp(0.6, 1.6);
        let blobs = [
            (Vec3::new(0.0, r * 0.34, -r * 0.04),
             Vec3::new(r * 0.085 * w, r * 0.30, r * 0.10)),
            (Vec3::new(0.0, r * 0.08, r * 0.03),
             Vec3::new(r * 0.105 * w, r * 0.22, r * 0.13)),
            (Vec3::new(0.0, -r * 0.16, r * 0.09),
             Vec3::new(r * 0.135 * w, r * 0.13, r * 0.13)),
            (Vec3::new(-r * 0.15 * w, -r * 0.26, r * 0.01),
             Vec3::new(r * 0.105 * w, r * 0.095, r * 0.105)),
            (Vec3::new(r * 0.15 * w, -r * 0.26, r * 0.01),
             Vec3::new(r * 0.105 * w, r * 0.095, r * 0.105)),
            (Vec3::new(0.0, -r * 0.31, r * 0.05),
             Vec3::new(r * 0.060 * w, r * 0.085, r * 0.085)),
        ];
        Self::sdf_blobs_cell(&blobs, r * 0.10, r * 0.045)
    }

    /// PHASE 2 FACE: lips as ONE SDF surface — cupid's-bow
    /// upper lip (two peaks), fuller lower lip, mouth corners.
    /// Origin at mouth centre, `r` = head radius.
    pub fn human_lips(r: f32, fullness: f32) -> Mesh {
        let f = fullness.clamp(0.5, 1.6);
        let blobs = [
            (Vec3::new(-r * 0.13, r * 0.045, 0.0),
             Vec3::new(r * 0.16, r * 0.058 * f, r * 0.075)),
            (Vec3::new(r * 0.13, r * 0.045, 0.0),
             Vec3::new(r * 0.16, r * 0.058 * f, r * 0.075)),
            (Vec3::new(0.0, -r * 0.085, r * 0.015),
             Vec3::new(r * 0.21, r * 0.082 * f, r * 0.085)),
            (Vec3::new(-r * 0.28, -r * 0.005, -r * 0.03),
             Vec3::new(r * 0.075, r * 0.052 * f, r * 0.055)),
            (Vec3::new(r * 0.28, -r * 0.005, -r * 0.03),
             Vec3::new(r * 0.075, r * 0.052 * f, r * 0.055)),
        ];
        Self::sdf_blobs_cell(&blobs, r * 0.07, r * 0.040)
    }

    /// PHASE 2 FACE: ear — outer helix shell + lobe as one
    /// SDF surface. Origin at ear centre, `r` = head radius;
    /// caller mirrors with scale.x sign via placement side.
    pub fn human_ear(r: f32) -> Mesh {
        let blobs = [
            (Vec3::new(0.0, r * 0.10, 0.0),
             Vec3::new(r * 0.085, r * 0.20, r * 0.14)),
            (Vec3::new(0.0, -r * 0.10, r * 0.01),
             Vec3::new(r * 0.075, r * 0.15, r * 0.12)),
            (Vec3::new(0.0, -r * 0.26, r * 0.02),
             Vec3::new(r * 0.065, r * 0.085, r * 0.085)),
        ];
        Self::sdf_blobs_cell(&blobs, r * 0.08, r * 0.045)
    }

    /// PHASE 2 FACE identity: trimmed beard shell following
    /// the jaw (cheek line, jaw angles, chin, under-jaw) with
    /// the mouth left open. Origin at head centre, `r` = head
    /// radius. Sai refs: short boxed beard, not a blob.
    pub fn human_beard(r: f32) -> Mesh {
        // FIX V3: thin neat layer (thickness ~0.006m at hero
        // scale), mouth gap kept clear (mouth at -0.52r, beard
        // top edge below -0.66r at centre).
        let mut blobs = vec![
            (Vec3::new(0.0, -r * 0.88, r * 0.34),
             Vec3::new(r * 0.30, r * 0.15, r * 0.20)),
            (Vec3::new(0.0, -r * 1.00, r * 0.14),
             Vec3::new(r * 0.32, r * 0.12, r * 0.24)),
            (Vec3::new(0.0, -r * 0.78, r * 0.46),
             Vec3::new(r * 0.22, r * 0.09, r * 0.12)),
        ];
        for side in [-1.0f32, 1.0] {
            blobs.push((Vec3::new(side * r * 0.54, -r * 0.50, r * 0.28),
                Vec3::new(r * 0.16, r * 0.22, r * 0.18)));
            blobs.push((Vec3::new(side * r * 0.58, -r * 0.70, r * 0.18),
                Vec3::new(r * 0.16, r * 0.21, r * 0.20)));
            blobs.push((Vec3::new(side * r * 0.40, -r * 0.92, r * 0.20),
                Vec3::new(r * 0.22, r * 0.14, r * 0.20)));
            // Cheek line rising toward the sideburn (thin).
            blobs.push((Vec3::new(side * r * 0.64, -r * 0.28, r * 0.20),
                Vec3::new(r * 0.10, r * 0.15, r * 0.13)));
        }
        Self::sdf_blobs_cell(&blobs, r * 0.07, r * 0.045)
    }

    /// PHASE 2 FACE identity: mustache — two swept wings over
    /// the upper lip with a centre dip. Origin at mouth centre.
    pub fn human_mustache(r: f32) -> Mesh {
        let blobs = [
            (Vec3::new(-r * 0.15, r * 0.02, 0.0),
             Vec3::new(r * 0.16, r * 0.045, r * 0.060)),
            (Vec3::new(r * 0.15, r * 0.02, 0.0),
             Vec3::new(r * 0.17, r * 0.062, r * 0.075)),
            (Vec3::new(-r * 0.30, -r * 0.03, -r * 0.03),
             Vec3::new(r * 0.09, r * 0.055, r * 0.06)),
            (Vec3::new(r * 0.30, -r * 0.03, -r * 0.03),
             Vec3::new(r * 0.09, r * 0.055, r * 0.06)),
        ];
        Self::sdf_blobs_cell(&blobs, r * 0.06, r * 0.038)
    }

    /// PHASE 2 FACE identity: short natural hair — close cap
    /// with a defined hairline arc, temple corners, side
    /// panels above the ears and short fringe tufts (Sai refs:
    /// short black hair, no spikes). Origin at head centre.
    pub fn human_hair_short(r: f32) -> Mesh {
        let mut mesh = Mesh::default();
        // Crown cap, pushed back/up so the hairline reads.
        mesh.merge(&Mesh::sphere(r * 0.94, 44, 30),
                   Vec3::new(0.0, r * 0.52, -r * 0.30),
                   Vec3::new(0.86, 0.72, 0.92));
        // Hairline band across the forehead top.
        mesh.merge(&Mesh::sphere(r * 0.62, 36, 24),
                   Vec3::new(0.0, r * 0.82, r * 0.28),
                   Vec3::new(1.02, 0.42, 0.62));
        for side in [-1.0f32, 1.0] {
            // Temple corner + side panel above ear.
            mesh.merge(&Mesh::sphere(r * 0.40, 28, 20),
                       Vec3::new(side * r * 0.62, r * 0.62, r * 0.18),
                       Vec3::new(0.55, 0.72, 0.78));
            mesh.merge(&Mesh::sphere(r * 0.46, 28, 20),
                       Vec3::new(side * r * 0.70, r * 0.34, -r * 0.28),
                       Vec3::new(0.42, 0.85, 0.85));
        }
        // Short fringe tufts along the hairline.
        for i in 0..7 {
            // FIX V3: no upward lift (horns) — fringe lies flat.
            let fx = -0.54 + i as f32 * 0.18;
            mesh.merge(&Mesh::sphere(r * 0.12, 20, 14),
                Vec3::new(fx * r, r * 0.80, r * 0.48),
                Vec3::new(0.85, 0.38, 0.62));
        }
        // PHASE 4 hair strands: fine tapered locks over crown/
        // fringe so hair reads as strands, not a clay cap.
        for i in 0..72 { // hair cards, FIX V3 direction.y<0.1:
            // short strands swept down/back, never up (horns).
            let a = i as f32 / 72.0 * std::f32::consts::TAU;
            let front = a.sin()*0.5+0.5;
            mesh.merge_rot(&Mesh::cone(r*0.032, r*(0.24+front*0.10), 6),
                Vec3::new(a.cos()*r*0.62, r*(0.84-front*0.20), a.sin()*r*0.52-r*0.10),
                Vec3::new(0.8,1.0,0.55),
                Vec3::new(2.9-front*0.4, 0.0, -a.cos()*0.35));
        }
        mesh.weld(r*0.02);
        mesh
    }

    /// PHASE 1 CONTINUOUS HUMAN MESH: trunk as ONE SDF
    /// smooth-union surface — pelvis, waist, abs, chest, pecs,
    /// lats, traps, neck and both shoulder roots fused with
    /// fillets, so there is no pelvis-sphere crease, no neck
    /// capsule seam and no deltoid ball intersection. Origin at
    /// the Hips pivot, +Y up the spine; `shoulder_dx` is the
    /// arm-pivot distance so the shoulder root ball sits exactly
    /// in the arm socket and rotation cannot open a gap.
    /// UVs wrap around Y (u) and run pelvis->neck (v).
    pub fn human_trunk(len: f32, width: f32, muscle: f32,
                       shoulder_dx: f32, waist: f32) -> Mesh {
        // BODY V2 FULL: waist 0.165m target applied in full
        // (factor 0.88 silhouette; abs/oblique/lat move too,
        // else they pinch the waist back to corset). 0.68 legacy.
        let wb = ((waist - 0.68) / 0.26).clamp(0.0, 1.0);
        let m = muscle.clamp(0.0, 1.0);
        let w = width.max(0.05);
        let l = len.max(0.1);
        let mut blobs: Vec<(Vec3, Vec3)> = vec![
            // Pelvis + hip masses.
            (Vec3::new(0.0, l * 0.05, 0.0),
             Vec3::new(w * (0.76 + wb * 0.06), l * 0.14, w * 0.56)),
            // Waist -> abs -> chest (V-taper by blob radii).
            (Vec3::new(0.0, l * 0.30, 0.0),
             Vec3::new(w * waist, l * 0.22, w * (0.54 + wb * 0.06))),
            (Vec3::new(0.0, l * 0.50, w * 0.06),
             Vec3::new(w * (0.70 + m * 0.08 + wb * 0.12), l * 0.20, w * 0.56)),
            (Vec3::new(0.0, l * 0.72, 0.0),
             Vec3::new(w * (0.88 + m * 0.08), l * 0.25, w * 0.64)),
            // Traps sweeping into the neck.
            (Vec3::new(0.0, l * 0.925, -w * 0.16),
             Vec3::new(w * 0.54, l * 0.075, w * 0.42)), // QUEUED traps 0.45 class, shoulders up
            // Neck base flare rising into the skull volume:
            // wide at traps, narrow under jaw (not a column).
            (Vec3::new(0.0, l * 0.985, -w * 0.10),
             Vec3::new(w * 0.30, l * 0.11, w * 0.27)), // NECK FIX tapered base flare
        ];
        for side in [-1.0f32, 1.0] {
            blobs.push((Vec3::new(side * w * 0.44, l * 0.03, 0.0),
                Vec3::new(w * (0.40 + wb * 0.02), l * 0.13, w * 0.50))); // hip
            blobs.push((Vec3::new(side * w * 0.44, l * 0.76, w * 0.40),
                Vec3::new(w * (0.44 + m * 0.10), l * 0.16,
                          w * 0.36))); // pec
            blobs.push((Vec3::new(side * w * (0.80 + wb * 0.06), l * (0.54 + wb * 0.01), -w * 0.10),
                Vec3::new(w * 0.36, l * 0.26, w * 0.46))); // lat
            // Shoulder root ball centred on the arm pivot.
            // FIX V3 shoulders size 0.72 (was balloon): smaller
            // root ball, blend stays small (0.010 class).
            blobs.push((Vec3::new(side * shoulder_dx, l * 0.92, 0.0), // QUEUED shoulder point up
                Vec3::new(w * 0.26, w * 0.30, w * 0.26)));
            // Clavicle bridge chest -> shoulder root.
            blobs.push((Vec3::new(side * w * 0.86, l * 0.885, w * 0.16),
                Vec3::new(w * 0.34, l * 0.10, w * 0.30)));
            // Six-pack blocks (small blend keeps gaps readable).
            for row in 0..3 {
                // FIX V3 abs flat + shallow lines, not rolls:
                // flatter blocks sitting closer to the trunk.
                blobs.push((Vec3::new(side * w * (0.24 + wb * 0.08),
                    l * (0.36 + row as f32 * 0.11), w * 0.46),
                    Vec3::new(w * (0.21 + wb * 0.07), l * 0.038, w * 0.10)));
            }
            // Oblique ridge.
            blobs.push((Vec3::new(side * w * (0.58 + wb * 0.16), l * 0.42, w * 0.30),
                Vec3::new(w * (0.16 + wb * 0.05), l * 0.18, w * 0.30)));
        }
        Self::sdf_blobs_cell(&blobs, w * 0.18, w * 0.058) // REAL muscle groups: small blend, groups stay separate
    }

    /// Continuous arm: deltoid -> bicep -> elbow dip -> forearm
    /// -> wrist as one SDF smooth-union chain along a gentle
    /// outward curve. Origin at the shoulder pivot; the first
    /// blob is centred on the pivot so arm rotation stays in
    /// the trunk's shoulder socket (bend without collapse).
    pub fn human_arm(len: f32, radius: f32, muscle: f32,
                     side: f32) -> Mesh {
        let m = muscle.clamp(0.0, 1.0);
        let s = if side < 0.0 { -1.0 } else { 1.0 };
        // (y/len, x/len, radius factor, ry/len)
        let pts: [(f32, f32, f32, f32); 8] = [
            (0.00, 0.000, 0.95, 0.10), // FIX V3 shoulder 0.72
            (-0.13, 0.030, 1.02 + m * 0.16, 0.12),
            (-0.29, 0.058, 1.14 + m * 0.22, 0.12),
            (-0.44, 0.078, 0.94, 0.10),
            (-0.54, 0.088, 0.99, 0.09), // BOOTS V2 elbow filled FULL arm_blend 0.018
            (-0.68, 0.090, 1.00 + m * 0.12, 0.11), // forearm
            (-0.84, 0.082, 0.78, 0.10),
            (-0.97, 0.072, 0.66, 0.08), // wrist
        ];
        let blobs: Vec<(Vec3, Vec3)> = pts.iter().map(|&(y, x, rf, ry)| (
            Vec3::new(s * x * len, y * len, 0.0),
            Vec3::new(radius * rf, len * ry, radius * rf * 0.94),
        )).collect();
        // BOOTS+ARMS arm_blend 0.018 class half: smoother
        // bicep->elbow->forearm, no segment gaps.
        Self::sdf_blobs_cell(&blobs, radius * 1.05, radius * 0.16) // BOOTS V2 arm blend FULL, no segments
    }

    /// Continuous leg: hip ball -> thigh -> knee dip -> calf ->
    /// ankle as one SDF smooth-union chain. Origin at the hip
    /// pivot (first blob centred there, so leg rotation stays
    /// in the pelvis socket).
    pub fn human_leg(len: f32, radius: f32, muscle: f32,
                     side: f32, thigh: f32) -> Mesh {
        // BODY V2 FULL: thigh size 0.95 -> 0.78 in full,
        // gradual taper to knee ~0.55; 0.95 = legacy.
        let tb = ((0.95 - thigh) / 0.17).clamp(0.0, 1.0);
        let m = muscle.clamp(0.0, 1.0);
        let s = if side < 0.0 { -1.0 } else { 1.0 };
        let pts: [(f32, f32, f32, f32); 8] = [
            (0.00, 0.000, 1.28, 0.09),
            (-0.16, 0.012, 1.32 + m * 0.24, 0.11),
            (-0.34, 0.024, 1.12 + m * 0.16, 0.11),
            (-0.48, 0.032, 0.90, 0.09),
            (-0.56, 0.037, 0.90, 0.08), // knee dip
            (-0.70, 0.043, 1.00 + m * 0.14, 0.10), // calf
            (-0.86, 0.050, 0.74, 0.09),
            (-0.97, 0.054, 0.58, 0.07), // ankle
        ];
        // Per-point radius scale, hip -> ankle: thigh slims
        // most, knee lands ~0.55x upper thigh (taper 0.55),
        // calf/ankle nearly untouched. Gradual, no step.
        let scale: [f32; 8] = [0.80, 0.78, 0.74, 0.72,
                               0.70, 0.88, 0.94, 1.0];
        let blobs: Vec<(Vec3, Vec3)> = pts.iter().enumerate()
            .map(|(i, &(y, x, rf, ry))| {
            let k = 1.0 + (scale[i] - 1.0) * tb;
            (Vec3::new(s * x * len, y * len, 0.0),
             Vec3::new(radius * rf * k, len * ry,
                       radius * rf * k * 0.96))
        }).collect();
        Self::sdf_blobs_cell(&blobs, radius * 0.70, radius * 0.16) // small blend: bicep/forearm, thigh/calf separate
    }

    /// Curved armor shell: lofted tapered tube segment hugging
    /// a limb (gauntlet / thigh / shin), front (+Z) fuller than
    /// the back, capped poles, UV u around / v along so
    /// hero_armor scratches wrap. Origin at the top centre,
    /// extends down -Y by `len`. Replaces blocky beveled boxes
    /// that read as separate doll segments.
    pub fn armor_shell(len: f32, r_top: f32, r_mid: f32,
                       r_bot: f32) -> Mesh {
        let prof: [(f32, f32); 7] = [
            (0.0, 0.55), (0.08, 0.92), (0.30, 1.0), (0.55, 0.97),
            (0.80, 0.90), (0.94, 0.78), (1.0, 0.45),
        ];
        let radius = |t: f32| -> f32 {
            let base = if t < 0.5 {
                r_top + (r_mid - r_top) * (t * 2.0)
            } else {
                r_mid + (r_bot - r_mid) * ((t - 0.5) * 2.0)
            };
            for w in prof.windows(2) {
                if t <= w[1].0 {
                    let u = ((t - w[0].0) / (w[1].0 - w[0].0))
                        .clamp(0.0, 1.0);
                    let sm = u * u * (3.0 - 2.0 * u);
                    return base * (w[0].1 + (w[1].1 - w[0].1) * sm);
                }
            }
            base * 0.45
        };
        let rows = 28u32; let segs = 36u32;
        let mut mesh = Mesh::default();
        mesh.push(Vec3::new(0.0, len * 0.03, 0.0), Vec3::Y, [0.5, 0.0]);
        for row in 0..=rows {
            let t = row as f32 / rows as f32;
            let r = radius(t);
            for seg in 0..=segs {
                let a = if seg == segs { 0.0 }
                    else { seg as f32 / segs as f32 * std::f32::consts::TAU };
                let (cx, sz) = (a.cos(), a.sin());
                // Front plate fuller, back hugs the limb.
                let zf = if sz > 0.0 { 1.02 } else { 0.80 };
                let pos = Vec3::new(cx * r, -t * len, sz * r * zf);
                let n = Vec3::new(cx, 0.10, sz / zf).normalize();
                mesh.push(pos, n, [seg as f32 / segs as f32, t]);
            }
        }
        let bot = mesh.push(Vec3::new(0.0, -len * 1.03, 0.0),
                            Vec3::new(0.0, -1.0, 0.0), [0.5, 1.0]);
        let stride = segs + 1;
        for seg in 0..segs {
            mesh.indices.push([0, 1 + seg + 1, 1 + seg]);
        }
        for row in 0..rows {
            let base = 1 + row * stride;
            for seg in 0..segs {
                let (a, b) = (base + seg, base + seg + 1);
                let (c, d) = (a + stride, b + stride);
                mesh.indices.push([a, b, c]);
                mesh.indices.push([b, d, c]);
            }
        }
        let last = 1 + rows * stride;
        for seg in 0..segs {
            mesh.indices.push([last + seg, bot, last + seg + 1]);
        }
        mesh
    }

    /// Curved chest/ab plate: three fused SDF blobs forming a
    /// rounded plate that follows the trunk instead of a flat
    /// beveled slab. Origin at plate centre, front +Z.
    pub fn armor_plate(w: f32, h: f32, d: f32) -> Mesh {
        let blobs = [
            (Vec3::new(0.0, h * 0.22, 0.0),
             Vec3::new(w * 0.50, h * 0.34, d * 0.55)),
            (Vec3::new(0.0, -h * 0.18, d * 0.06),
             Vec3::new(w * 0.44, h * 0.34, d * 0.52)),
            (Vec3::new(0.0, -h * 0.44, 0.0),
             Vec3::new(w * 0.34, h * 0.20, d * 0.44)),
        ];
        Self::sdf_blobs_cell(&blobs, d * 0.45, d * 0.16)
    }

    /// HUMAN GENERATOR hair: swept cap + sculpted strand spikes
    /// (merged, one part). style 0 swept hero, 1 spiky kid,
    /// 2 slick armor. Origin at head centre, `r` = head radius.
    pub fn hair_swept(r: f32, style: f32) -> Mesh {
        let mut mesh = Mesh::default();
        // Cap pushed up/back so the face plane stays clear.
        mesh.merge(&Mesh::sphere(r * 0.92, 40, 28),
                   Vec3::new(0.0, r * 0.64, -r * 0.52),
                   Vec3::new(0.88, 0.66, 0.88));
        // Side panels above the ears.
        for side in [-1.0f32, 1.0] {
            mesh.merge(&Mesh::sphere(r * 0.52, 28, 20),
                       Vec3::new(side * r * 0.66, r * 0.58,
                                 -r * 0.44),
                       Vec3::new(0.50, 0.68, 0.82));
        }
        // Swept strand spikes arcing back over the crown.
        let spikes: [(f32, f32, f32, f32); 7] = [
            (-0.58, 0.78, 0.30, 0.95), (-0.34, 0.94, 0.38, 1.15),
            (-0.10, 1.02, 0.42, 1.30), (0.16, 1.00, 0.40, 1.22),
            (0.40, 0.92, 0.34, 1.05), (0.60, 0.76, 0.24, 0.85),
            (0.02, 0.88, 0.62, 1.05),
        ];
        let lift = if style > 0.5 && style < 1.5 { 0.35 }
            else if style >= 1.5 { -0.18 } else { 0.0 };
        for (sx, sy, sz, sl) in spikes {
            mesh.merge_rot(
                &Mesh::cone(r * 0.30, r * sl, 18),
                Vec3::new(sx * r, (sy + 0.16) * r, sz * r - r * 0.48),
                Vec3::new(0.85, 1.0, 0.62),
                Vec3::new(-0.85 - lift, 0.0, -sx * 0.55));
        }
        // Front fringe sweep across the forehead.
        mesh.merge_rot(&Mesh::sphere(r * 0.55, 32, 22),
                       Vec3::new(r * 0.14, r * 0.98, r * 0.22),
                       Vec3::new(1.15, 0.40, 0.62),
                       Vec3::new(0.25, 0.0, -0.22));
        mesh
    }

    /// Messy fringe hair clumps: separate tapered locks over
    /// crown/fringe/sides (premium animation hair, not a cap).
    pub fn hair_clumps(r: f32, count: u32) -> Mesh {
        let mut mesh = Mesh::default();
        mesh.merge(&Mesh::sphere(r * 0.94, 40, 28),
                   Vec3::new(0.0, r * 0.58, -r * 0.42),
                   Vec3::new(0.92, 0.68, 0.90));
        let n = count.clamp(6, 40);
        for i in 0..n {
            let f = i as f32 / n as f32;
            let a = f * std::f32::consts::TAU;
            let front = (a.sin() * 0.5 + 0.5).powf(1.5);
            let len = r * (0.55 + front * 0.75
                + ((i * 37 % 10) as f32) * 0.035);
            let x = a.cos() * r * 0.72;
            let z = a.sin() * r * 0.62 - r * 0.10;
            let y = r * (0.78 - front * 0.22);
            mesh.merge_rot(&Mesh::cone(r * 0.20, len, 14),
                Vec3::new(x, y, z), Vec3::new(0.9, 1.0, 0.62),
                Vec3::new(2.55 - front * 0.55, 0.0, -a.cos() * 0.65));
        }
        mesh
    }

    /// Serpent staff/prop: S-curve tube body + head + jaw +
    /// forked tongue, one mesh. Origin at tail, head at top
    /// (+Y `len`), front +Z. Pair with emissive finish.
    pub fn serpent(len: f32, radius: f32) -> Mesh {
        let rows = 56u32; let segs = 22u32;
        let spine = |t: f32| -> Vec3 {
            Vec3::new((t * 4.6).sin() * len * 0.16 * (1.0 - t * 0.35),
                      t * len,
                      (t * 3.1).cos() * len * 0.03)
        };
        let mut mesh = Mesh::default();
        let p0 = spine(0.0);
        mesh.push(p0 + Vec3::new(0.0, -radius, 0.0),
                  Vec3::new(0.0, -1.0, 0.0), [0.5, 0.0]);
        for row in 0..=rows {
            let t = row as f32 / rows as f32;
            let c = spine(t);
            let r = radius * (0.35 + 0.75 * (t * 2.4).min(1.0))
                * (1.0 - 0.25 * t);
            for seg in 0..=segs {
                let a = if seg == segs { 0.0 }
                    else { seg as f32 / segs as f32
                           * std::f32::consts::TAU };
                let dir = Vec3::new(a.cos(), 0.0, a.sin());
                mesh.push(c + dir * r, dir,
                          [seg as f32 / segs as f32, t]);
            }
        }
        let stride = segs + 1;
        for seg in 0..segs {
            mesh.indices.push([0, 1 + seg, 1 + seg + 1]);
        }
        for row in 0..rows {
            let base = 1 + row * stride;
            for seg in 0..segs {
                let (a, b) = (base + seg, base + seg + 1);
                let (c, d) = (a + stride, b + stride);
                mesh.indices.push([a, c, b]);
                mesh.indices.push([b, c, d]);
            }
        }
        // Head: flattened skull + open jaw + tongue + crest.
        let hp = spine(1.0) + Vec3::new(len * 0.05, radius * 1.6, 0.0);
        mesh.merge(&Mesh::sphere(radius * 1.65, 32, 22), hp,
                   Vec3::new(1.25, 0.78, 0.92));
        mesh.merge_rot(&Mesh::cone(radius * 1.15, radius * 3.4, 20),
                       hp + Vec3::new(radius * 2.2, -radius * 0.5, 0.0),
                       Vec3::new(1.0, 1.0, 0.72),
                       Vec3::new(0.0, 0.0, -1.85));
        mesh.merge_rot(&Mesh::cone(radius * 0.85, radius * 2.6, 18),
                       hp + Vec3::new(radius * 1.9, -radius * 1.5, 0.0),
                       Vec3::new(1.0, 1.0, 0.6),
                       Vec3::new(0.0, 0.0, -1.25));
        for side in [-1.0f32, 1.0] {
            mesh.merge_rot(
                &Mesh::capsule(radius * 0.16, radius * 1.7, 10),
                hp + Vec3::new(radius * 3.6, -radius * 1.1,
                               side * radius * 0.35),
                Vec3::ONE,
                Vec3::new(side * 0.35, 0.0, -1.35));
            mesh.merge(&Mesh::sphere(radius * 0.42, 18, 12),
                       hp + Vec3::new(radius * 0.9, radius * 0.75,
                                      side * radius * 1.25),
                       Vec3::ONE);
        }
        mesh
    }

    pub fn merge(&mut self, other: &Mesh, offset: Vec3, scale: Vec3) {
        let base = self.positions.len() as u32;
        for i in 0..other.positions.len() {
            let p = other.positions[i];
            let n = other.normals[i];
            self.push(offset + Vec3::new(p.x * scale.x, p.y * scale.y,
                                         p.z * scale.z),
                      Vec3::new(n.x / scale.x.max(1e-6),
                                n.y / scale.y.max(1e-6),
                                n.z / scale.z.max(1e-6)).normalize(),
                      other.uv(i));
        }
        for tri in &other.indices {
            self.indices.push([tri[0] + base, tri[1] + base,
                               tri[2] + base]);
        }
    }
    /// Append another mesh with offset + scale + euler rotation
    /// (form-system fingers/thumbs/laces merged into one part).
    pub fn merge_rot(&mut self, other: &Mesh, offset: Vec3,
                     scale: Vec3, euler: Vec3) {
        let q = Quat::from_euler(euler.x, euler.y, euler.z);
        let base = self.positions.len() as u32;
        for i in 0..other.positions.len() {
            let p = other.positions[i];
            let n = other.normals[i];
            let sp = Vec3::new(p.x * scale.x, p.y * scale.y,
                               p.z * scale.z);
            let sn = Vec3::new(n.x / scale.x.max(1e-6),
                               n.y / scale.y.max(1e-6),
                               n.z / scale.z.max(1e-6)).normalize();
            self.push(offset + q.rotate(sp), q.rotate(sn),
                      other.uv(i));
        }
        for tri in &other.indices {
            self.indices.push([tri[0] + base, tri[1] + base,
                               tri[2] + base]);
        }
    }

}

#[derive(Clone, Copy, Debug)]
pub struct Transform {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self { position: Vec3::ZERO, rotation: Quat::IDENTITY, scale: Vec3::ONE }
    }
}

impl Transform {
    pub fn at(position: Vec3) -> Self {
        Self { position, ..Default::default() }
    }
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_trs(self.position, self.rotation, self.scale)
    }
}

/// Roadmap step 4 carve/subtract: a volume removed from one
/// part's surface (carved D-smile mouth, eye socket, panel
/// inset). Authored in the target node's local space — the
/// same space its children use — so the cavity follows the
/// part through animation. The renderer evaluates the carve
/// analytically per pixel: fragments inside the volume are
/// replaced by the cavity's far wall (ray ∩ carve shape),
/// shaded with the interior color and depth AO. This is true
/// CSG interior for a convex carve shape intersecting the
/// part's front surface; it does not change the part's
/// silhouette, and the far wall is the carve shape itself, so
/// keep carves shallower than the part is thick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarveShape { Ellipsoid, Box, DSmile }

#[derive(Clone, Copy, Debug)]
pub struct Carve {
    pub shape: CarveShape,
    /// Center in target-node local space.
    pub center: Vec3,
    /// Half-extents (ellipsoid radii / box half size), local.
    pub radii: Vec3,
    /// Soft rim width as a fraction of the smallest radius
    /// (0 = hard edge, 1 = very rounded lip), 0..=1.
    pub softness: f32,
    /// Cavity wall color; None = part color darkened.
    pub interior: Option<Color>,
}

impl Carve {
    pub fn validate(&self) -> Result<(), String> {
        if !(self.radii.x > 0.0 && self.radii.y > 0.0 && self.radii.z > 0.0) {
            return Err(format!("carve radii must be > 0, got ({}, {}, {})",
                               self.radii.x, self.radii.y, self.radii.z));
        }
        if !(0.0..=1.0).contains(&self.softness) {
            return Err(format!("carve softness {} outside 0..=1", self.softness));
        }
        Ok(())
    }
    /// Signed distance (local units, approximate for ellipsoid)
    /// from a local-space point to the carve surface.
    /// Negative inside the cavity volume.
    pub fn sdf_local(&self, p: Vec3) -> f32 {
        let q = p - self.center;
        match self.shape {
            CarveShape::Ellipsoid => {
                let u = Vec3::new(q.x / self.radii.x, q.y / self.radii.y,
                                  q.z / self.radii.z);
                let k0 = u.length();
                if k0 < 1e-8 { return -self.radii.x.min(self.radii.y).min(self.radii.z); }
                let k1 = Vec3::new(q.x / (self.radii.x * self.radii.x),
                                   q.y / (self.radii.y * self.radii.y),
                                   q.z / (self.radii.z * self.radii.z)).length();
                k0 * (k0 - 1.0) / k1.max(1e-8)
            }
            CarveShape::DSmile => {
                // Flat-top D: ellipsoid clipped by the plane
                // y <= 0.32*ry (straight top edge under the
                // teeth, round bottom/sides). Intersection SDF
                // is the max of the two SDFs.
                let ell = Carve { shape: CarveShape::Ellipsoid, ..*self }
                    .sdf_local(p);
                ell.max(q.y - 0.32 * self.radii.y)
            }
            CarveShape::Box => {
                let d = Vec3::new(q.x.abs() - self.radii.x,
                                  q.y.abs() - self.radii.y,
                                  q.z.abs() - self.radii.z);
                let outside = Vec3::new(d.x.max(0.0), d.y.max(0.0), d.z.max(0.0)).length();
                outside + d.x.max(d.y).max(d.z).min(0.0)
            }
        }
    }
}

/// Phase 3 skinning: one joint influencing a skinned mesh.
/// `bind_rel` is the joint node's transform relative to the
/// mesh node in bind (rest) pose; at render time the skin
/// matrix is `posed_rel * inverse(bind_rel)`, so rest pose
/// deforms by exactly identity.
#[derive(Clone, Debug)]
pub struct SkinJoint {
    pub name: String,
    pub bind_rel: Mat4,
}

/// Linear-blend skinning data for one mesh node: up to 4
/// joints, per-vertex weights (rows sum to 1). Shared via Arc
/// so posing clones of the tree stay cheap. The renderer
/// deforms vertices/normals in collect(); unskinned nodes
/// (skin = None, almost everything) render byte-identically.
#[derive(Clone, Debug)]
pub struct Skin {
    pub joints: Vec<SkinJoint>,
    pub weights: Vec<[f32; 4]>,
}

impl Skin {
    pub fn validate(&self, vertex_count: usize) -> Result<(), String> {
        if self.joints.is_empty() || self.joints.len() > 4 {
            return Err(format!(
                "skin joints {} outside 1..=4", self.joints.len()));
        }
        if self.weights.len() != vertex_count {
            return Err(format!(
                "skin weights {} != vertices {vertex_count}",
                self.weights.len()));
        }
        for (i, w) in self.weights.iter().enumerate() {
            let sum: f32 = w.iter().sum();
            if !w.iter().all(|v| v.is_finite() && *v >= 0.0)
                || (sum - 1.0).abs() > 1e-3 {
                return Err(format!(
                    "skin weight row {i} {w:?} must be >= 0 and sum to 1"));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct Node {
    pub name: String,
    pub transform: Transform,
    pub mesh: Option<Mesh>,
    pub material: Option<Material>,
    pub children: Vec<Node>,
    pub visible: bool,
    /// Phase 3 LBS skinning for this node's mesh (None = rigid).
    pub skin: Option<std::sync::Arc<Skin>>,
    /// Carve/subtract volumes applied to this node's mesh only
    /// (children such as teeth/tongue inside a mouth cavity are
    /// not carved). Empty for almost every node.
    pub carves: Vec<Carve>,
    /// Real image albedo texture (decoded PNG/JPEG via
    /// killer-render, or painted/procedural Texture). None =
    /// procedural pattern only, exactly the legacy look.
    pub texture: Option<std::sync::Arc<crate::texture::Texture>>,
}

impl Node {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            transform: Transform::default(),
            mesh: None,
            material: None,
            children: Vec::new(),
            visible: true,
            skin: None,
            carves: Vec::new(),
            texture: None,
        }
    }
    pub fn with_skin(mut self, skin: Skin) -> Self {
        self.skin = Some(std::sync::Arc::new(skin));
        self
    }
    pub fn with_texture(mut self, texture: crate::texture::Texture) -> Self {
        self.texture = Some(std::sync::Arc::new(texture));
        self
    }
    pub fn with_carve(mut self, carve: Carve) -> Self {
        self.carves.push(carve);
        self
    }
    pub fn with_mesh(mut self, mesh: Mesh, material: Material) -> Self {
        self.mesh = Some(mesh);
        self.material = Some(material);
        self
    }
    pub fn at(mut self, position: Vec3) -> Self {
        self.transform.position = position;
        self
    }
    pub fn scaled(mut self, scale: Vec3) -> Self {
        self.transform.scale = scale;
        self
    }
    pub fn rotated(mut self, rotation: Quat) -> Self {
        self.transform.rotation = rotation;
        self
    }
    pub fn add(mut self, child: Node) -> Self {
        self.children.push(child);
        self
    }

    pub fn find_mut(&mut self, name: &str) -> Option<&mut Node> {
        if self.name == name {
            return Some(self);
        }
        for child in &mut self.children {
            if let Some(found) = child.find_mut(name) {
                return Some(found);
            }
        }
        None
    }
    pub fn find(&self, name: &str) -> Option<&Node> {
        if self.name == name {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(name))
    }
    /// Mesh finish pass over this whole character subtree.
    /// Skinned meshes are left alone (finish before skinning).
    /// Returns (parts finished, mean movement).
    pub fn finish_recursive(&mut self, amount: f32, crease_deg: f32) -> (usize, f32) {
        let (mut parts, mut moved) = (0usize, 0.0f32);
        // Identity spikes stay sharp: leaf crowns/hair/headband
        // tails are authored silhouettes, not noise to smooth.
        let lower = self.name.to_lowercase();
        let identity_spike = ["leaf", "crown", "spike", "hair", "tail"]
            .iter().any(|k| lower.contains(k));
        if self.skin.is_none() && !identity_spike {
            if let Some(mesh) = &mut self.mesh {
                let m = mesh.finish(amount, crease_deg);
                if m > 0.0 { parts += 1; moved += m; }
            }
        }
        for child in &mut self.children {
            let (p, m) = child.finish_recursive(amount, crease_deg);
            parts += p; moved += m;
        }
        (parts, if parts > 0 { moved / parts as f32 } else { 0.0 })
    }
    /// Wavefront OBJ export of this subtree in world space:
    /// one `o <part>` group per visible mesh node, v/vt/vn/f
    /// with the part's material color as a comment. Proof
    /// artifact for the continuous mesh (open in any DCC to
    /// inspect topology/UVs); carves are renderer-analytic
    /// and are not baked into the export.
    pub fn to_obj(&self) -> String {
        fn walk(node: &Node, parent: Mat4, out: &mut String,
                base: &mut u32) {
            if !node.visible { return; }
            let world = parent * node.transform.matrix();
            if let Some(mesh) = &node.mesh {
                if !mesh.positions.is_empty() && !mesh.indices.is_empty() {
                    let c = node.material.map(|m| m.color)
                        .unwrap_or(Color::rgb(1.0, 1.0, 1.0));
                    out.push_str(&format!(
                        "o {}\n# material rgb {:.3} {:.3} {:.3}\n",
                        node.name, c.r, c.g, c.b));
                    for p in &mesh.positions {
                        let w = world.transform_point(*p);
                        out.push_str(&format!("v {:.5} {:.5} {:.5}\n",
                            w.x, w.y, w.z));
                    }
                    for i in 0..mesh.positions.len() {
                        let uv = mesh.uv(i);
                        out.push_str(&format!("vt {:.5} {:.5}\n",
                            uv[0], uv[1]));
                    }
                    for n in &mesh.normals {
                        let w = world.transform_normal(*n).normalize();
                        out.push_str(&format!("vn {:.5} {:.5} {:.5}\n",
                            w.x, w.y, w.z));
                    }
                    for t in &mesh.indices {
                        let (a, b, cc) = (t[0] + 1 + *base,
                            t[1] + 1 + *base, t[2] + 1 + *base);
                        out.push_str(&format!(
                            "f {a}/{a}/{a} {b}/{b}/{b} {cc}/{cc}/{cc}\n"));
                    }
                    *base += mesh.positions.len() as u32;
                }
            }
            for child in &node.children {
                walk(child, world, out, base);
            }
        }
        let mut out = format!("# K-Studios OBJ export: {}\n", self.name);
        let mut base = 0u32;
        walk(self, Mat4::IDENTITY, &mut out, &mut base);
        out
    }

    pub fn count_nodes(&self) -> usize {
        1 + self.children.iter().map(|c| c.count_nodes()).sum::<usize>()
    }
    /// Planning P2 measured pin source: world-space centre +
    /// size of one named part's OWN mesh (children excluded, so
    /// a Body pin measures the body, not crown+cape+arms), plus
    /// mean world scale. None when the part is missing, hidden,
    /// or meshless — the gate then fails honestly instead of
    /// trusting the authored card (P1 self-check).
    pub fn measured_part(&self, part: &str)
        -> Option<(Vec3, Vec3, f32)> {
        fn walk(node: &Node, parent: Mat4, part: &str, pscale: Vec3)
            -> Option<(Vec3, Vec3, f32)> {
            if !node.visible { return None; }
            let world = parent * node.transform.matrix();
            let wscale = Vec3::new(pscale.x * node.transform.scale.x,
                                   pscale.y * node.transform.scale.y,
                                   pscale.z * node.transform.scale.z);
            if node.name == part {
                let mesh = node.mesh.as_ref()?;
                if mesh.positions.is_empty() { return None; }
                let (lo, hi) = mesh.bounds();
                let (mut wlo, mut whi) = (Vec3::new(f32::MAX, f32::MAX, f32::MAX),
                                          Vec3::new(f32::MIN, f32::MIN, f32::MIN));
                for cx in [lo.x, hi.x] { for cy in [lo.y, hi.y] {
                    for cz in [lo.z, hi.z] {
                        let p = world.transform_point(Vec3::new(cx, cy, cz));
                        wlo = Vec3::new(wlo.x.min(p.x), wlo.y.min(p.y), wlo.z.min(p.z));
                        whi = Vec3::new(whi.x.max(p.x), whi.y.max(p.y), whi.z.max(p.z));
                    }
                } }
                // Mean world scale from the transform chain
                // (AABB ratio inflates under rotation — a yawed
                // shoe measured 1.39 for a scale-1.0 part).
                let we = whi - wlo;
                let mean = (wscale.x.abs() + wscale.y.abs()
                            + wscale.z.abs()) / 3.0;
                return Some(((wlo + whi) * 0.5, we, mean));
            }
            node.children.iter().find_map(|c| walk(c, world, part, wscale))
        }
        walk(self, Mat4::IDENTITY, part, Vec3::ONE)
    }
    /// Names of every visible mesh-bearing part (identity
    /// presence check source for Planning P2).
    pub fn mesh_part_names(&self) -> Vec<String> {
        fn walk(node: &Node, out: &mut Vec<String>) {
            if !node.visible { return; }
            if node.mesh.as_ref().is_some_and(|m| !m.positions.is_empty()) {
                out.push(node.name.clone());
            }
            for c in &node.children { walk(c, out); }
        }
        let mut out = Vec::new();
        walk(self, &mut out);
        out
    }
    /// World-space bounds of every visible mesh under this node
    /// (roadmap step 6 poster fit). The studio floor disc is
    /// excluded — it is set dressing, not subject; including its
    /// 42-unit radius would frame the whole cyclorama. Bounds
    /// corners are transformed, so rotated parts are framed
    /// conservatively. None when nothing visible has a mesh.
    pub fn world_bounds(&self) -> Option<(Vec3, Vec3)> {
        fn walk(node: &Node, parent: Mat4, acc: &mut Option<(Vec3, Vec3)>) {
            if !node.visible { return; }
            let world = parent * node.transform.matrix();
            if node.name != "StudioFloor" {
                if let Some(mesh) = &node.mesh {
                    if !mesh.positions.is_empty() {
                        let (mut lo, mut hi) = mesh.bounds();
                        if node.skin.is_some() {
                            // Bent limbs leave the rest bounds;
                            // inflate so poster framing keeps
                            // the posed limb in frame.
                            let pad = (hi - lo) * 0.55;
                            lo = lo - pad; hi = hi + pad;
                        }
                        for cx in [lo.x, hi.x] { for cy in [lo.y, hi.y] {
                            for cz in [lo.z, hi.z] {
                                let p = world.transform_point(Vec3::new(cx, cy, cz));
                                if !(p.x.is_finite() && p.y.is_finite() && p.z.is_finite()) {
                                    continue;
                                }
                                *acc = Some(match *acc {
                                    None => (p, p),
                                    Some((a, b)) => (
                                        Vec3::new(a.x.min(p.x), a.y.min(p.y), a.z.min(p.z)),
                                        Vec3::new(b.x.max(p.x), b.y.max(p.y), b.z.max(p.z)),
                                    ),
                                });
                            }
                        } }
                    }
                }
            }
            for child in &node.children { walk(child, world, acc); }
        }
        let mut acc = None;
        walk(self, Mat4::IDENTITY, &mut acc);
        acc
    }
}

/// Hero presentation modes (cute switch): the same authored
/// fighter character, re-proportioned at render time. The
/// character file never changes — `hero.mode("cute")` in Killer
/// selects this transform for posters/movie, and the carousel
/// renders both modes from one definition.
pub const HERO_MODES: [&str; 2] = ["fighter", "cute"];

pub fn validate_hero_mode(mode: &str) -> Result<String, String> {
    let m = mode.trim().to_lowercase();
    if HERO_MODES.contains(&m.as_str()) {
        Ok(m)
    } else {
        Err(format!("hero mode '{mode}' unknown (fighter|cute)"))
    }
}

/// Apply a hero mode to a posed character root, in place.
/// "fighter" is the authored proportions (exact no-op, legacy
/// renders byte-identical). "cute" squashes the whole hero
/// (scale_y 0.86, width 1.10 — applied to top-level parts so
/// descendants inherit once, and so poster code overwriting the
/// root scale cannot lose it), grows the eyes (1.22x against
/// the squash), softens brows (thinner, angle halved toward
/// level), lifts lids so bigger eyes stay open, and shrinks
/// costume pieces to 0.9 so belts/capes read kid-sized.
pub fn apply_hero_mode(root: &mut Node, mode: &str) -> Result<(), String> {
    let mode = validate_hero_mode(mode)?;
    if mode == "fighter" {
        return Ok(());
    }
    const SQUASH_Y: f32 = 0.86;
    const WIDTH: f32 = 1.10;
    const EYE: f32 = 1.22;
    for child in &mut root.children {
        child.transform.position.x *= WIDTH;
        child.transform.position.y *= SQUASH_Y;
        child.transform.position.z *= 1.05;
        child.transform.scale.x *= WIDTH;
        child.transform.scale.y *= SQUASH_Y;
        child.transform.scale.z *= 1.05;
    }
    fn is_eye_part(name: &str) -> bool {
        ["Eye", "Iris", "Pupil"].iter().any(|p| name.contains(p))
    }
    fn is_costume_part(name: &str) -> bool {
        ["Sash", "Cape", "Headband", "Gi", "Belt", "Crown",
         "Wristband", "Cuff", "Lens", "Bridge", "Temple",
         "Leaf", "Laurel"].iter().any(|p| name.contains(p))
    }
    fn walk(node: &mut Node, in_costume: bool) {
        let name = node.name.clone();
        if is_eye_part(&name) {
            // Grow back against the global squash so eyes end
            // EYE x their fighter size in both axes.
            node.transform.scale.x *= EYE / WIDTH;
            node.transform.scale.y *= EYE / SQUASH_Y;
            node.transform.scale.z *= EYE / 1.05;
        } else if name.contains("Lid") {
            node.transform.scale.x *= EYE / WIDTH;
            node.transform.scale.y *= 0.72 / SQUASH_Y;
            node.transform.position.y += 0.05;
        } else if name.contains("Brow") {
            node.transform.scale.y *= 0.70;
            node.transform.rotation =
                Quat::IDENTITY.slerp(node.transform.rotation, 0.20);
            node.transform.position.y += 0.04;
        }
        let costume = is_costume_part(&name);
        if costume && !in_costume {
            node.transform.scale.x *= 0.90;
            node.transform.scale.y *= 0.90;
            node.transform.scale.z *= 0.90;
        }
        for child in &mut node.children {
            walk(child, in_costume || costume);
        }
    }
    for child in &mut root.children {
        walk(child, false);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub position: Vec3,
    pub target: Vec3,
    pub fov_degrees: f32,
    /// Focal length preset (24/35/50/85mm); fov derives from it.
    pub lens_mm: f32,
    /// DOF focus distance; 0 = track target distance.
    pub focus_distance: f32,
    /// DOF strength 0..1 (0 = everything sharp).
    pub aperture: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            position: Vec3::new(0.0, 2.2, 7.5),
            target: Vec3::new(0.0, 1.6, 0.0),
            fov_degrees: 42.0,
            lens_mm: 35.0,
            focus_distance: 0.0,
            aperture: 0.35,
        }
    }
}

impl Camera {
    /// Orbits around the target; angle in radians, height offset in world units.
    pub fn orbit(&mut self, angle: f32, radius: f32, height: f32) {
        self.position = Vec3::new(
            self.target.x + angle.sin() * radius,
            self.target.y + height,
            self.target.z + angle.cos() * radius,
        );
    }
}

/// Roadmap step 6 poster camera: framing authored in Killer for
/// one poster (studio.poster_camera / frame_all / poster_target /
/// poster_shift). Every field is optional — unset fields keep the
/// poster's built-in framing, so posters that never touch the
/// camera API render byte-identically to before. `fit_margin`
/// auto-frames the scene bounds (whole team in frame with that
/// fraction of the frame as margin on every side); an explicit
/// `distance` wins over the fit distance. `shift` moves the
/// subject in the frame by fractions of frame width/height
/// (positive x = subject right, positive y = subject up) for
/// composition headroom/floor balance.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PosterCamera {
    /// Orbit yaw around the target, degrees (0 = straight-on).
    pub yaw_degrees: Option<f32>,
    /// Camera elevation above the target, degrees.
    pub pitch_degrees: Option<f32>,
    /// Camera distance from the target, world units.
    pub distance: Option<f32>,
    /// Vertical field of view, degrees.
    pub fov_degrees: Option<f32>,
    /// Look-at target; default is the built-in target, or the
    /// bounds center when fitting.
    pub target: Option<Vec3>,
    /// Auto-frame margin as a fraction of the frame, 0..=0.45.
    pub fit_margin: Option<f32>,
    /// Subject shift in frame fractions, each -0.5..=0.5.
    pub shift: (f32, f32),
}

impl PosterCamera {
    pub fn validate(&self) -> Result<(), String> {
        let range = |name: &str, v: Option<f32>, lo: f32, hi: f32| -> Result<(), String> {
            match v {
                Some(v) if !(lo..=hi).contains(&v) =>
                    Err(format!("poster camera {name} {v} outside {lo}..={hi}")),
                _ => Ok(()),
            }
        };
        range("yaw", self.yaw_degrees, -180.0, 180.0)?;
        range("pitch", self.pitch_degrees, -60.0, 60.0)?;
        range("distance", self.distance, 0.5, 80.0)?;
        range("fov", self.fov_degrees, 10.0, 90.0)?;
        range("fit margin", self.fit_margin, 0.0, 0.45)?;
        for (name, v) in [("shift x", self.shift.0), ("shift y", self.shift.1)] {
            if !(-0.5..=0.5).contains(&v) {
                return Err(format!("poster camera {name} {v} outside -0.5..=0.5"));
            }
        }
        if let Some(t) = self.target {
            if !(t.x.is_finite() && t.y.is_finite() && t.z.is_finite()) {
                return Err("poster camera target must be finite".into());
            }
        }
        Ok(())
    }

    /// Applies this framing to `camera`, which the caller has
    /// already set to the poster's built-in default. `bounds` is
    /// the world-space subject bounds used by the fit mode;
    /// `aspect` is frame width / height. Deterministic.
    pub fn apply(&self, camera: &mut Camera, bounds: Option<(Vec3, Vec3)>, aspect: f32) {
        let aspect = if aspect.is_finite() && aspect > 0.0 { aspect } else { 4.0 / 3.0 };
        let fov = self.fov_degrees.unwrap_or(camera.fov_degrees);
        // Current framing as the fallback for every unset field.
        let rel = camera.position - camera.target;
        let current_distance = rel.length().max(0.5);
        let yaw = self.yaw_degrees.map(|d| d.to_radians())
            .unwrap_or_else(|| rel.x.atan2(rel.z));
        let pitch = self.pitch_degrees.map(|d| d.to_radians())
            .unwrap_or_else(|| (rel.y / current_distance).asin());
        let target = self.target
            .or_else(|| match (self.fit_margin, bounds) {
                (Some(_), Some((lo, hi))) => Some((lo + hi) * 0.5),
                _ => None,
            })
            .unwrap_or(camera.target);
        // Unit vector from target toward the camera.
        let dir = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(),
                            yaw.cos() * pitch.cos());
        let distance = self.distance.or_else(|| {
            let (margin, (lo, hi)) = (self.fit_margin?, bounds?);
            let forward = dir * -1.0;
            let right = forward.cross(Vec3::Y).normalize();
            let up = right.cross(forward).normalize();
            let tan_half = (fov.to_radians() * 0.5).tan().max(1e-4);
            // Shift eats into the margin on its axis.
            let allow_x = (1.0 - 2.0 * (margin + self.shift.0.abs())).max(0.05);
            let allow_y = (1.0 - 2.0 * (margin + self.shift.1.abs())).max(0.05);
            let mut need = 0.5f32;
            for cx in [lo.x, hi.x] { for cy in [lo.y, hi.y] { for cz in [lo.z, hi.z] {
                let r = Vec3::new(cx, cy, cz) - target;
                let toward = r.dot(dir);
                need = need.max(toward + r.dot(right).abs()
                    / (tan_half * aspect * allow_x));
                need = need.max(toward + r.dot(up).abs()
                    / (tan_half * allow_y));
            } } }
            Some(need)
        }).unwrap_or(current_distance);
        let forward = dir * -1.0;
        let right = forward.cross(Vec3::Y).normalize();
        let up = right.cross(forward).normalize();
        let tan_half = (fov.to_radians() * 0.5).tan();
        // Shift the subject in-frame: move camera + target the
        // opposite way along the camera axes.
        let offset = right * (-self.shift.0 * 2.0 * distance * tan_half * aspect)
            + up * (-self.shift.1 * 2.0 * distance * tan_half);
        camera.target = target + offset;
        camera.position = target + dir * distance + offset;
        camera.fov_degrees = fov;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Light {
    pub direction: Vec3,
    pub color: Color,
    pub intensity: f32,
    /// Area-light approximation: angular radius of the emitter.
    /// Widens specular highlights + softens shadow sampling.
    pub area_radius: f32,
    /// World position for point/area falloff; None = directional.
    pub position: Option<Vec3>,
}

impl Light {
    pub fn sun() -> Self {
        Self {
            direction: Vec3::new(-0.5, -1.0, -0.35).normalize(),
            color: Color::rgb(1.0, 0.96, 0.88),
            intensity: 1.15,
            area_radius: 0.06,
            position: None,
        }
    }
}

/// Visual Quality 3.0 quality profiles: same character assets,
/// skeleton, animation and materials — only the rendering
/// profile changes (Sai: STYLIZED identity vs CINEMATIC surface).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QualityProfile { Fast, Stylized, Cinematic, Ultra }
impl QualityProfile {
    pub fn name(self) -> &'static str {
        match self { QualityProfile::Fast => "FAST",
                     QualityProfile::Stylized => "STYLIZED",
                     QualityProfile::Cinematic => "CINEMATIC",
                     QualityProfile::Ultra => "ULTRA" }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "fast" | "draft" => Some(QualityProfile::Fast),
            "stylized" | "style" => Some(QualityProfile::Stylized),
            "cinematic" | "cine" => Some(QualityProfile::Cinematic),
            // Native Quality (own renderer, NOT Blender/Cycles):
            // AgX-like tone + area softbox + PBR roughness floor
            // + edge-aware denoise, driven by this profile.
            "ultra" => Some(QualityProfile::Ultra),
            _ => None,
        }
    }
    /// Micro-detail multiplier applied by the renderer.
    pub fn detail_scale(self) -> f32 {
        match self { QualityProfile::Fast => 0.25,
                     QualityProfile::Stylized => 0.45,
                     QualityProfile::Cinematic => 1.0,
                     QualityProfile::Ultra => 1.25 }
    }
}

#[derive(Clone, Debug)]
pub struct Scene {
    pub root: Node,
    pub camera: Camera,
    pub lights: Vec<Light>,
    pub sky_top: Color,
    pub sky_bottom: Color,
    pub ambient: f32,
    /// Studio backdrop: radial gradient center/edge + floor color.
    /// When `studio_backdrop` is true the renderer draws a clean
    /// reference-style gradient studio background instead of sky.
    pub studio_backdrop: bool,
    /// Display-exact backdrop: authored backdrop colors are written
    /// to the frame as authored (sRGB), bypassing the filmic grade
    /// that otherwise tone-maps a white cyclorama down to grey.
    /// Used for hex backdrops and the named "white" backdrop;
    /// named color backdrops keep the graded look.
    pub backdrop_display_exact: bool,
    pub backdrop_center: Color,
    pub backdrop_edge: Color,
    pub floor_color: Color,
    /// Reflection-probe / environment approximation: gradient env
    /// sampled by reflection direction (image-based lighting approx).
    pub env_top: Color,
    pub env_horizon: Color,
    pub env_bottom: Color,
    pub env_intensity: f32,
    /// Visual Quality 3.0: STYLIZED / CINEMATIC profile (same assets).
    pub profile: QualityProfile,
    /// One-bounce GI / irradiance-probe strength (0..1).
    pub gi_strength: f32,
    /// Contact-shadow darkening near the ground / crevices (0..1).
    pub contact_shadow: f32,
    /// Volumetric fog / light-shaft density (0..1).
    pub volumetric_density: f32,
    pub volumetric_color: Color,
    /// Roadmap step 7 post quality: soft shadows, screen-space
    /// AO and emission bloom. Defaults are ON with tasteful
    /// values; studio.post(...) in Killer overrides per scene,
    /// all-zero strengths restore the pre-step-7 look.
    pub post: PostSettings,
    /// Material+light rich preset (studio.rich in Killer).
    /// None = legacy lighting/material response exactly.
    pub rich: Option<RichSettings>,
}

/// Shadow / AO / bloom settings (roadmap step 7). Radii are in
/// pixels at 1080p frame height and scale with resolution.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PostSettings {
    /// PCF penumbra width + floor pool softness (0..1).
    pub shadow_softness: f32,
    /// Screen-space AO strength (0..1).
    pub ao_strength: f32,
    /// AO sampling radius, px at 1080p (0..=96).
    pub ao_radius: f32,
    /// Emission bloom strength (0..1).
    pub bloom_strength: f32,
    /// Bloom blur radius, px at 1080p (0..=96).
    pub bloom_radius: f32,
}

impl Default for PostSettings {
    fn default() -> Self {
        Self { shadow_softness: 0.65, ao_strength: 0.55,
               ao_radius: 26.0, bloom_strength: 0.55,
               bloom_radius: 18.0 }
    }
}

impl PostSettings {
    /// All effects off (pre-step-7 look, as close as possible).
    pub fn off() -> Self {
        Self { shadow_softness: 0.0, ao_strength: 0.0,
               bloom_strength: 0.0, ..Self::default() }
    }
    pub fn validate(&self) -> Result<(), String> {
        let unit = |name: &str, v: f32| -> Result<(), String> {
            if (0.0..=1.0).contains(&v) { Ok(()) } else {
                Err(format!("post {name} {v} out of range 0..=1"))
            }
        };
        unit("shadow_softness", self.shadow_softness)?;
        unit("ao_strength", self.ao_strength)?;
        unit("bloom_strength", self.bloom_strength)?;
        for (name, v) in [("ao_radius", self.ao_radius),
                          ("bloom_radius", self.bloom_radius)] {
            if !(0.0..=96.0).contains(&v) {
                return Err(format!("post {name} {v} out of range 0..=96"));
            }
        }
        Ok(())
    }
}

/// Material+light rich preset: ONE Killer call
/// (`studio.rich("vinyl" [, strength])`) tunes the whole
/// first-impression look — key/fill/rim lights, cyclorama
/// centre glow, floor light pool, material gloss, saturation,
/// SSS rim and shadow/AO/bloom post — instead of fixing every
/// character separately. Strength 1 = preset, 0 = legacy
/// values, up to 1.5 pushes further. Defaults (no call)
/// reproduce the legacy look exactly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RichSettings {
    pub key: f32, pub fill: f32, pub rim: f32,
    pub ambient: f32, pub env: f32,
    pub saturation: f32, pub gloss: f32, pub sss: f32,
    pub backdrop_glow: f32, pub floor_pool: f32,
    pub post: PostSettings,
    /// Cinematic rig: hard 45-degree key, cyan rim, low fill.
    pub cinematic: bool,
}
impl RichSettings {
    pub fn preset(name: &str, strength: Option<f32>) -> Result<Self, String> {
        let strength = strength.unwrap_or(1.0);
        if !(0.0..=1.5).contains(&strength) {
            return Err(format!("rich strength {strength} outside 0..=1.5"));
        }
        // (key, fill, rim, ambient, env, saturation, gloss, sss,
        //  glow, pool, post shadow/ao/bloom)
        let v = match name.trim().to_lowercase().as_str() {
            // Fruit heroes / vinyl toys: bright centre, saturated
            // gloss, strong rim separation, soft pool.
            "vinyl" => (1.36, 0.58, 1.08, 0.36, 0.52, 1.10, 1.40, 1.24,
                        0.58, 0.52, (0.82, 0.50, 0.42)),
            // Reference studio: clean white, gentle saturation,
            // calm bloom (cat/philosopher/mech/crystal range).
            "studio" => (1.16, 0.54, 0.72, 0.36, 0.66, 1.10, 1.14, 1.08,
                         0.36, 0.42, (0.86, 0.46, 0.32)),
            // Hero/TitanX: harder key, blue-ish rim punch, bloom.
            "hero" => (1.42, 0.46, 1.30, 0.31, 1.02, 1.13, 1.28, 1.02,
                       0.46, 0.56, (0.74, 0.52, 0.72)),
            // HUMAN FINISH cinematic: hard key, low fill (shadow
            // stays shadow), strong cyan rim, deep AO, bloom spill.
            "cinematic" => (1.72, 0.38, 1.50, 0.30, 0.72, 1.09, 1.06, 1.18,
                       0.24, 0.34, (0.34, 0.74, 0.88)),
            other => return Err(format!(
                "unknown rich preset '{other}' (vinyl/studio/hero/cinematic)")),
        };
        // Legacy studio values are the strength-0 anchor.
        let legacy = (1.18, 0.52, 0.55, 0.34, 0.65, 1.0, 1.0, 1.0,
                      0.0, 0.0, (0.65, 0.55, 0.55));
        let mix = |a: f32, b: f32| a + (b - a) * strength;
        Ok(Self {
            key: mix(legacy.0, v.0), fill: mix(legacy.1, v.1),
            rim: mix(legacy.2, v.2), ambient: mix(legacy.3, v.3),
            env: mix(legacy.4, v.4), saturation: mix(legacy.5, v.5),
            gloss: mix(legacy.6, v.6), sss: mix(legacy.7, v.7),
            backdrop_glow: mix(legacy.8, v.8),
            floor_pool: mix(legacy.9, v.9),
            post: PostSettings {
                shadow_softness: mix(legacy.10.0, v.10.0),
                ao_strength: mix(legacy.10.1, v.10.1),
                bloom_strength: mix(legacy.10.2, v.10.2),
                ..PostSettings::default()
            },
            cinematic: name.trim().eq_ignore_ascii_case("cinematic"),
        })
    }
}

impl Scene {
    pub fn new() -> Self {
        Self {
            root: Node::new("Scene"),
            camera: Camera::default(),
            lights: vec![Light::sun()],
            sky_top: Color::rgb(0.35, 0.65, 1.0),
            sky_bottom: Color::rgb(0.85, 0.95, 1.0),
            ambient: 0.42,
            studio_backdrop: false,
            backdrop_display_exact: false,
            backdrop_center: Color::rgb(0.62, 0.35, 0.95),
            backdrop_edge: Color::rgb(0.32, 0.08, 0.62),
            floor_color: Color::rgb(0.40, 0.14, 0.72),
            env_top: Color::rgb(0.45, 0.65, 1.0),
            env_horizon: Color::rgb(0.90, 0.95, 1.0),
            env_bottom: Color::rgb(0.30, 0.45, 0.28),
            env_intensity: 0.55,
            profile: QualityProfile::Stylized,
            gi_strength: 0.35,
            contact_shadow: 0.45,
            volumetric_density: 0.12,
            volumetric_color: Color::rgb(0.55, 0.48, 0.78),
            post: PostSettings::default(),
            rich: None,
        }
    }

    /// Switch STYLIZED <-> CINEMATIC without touching any asset:
    /// only profile-driven lighting/detail parameters change.
    pub fn apply_profile(&mut self, profile: QualityProfile) {
        self.profile = profile;
        match profile {
            QualityProfile::Fast => {
                self.gi_strength = 0.15;
                self.contact_shadow = 0.30;
                self.volumetric_density = 0.0;
            }
            QualityProfile::Stylized => {
                self.gi_strength = 0.35;
                self.contact_shadow = 0.45;
                self.volumetric_density = 0.12;
            }
            QualityProfile::Cinematic => {
                self.gi_strength = 0.85;
                self.contact_shadow = 0.85;
                self.volumetric_density = 0.42;
            }
            QualityProfile::Ultra => {
                self.gi_strength = 0.95;
                self.contact_shadow = 0.92;
                self.volumetric_density = 0.44;
            }
        }
    }

    /// Apply a material+light rich preset: replace the light
    /// rig with tuned key/fill/rim, lift ambient/env, set post.
    /// Renderer reads `rich` for backdrop glow, floor pool,
    /// saturation, gloss and SSS rim. Authored studio.post
    /// after this still wins (applied later by the plan).
    pub fn apply_rich(&mut self, rich: RichSettings) {
        self.rich = Some(rich);
        self.ambient = rich.ambient;
        self.env_intensity = rich.env;
        self.post = rich.post;
        self.gi_strength = self.gi_strength.max(0.55);
        self.contact_shadow = self.contact_shadow.max(0.55);
        self.lights = if rich.cinematic {
            vec![
            // Hard key at ~45 degrees, small area = crisp shadow.
            Light { direction: Vec3::new(-0.62, -0.72, -0.45).normalize(),
                    color: Color::rgb(1.0, 0.96, 0.88),
                    intensity: rich.key, area_radius: 0.10, position: None },
            Light { direction: Vec3::new(0.68, -0.30, -0.72).normalize(),
                    color: Color::rgb(0.82, 0.90, 1.0),
                    intensity: rich.fill, area_radius: 0.40, position: None },
            // Cyan rim from behind: silhouette separation.
            Light { direction: Vec3::new(0.34, -0.42, 0.92).normalize(),
                    color: Color::rgb(0.32, 0.85, 1.0),
                    intensity: rich.rim, area_radius: 0.14, position: None },
            ]
        } else { vec![
            Light { direction: Vec3::new(-0.42, -0.82, -0.58).normalize(),
                    color: Color::rgb(1.0, 0.98, 0.93),
                    intensity: rich.key, area_radius: 0.42, position: None },
            Light { direction: Vec3::new(0.68, -0.30, -0.72).normalize(),
                    color: Color::rgb(0.90, 0.95, 1.0),
                    intensity: rich.fill, area_radius: 0.36, position: None },
            Light { direction: Vec3::new(0.30, -0.50, 0.88).normalize(),
                    color: Color::rgb(1.0, 1.0, 1.0),
                    intensity: rich.rim, area_radius: 0.26, position: None },
        ] };
    }

    /// Clean studio stage: seamless radial-gradient backdrop + floor,
    /// three-point lighting (key / fill / rim) for hero posters.
    pub fn studio(center: Color, edge: Color, floor: Color) -> Scene {
        let mut scene = Scene::new();
        scene.studio_backdrop = true;
        scene.env_top = center;
        scene.env_horizon = center.scaled(0.75);
        scene.env_bottom = floor;
        scene.env_intensity = 0.65;
        scene.backdrop_center = center;
        scene.backdrop_edge = edge;
        scene.floor_color = floor;
        // Soft studio (reference range): big softbox key + gentle
        // fill + weak rim, higher ambient so shadows stay soft and
        // materials read satin, not hard plastic.
        scene.ambient = 0.34;
        scene.lights = vec![
            Light { direction: Vec3::new(-0.45, -0.85, -0.55).normalize(),
                    color: Color::rgb(1.0, 0.98, 0.94), intensity: 1.18, area_radius: 0.38, position: None },
            Light { direction: Vec3::new(0.65, -0.35, -0.75).normalize(),
                    color: Color::rgb(0.88, 0.94, 1.0), intensity: 0.52, area_radius: 0.32, position: None },
            Light { direction: Vec3::new(0.25, -0.55, 0.85).normalize(),
                    color: Color::rgb(1.0, 1.0, 1.0), intensity: 0.55, area_radius: 0.24, position: None },
        ];
        // Seamless cyclorama: floor carries backdrop color so no horizon line.
        // Floor tinted from backdrop center so the horizon melts
        // into the radial gradient (seamless cyclorama).
        // Heroes push: floor emissive solved so the shaded floor
        // lands on the backdrop's floor_tone (center*0.72 through
        // the same grade) — horizon melts instead of cutting.
        let mut floor_mat = Material::matte(center.scaled(0.02));
        floor_mat.emissive = center.scaled(0.88);
        floor_mat.ao = 0.0; floor_mat.specular = 0.0;
        let _ = floor;
        floor_mat.shininess = 0.0;
        floor_mat.clearcoat = 0.0;
        floor_mat.subsurface = 0.0;
        floor_mat.variation = 0.0; floor_mat.normal_strength = 0.0; floor_mat.height = 0.0;
        let ground = Node::new("StudioFloor")
            .with_mesh(Mesh::disc(42.0, 64), floor_mat);
        scene.root.children.push(ground);
        scene
    }

    /// Studio stage whose backdrop is display-exact: the authored
    /// center/edge colors reach the frame unchanged (no filmic
    /// darkening, no vignette), so "#FFFFFF" renders seamless white
    /// instead of grey. Floor still gets the soft contact blob.
    pub fn studio_display_exact(center: Color, edge: Color, floor: Color) -> Scene {
        let mut scene = Self::studio(center, edge, floor);
        scene.backdrop_display_exact = true;
        scene
    }

    /// Cinematic magic-forest stage: ground disc, fruit trees, mushrooms.
    pub fn magic_forest() -> Scene {
        let mut scene = Scene::new();
        let ground = Node::new("Ground")
            .with_mesh(Mesh::disc(14.0, 48), Material::matte(Color::rgb(0.25, 0.72, 0.30)));
        scene.root.children.push(ground);
        // Backdrop hills
        for (i, x) in [-6.0, 0.0, 6.0].iter().enumerate() {
            let hill = Node::new(&format!("Hill{i}"))
                .with_mesh(Mesh::sphere(4.5, 24, 16), Material::matte(Color::rgb(0.30, 0.78, 0.38)))
                .at(Vec3::new(*x, -2.6, -9.0));
            scene.root.children.push(hill);
        }
        // Fruit trees: trunk + canopy + glowing fruit dots
        let tree_spots = [(-3.4, -3.2), (3.6, -3.6), (-5.2, -1.0), (5.4, -0.6), (-2.6, -5.4), (2.8, -5.8)];
        for (i, (x, z)) in tree_spots.iter().enumerate() {
            let mut tree = Node::new(&format!("Tree{i}")).at(Vec3::new(*x, 0.0, *z));
            tree.children.push(
                Node::new("Trunk")
                    .with_mesh(Mesh::capsule(0.22, 1.6, 12), Material::matte(Color::rgb(0.45, 0.28, 0.15)))
                    .at(Vec3::new(0.0, 1.1, 0.0)),
            );
            tree.children.push(
                Node::new("Canopy")
                    .with_mesh(Mesh::sphere(1.25, 24, 16), Material::matte(Color::rgb(0.16, 0.62, 0.26)))
                    .at(Vec3::new(0.0, 2.9, 0.0)),
            );
            for j in 0..5 {
                let a = j as f32 * 1.256;
                tree.children.push(
                    Node::new(&format!("Fruit{j}"))
                        .with_mesh(
                            Mesh::sphere(0.16, 12, 8),
                            Material::glowing(Color::rgb(1.0, 0.35, 0.30), Color::rgb(0.35, 0.05, 0.02)),
                        )
                        .at(Vec3::new(a.cos() * 1.05, 2.7 + (j % 2) as f32 * 0.45, a.sin() * 1.05)),
                );
            }
            scene.root.children.push(tree);
        }
        // Mushrooms
        for (i, (x, z)) in [(-1.9, 1.6), (2.1, 1.9), (-3.0, 0.4)].iter().enumerate() {
            let mut shroom = Node::new(&format!("Mushroom{i}")).at(Vec3::new(*x, 0.0, *z));
            shroom.children.push(
                Node::new("Stem")
                    .with_mesh(Mesh::capsule(0.14, 0.35, 10), Material::matte(Color::rgb(1.0, 0.95, 0.85)))
                    .at(Vec3::new(0.0, 0.3, 0.0)),
            );
            shroom.children.push(
                Node::new("Cap")
                    .with_mesh(Mesh::sphere(0.42, 18, 10), Material::shiny(Color::rgb(0.95, 0.25, 0.35)))
                    .at(Vec3::new(0.0, 0.62, 0.0))
                    .scaled(Vec3::new(1.0, 0.55, 1.0)),
            );
            scene.root.children.push(shroom);
        }
        scene
    }

    /// Party-town stage (reusable environment system): pastel
    /// fruit-town houses, bunting, balloons, string lights and a
    /// checkered dance floor that fills the foreground, so a
    /// vertical frame has environment top-to-bottom instead of a
    /// gradient void. Authored from Killer as
    /// studio.background("party") / studio.environment("party").
    pub fn party_town() -> Scene {
        let mut scene = Scene::new();
        scene.sky_top = Color::rgb(0.36, 0.20, 0.78);
        scene.sky_bottom = Color::rgb(0.98, 0.62, 0.78);
        scene.env_top = Color::rgb(0.55, 0.45, 0.95);
        scene.env_horizon = Color::rgb(1.0, 0.75, 0.80);
        scene.env_bottom = Color::rgb(0.35, 0.25, 0.65);
        scene.env_intensity = 0.72;
        scene.ambient = 0.40;
        scene.lights = vec![
            Light { direction: Vec3::new(-0.45, -0.85, -0.55).normalize(),
                    color: Color::rgb(1.0, 0.96, 0.90), intensity: 1.15, area_radius: 0.38, position: None },
            Light { direction: Vec3::new(0.65, -0.35, -0.75).normalize(),
                    color: Color::rgb(0.85, 0.92, 1.0), intensity: 0.50, area_radius: 0.32, position: None },
            Light { direction: Vec3::new(0.25, -0.55, 0.85).normalize(),
                    color: Color::rgb(1.0, 0.80, 0.95), intensity: 0.55, area_radius: 0.24, position: None },
        ];
        // Checkered dance floor: alternating pastel tiles reaching
        // into the foreground (outside-video floor), plus a pink /
        // cyan dance disc at centre stage.
        let tile_cols = [
            Color::rgb(0.30, 0.85, 0.85), Color::rgb(0.55, 0.35, 0.95),
            Color::rgb(0.98, 0.65, 0.85), Color::rgb(0.45, 0.30, 0.85),
        ];
        for ix in -5i32..=5 {
            for iz in -3i32..=5 {
                let c = tile_cols[((ix + iz).rem_euclid(4)) as usize];
                scene.root.children.push(
                    Node::new(&format!("PartyTile{ix}_{iz}"))
                        .with_mesh(Mesh::box_mesh(Vec3::new(1.42, 0.06, 1.42)),
                                   Material::shiny(c))
                        .at(Vec3::new(ix as f32 * 1.42, -0.03, iz as f32 * 1.42 - 0.4)),
                );
            }
        }
        scene.root.children.push(
            Node::new("PartyDanceDisc")
                .with_mesh(Mesh::cylinder(2.9, 0.07, 48),
                           Material::shiny(Color::rgb(0.98, 0.72, 0.88)))
                .at(Vec3::new(0.0, 0.035, 0.1)),
        );
        scene.root.children.push(
            Node::new("PartyDanceRing")
                .with_mesh(Mesh::torus(2.9, 0.09, 64, 8),
                           Material::glowing(Color::rgb(0.35, 0.95, 1.0),
                                             Color::rgb(0.05, 0.35, 0.45)))
                .at(Vec3::new(0.0, 0.07, 0.1))
                .scaled(Vec3::new(1.0, 0.35, 1.0)),
        );
        // Fruit-town houses: pastel rounded bodies, cone/sphere
        // roofs, striped awnings, glowing windows, fruit signs.
        let houses = [
            (-6.2, 3.4, Color::rgb(0.95, 0.55, 0.35), Color::rgb(0.95, 0.35, 0.45)),
            (-4.1, 4.3, Color::rgb(0.45, 0.75, 0.98), Color::rgb(0.30, 0.70, 0.95)),
            (-2.0, 3.7, Color::rgb(0.98, 0.72, 0.30), Color::rgb(0.98, 0.55, 0.20)),
            (0.1, 4.6, Color::rgb(0.82, 0.50, 0.95), Color::rgb(0.62, 0.30, 0.95)),
            (2.2, 3.8, Color::rgb(0.40, 0.90, 0.55), Color::rgb(0.25, 0.75, 0.45)),
            (4.3, 4.4, Color::rgb(0.98, 0.55, 0.65), Color::rgb(0.95, 0.30, 0.55)),
            (6.4, 3.5, Color::rgb(0.55, 0.65, 0.98), Color::rgb(0.40, 0.45, 0.95)),
        ];
        for (i, (x, h, body_c, roof_c)) in houses.iter().enumerate() {
            let mut house = Node::new(&format!("PartyHouse{i}"))
                .at(Vec3::new(*x, 0.0, -7.6 - (i % 2) as f32 * 0.7));
            house.children.push(
                Node::new("Body")
                    .with_mesh(Mesh::box_mesh(Vec3::new(2.05, *h + 1.1, 1.4)),
                               Material::matte(*body_c))
                    .at(Vec3::new(0.0, (h + 1.1) * 0.5, 0.0)),
            );
            house.children.push(
                Node::new("Roof")
                    .with_mesh(Mesh::cone(1.18, 1.05, 20), Material::shiny(*roof_c))
                    .at(Vec3::new(0.0, h + 1.55, 0.0))
                    .scaled(Vec3::new(1.0, 1.0, 0.75)),
            );
            house.children.push(
                Node::new("Awning")
                    .with_mesh(Mesh::box_mesh(Vec3::new(1.7, 0.10, 0.75)),
                               Material::shiny(*roof_c))
                    .at(Vec3::new(0.0, 1.55, 0.85))
                    .rotated(Quat::from_euler(0.42, 0.0, 0.0)),
            );
            for (j, wx) in [-0.48f32, 0.48].iter().enumerate() {
                house.children.push(
                    Node::new(&format!("Window{j}"))
                        .with_mesh(Mesh::rounded_box_lod(Vec3::new(0.52, 0.72, 0.10), 0.35, 8, 6),
                                   Material::glowing(Color::rgb(1.0, 0.85, 0.45),
                                                     Color::rgb(0.55, 0.35, 0.05)))
                        .at(Vec3::new(*wx, h * 0.62, 0.72)),
                );
            }
            house.children.push(
                Node::new("FruitSign")
                    .with_mesh(Mesh::sphere(0.34, 16, 12), Material::shiny(*roof_c))
                    .at(Vec3::new(0.0, h + 2.45, 0.25)),
            );
            house.children.push(
                Node::new("SignLeaf")
                    .with_mesh(Mesh::sphere(0.20, 12, 8),
                               Material::shiny(Color::rgb(0.25, 0.85, 0.35)))
                    .at(Vec3::new(0.22, h + 2.78, 0.25))
                    .scaled(Vec3::new(1.3, 0.45, 0.7)),
            );
            scene.root.children.push(house);
        }
        // Bunting: two sagging rows of coloured pennants.
        let flag_cols = [
            Color::rgb(1.0, 0.45, 0.40), Color::rgb(1.0, 0.80, 0.25),
            Color::rgb(0.35, 0.90, 0.85), Color::rgb(0.65, 0.45, 1.0),
            Color::rgb(0.45, 0.95, 0.45), Color::rgb(1.0, 0.55, 0.85),
        ];
        for (row, (y0, z)) in [(6.1f32, -5.2f32), (7.1, -6.4)].iter().enumerate() {
            for i in 0..17 {
                let t = i as f32 / 16.0;
                let x = -6.4 + t * 12.8;
                let sag = (t * std::f32::consts::PI).sin() * 0.85;
                scene.root.children.push(
                    Node::new(&format!("PartyFlag{row}_{i}"))
                        .with_mesh(Mesh::cone(0.23, 0.48, 4),
                                   Material::shiny(flag_cols[i % flag_cols.len()]))
                        .at(Vec3::new(x, y0 - sag, *z))
                        .rotated(Quat::from_euler(std::f32::consts::PI, 0.0, 0.0))
                        .scaled(Vec3::new(1.0, 1.0, 0.28)),
                );
                scene.root.children.push(
                    Node::new(&format!("PartyBulb{row}_{i}"))
                        .with_mesh(Mesh::sphere(0.09, 10, 8),
                                   Material::glowing(Color::rgb(1.0, 0.88, 0.55),
                                                     Color::rgb(0.65, 0.42, 0.08)))
                        .at(Vec3::new(x + 0.4, y0 - sag + 0.18, *z + 0.15)),
                );
            }
        }
        // Balloon clusters framing the stage sides.
        for (side, bx) in [(-1.0f32, -4.6f32), (1.0, 4.6)] {
            for j in 0..5 {
                let a = j as f32 * 1.26;
                scene.root.children.push(
                    Node::new(&format!("PartyBalloon{side}_{j}"))
                        .with_mesh(Mesh::sphere(0.42, 18, 14),
                                   Material::shiny(flag_cols[(j + if side > 0.0 { 3 } else { 0 }) % flag_cols.len()]))
                        .at(Vec3::new(bx + a.cos() * 0.55, 3.6 + (j % 3) as f32 * 0.75, -3.4 + a.sin() * 0.4))
                        .scaled(Vec3::new(0.92, 1.12, 0.92)),
                );
            }
        }
        scene
    }

    /// FRUIT FIGHT castle arena (Sai reference images): bright
    /// daytime sky, cream castle with pink roofs + flags behind,
    /// tiered arena stands with colourful crowd, sandy arena floor,
    /// banners, trees, clouds. Authored as
    /// studio.background("castle_arena") / environment("castle_arena").
    pub fn castle_arena() -> Scene {
        let mut scene = Scene::new();
        scene.sky_top = Color::rgb(0.04, 0.40, 0.98);
        scene.sky_bottom = Color::rgb(0.42, 0.76, 1.0);
        scene.env_top = Color::rgb(0.45, 0.68, 1.0);
        scene.env_horizon = Color::rgb(0.95, 0.90, 0.78);
        scene.env_bottom = Color::rgb(0.55, 0.42, 0.28);
        scene.env_intensity = 0.75;
        scene.ambient = 0.42;
        scene.lights = vec![
            Light { direction: Vec3::new(-0.40, -0.85, -0.45).normalize(),
                    color: Color::rgb(1.0, 0.97, 0.90), intensity: 1.20, area_radius: 0.35, position: None },
            Light { direction: Vec3::new(0.65, -0.35, -0.70).normalize(),
                    color: Color::rgb(0.85, 0.92, 1.0), intensity: 0.50, area_radius: 0.30, position: None },
            Light { direction: Vec3::new(0.20, -0.50, 0.85).normalize(),
                    color: Color::rgb(1.0, 0.90, 0.75), intensity: 0.45, area_radius: 0.25, position: None },
        ];
        // V4 detail: castle_stone/roof_tile procedural patterns
        // instead of flat matte cream (flat walls gave the
        // reviewer almost no edge density or color buckets, and
        // read as blank pillars vs the reference castle).
        let cream = Material::preset("castle_stone", Color::rgb(0.99, 0.88, 0.66));
        let cream_dark = Material::preset("castle_stone", Color::rgb(0.92, 0.76, 0.52));
        let roof = Material::preset("roof_tile", Color::rgb(0.96, 0.22, 0.38));
        let roof2 = Material::preset("roof_tile", Color::rgb(0.80, 0.10, 0.34));
        let window = Material::glowing(Color::rgb(0.35, 0.55, 0.85), Color::rgb(0.05, 0.10, 0.25));
        let wood = Material::matte(Color::rgb(0.52, 0.34, 0.18));
        let leaf = Material::preset("leaf", Color::rgb(0.10, 0.72, 0.22));
        let leaf_dark = Material::preset("leaf", Color::rgb(0.04, 0.52, 0.16));
        // Sandy arena floor + centre ring + scattered stones/leaves
        scene.root.children.push(
            Node::new("ArenaGround")
                .with_mesh(Mesh::disc(30.0, 56), Material::preset("ground_rock", Color::rgb(0.82, 0.66, 0.44))),
        );
        scene.root.children.push(
            Node::new("ArenaDisc")
                .with_mesh(Mesh::cylinder(5.4, 0.16, 48), Material::preset("ground_rock", Color::rgb(0.90, 0.74, 0.52)))
                .at(Vec3::new(0.0, 0.04, 0.0)),
        );
        scene.root.children.push(
            Node::new("ArenaRing")
                .with_mesh(Mesh::torus(4.9, 0.09, 64, 8), Material::shiny(Color::rgb(0.92, 0.30, 0.25)))
                .at(Vec3::new(0.0, 0.14, 0.0)).scaled(Vec3::new(1.0, 0.35, 1.0)),
        );
        for i in 0..26 {
            let a = i as f32 * 2.399; // golden angle scatter
            let r = 2.2 + (i % 7) as f32 * 0.55;
            let (x, z) = (a.cos() * r, a.sin() * r * 0.7 + 1.2);
            if z < -2.6 { continue; }
            // Mostly stones; occasional dark leaf litter (bright
            // green flattened spheres read as slime puddles).
            let m = if i % 4 == 0 { leaf_dark } else { Material::matte(Color::rgb(0.62, 0.55, 0.48)) };
            scene.root.children.push(
                Node::new(&format!("ArenaScatter{i}"))
                    .with_mesh(Mesh::sphere(0.13 + (i % 4) as f32 * 0.05, 10, 8), m)
                    .at(Vec3::new(x, 0.10, z)).scaled(Vec3::new(1.3, 0.55, 1.0)),
            );
        }
        // V4 foreground detail: paving rings + radial inlay on the
        // arena disc, confetti/pebbles across the sand, and leafy
        // foreground props at the bottom corners (reference has
        // rocks/leaves framing the bottom; ours was empty sand,
        // which also read as empty foreground in the reviewer).
        for (i, r) in [1.8f32, 3.0, 4.15].iter().enumerate() {
            scene.root.children.push(
                Node::new(&format!("ArenaPavingRing{i}"))
                    .with_mesh(Mesh::torus(*r, 0.045, 64, 6),
                               Material::matte(Color::rgb(0.78, 0.58, 0.38)))
                    .at(Vec3::new(0.0, 0.135, 0.0)).scaled(Vec3::new(1.0, 0.22, 1.0)),
            );
        }
        let confetti_cols = [
            Color::rgb(0.95,0.25,0.30), Color::rgb(0.20,0.55,0.98), Color::rgb(0.98,0.80,0.15),
            Color::rgb(0.25,0.85,0.40), Color::rgb(0.72,0.35,0.98), Color::rgb(0.98,0.55,0.80),
            Color::rgb(0.15,0.85,0.85), Color::rgb(0.98,0.50,0.15),
        ];
        for i in 0..110 {
            let a = i as f32 * 2.399963; // golden angle
            let r = 1.4 + (i % 23) as f32 * 0.24;
            let (x, z) = (a.cos() * r, a.sin() * r * 0.72 + 1.6);
            if z < -3.2 { continue; }
            scene.root.children.push(
                Node::new(&format!("ArenaConfetti{i}"))
                    .with_mesh(Mesh::box_mesh(Vec3::new(0.16, 0.025, 0.10)),
                               Material::shiny(confetti_cols[i % confetti_cols.len()]))
                    .at(Vec3::new(x, 0.16, z))
                    .rotated(Quat::from_euler(0.0, a, 0.0)),
            );
        }
        for (side, bx) in [(-1.0f32, -4.35f32), (1.0, 4.35)] {
            for j in 0..6 {
                let a = j as f32 * 1.05;
                scene.root.children.push(
                    Node::new(&format!("ForegroundLeaf{side}_{j}"))
                        .with_mesh(Mesh::cone(0.30, 0.82, 8),
                                   if j % 2 == 0 { leaf } else { leaf_dark })
                        .at(Vec3::new(bx + a.cos() * 0.5, 0.30, 3.35 + a.sin() * 0.4))
                        .rotated(Quat::from_euler(0.35, 0.0, side * -0.45))
                        .scaled(Vec3::new(1.0, 1.0, 0.35)),
                );
            }
            scene.root.children.push(
                Node::new(&format!("ForegroundRock{side}"))
                    .with_mesh(Mesh::sphere(0.55, 14, 10),
                               Material::preset("ground_rock", Color::rgb(0.62, 0.52, 0.44)))
                    .at(Vec3::new(bx * 1.08, 0.16, 4.15)).scaled(Vec3::new(1.35, 0.55, 1.0)),
            );
            for j in 0..5 {
                scene.root.children.push(
                    Node::new(&format!("ForegroundFlower{side}_{j}"))
                        .with_mesh(Mesh::sphere(0.13, 10, 8),
                                   Material::shiny(confetti_cols[(j + if side > 0.0 { 3 } else { 0 }) % confetti_cols.len()]))
                        .at(Vec3::new(bx + (j as f32 - 2.0) * 0.42, 0.30 + (j % 2) as f32 * 0.16, 3.25)),
                );
            }
        }
        // Castle: centre keep + 4 towers, pink cone roofs, flags,
        // arched windows, gate, battlements.
        let towers = [(-6.2f32, 4.3f32, 1.05f32), (-3.2, 5.7, 1.25), (0.0, 6.8, 1.55), (3.2, 5.7, 1.25), (6.2, 4.3, 1.05)];
        for (i, (x, h, r)) in towers.iter().enumerate() {
            let z = -13.8 - (i % 2) as f32 * 0.8;
            scene.root.children.push(
                Node::new(&format!("CastleTower{i}"))
                    .with_mesh(Mesh::cylinder(*r, *h, 24), if i % 2 == 0 { cream } else { cream_dark })
                    .at(Vec3::new(*x, h * 0.5, z)),
            );
            scene.root.children.push(
                Node::new(&format!("CastleRoof{i}"))
                    .with_mesh(Mesh::cone(r * 1.35, 2.2, 24), if i % 2 == 0 { roof } else { roof2 })
                    .at(Vec3::new(*x, h + 1.05, z)),
            );
            // Flag pole + pennant
            scene.root.children.push(
                Node::new(&format!("CastlePole{i}"))
                    .with_mesh(Mesh::cylinder(0.045, 1.3, 8), wood)
                    .at(Vec3::new(*x, h + 2.6, z)),
            );
            scene.root.children.push(
                Node::new(&format!("CastleFlag{i}"))
                    .with_mesh(Mesh::cone(0.34, 0.95, 4), Material::shiny(Color::rgb(0.95, 0.25, 0.30)))
                    .at(Vec3::new(*x + 0.48, h + 2.95, z))
                    .rotated(Quat::from_euler(0.0, 0.0, -std::f32::consts::FRAC_PI_2))
                    .scaled(Vec3::new(1.0, 1.0, 0.22)),
            );
            // Stone trim rings break up the tower silhouette.
            for (k, fy) in [0.34f32, 0.62, 0.88].iter().enumerate() {
                scene.root.children.push(
                    Node::new(&format!("CastleTrim{i}_{k}"))
                        .with_mesh(Mesh::torus(r * 1.02, 0.09, 36, 8), cream_dark)
                        .at(Vec3::new(*x, h * fy, z)).scaled(Vec3::new(1.0, 0.55, 1.0)),
                );
            }
            for j in 0..4 {
                let (wx, wy) = (*x + ((j % 2) as f32 - 0.5) * r * 0.85,
                                h * (0.30 + (j / 2) as f32 * 0.34 + (j % 2) as f32 * 0.10));
                scene.root.children.push(
                    Node::new(&format!("CastleWindowFrame{i}_{j}"))
                        .with_mesh(Mesh::rounded_box_lod(Vec3::new(0.52, 0.84, 0.10), 0.4, 8, 6), cream_dark)
                        .at(Vec3::new(wx, wy, z + r * 0.90)),
                );
                scene.root.children.push(
                    Node::new(&format!("CastleWindow{i}_{j}"))
                        .with_mesh(Mesh::rounded_box_lod(Vec3::new(0.38, 0.68, 0.12), 0.4, 8, 6), window)
                        .at(Vec3::new(wx, wy, z + r * 0.94)),
                );
            }
        }
        // Curtain walls between towers + battlements + gate
        for (i, x) in [-4.25f32, -1.45, 1.45, 4.25].iter().enumerate() {
            scene.root.children.push(
                Node::new(&format!("CastleWall{i}"))
                    .with_mesh(Mesh::box_mesh(Vec3::new(3.1, 3.6, 0.9)), cream_dark)
                    .at(Vec3::new(*x, 1.8, -14.2)),
            );
            for j in 0..5 {
                scene.root.children.push(
                    Node::new(&format!("Battlement{i}_{j}"))
                        .with_mesh(Mesh::box_mesh(Vec3::new(0.42, 0.55, 0.95)), cream)
                        .at(Vec3::new(x - 1.2 + j as f32 * 0.6, 3.85, -14.2)),
                );
            }
        }
        // Colourful hanging banners on the curtain walls.
        let banner_cols = [Color::rgb(0.92,0.22,0.28), Color::rgb(0.98,0.75,0.15),
                           Color::rgb(0.55,0.30,0.95), Color::rgb(0.15,0.70,0.85)];
        for (i, x) in [-4.7f32, -1.6, 1.6, 4.7].iter().enumerate() {
            scene.root.children.push(
                Node::new(&format!("CastleBanner{i}"))
                    .with_mesh(Mesh::box_mesh(Vec3::new(0.85, 2.0, 0.08)),
                               Material::preset("cloth", banner_cols[i % banner_cols.len()]))
                    .at(Vec3::new(*x, 2.35, -13.68)),
            );
            scene.root.children.push(
                Node::new(&format!("CastleBannerTip{i}"))
                    .with_mesh(Mesh::cone(0.42, 0.7, 4),
                               Material::shiny(Color::rgb(0.98, 0.82, 0.20)))
                    .at(Vec3::new(*x, 1.05, -13.68))
                    .rotated(Quat::from_euler(std::f32::consts::PI, 0.0, 0.0))
                    .scaled(Vec3::new(1.0, 1.0, 0.20)),
            );
        }
        scene.root.children.push(
            Node::new("CastleGate")
                .with_mesh(Mesh::rounded_box_lod(Vec3::new(1.7, 2.6, 0.3), 0.45, 10, 8), wood)
                .at(Vec3::new(0.0, 1.3, -13.65)),
        );
        // Tiered arena stands left/right with colourful crowd.
        // V4: stands were at |x|>=7.6, outside the vertical
        // (720x1280) frame, so the crowd barely existed on
        // screen. Bring them in to |x|~5.4+, two rows per tier
        // with head+body, denser along z: the reference crowd
        // fills both sides of the frame with speckled colour.
        let crowd_cols = [
            Color::rgb(0.95,0.30,0.30), Color::rgb(0.20,0.50,0.98), Color::rgb(0.98,0.80,0.18),
            Color::rgb(0.25,0.85,0.40), Color::rgb(0.72,0.35,0.98), Color::rgb(0.98,0.55,0.75),
            Color::rgb(0.98,0.95,0.90), Color::rgb(0.15,0.85,0.85), Color::rgb(0.98,0.50,0.15),
            Color::rgb(0.55,0.30,0.15), Color::rgb(0.98,0.75,0.55), Color::rgb(0.20,0.25,0.55),
        ];
        for side in [-1.0f32, 1.0] {
            for tier in 0..5 {
                let y = 0.55 + tier as f32 * 0.78;
                let x = side * (5.35 + tier as f32 * 0.72);
                scene.root.children.push(
                    Node::new(&format!("Stand{side}_{tier}"))
                        .with_mesh(Mesh::box_mesh(Vec3::new(1.55, 0.78, 13.5)),
                                   Material::preset("stone", if tier % 2 == 0 {
                                       Color::rgb(0.90, 0.78, 0.60) } else {
                                       Color::rgb(0.84, 0.68, 0.50) }))
                        .at(Vec3::new(x, y, -5.2)),
                );
                for row in 0..2 {
                    for j in 0..15 {
                        let z = -11.2 + j as f32 * 0.88 + row as f32 * 0.42;
                        let seed = j * 7 + tier * 13 + row * 29 + if side > 0.0 { 5 } else { 0 };
                        let c = crowd_cols[seed % crowd_cols.len()];
                        let cx = x - side * (0.42 - row as f32 * 0.55);
                        let bob = ((seed % 5) as f32 - 2.0) * 0.045;
                        scene.root.children.push(
                            Node::new(&format!("CrowdBody{side}_{tier}_{row}_{j}"))
                                .with_mesh(Mesh::capsule(0.17, 0.34, 10), Material::matte(c))
                                .at(Vec3::new(cx, y + 0.62 + bob, z)),
                        );
                        scene.root.children.push(
                            Node::new(&format!("Crowd{side}_{tier}_{row}_{j}"))
                                .with_mesh(Mesh::sphere(0.155, 10, 8),
                                           Material::matte(crowd_cols[(seed + 7) % crowd_cols.len()]))
                                .at(Vec3::new(cx, y + 1.02 + bob, z)),
                        );
                    }
                }
            }
            // Banner poles flanking the arena (inside vertical frame)
            for (j, z) in [-7.5f32, -3.0].iter().enumerate() {
                let x = side * 5.0;
                scene.root.children.push(
                    Node::new(&format!("BannerPole{side}_{j}"))
                        .with_mesh(Mesh::cylinder(0.07, 5.6, 10), wood)
                        .at(Vec3::new(x, 2.8, *z)),
                );
                scene.root.children.push(
                    Node::new(&format!("Banner{side}_{j}"))
                        .with_mesh(Mesh::box_mesh(Vec3::new(0.08, 2.4, 1.05)),
                                   Material::preset("cloth", if j == 0 { Color::rgb(0.92,0.22,0.28) } else { Color::rgb(0.98,0.72,0.14) }))
                        .at(Vec3::new(x, 4.15, *z + 0.55)),
                );
                scene.root.children.push(
                    Node::new(&format!("BannerBall{side}_{j}"))
                        .with_mesh(Mesh::sphere(0.16, 12, 10),
                                   Material::preset("gold_metal", Color::rgb(0.98, 0.80, 0.25)))
                        .at(Vec3::new(x, 5.72, *z)),
                );
            }
        }
        // Bunting: two sagging pennant strings across the arena
        // (colour + edges in the upper frame, like reference flags).
        for (row, (y0, z)) in [(6.4f32, -8.6f32), (7.3, -11.0)].iter().enumerate() {
            for i in 0..19 {
                let t = i as f32 / 18.0;
                let x = -6.8 + t * 13.6;
                let sag = (t * std::f32::consts::PI).sin() * 0.8;
                scene.root.children.push(
                    Node::new(&format!("ArenaBunting{row}_{i}"))
                        .with_mesh(Mesh::cone(0.26, 0.58, 4),
                                   Material::shiny(crowd_cols[(i + row * 3) % crowd_cols.len()]))
                        .at(Vec3::new(x, y0 - sag, *z))
                        .rotated(Quat::from_euler(std::f32::consts::PI, 0.0, 0.0))
                        .scaled(Vec3::new(1.0, 1.0, 0.25)),
                );
            }
        }
        // Trees + clouds + sun glow
        for (i, (x, z)) in [(-6.4f32,-9.5f32),(6.4,-9.5),(-7.4,-4.0),(7.4,-4.0)].iter().enumerate() {
            scene.root.children.push(
                Node::new(&format!("ArenaTrunk{i}"))
                    .with_mesh(Mesh::capsule(0.26, 1.9, 12), wood)
                    .at(Vec3::new(*x, 1.2, *z)),
            );
            for j in 0..3 {
                scene.root.children.push(
                    Node::new(&format!("ArenaCanopy{i}_{j}"))
                        .with_mesh(Mesh::sphere(1.25 - j as f32 * 0.22, 20, 14), if j % 2 == 0 { leaf } else { leaf_dark })
                        .at(Vec3::new(x + (j as f32 - 1.0) * 0.75, 3.1 + j as f32 * 0.55, *z)),
                );
            }
        }
        for (i, (x, y, z)) in [(-6.5f32,9.5f32,-14.0f32),(5.5,10.5,-15.0),(0.5,11.5,-16.0),(-11.0,8.0,-12.0),(11.0,8.5,-12.0)].iter().enumerate() {
            for j in 0..3 {
                scene.root.children.push(
                    Node::new(&format!("Cloud{i}_{j}"))
                        .with_mesh(Mesh::sphere(1.15 - j as f32 * 0.2, 16, 12), Material::matte(Color::rgb(1.0, 1.0, 1.0)))
                        .at(Vec3::new(x + (j as f32 - 1.0) * 1.15, *y + (j % 2) as f32 * 0.35, *z))
                        .scaled(Vec3::new(1.35, 0.62, 0.8)),
                );
            }
        }
        scene
    }


    /// OPEN GROUND RING (Sai: 17 warriors, open ground, one big
    /// ring in the middle): wide grass field, sandy centre disc,
    /// one large red/white fighting ring with corner posts and
    /// ropes, team banners, distant hills/trees, clouds, daylight.
    /// studio.background("open_ground_ring")
    pub fn open_ground_ring() -> Scene {
        let mut scene = Scene::new();
        scene.sky_top = Color::rgb(0.05, 0.42, 0.98);
        scene.sky_bottom = Color::rgb(0.55, 0.82, 1.0);
        scene.env_top = Color::rgb(0.45, 0.68, 1.0);
        scene.env_horizon = Color::rgb(0.85, 0.95, 0.75);
        scene.env_bottom = Color::rgb(0.25, 0.55, 0.22);
        scene.env_intensity = 0.80;
        scene.ambient = 0.45;
        scene.lights = vec![
            Light { direction: Vec3::new(-0.40, -0.85, -0.45).normalize(),
                    color: Color::rgb(1.0, 0.97, 0.90), intensity: 1.25, area_radius: 0.35, position: None },
            Light { direction: Vec3::new(0.65, -0.35, -0.70).normalize(),
                    color: Color::rgb(0.85, 0.92, 1.0), intensity: 0.50, area_radius: 0.30, position: None },
            Light { direction: Vec3::new(0.20, -0.50, 0.85).normalize(),
                    color: Color::rgb(1.0, 0.90, 0.75), intensity: 0.45, area_radius: 0.25, position: None },
        ];
        let grass = Material::preset("leaf", Color::rgb(0.16, 0.72, 0.24));
        let grass_dark = Material::preset("leaf", Color::rgb(0.08, 0.52, 0.18));
        let sand = Material::preset("ground_rock", Color::rgb(0.90, 0.74, 0.50));
        let wood = Material::matte(Color::rgb(0.52, 0.34, 0.18));
        // Open grass ground stretching to horizon
        scene.root.children.push(Node::new("OpenGround")
            .with_mesh(Mesh::disc(42.0, 56), grass));
        for i in 0..90 {
            let a = i as f32 * 2.399963;
            let r = 7.0 + (i % 19) as f32 * 0.85;
            scene.root.children.push(Node::new(&format!("GrassPatch{i}"))
                .with_mesh(Mesh::disc(0.7 + (i % 4) as f32 * 0.25, 14),
                           if i % 2 == 0 { grass_dark } else { grass })
                .at(Vec3::new(a.cos() * r, 0.02, a.sin() * r * 0.75 - 2.0)));
        }
        // Sandy centre + ONE BIG RING in the middle
        scene.root.children.push(Node::new("RingGround")
            .with_mesh(Mesh::disc(6.6, 56), sand)
            .at(Vec3::new(0.0, 0.12, 0.0)));
        scene.root.children.push(Node::new("BigRingOuter")
            .with_mesh(Mesh::torus(5.9, 0.16, 72, 10), Material::shiny(Color::rgb(0.92, 0.16, 0.20)))
            .at(Vec3::new(0.0, 0.18, 0.0)).scaled(Vec3::new(1.0, 0.45, 1.0)));
        scene.root.children.push(Node::new("BigRingInner")
            .with_mesh(Mesh::torus(5.35, 0.10, 72, 8), Material::shiny(Color::rgb(1.0, 1.0, 1.0)))
            .at(Vec3::new(0.0, 0.18, 0.0)).scaled(Vec3::new(1.0, 0.45, 1.0)));
        scene.root.children.push(Node::new("BigRingGold")
            .with_mesh(Mesh::torus(3.2, 0.07, 64, 8), Material::preset("gold_metal", Color::rgb(0.98, 0.80, 0.22)))
            .at(Vec3::new(0.0, 0.17, 0.0)).scaled(Vec3::new(1.0, 0.4, 1.0)));
        // Ring posts + ropes around (team colours)
        let team_cols = [Color::rgb(0.92,0.18,0.22), Color::rgb(0.15,0.45,0.98),
                         Color::rgb(0.98,0.78,0.12), Color::rgb(0.55,0.28,0.95)];
        for i in 0..12 {
            let a = i as f32 / 12.0 * std::f32::consts::TAU;
            let (x, z) = (a.cos() * 6.25, a.sin() * 6.25);
            scene.root.children.push(Node::new(&format!("RingPost{i}"))
                .with_mesh(Mesh::cylinder(0.11, 1.55, 12), Material::shiny(team_cols[i % 4]))
                .at(Vec3::new(x, 0.85, z)));
            scene.root.children.push(Node::new(&format!("RingPostBall{i}"))
                .with_mesh(Mesh::sphere(0.19, 14, 10), Material::preset("gold_metal", Color::rgb(0.98,0.80,0.22)))
                .at(Vec3::new(x, 1.72, z)));
            // rope segment to next post (thin cylinder approximated by box)
            let a2 = (i + 1) as f32 / 12.0 * std::f32::consts::TAU;
            let (x2, z2) = (a2.cos() * 6.25, a2.sin() * 6.25);
            let len = ((x2-x)*(x2-x) + (z2-z)*(z2-z)).sqrt();
            scene.root.children.push(Node::new(&format!("RingRope{i}"))
                .with_mesh(Mesh::box_mesh(Vec3::new(len, 0.07, 0.07)),
                           Material::shiny(team_cols[i % 4]))
                .at(Vec3::new((x+x2)*0.5, 1.42, (z+z2)*0.5))
                .rotated(Quat::from_euler(0.0, -(z2-z).atan2(x2-x), 0.0)));
        }
        // Team banner poles behind ring
        for (i, x) in [-6.8f32, -3.4, 0.0, 3.4, 6.8].iter().enumerate() {
            scene.root.children.push(Node::new(&format!("TeamPole{i}"))
                .with_mesh(Mesh::cylinder(0.07, 5.8, 10), wood)
                .at(Vec3::new(*x, 2.9, -8.2)));
            scene.root.children.push(Node::new(&format!("TeamBanner{i}"))
                .with_mesh(Mesh::box_mesh(Vec3::new(1.15, 2.3, 0.08)),
                           Material::preset("cloth", team_cols[i % 4]))
                .at(Vec3::new(*x, 4.35, -8.1)));
        }
        // Distant hills + trees + clouds (open ground, no castle)
        for (i, (x, z, r)) in [(-13.0f32,-16.0f32,7.0f32),(0.0,-19.0,9.0),(13.0,-16.0,7.0)].iter().enumerate() {
            scene.root.children.push(Node::new(&format!("Hill{i}"))
                .with_mesh(Mesh::sphere(*r, 24, 16), grass_dark)
                .at(Vec3::new(*x, -r*0.55, *z)).scaled(Vec3::new(1.3, 0.75, 1.0)));
        }
        for (i, (x, z)) in [(-8.5f32,-6.0f32),(8.5,-6.0),(-9.5,-1.0),(9.5,-1.0),(-7.5,3.5),(7.5,3.5)].iter().enumerate() {
            scene.root.children.push(Node::new(&format!("OpenTrunk{i}"))
                .with_mesh(Mesh::capsule(0.26, 1.9, 12), wood)
                .at(Vec3::new(*x, 1.2, *z)));
            for j in 0..3 {
                scene.root.children.push(Node::new(&format!("OpenCanopy{i}_{j}"))
                    .with_mesh(Mesh::sphere(1.25 - j as f32 * 0.22, 20, 14),
                               if j % 2 == 0 { grass } else { grass_dark })
                    .at(Vec3::new(x + (j as f32 - 1.0) * 0.75, 3.1 + j as f32 * 0.55, *z)));
            }
        }
        for (i, (x, y, z)) in [(-7.0f32,9.5f32,-14.0f32),(6.0,10.5,-15.0),(0.0,11.5,-16.0)].iter().enumerate() {
            for j in 0..3 {
                scene.root.children.push(Node::new(&format!("OpenCloud{i}_{j}"))
                    .with_mesh(Mesh::sphere(1.15 - j as f32 * 0.2, 16, 12), Material::matte(Color::rgb(1.0,1.0,1.0)))
                    .at(Vec3::new(x + (j as f32 - 1.0) * 1.15, *y + (j % 2) as f32 * 0.35, *z))
                    .scaled(Vec3::new(1.35, 0.62, 0.8)));
            }
        }
        // Confetti on sand for detail
        for i in 0..80 {
            let a = i as f32 * 2.399963;
            let r = 1.0 + (i % 17) as f32 * 0.30;
            scene.root.children.push(Node::new(&format!("RingConfetti{i}"))
                .with_mesh(Mesh::box_mesh(Vec3::new(0.16, 0.025, 0.10)),
                           Material::shiny(team_cols[i % 4]))
                .at(Vec3::new(a.cos()*r, 0.17, a.sin()*r))
                .rotated(Quat::from_euler(0.0, a, 0.0)));
        }
        scene
    }

    /// FRUIT WARS battlefield: dark castle, storm clouds, lightning,
    /// glowing windows, broken tower — original cinematic environment.
    pub fn dark_castle() -> Scene {
        let mut scene = Scene::new();
        scene.sky_top = Color::rgb(0.05, 0.06, 0.18);
        scene.sky_bottom = Color::rgb(0.27, 0.27, 0.38);
        scene.env_top = Color::rgb(0.20, 0.26, 0.42);
        scene.env_horizon = Color::rgb(0.45, 0.48, 0.58);
        scene.env_bottom = Color::rgb(0.10, 0.08, 0.16);
        scene.env_intensity = 0.70;
        scene.ambient = 0.36;
        scene.lights = vec![
            Light { direction: Vec3::new(-0.45, -0.85, -0.45).normalize(),
                    color: Color::rgb(0.88, 0.90, 1.0), intensity: 0.95, area_radius: 0.14, position: None },
            Light { direction: Vec3::new(0.55, -0.35, -0.8).normalize(),
                    color: Color::rgb(1.0, 0.82, 0.55), intensity: 0.55, area_radius: 0.10, position: None },
            Light { direction: Vec3::new(0.2, -0.5, 0.85).normalize(),
                    color: Color::rgb(0.82, 0.84, 1.0), intensity: 0.50, area_radius: 0.10, position: None },
        ];
        scene.apply_profile(QualityProfile::Cinematic);
        scene.volumetric_color = Color::rgb(0.36, 0.38, 0.48);
        // VQ3.8: stronger atmospheric depth so castle/mountains
        // separate from arena (fog starts past the characters).
        scene.volumetric_density = 0.58;
        // Visual Quality 3.0 environment: stone-block / roof-tile /
        // ground-rock procedural materials (displacement-feel via
        // micro-normal + height), not flat matte primitives.
        let stone = Material::preset("stone", Color::rgb(0.39, 0.40, 0.45));
        let stone_dark = Material::preset("stone", Color::rgb(0.23, 0.24, 0.33));
        let roof = Material::preset("roof_tile", Color::rgb(0.30, 0.20, 0.40));
        let window = Material::glowing(Color::rgb(1.0, 0.78, 0.30), Color::rgb(0.55, 0.32, 0.05));
        let mut void_glow = Material::glowing(Color::rgb(0.72, 0.30, 1.0), Color::rgb(0.38, 0.10, 0.55));
        void_glow.alpha = 0.72; // VQ3.9 translucent void orbs
        // Rocky ground + battlefield platform
        // VQ3.5 ground investigation: the large dark ellipse was
        // intentional BattlePlatform geometry (r=4.6 cylinder)
        // rendered near-black by dark albedo + ground-AO/contact
        // double-darkening in the renderer (fixed there). Here the
        // albedo is lifted and paving rings/radial joints are added
        // so the arena reads as stone, not a black shadow patch.
        scene.root.children.push(
            Node::new("CastleGround")
                .with_mesh(Mesh::disc(34.0, 64), Material::preset("ground_rock", Color::rgb(0.36, 0.37, 0.42))),
        );
        scene.root.children.push(
            Node::new("BattlePlatform")
                .with_mesh(Mesh::cylinder(4.6, 0.22, 48), Material::preset("stone", Color::rgb(0.54, 0.54, 0.58)))
                .at(Vec3::new(0.0, 0.05, 0.0)),
        );
        // VQ3.6 ground fix: the radial "debug lines" were these
        // joints — 12 full-length (4.3u) raised strips crossing at
        // the centre, thin enough to alias black and cast their
        // own shadow lines, with the stone-block pattern stretched
        // over a 0..1 UV. Replace with flush segmented inlay:
        // short joints between paving rings, 6mm proud of the
        // platform top (no z-fighting, no cast shadow line),
        // plain matte stone slightly darker than the platform.
        // Close to platform albedo (0.52,0.50,0.64): in linear
        // space 0.40 vs 0.52 is ~half brightness = black lines.
        let joint_mat = Material::matte(Color::rgb(0.49, 0.49, 0.54));
        for (i, r) in [1.6f32, 2.7, 3.8].iter().enumerate() {
            scene.root.children.push(
                Node::new(&format!("PlatformPavingRing{i}"))
                    .with_mesh(Mesh::torus(*r, 0.035, 64, 6), joint_mat)
                    .at(Vec3::new(0.0, 0.163, 0.0))
                    .scaled(Vec3::new(1.0, 0.18, 1.0)),
            );
        }
        for i in 0..12 {
            let a = i as f32 / 12.0 * std::f32::consts::TAU;
            for (j, (r, len)) in [(1.05f32, 0.90f32), (2.15, 0.95), (3.25, 0.95)].iter().enumerate() {
                let mut joint = Node::new(&format!("PlatformJoint{i}_{j}"))
                    .with_mesh(Mesh::box_mesh(Vec3::new(0.055, 0.006, *len)), joint_mat)
                    .at(Vec3::new(a.cos() * r, 0.163, a.sin() * r));
                joint.transform.rotation = Quat::from_euler(0.0, -a + std::f32::consts::FRAC_PI_2, 0.0);
                scene.root.children.push(joint);
            }
        }
        // VQ3.8 arena: outer step ring + perimeter trim stones so
        // the platform edge reads as built masonry, plus a stone
        // path from arena to castle gate (leading line / depth).
        scene.root.children.push(
            Node::new("PlatformStep")
                .with_mesh(Mesh::cylinder(5.15, 0.14, 56), stone_dark)
                .at(Vec3::new(0.0, -0.02, 0.0)),
        );
        for i in 0..28 {
            let a = i as f32 / 28.0 * std::f32::consts::TAU;
            let mut trim = Node::new(&format!("PlatformTrim{i}"))
                .with_mesh(Mesh::rounded_box_lod(Vec3::new(0.92, 0.20, 0.34), 0.30, 8, 6),
                    stone)
                .at(Vec3::new(a.cos() * 4.85, 0.03, a.sin() * 4.85));
            trim.transform.rotation = Quat::from_euler(0.0, -a + std::f32::consts::FRAC_PI_2, 0.0);
            scene.root.children.push(trim);
        }
        for i in 0..5 {
            scene.root.children.push(
                Node::new(&format!("GatePathStone{i}"))
                    .with_mesh(Mesh::cylinder(0.85 - i as f32 * 0.06, 0.07, 9),
                        if i % 2 == 0 { stone } else { stone_dark })
                    .at(Vec3::new(if i % 2 == 0 { -0.18 } else { 0.18 }, 0.02, -5.3 - i as f32 * 0.78)),
            );
        }
        let mut ring_mat = Material::glowing(Color::rgb(0.85, 0.55, 1.0), Color::rgb(0.30, 0.12, 0.45));
        ring_mat.shininess = 0.4;
        ring_mat.alpha = 0.62; // VQ3.9 magic ring blends over arena
        scene.root.children.push(
            Node::new("MagicRing")
                .with_mesh(Mesh::torus(3.4, 0.045, 72, 10), ring_mat)
                .at(Vec3::new(0.0, 0.18, 0.0)),
        );
        // Mountains
        for (i, (x, h)) in [(-11.0, 7.0), (-6.5, 5.2), (7.0, 6.0), (12.0, 8.0)].iter().enumerate() {
            scene.root.children.push(
                Node::new(&format!("Mountain{i}"))
                    .with_mesh(Mesh::cone(3.6, *h, 24), stone_dark)
                    .at(Vec3::new(*x, h * 0.32, -15.0)),
            );
        }
        // Central keep + side towers + roofs + battlements
        let mut castle = Node::new("DarkCastle").at(Vec3::new(0.0, 0.0, -8.6));
        castle.children.push(
            Node::new("Keep")
                .with_mesh(Mesh::rounded_box_lod(Vec3::new(5.4, 6.4, 2.2), 0.10, 16, 12), stone)
                .at(Vec3::new(0.0, 3.2, 0.0)),
        );
        castle.children.push(
            Node::new("KeepRoof")
                .with_mesh(Mesh::cone(3.4, 2.6, 4), roof)
                .at(Vec3::new(0.0, 7.6, 0.0))
                .rotated(Quat::from_euler(0.0, std::f32::consts::FRAC_PI_4, 0.0))
                .scaled(Vec3::new(1.0, 1.0, 0.55)),
        );
        for (side, x) in [("Left", -3.7), ("Right", 3.7)] {
            castle.children.push(
                Node::new(&format!("{side}Tower"))
                    .with_mesh(Mesh::cylinder(1.25, 8.2, 28), stone)
                    .at(Vec3::new(x, 4.1, 0.3)),
            );
            castle.children.push(
                Node::new(&format!("{side}Roof"))
                    .with_mesh(Mesh::cone(1.65, 2.8, 28), roof)
                    .at(Vec3::new(x, 9.5, 0.3)),
            );
            castle.children.push(
                Node::new(&format!("{side}SpireOrb"))
                    .with_mesh(Mesh::sphere(0.24, 20, 14), void_glow)
                    .at(Vec3::new(x, 11.1, 0.3)),
            );
            for j in 0..3 {
                castle.children.push(
                    Node::new(&format!("{side}TowerWindow{j}"))
                        .with_mesh(Mesh::box_mesh(Vec3::new(0.34, 0.62, 0.10)), window)
                        .at(Vec3::new(x, 2.6 + j as f32 * 2.1, 1.52)),
                );
            }
        }
        for i in 0..7 {
            let x = -2.4 + i as f32 * 0.8;
            castle.children.push(
                Node::new(&format!("Battlement{i}"))
                    .with_mesh(Mesh::rounded_box_lod(Vec3::new(0.5, 0.7, 0.5), 0.28, 10, 8), stone_dark)
                    .at(Vec3::new(x, 6.7, 0.95)),
            );
        }
        // Gate + glowing windows on the keep
        castle.children.push(
            Node::new("Gate")
                .with_mesh(Mesh::box_mesh(Vec3::new(1.5, 2.4, 0.16)), Material::matte(Color::rgb(0.07, 0.05, 0.12)))
                .at(Vec3::new(0.0, 1.2, 1.14)),
        );
        castle.children.push(
            Node::new("GateGlow")
                .with_mesh(Mesh::sphere(0.30, 20, 14), void_glow)
                .at(Vec3::new(0.0, 2.85, 1.18)),
        );
        for row in 0..3 {
            for col in 0..4 {
                if row == 0 && (col == 1 || col == 2) { continue; }
                castle.children.push(
                    Node::new(&format!("Window{row}_{col}"))
                        .with_mesh(Mesh::box_mesh(Vec3::new(0.42, 0.72, 0.10)), window)
                        .at(Vec3::new(-1.95 + col as f32 * 1.3, 1.7 + row as f32 * 1.75, 1.14)),
                );
            }
        }
        // Visual Quality 3.0 architectural detail: buttresses,
        // gate arch + columns, window frames/sills, tower rings,
        // keep cornice — depth at wide/medium/close shots.
        for (i, x) in [-2.45f32, -0.95, 0.95, 2.45].iter().enumerate() {
            castle.children.push(
                Node::new(&format!("Buttress{i}"))
                    .with_mesh(Mesh::rounded_box_lod(Vec3::new(0.42, 4.6, 0.55), 0.30, 10, 10), stone_dark)
                    .at(Vec3::new(*x, 2.3, 1.18)),
            );
            castle.children.push(
                Node::new(&format!("ButtressCap{i}"))
                    .with_mesh(Mesh::cone(0.36, 0.7, 4), roof)
                    .at(Vec3::new(*x, 4.95, 1.18))
                    .rotated(Quat::from_euler(0.0, std::f32::consts::FRAC_PI_4, 0.0)),
            );
        }
        castle.children.push(
            Node::new("Cornice")
                .with_mesh(Mesh::rounded_box_lod(Vec3::new(5.9, 0.34, 2.7), 0.32, 14, 8), stone_dark)
                .at(Vec3::new(0.0, 6.35, 0.0)),
        );
        castle.children.push(
            Node::new("GateArch")
                .with_mesh(Mesh::torus(0.95, 0.16, 40, 10), stone_dark)
                .at(Vec3::new(0.0, 2.35, 1.22))
                .rotated(Quat::from_euler(1.57, 0.0, 0.0)),
        );
        for (side, x) in [("Left", -0.95f32), ("Right", 0.95f32)] {
            castle.children.push(
                Node::new(&format!("GateColumn{side}"))
                    .with_mesh(Mesh::cylinder(0.17, 2.5, 16), stone)
                    .at(Vec3::new(x, 1.25, 1.22)),
            );
            castle.children.push(
                Node::new(&format!("GateTorch{side}"))
                    .with_mesh(Mesh::sphere(0.17, 18, 12), window)
                    .at(Vec3::new(x * 1.45, 2.15, 1.30)),
            );
        }
        for row in 0..3 {
            for col in 0..4 {
                if row == 0 && (col == 1 || col == 2) { continue; }
                let (wx, wy) = (-1.95 + col as f32 * 1.3, 1.7 + row as f32 * 1.75);
                castle.children.push(
                    Node::new(&format!("WindowFrame{row}_{col}"))
                        .with_mesh(Mesh::box_mesh(Vec3::new(0.58, 0.88, 0.06)), stone_dark)
                        .at(Vec3::new(wx, wy, 1.10)),
                );
                castle.children.push(
                    Node::new(&format!("WindowSill{row}_{col}"))
                        .with_mesh(Mesh::box_mesh(Vec3::new(0.66, 0.10, 0.18)), stone)
                        .at(Vec3::new(wx, wy - 0.48, 1.16)),
                );
            }
        }
        // VQ3.8 windows: dark mullion crosses over the flat glow
        // rectangles + alternating warm/dim glass so windows read
        // as lit openings, not yellow stickers.
        let mullion = Material::matte(Color::rgb(0.10, 0.09, 0.14));
        for row in 0..3 {
            for col in 0..4 {
                if row == 0 && (col == 1 || col == 2) { continue; }
                let (wx, wy) = (-1.95 + col as f32 * 1.3, 1.7 + row as f32 * 1.75);
                castle.children.push(Node::new(&format!("WindowMullionV{row}_{col}"))
                    .with_mesh(Mesh::box_mesh(Vec3::new(0.055, 0.72, 0.04)), mullion)
                    .at(Vec3::new(wx, wy, 1.21)));
                castle.children.push(Node::new(&format!("WindowMullionH{row}_{col}"))
                    .with_mesh(Mesh::box_mesh(Vec3::new(0.42, 0.055, 0.04)), mullion)
                    .at(Vec3::new(wx, wy, 1.21)));
                castle.children.push(Node::new(&format!("WindowArch{row}_{col}"))
                    .with_mesh(Mesh::torus(0.27, 0.055, 20, 6), stone)
                    .at(Vec3::new(wx, wy + 0.36, 1.16))
                    .rotated(Quat::from_euler(1.57, 0.0, 0.0)));
            }
        }
        for (side, x) in [("Left", -3.7f32), ("Right", 3.7f32)] {
            for j in 0..3 {
                castle.children.push(Node::new(&format!("{side}TowerMullion{j}"))
                    .with_mesh(Mesh::box_mesh(Vec3::new(0.05, 0.62, 0.04)), mullion)
                    .at(Vec3::new(x, 2.6 + j as f32 * 2.1, 1.59)));
            }
            // Tower crenellations under the roof eave.
            for k in 0..12 {
                let a = k as f32 / 12.0 * std::f32::consts::TAU;
                castle.children.push(Node::new(&format!("{side}Merlon{k}"))
                    .with_mesh(Mesh::rounded_box_lod(Vec3::new(0.34, 0.42, 0.24), 0.30, 8, 6), stone_dark)
                    .at(Vec3::new(x + a.cos() * 1.22, 8.05, 0.3 + a.sin() * 1.22)));
            }
            // Crimson banner with gold trim (castle identity).
            let banner = Material::preset("cloth", Color::rgb(0.55, 0.10, 0.20));
            castle.children.push(Node::new(&format!("{side}Banner"))
                .with_mesh(Mesh::box_mesh(Vec3::new(0.62, 1.7, 0.05)), banner)
                .at(Vec3::new(x, 6.35, 1.58)));
            castle.children.push(Node::new(&format!("{side}BannerTrim"))
                .with_mesh(Mesh::box_mesh(Vec3::new(0.62, 0.14, 0.06)),
                    Material::preset("gold_metal", Color::rgb(0.85, 0.62, 0.20)))
                .at(Vec3::new(x, 5.55, 1.58)));
        }
        // Keep string courses: horizontal ledges breaking the wall.
        for (i, y) in [2.55f32, 4.30].iter().enumerate() {
            castle.children.push(Node::new(&format!("StringCourse{i}"))
                .with_mesh(Mesh::rounded_box_lod(Vec3::new(5.65, 0.18, 2.45), 0.30, 12, 6), stone_dark)
                .at(Vec3::new(0.0, *y, 0.0)));
        }
        // Gate door planks + iron bands.
        for i in 0..4 {
            castle.children.push(Node::new(&format!("GatePlank{i}"))
                .with_mesh(Mesh::box_mesh(Vec3::new(0.05, 2.3, 0.04)), mullion)
                .at(Vec3::new(-0.56 + i as f32 * 0.37, 1.2, 1.24)));
        }
        for (side, x) in [("Left", -3.7f32), ("Right", 3.7f32)] {
            for j in 0..3 {
                castle.children.push(
                    Node::new(&format!("{side}TowerRing{j}"))
                        .with_mesh(Mesh::torus(1.30, 0.09, 36, 8), stone_dark)
                        .at(Vec3::new(x, 2.2 + j as f32 * 2.4, 0.3)),
                );
            }
        }
        // VQ3.5 architecture: alternating corner quoin blocks,
        // individual front stone blocks with slight depth offsets
        // (real geometry, not only texture), roof eave trim.
        for (side, qx) in [("Left", -2.62f32), ("Right", 2.62f32)] {
            for j in 0..8 {
                let long = j % 2 == 0;
                castle.children.push(
                    Node::new(&format!("{side}Quoin{j}"))
                        .with_mesh(Mesh::rounded_box_lod(
                            Vec3::new(if long { 0.62 } else { 0.44 }, 0.62, 0.34), 0.30, 10, 8),
                            if long { stone } else { stone_dark })
                        .at(Vec3::new(qx, 0.55 + j as f32 * 0.78, 1.02)),
                );
            }
        }
        for row in 0..4 {
            for col in 0..6 {
                if row < 2 && (col == 2 || col == 3) { continue; } // gate
                let depth = 0.10 + ((row * 6 + col) % 3) as f32 * 0.035;
                castle.children.push(
                    Node::new(&format!("FrontStone{row}_{col}"))
                        .with_mesh(Mesh::rounded_box_lod(Vec3::new(0.78, 0.52, depth), 0.34, 10, 8),
                            if (row + col) % 2 == 0 { stone } else { stone_dark })
                        .at(Vec3::new(-2.15 + col as f32 * 0.86, 0.62 + row as f32 * 0.62, 1.10)),
                );
            }
        }
        for (side, x) in [("Left", -3.7f32), ("Right", 3.7f32)] {
            castle.children.push(
                Node::new(&format!("{side}RoofEave"))
                    .with_mesh(Mesh::torus(1.52, 0.10, 40, 8), stone_dark)
                    .at(Vec3::new(x, 8.28, 0.3)),
            );
            castle.children.push(
                Node::new(&format!("{side}TowerBalcony"))
                    .with_mesh(Mesh::cylinder(1.48, 0.20, 32), stone_dark)
                    .at(Vec3::new(x, 5.55, 0.3)),
            );
        }
        castle.children.push(
            Node::new("KeepRoofEave")
                .with_mesh(Mesh::rounded_box_lod(Vec3::new(5.7, 0.24, 2.9), 0.34, 14, 8), roof)
                .at(Vec3::new(0.0, 6.62, 0.0)),
        );
        scene.root.children.push(castle);
        // Foreground props for depth separation (broken pillars).
        for (i, (x, z, h)) in [(-6.4f32, 2.6f32, 1.7f32), (6.8, 2.2, 1.3), (-7.6, -1.8, 2.3)].iter().enumerate() {
            scene.root.children.push(
                Node::new(&format!("BrokenPillar{i}"))
                    .with_mesh(Mesh::cylinder(0.34, *h, 18), stone)
                    .at(Vec3::new(*x, h * 0.5, *z)),
            );
            scene.root.children.push(
                Node::new(&format!("PillarCapital{i}"))
                    .with_mesh(Mesh::box_mesh(Vec3::new(0.85, 0.22, 0.85)), stone_dark)
                    .at(Vec3::new(*x, h + 0.11, *z)),
            );
        }
        // Broken tower (Apple King's perch) + rocks
        let broken = Node::new("BrokenTower")
            .with_mesh(Mesh::cylinder(0.95, 3.4, 24), stone_dark)
            .at(Vec3::new(-4.9, 1.55, -3.4))
            .rotated(Quat::from_euler(0.0, 0.0, 0.10));
        scene.root.children.push(broken);
        for (i, (x, z, s)) in [(-3.4, 2.4, 0.55), (3.8, 2.0, 0.7), (-5.4, -0.6, 0.8), (5.6, -1.2, 0.6)].iter().enumerate() {
            scene.root.children.push(
                Node::new(&format!("Rock{i}"))
                    .with_mesh(Mesh::cone(*s, *s * 1.7, 9), stone_dark)
                    .at(Vec3::new(*x, *s * 0.7, *z)),
            );
        }
        // VQ3.8 background depth: far ridge (fog-tinted, behind
        // castle) + dark pine silhouettes flanking the arena.
        let ridge = Material::matte(Color::rgb(0.24, 0.25, 0.40));
        for (i, (x, h)) in [(-14.0f32, 9.0f32), (-8.0, 11.0), (0.0, 8.0), (8.5, 10.5), (14.5, 9.5)].iter().enumerate() {
            scene.root.children.push(
                Node::new(&format!("FarRidge{i}"))
                    .with_mesh(Mesh::cone(5.2, *h, 18), ridge)
                    .at(Vec3::new(*x, h * 0.30, -19.0)),
            );
        }
        let pine = Material::preset("leaf", Color::rgb(0.08, 0.20, 0.20));
        let trunk = Material::matte(Color::rgb(0.16, 0.11, 0.09));
        for (i, (x, z, h)) in [(-8.6f32, -4.5f32, 3.2f32), (-9.8, -1.5, 2.5), (8.8, -4.0, 3.0),
                                (10.0, -0.8, 2.3), (-7.4, -7.0, 3.8), (7.6, -7.2, 3.6)].iter().enumerate() {
            scene.root.children.push(Node::new(&format!("PineTrunk{i}"))
                .with_mesh(Mesh::cylinder(0.13, 0.9, 10), trunk)
                .at(Vec3::new(*x, 0.45, *z)));
            for t in 0..3 {
                let r = 1.05 - t as f32 * 0.28;
                scene.root.children.push(Node::new(&format!("Pine{i}_{t}"))
                    .with_mesh(Mesh::cone(r, h * 0.52, 14), pine)
                    .at(Vec3::new(*x, 0.8 + h * 0.30 + t as f32 * h * 0.26, *z)));
            }
        }
        // Storm clouds, moon, stars, lightning
        let cloud = Material::glowing(Color::rgb(0.26, 0.25, 0.40), Color::rgb(0.05, 0.05, 0.09));
        for (i, (x, y, sx)) in [(-6.0, 9.6, 3.4), (-1.5, 10.6, 4.2), (3.5, 10.0, 3.6), (7.5, 9.2, 2.8)].iter().enumerate() {
            scene.root.children.push(
                Node::new(&format!("StormCloud{i}"))
                    .with_mesh(Mesh::sphere(1.5, 28, 18), cloud)
                    .at(Vec3::new(*x, *y, -11.5))
                    .scaled(Vec3::new(*sx / 1.5, 0.55, 0.8)),
            );
        }
        scene.root.children.push(
            Node::new("Moon")
                .with_mesh(Mesh::sphere(0.95, 32, 22),
                    Material::glowing(Color::rgb(0.95, 0.93, 0.85), Color::rgb(0.42, 0.40, 0.32)))
                .at(Vec3::new(6.8, 8.6, -12.5)),
        );
        for i in 0..26 {
            let x = -10.0 + (i * 37 % 200) as f32 * 0.1;
            let y = 6.2 + (i * 53 % 50) as f32 * 0.1;
            scene.root.children.push(
                Node::new(&format!("Star{i}"))
                    .with_mesh(Mesh::sphere(0.055, 8, 6),
                        Material::glowing(Color::rgb(1.0, 1.0, 1.0), Color::rgb(0.6, 0.6, 0.7)))
                    .at(Vec3::new(x, y, -13.0)),
            );
        }
        let bolt = Material::glowing(Color::rgb(0.85, 0.92, 1.0), Color::rgb(0.55, 0.65, 0.95));
        for (i, (x, y, rz)) in [(-5.6, 8.4, 0.35), (-5.25, 7.2, -0.30), (-5.6, 6.0, 0.28), (-5.3, 4.9, -0.22)].iter().enumerate() {
            scene.root.children.push(
                Node::new(&format!("Lightning{i}"))
                    .with_mesh(Mesh::box_mesh(Vec3::new(0.14, 1.5, 0.14)), bolt)
                    .at(Vec3::new(*x, *y, -10.5))
                    .rotated(Quat::from_euler(0.0, 0.0, *rz)),
            );
        }
        scene
    }
}

impl Default for Scene {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loop_subdivision_smooths_sphere_and_keeps_boundary() {
        // Coarse sphere: Loop levels must reduce radial spread
        // (faceting) without inflating like the old bulge hack.
        let coarse = Mesh::sphere(1.0, 10, 8);
        // Faceting = angle between neighbouring face normals.
        // Loop's limit surface is smoother: that angle must fall
        // (radius itself shrinks toward the limit surface, as in
        // Blender — that is correct Loop behaviour, not a bug).
        let spread = |m: &Mesh| {
            let mut edge_faces: std::collections::HashMap<(u32,u32), Vec<Vec3>> = Default::default();
            for t in &m.indices {
                let (a,b,c) = (m.positions[t[0] as usize], m.positions[t[1] as usize], m.positions[t[2] as usize]);
                let n = (b-a).cross(c-a).normalize();
                for (x,y) in [(t[0],t[1]),(t[1],t[2]),(t[2],t[0])] {
                    edge_faces.entry(if x<y {(x,y)} else {(y,x)}).or_default().push(n);
                }
            }
            let (mut sum, mut cnt) = (0.0f32, 0usize);
            for faces in edge_faces.values() {
                if faces.len() == 2 {
                    sum += faces[0].dot(faces[1]).clamp(-1.0,1.0).acos(); cnt += 1;
                }
            }
            sum / cnt.max(1) as f32
        };
        let mean_r = |m: &Mesh| m.positions.iter().map(|p| p.length()).sum::<f32>()
            / m.positions.len() as f32;
        let sub = coarse.subdivided(2);
        assert_eq!(sub.indices.len(), coarse.indices.len() * 16);
        assert!(spread(&sub) < spread(&coarse) * 0.6,
            "spread {} -> {}", spread(&coarse), spread(&sub));
        assert!(mean_r(&sub) > 0.90 && mean_r(&sub) < 1.02,
            "mean radius inflated/shrank: {}", mean_r(&sub));
        assert!(sub.normals.iter().all(|n| (n.length() - 1.0).abs() < 0.01));
        // Open sheet: boundary rule keeps the outline extent
        // (midpoint-only subdivision shrinks capes/leaves).
        let mut sheet = Mesh::default();
        sheet.push(Vec3::new(-1.0,-1.0,0.0), Vec3::new(0.0,0.0,1.0), [0.0,0.0]);
        sheet.push(Vec3::new( 1.0,-1.0,0.0), Vec3::new(0.0,0.0,1.0), [1.0,0.0]);
        sheet.push(Vec3::new( 1.0, 1.0,0.0), Vec3::new(0.0,0.0,1.0), [1.0,1.0]);
        sheet.push(Vec3::new(-1.0, 1.0,0.0), Vec3::new(0.0,0.0,1.0), [0.0,1.0]);
        sheet.indices = vec![[0,1,2],[0,2,3]];
        let s2 = sheet.subdivided(2);
        let max_x = s2.positions.iter().map(|p| p.x).fold(0.0f32, f32::max);
        assert!(max_x > 0.95, "boundary shrank to {max_x}");
    }

    #[test]
    fn mesh_finish_smooths_noise_keeps_volume_and_creases() {
        // Noisy sphere: finish must reduce radial variance without
        // shrinking the ball (Taubin, not plain Laplacian).
        let mut mesh = Mesh::sphere(1.0, 24, 18);
        for (i, p) in mesh.positions.iter_mut().enumerate() {
            let n = p.normalize();
            *p = *p + n * (((i * 37) % 11) as f32 - 5.0) * 0.012;
        }
        let radii = |m: &Mesh| m.positions.iter().map(|p| p.length()).collect::<Vec<_>>();
        let var = |v: &[f32]| {
            let mean = v.iter().sum::<f32>() / v.len() as f32;
            v.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / v.len() as f32
        };
        let (v0, r0) = (var(&radii(&mesh)),
            radii(&mesh).iter().sum::<f32>() / mesh.positions.len() as f32);
        let moved = mesh.finish(0.7, 55.0);
        let r1 = radii(&mesh).iter().sum::<f32>() / mesh.positions.len() as f32;
        assert!(moved > 0.001, "finish moved {moved}");
        assert!(var(&radii(&mesh)) < v0 * 0.6, "noise not smoothed");
        assert!((r1 - r0).abs() < 0.03, "volume shrank {r0}->{r1}");
        // Box: crease normals keep hard edges (split corners,
        // axis-aligned normals survive), amount 0 is a no-op.
        let mut b = Mesh::box_mesh(Vec3::new(1.0, 1.0, 1.0));
        let before = b.positions.len();
        assert_eq!(b.finish(0.0, 55.0), 0.0);
        assert_eq!(b.positions.len(), before);
        b.finish(0.5, 55.0);
        assert!(b.positions.len() > 8, "crease corners not split");
        assert!(b.normals.iter().all(|n| {
            let a = [n.x.abs(), n.y.abs(), n.z.abs()];
            a.iter().filter(|&&c| c > 0.9).count() == 1
        }), "box normals blurred across crease");
    }

    #[test]
    fn drape_taper_wraps_panel_and_tapers_silhouette() {
        // Vest slab: drape narrows hem, wraps edges back.
        let mut vest = Mesh::sphere(0.55, 24, 18);
        let width_at = |m: &Mesh, y: f32| {
            m.positions.iter().filter(|p| (p.y - y).abs() < 0.12)
                .map(|p| p.x).fold(f32::MIN, f32::max)
        };
        let (hem0, top0) = (width_at(&vest, -0.35), width_at(&vest, 0.35));
        assert_eq!(vest.drape_taper(0.0), 0.0);
        let moved = vest.drape_taper(0.8);
        assert!(moved > 0.005, "drape moved {moved}");
        assert!(width_at(&vest, -0.35) < hem0 * 0.92,
            "hem not tapered {} vs {hem0}", width_at(&vest, -0.35));
        assert!(width_at(&vest, 0.35) > top0 * 0.9, "shoulders kept");
        let edge_z = vest.positions.iter()
            .filter(|p| p.x.abs() > 0.35).map(|p| p.z)
            .fold(f32::MAX, f32::min);
        assert!(edge_z < -0.15, "edges not wrapped back: {edge_z}");
        // Body ball: silhouette taper narrows waist vs equator.
        let mut body = Mesh::sphere(1.0, 28, 20);
        assert_eq!(body.silhouette_taper(0.0), 0.0);
        assert!(body.silhouette_taper(0.7) > 0.005);
        let waist = width_at(&body, -0.75);
        let equator = width_at(&body, 0.0);
        assert!(waist < equator * 0.68,
            "waist {waist} vs equator {equator}");
        // Silhouette profile: cherry bottom-point narrows hem,
        // chest stays wide; all-1.0 is an exact no-op.
        let mut cherry = Mesh::sphere(1.0, 28, 20);
        assert_eq!(cherry.silhouette_profile([1.0; 5]), 0.0);
        assert!(cherry.silhouette_profile(
            [0.72, 0.92, 1.05, 1.02, 0.88]) > 0.005);
        assert!(width_at(&cherry, -0.75) < width_at(&cherry, 0.0) * 0.75,
            "profile hem not narrowed");
        // Measured part: own mesh only, world centre + scale.
        let mut root = Node::new("Hero");
        let mut body_node = Node::new("Body")
            .with_mesh(Mesh::sphere(1.0, 16, 12),
                       Material::pbr(Color::rgb(1.0, 0.0, 0.0), 0.5, 0.0, 0.5, 0.0, 0.0))
            .at(Vec3::new(0.0, 1.98, 0.0))
            .scaled(Vec3::new(0.92, 1.08, 0.90));
        body_node.children.push(Node::new("Crown")
            .with_mesh(Mesh::sphere(0.5, 12, 8),
                       Material::pbr(Color::rgb(0.0, 1.0, 0.0), 0.5, 0.0, 0.5, 0.0, 0.0))
            .at(Vec3::new(0.0, 1.6, 0.0)));
        root.children.push(body_node);
        let (centre, size, mean) = root.measured_part("Body").unwrap();
        assert!((centre.y - 1.98).abs() < 0.01, "centre {centre:?}");
        assert!((size.y - 2.16).abs() < 0.02, "size {size:?}");
        assert!((mean - 0.97).abs() < 0.03, "mean scale {mean}");
        assert!(root.measured_part("Missing").is_none());
        assert_eq!(root.mesh_part_names(), vec!["Body", "Crown"]);
    }

    #[test]
    fn party_town_fills_frame_with_environment() {
        let scene = Scene::party_town();
        for name in ["PartyDanceDisc", "PartyHouse0", "PartyHouse6",
                     "PartyFlag0_0", "PartyFlag1_16"] {
            assert!(scene.root.find(name).is_some(), "missing {name}");
        }
        // Checkered floor reaches the foreground, houses behind.
        assert!(scene.root.children.len() > 150);
        let tile = scene.root.find("PartyTile0_5").unwrap();
        assert!(tile.transform.position.z > 5.0);
    }

    #[test]
    fn primitives_have_geometry() {
        for mesh in [
            Mesh::sphere(1.0, 16, 12),
            Mesh::box_mesh(Vec3::ONE),
            Mesh::cone(0.5, 1.0, 12),
            Mesh::capsule(0.3, 1.0, 12),
            Mesh::disc(2.0, 24),
            Mesh::torus(1.0, 0.25, 24, 12),
            Mesh::cylinder(0.5, 2.0, 16),
        ] {
            assert!(!mesh.positions.is_empty());
            assert_eq!(mesh.positions.len(), mesh.normals.len());
            assert_eq!(mesh.positions.len(), mesh.uvs.len());
            assert!(mesh.uvs.iter().all(|uv| uv.iter().all(|v| (0.0..=1.0).contains(v))));
            assert!(mesh.indices.iter().all(|t| t.iter().all(|&i| (i as usize) < mesh.positions.len())));
        }
    }

    #[test]
    fn sdf_blobs_smooth_union_is_one_sculpted_surface() {
        // Two overlapping muscle masses fuse into one watertight-ish
        // surface wider than either blob, normals outward, UVs valid.
        let mesh = Mesh::sdf_blobs(&[
            (Vec3::new(-0.4, 0.0, 0.0), Vec3::new(0.5, 0.6, 0.5)),
            (Vec3::new(0.4, 0.2, 0.0), Vec3::new(0.45, 0.5, 0.45)),
        ], 0.22, 36);
        assert!(mesh.positions.len() > 400, "verts {}", mesh.positions.len());
        assert!(mesh.indices.len() > 800);
        assert_eq!(mesh.positions.len(), mesh.normals.len());
        assert!(mesh.uvs.iter().all(|uv| uv.iter().all(|v| (0.0..=1.0).contains(v))));
        let (lo, hi) = mesh.bounds();
        assert!(hi.x - lo.x > 1.6 && hi.y - lo.y > 1.1, "bounds {lo:?} {hi:?}");
        // No degenerate triangles, faces wound outward.
        for t in &mesh.indices {
            let (a, b, c) = (mesh.positions[t[0] as usize],
                             mesh.positions[t[1] as usize],
                             mesh.positions[t[2] as usize]);
            let face = (b - a).cross(c - a);
            assert!(face.length() > 1e-9);
            assert!(face.dot(mesh.normals[t[0] as usize]) > 0.0);
        }
        assert!(Mesh::sdf_blobs(&[], 0.2, 24).positions.is_empty());
    }

    #[test]
    fn dark_castle_has_battlefield() {
        let scene = Scene::dark_castle();
        for name in ["DarkCastle", "Keep", "LeftTower", "RightTower", "BrokenTower",
                     "BattlePlatform", "MagicRing", "Moon", "Lightning0", "StormCloud0"] {
            assert!(scene.root.find(name).is_some(), "{name}");
        }
        assert!(scene.root.count_nodes() > 80);
        // VQ3.5: paving, quoins, individual front stones, eaves.
        for name in ["PlatformPavingRing0", "PlatformJoint0_0", "LeftQuoin0",
                     "RightQuoin7", "FrontStone0_0", "LeftRoofEave",
                     "KeepRoofEave", "LeftTowerBalcony"] {
            assert!(scene.root.find(name).is_some(), "{name}");
        }
        // VQ3.8 environment detail present.
        for name in ["PlatformStep", "PlatformTrim0", "GatePathStone0",
                     "WindowMullionV1_0", "WindowArch1_0", "LeftMerlon0",
                     "LeftBanner", "StringCourse0", "GatePlank0",
                     "FarRidge0", "Pine0_0"] {
            assert!(scene.root.find(name).is_some(), "{name}");
        }
        // Purple wash reduced: roof less saturated than VQ3.7.
        let roof_m = scene.root.find("KeepRoof").unwrap().material.unwrap();
        assert!(roof_m.color.b - roof_m.color.g < 0.30, "roof {:?}", roof_m.color);
        // Platform albedo lifted (was near-black in render).
        let plat = scene.root.find("BattlePlatform").unwrap()
            .material.unwrap();
        assert!(plat.color.r > 0.45, "platform albedo {:?}", plat.color);
    }

    #[test]
    fn fruit_skin_less_toy_vq35() {
        // Higher roughness / lower clearcoat than glossy plastic.
        for name in ["apple_skin", "dragon_skin", "melon_rind"] {
            let m = Material::preset(name, Color::rgb(0.8, 0.3, 0.3));
            assert!(m.roughness >= 0.54, "{name} rough {}", m.roughness);
            assert!(m.clearcoat <= 0.08, "{name} coat {}", m.clearcoat);
            // Match pass: melon grain smoothed toward the
            // reference (stripes carry identity, not pores).
            let pore_min = if name == "melon_rind" { 0.18 } else { 0.5 };
            assert!(m.pore >= pore_min, "{name} pore {}", m.pore);
        }
    }

    #[test]
    fn fruit_surface_vq36_sss_and_detail() {
        // VQ3.6: real subsurface + fine detail, coarse mottling down.
        for name in ["apple_skin", "dragon_skin", "melon_rind"] {
            let m = Material::preset(name, Color::rgb(0.8, 0.3, 0.3));
            assert!(m.subsurface >= 0.52, "{name} sss {}", m.subsurface);
            assert!(m.detail >= 0.84, "{name} detail {}", m.detail);
            assert!(m.variation <= 0.18, "{name} variation {}", m.variation);
            let n_min = if name == "melon_rind" { 0.30 } else { 0.48 };
            assert!(m.normal_strength >= n_min, "{name} normal {}", m.normal_strength);
        }
    }

    #[test]
    fn fruit_surface_presets_vq3() {
        for (name, pattern) in [
            ("apple_skin", PATTERN_APPLE_SPECKLE),
            ("grape_skin", PATTERN_GRAPE_BLOOM),
            ("dragon_skin", PATTERN_DRAGON_SCALES),
            ("orange_skin", PATTERN_ORANGE_PORES),
            ("banana_skin", PATTERN_BANANA_RIDGES),
            ("strawberry_skin", PATTERN_STRAWBERRY_SEEDS),
            ("melon_rind", PATTERN_MELON_STRIPES),
            ("stone", PATTERN_STONE_BLOCKS),
            ("roof_tile", PATTERN_ROOF_TILES),
            ("iris", PATTERN_IRIS_RAYS),
        ] {
            let m = Material::preset(name, Color::rgb(0.8, 0.3, 0.3));
            assert_eq!(m.pattern, pattern, "{name}");
            assert!(m.detail > 0.10, "{name} detail {}", m.detail); // Step2 grape clay smooth detail 0.12
            assert!(m.subsurface > 0.0 || name == "stone" || name == "roof_tile", "{name} sss");
        }
        // Orange pores deeper than apple speckle; stone roughest.
        let orange = Material::preset("orange_skin", Color::rgb(1.0, 0.5, 0.1));
        let apple = Material::preset("apple_skin", Color::rgb(0.9, 0.1, 0.1));
        assert!(orange.pore > apple.pore);
        assert!(Material::preset("stone", Color::rgb(0.5,0.5,0.5)).roughness > orange.roughness);
    }

    #[test]
    fn quality_profiles_same_assets() {
        let mut scene = Scene::dark_castle();
        let nodes_before = scene.root.count_nodes();
        assert_eq!(scene.profile, QualityProfile::Cinematic);
        scene.apply_profile(QualityProfile::Stylized);
        assert_eq!(scene.root.count_nodes(), nodes_before);
        assert!(scene.gi_strength < 0.5);
        scene.apply_profile(QualityProfile::Cinematic);
        assert_eq!(scene.root.count_nodes(), nodes_before);
        assert!(scene.gi_strength > 0.8 && scene.contact_shadow > 0.8);
        assert_eq!(QualityProfile::parse("cinematic"), Some(QualityProfile::Cinematic));
        assert_eq!(QualityProfile::parse("STYLIZED"), Some(QualityProfile::Stylized));
        // Castle detail present.
        for name in ["Buttress0", "GateArch", "Cornice", "WindowFrame1_0",
                     "LeftTowerRing0", "BrokenPillar0"] {
            assert!(scene.root.find(name).is_some(), "{name}");
        }
    }

    #[test]
    fn environment_vq38_detail_and_fog() {
        let scene = Scene::dark_castle();
        assert!(scene.volumetric_density >= 0.55, "fog {}", scene.volumetric_density);
        for name in ["RightBanner", "RightMerlon11", "WindowMullionH2_3",
                     "PlatformTrim27", "FarRidge4", "Pine5_2"] {
            assert!(scene.root.find(name).is_some(), "{name}");
        }
        assert!(scene.root.count_nodes() > 220, "nodes {}", scene.root.count_nodes());
    }

    #[test]
    fn beveled_box_is_chamfered_and_outward() {
        // Roadmap step 3: 6 inset faces + 12 chamfers + 8 corners
        // = 44 triangles, flat outward normals, bounds = size,
        // chamfer/corner UVs inside the border strip (edge wear
        // lands there), face UVs inset from it.
        let mesh = Mesh::beveled_box(Vec3::new(2.0, 1.0, 1.0), 0.18);
        assert_eq!(mesh.indices.len(), 44);
        assert_eq!(mesh.positions.len(), mesh.normals.len());
        assert_eq!(mesh.positions.len(), mesh.uvs.len());
        let (lo, hi) = mesh.bounds();
        assert!((hi.x - lo.x - 2.0).abs() < 1e-5);
        assert!((hi.y - lo.y - 1.0).abs() < 1e-5);
        let mut volume = 0.0;
        for t in &mesh.indices {
            let (a, b, c) = (mesh.positions[t[0] as usize],
                             mesh.positions[t[1] as usize],
                             mesh.positions[t[2] as usize]);
            let face = (b - a).cross(c - a);
            assert!(face.length() > 1e-9, "degenerate {t:?}");
            assert!(face.dot(mesh.normals[t[0] as usize]) > 0.0);
            assert!(mesh.normals[t[0] as usize].dot(a + b + c) > 0.0);
            volume += a.dot(b.cross(c)) / 6.0;
        }
        // Chamfered: less than the sharp box (2.0), more than 85%.
        assert!(volume > 1.7 && volume < 2.0, "volume {volume}");
        // Some vertices in the UV border strip (chamfers/corners),
        // face centers inset.
        assert!(mesh.uvs.iter().any(|uv| uv[0] < 0.05 || uv[1] < 0.05));
        assert!(mesh.uvs.iter().all(|uv| uv.iter().all(|v| (0.0..=1.0).contains(v))));
        // Diagonal chamfer normals exist (not just axis faces).
        assert!(mesh.normals.iter().any(|n| n.x.abs() > 0.3 && n.y.abs() > 0.3));
        // Armor presets carry wear and validate.
        assert!(Material::preset("armor", Color::rgb(0.2, 0.5, 0.2)).wear > 0.5);
        assert!(Material::preset("weathered", Color::rgb(0.2, 0.5, 0.2)).wear > 0.8);
        assert_eq!(Material::shiny(Color::rgb(1.0, 0.0, 0.0)).wear, 0.0);
    }

    #[test]
    fn gem_is_octagonal_faceted_and_outward() {
        // Equal Pass 4: 3 facet bands x 8 + 2 octagon caps
        // (6 tris each) = 60 triangles, flat outward normals,
        // flat facet facing +Z at z = half depth, table/base
        // narrower than the girdle, per-facet UVs in 0..1.
        let mesh = Mesh::gem(Vec3::new(2.0, 3.0, 1.6));
        assert_eq!(mesh.indices.len(), 60);
        assert_eq!(mesh.positions.len(), mesh.normals.len());
        assert_eq!(mesh.positions.len(), mesh.uvs.len());
        let (lo, hi) = mesh.bounds();
        assert!((hi.y - lo.y - 3.0).abs() < 1e-5);
        assert!((hi.z - 0.8).abs() < 1e-5, "front facet z {}", hi.z);
        // Girdle wider than table: max |x| at mid height beats
        // max |x| at the top ring.
        let top_x = mesh.positions.iter().filter(|p| p.y > 1.49)
            .map(|p| p.x.abs()).fold(0.0f32, f32::max);
        let mid_x = mesh.positions.iter().map(|p| p.x.abs())
            .fold(0.0f32, f32::max);
        assert!(mid_x > top_x * 1.2, "mid {mid_x} top {top_x}");
        let mut volume = 0.0;
        for t in &mesh.indices {
            let (a, b, c) = (mesh.positions[t[0] as usize],
                             mesh.positions[t[1] as usize],
                             mesh.positions[t[2] as usize]);
            let face = (b - a).cross(c - a);
            assert!(face.length() > 1e-9, "degenerate {t:?}");
            assert!(face.dot(mesh.normals[t[0] as usize]) > 0.0);
            volume += a.dot(b.cross(c)) / 6.0;
        }
        assert!(volume > 0.0, "volume {volume}");
        assert!(mesh.uvs.iter().all(|uv| uv.iter().all(|v| (0.0..=1.0).contains(v))));
        // Diagonal crown/pavilion facet normals exist.
        assert!(mesh.normals.iter().any(|n| n.y.abs() > 0.3 && n.z.abs() > 0.3));
    }

    
    #[test]
    fn fruit_pass2_shapes_cluster_dsmile_vinyl() {
        // Curved banana: tip bends +X, tapered ends, outward
        // winding (signed volume > 0), finite verts.
        let banana = Mesh::curved(2.85);
        let (lo, hi) = banana.bounds();
        assert!(hi.y - lo.y < 2.85 * 0.90, "match14 tip 0.38 compressed height {}", hi.y - lo.y);
        assert!(hi.x > 0.9, "tip bend {}", hi.x);
        assert!(banana.positions.iter().all(|p| p.x.is_finite()
            && p.y.is_finite() && p.z.is_finite()));
        let volume: f32 = banana.indices.iter().map(|t| {
            let (a, b, c) = (banana.positions[t[0] as usize],
                banana.positions[t[1] as usize],
                banana.positions[t[2] as usize]);
            a.dot(b.cross(c)) / 6.0
        }).sum();
        assert!(volume > 0.1, "curved outward volume {volume}");
        // Teardrop: wide top half, narrow bottom point.
        let berry = Mesh::teardrop(2.45);
        let width_at = |y0: f32, y1: f32| berry.positions.iter()
            .filter(|p| p.y >= y0 && p.y <= y1)
            .map(|p| p.x.abs()).fold(0.0f32, f32::max);
        assert!(width_at(0.2, 0.9) > width_at(-1.22, -1.0) * 1.45);
        // Cluster: deterministic, bunch bounds, no grid.
        let c1 = Mesh::cluster(40, 0.36, 0.86, 1.0, 7.0);
        let c2 = Mesh::cluster(40, 0.36, 0.86, 1.0, 7.0);
        assert_eq!(c1.positions.len(), c2.positions.len());
        assert_eq!(c1.positions[10].x, c2.positions[10].x);
        let (lo, hi) = c1.bounds();
        assert!(hi.x - lo.x > 1.6 && hi.y - lo.y > 1.9);
        // D-smile: flat top clips above 0.32*ry, round bottom in.
        let mouth = Carve { shape: CarveShape::DSmile,
            center: Vec3::ZERO, radii: Vec3::new(0.46, 0.36, 0.38),
            softness: 0.22, interior: None };
        assert!(mouth.sdf_local(Vec3::new(0.0, -0.2, 0.2)) < 0.0);
        assert!(mouth.sdf_local(Vec3::new(0.0, 0.30, 0.0)) > 0.1);
        assert!(mouth.sdf_local(Vec3::new(0.40, 0.05, 0.0)) < 0.05);
        // Vinyl preset: soft gloss (reference fruit, not neon
        // plastic), clean surface.
        let v = Material::preset("vinyl", Color::rgb(0.9, 0.1, 0.15));
        assert!(v.clearcoat > 0.6 && v.clearcoat < 0.85
            && v.roughness > 0.20 && v.roughness < 0.35);
        assert!(v.variation < 0.08);
    }


    #[test]
    fn form_system_limb_fist_hand_shoe() {
        let volume = |m: &Mesh| -> f32 { m.indices.iter().map(|t| {
            let (a, b, c) = (m.positions[t[0] as usize],
                m.positions[t[1] as usize], m.positions[t[2] as usize]);
            a.dot(b.cross(c)) / 6.0 }).sum() };
        // Straight leg: hangs down length, outward winding,
        // muscle bulge wider than the wrist taper.
        let leg = Mesh::limb(1.0, 0.3, 0.9, -0.4, 0.0);
        let (lo, hi) = leg.bounds();
        assert!(lo.y < -0.95 && hi.y < 0.25, "leg {lo:?} {hi:?}");
        assert!(lo.x < -0.48, "stance leg spreads outward {}", lo.x);
        assert!(volume(&leg) > 0.05, "limb volume {}", volume(&leg));
        let width_at = |y0: f32, y1: f32| {
            let xs: Vec<f32> = leg.positions.iter()
                .filter(|p| p.y >= y0 && p.y <= y1)
                .map(|p| p.x).collect();
            xs.iter().fold(f32::MIN, |a, &b| a.max(b))
                - xs.iter().fold(f32::MAX, |a, &b| a.min(b))
        };
        assert!(width_at(-0.35, -0.1) > width_at(-1.0, -0.9) * 1.3);
        // Flexed arm: wrist curls back up near shoulder height,
        // elbow bows out to the bend side.
        let arm = Mesh::limb(1.55, 0.42, 1.0, -0.85, 0.92);
        let (lo, hi) = arm.bounds();
        assert!(lo.x < -1.0, "elbow bow {}", lo.x);
        assert!(arm.positions.iter().any(|p| p.y > -0.2 && p.x < -0.4),
            "wrist curled up");
        assert!(hi.y < 0.3);
        // Fist/hand: merged fingers, thumb side mirrors, finite.
        let fist = Mesh::fist(0.4, 1.0);
        let (flo, fhi) = fist.bounds();
        assert!(fhi.y - flo.y < 0.4 * 2.3,
            "fist curled, not stick fingers {}..{}", flo.y, fhi.y);
        let palm = Mesh::hand(0.3, 1.0, 0.0);
        let (plo, phi) = palm.bounds();
        assert!(phi.y - plo.y < 0.3 * 3.4,
            "open hand fingers short {}..{}", plo.y, phi.y);
        assert!(fist.positions.len() > 800);
        assert!(volume(&fist) > 0.02);
        let open = Mesh::hand(0.3, 1.0, 0.0);
        let (_, hi) = open.bounds();
        assert!(hi.y > 0.55, "fingers up {}", hi.y);
        let up = Mesh::hand(0.32, -1.0, 1.0);
        let (_, hi) = up.bounds();
        assert!(hi.y > 0.45, "thumb up {}", hi.y);
        // Shoe upper: toe forward +Z, collar high at heel.
        let shoe = Mesh::shoe_upper(0.55);
        let (lo, hi) = shoe.bounds();
        assert!(hi.z > 0.7 && lo.z < -0.55, "shoe z {lo:?} {hi:?}");
        assert!(hi.y > 0.6, "collar {}", hi.y);
        assert!(shoe.positions.iter().all(|p| p.x.is_finite()
            && p.y.is_finite() && p.z.is_finite()));
        // FACE SYSTEM brow: thick inner end, tapered outer
        // tail, mirrored by side, outward winding both ways.
        for side in [1.0f32, -1.0] {
            let brow = Mesh::brow(0.46, 0.055, side, 0.03);
            assert!(volume(&brow) > 0.0005,
                "brow side {side} volume {}", volume(&brow));
            let thick_at = |x0: f32, x1: f32| {
                let ys: Vec<f32> = brow.positions.iter()
                    .filter(|p| p.x >= x0.min(x1) && p.x <= x0.max(x1))
                    .map(|p| p.y).collect();
                ys.iter().fold(f32::MIN, |a, &b| a.max(b))
                    - ys.iter().fold(f32::MAX, |a, &b| a.min(b))
            };
            // Inner third (nose side) vs outer tail third.
            let inner = thick_at(-side * 0.23, -side * 0.08);
            let outer = thick_at(side * 0.12, side * 0.23);
            assert!(inner > outer * 1.5,
                "brow taper side {side}: inner {inner} outer {outer}");
            assert!(brow.positions.iter().all(|p| p.x.is_finite()
                && p.y.is_finite() && p.z.is_finite()));
        }
    }

    #[test]
    fn hero_mode_cute_reproportions() {
        // Fighter = exact no-op; cute squashes/widens the
        // hero, grows eyes against the squash, softens brows,
        // shrinks costume; unknown mode errors.
        let build = || {
            let mut root = Node::new("Hero");
            let mut body = Node::new("Body").at(Vec3::new(0.0, 2.0, 0.0));
            body.children.push(Node::new("LeftEye")
                .at(Vec3::new(-0.3, 0.4, 0.8)));
            let mut brow = Node::new("LeftBrow")
                .at(Vec3::new(-0.3, 0.7, 0.85));
            brow.transform.rotation = Quat::from_euler(0.0, 0.0, -0.5);
            body.children.push(brow);
            body.children.push(Node::new("Sash")
                .at(Vec3::new(0.0, -0.8, 0.0)));
            root.children.push(body);
            root
        };
        let mut fighter = build();
        apply_hero_mode(&mut fighter, "fighter").unwrap();
        assert_eq!(fighter.children[0].transform.position.y, 2.0);
        assert_eq!(fighter.children[0].transform.scale, Vec3::ONE);
        let mut cute = build();
        apply_hero_mode(&mut cute, "cute").unwrap();
        let body = &cute.children[0];
        assert!((body.transform.position.y - 1.72).abs() < 1e-4);
        assert!((body.transform.scale.x - 1.10).abs() < 1e-4);
        assert!((body.transform.scale.y - 0.86).abs() < 1e-4);
        let eye = body.find("LeftEye").unwrap();
        // Net eye height = squash * local = 1.22x fighter.
        assert!((eye.transform.scale.y * 0.86 - 1.22).abs() < 1e-3);
        let brow = body.find("LeftBrow").unwrap();
        assert!(brow.transform.scale.y < 0.75);
        assert!(brow.transform.rotation.z.abs() < 0.12);
        let sash = body.find("Sash").unwrap();
        assert!((sash.transform.scale.x - 0.90).abs() < 1e-4);
        assert!(apply_hero_mode(&mut cute, "sleepy").is_err());
        assert_eq!(validate_hero_mode(" Cute ").unwrap(), "cute");
    }

    #[test]
    fn human_system_meshes() {
        // Lofted torso/head/serpent: finite, outward winding
        // (positive signed volume), sane bounds; hair finite.
        let volume = |m: &Mesh| -> f32 { m.indices.iter().map(|t| {
            let (a, b, c) = (m.positions[t[0] as usize],
                m.positions[t[1] as usize], m.positions[t[2] as usize]);
            a.dot(b.cross(c)) / 6.0 }).sum() };
        let finite = |m: &Mesh| m.positions.iter().all(|p|
            p.x.is_finite() && p.y.is_finite() && p.z.is_finite())
            && m.indices.iter().all(|t| t.iter().all(|&i|
                (i as usize) < m.positions.len()));
        let torso = Mesh::human_torso(1.1, 0.38, 0.85);
        assert!(finite(&torso) && volume(&torso) > 0.05,
            "torso vol {}", volume(&torso));
        let (lo, hi) = torso.bounds();
        assert!(hi.y > 1.05 && hi.x > 0.34 && lo.x < -0.34);
        // Muscle relief pushes the chest front out.
        let soft = Mesh::human_torso(1.1, 0.38, 0.0);
        assert!(torso.bounds().1.z > soft.bounds().1.z);
        let head = Mesh::human_head(0.27, 0.85);
        assert!(finite(&head) && volume(&head) > 0.005,
            "head vol {}", volume(&head));
        let (lo, hi) = head.bounds();
        assert!(hi.y - lo.y > 0.5 && hi.x - lo.x > 0.36);
        for style in [0.0, 1.0, 2.0] {
            assert!(finite(&Mesh::hair_swept(0.28, style)));
        }
        let snake = Mesh::serpent(3.3, 0.15);
        assert!(finite(&snake) && snake.bounds().1.y > 3.2);
        // Skin preset: SSS + pores, not vinyl gloss.
        let skin = Material::preset("skin", Color::rgb(0.72, 0.48, 0.35));
        assert!(skin.subsurface >= 0.55 && skin.pore >= 0.4
            && skin.clearcoat <= 0.2);
    }

    #[test]
    fn human_finish_materials_and_cinematic() {
        let skin = Material::preset("skin", Color::rgb(0.6,0.4,0.26));
        assert_eq!(skin.pattern, PATTERN_SKIN_PORES);
        assert!(skin.subsurface >= 0.7 && skin.roughness >= 0.5);
        let armor = Material::preset("hero_armor", Color::rgb(0.08,0.17,0.33));
        assert!(armor.metallic >= 0.8 && armor.wear > 0.3
            && (armor.roughness - 0.35).abs() < 0.01);
        assert_eq!(Material::preset("cape_fabric", Color::rgb(0.1,0.1,0.3)).pattern,
            PATTERN_FABRIC_WEAVE);
        assert_eq!(Material::preset("suit_fabric", Color::rgb(0.1,0.1,0.3)).pattern,
            PATTERN_SUIT_SEAMS);
        let cine = RichSettings::preset("cinematic", None).unwrap();
        assert!(cine.cinematic && cine.key > 1.6 && cine.rim >= 1.5
            && cine.fill < 0.45);
        assert!(RichSettings::preset("cinematic", Some(2.0)).is_err());
    }

    #[test]
    fn premium_patterns_and_hair_clumps() {
        assert_eq!(Material::preset("plaid", Color::rgb(0.7,0.1,0.1)).pattern,
            PATTERN_PLAID);
        assert_eq!(Material::preset("knit", Color::rgb(0.5,0.5,0.5)).pattern,
            PATTERN_KNIT);
        assert_eq!(Material::preset("denim", Color::rgb(0.2,0.3,0.4)).pattern,
            PATTERN_DENIM);
        let hair = Mesh::hair_clumps(0.28, 24);
        assert!(hair.positions.iter().all(|p| p.x.is_finite()
            && p.y.is_finite() && p.z.is_finite()));
        assert!(hair.indices.len() > 500);
    }

    #[test]
    fn fix_v3_curved_tee_beard_gap_no_horns() {
        // Curved tee plane: centre bows +Z, edges back, thin.
        let tee = Mesh::curved_plane(0.22, 0.50, 0.03);
        let (lo, hi) = tee.bounds();
        assert!((hi.x - lo.x - 0.22).abs() < 0.01);
        assert!(hi.z > 0.02 && hi.z - lo.z < 0.06,
            "tee z {}..{}", lo.z, hi.z);
        // Beard mouth gap: no beard vertex in mouth zone
        // (centre front, y around -0.52r).
        let r = 0.24;
        let beard = Mesh::human_beard(r);
        assert!(!beard.positions.iter().any(|p|
            p.x.abs() < r * 0.30 && p.y > -r * 0.64
            && p.z > r * 0.30), "beard covers mouth");
        // Hair no horns: nothing spikes far above crown cap.
        let hair = Mesh::human_hair_short(r);
        assert!(hair.bounds().1.y < r * 1.30,
            "hair top {}", hair.bounds().1.y);
    }

    #[test]
    fn fix_v4_lid_hair_star_boot() {
        let lid = Mesh::eyelid(0.03);
        assert!(lid.positions.iter().all(|p| p.y >= -0.001),
            "lid below line");
        let hair = Mesh::hair_long(0.20);
        assert!(hair.bounds().0.y < -0.38, "long hair {}", hair.bounds().0.y);
        let star = Mesh::star_emblem(0.09);
        let (lo, hi) = star.bounds();
        assert!((hi.x - lo.x - 0.171).abs() < 0.01 && hi.z > 0.02);
        let boot = Mesh::boot(0.35, 0.09);
        let (lo, hi) = boot.bounds();
        assert!(hi.z - lo.z > 0.18 && lo.y < -0.40);
        let tee = Mesh::curved_plane(0.22, 0.50, 0.03);
        assert!((tee.bounds().1.x - tee.bounds().0.x - 0.22).abs() < 0.01);
    }

    #[test]
    fn neck_fix_tapered_not_cylinder() {
        // Base flares wider than jaw end; height honoured;
        // finite geometry (visible 0.035 / collar 0.045 are
        // placement values in the VM human builder).
        let neck = Mesh::human_neck(0.085, 0.126, 0.30);
        let (lo, hi) = neck.bounds();
        assert!((hi.y - lo.y - 0.30).abs() < 0.02, "neck h {}", hi.y - lo.y);
        let width_at = |y0: f32, y1: f32| neck.positions.iter()
            .filter(|p| p.y >= y0 && p.y <= y1)
            .map(|p| p.x.abs()).fold(0.0f32, f32::max);
        assert!(width_at(-0.15, -0.10) > width_at(0.10, 0.15) * 1.25,
            "neck not tapered");
        assert!(neck.positions.iter().all(|p| p.x.is_finite()
            && p.y.is_finite() && p.z.is_finite()));
    }

    #[test]
    fn body_shape_waist_wider_thigh_tapers() {
        // Waist half-width at waist band wider for heroes.
        let band = |m: &Mesh, y0: f32, y1: f32| m.positions.iter()
            .filter(|p| p.y >= y0 && p.y <= y1 && p.z.abs() < 0.06)
            .map(|p| p.x.abs()).fold(0.0f32, f32::max);
        let old = Mesh::human_trunk(0.97, 0.38, 0.78, 0.42, 0.68);
        let new = Mesh::human_trunk(0.97, 0.38, 0.78, 0.42, 0.94);
        assert!(band(&new, 0.20, 0.28) > band(&old, 0.20, 0.28) * 1.12,
            "waist not wider {} vs {}", band(&new, 0.20, 0.28),
            band(&old, 0.20, 0.28));
        // Thigh slimmer + gradual taper: knee band ~0.55-0.7x
        // upper-thigh band (centres offset, so use width).
        let width = |m: &Mesh, y0: f32, y1: f32| {
            let xs: Vec<f32> = m.positions.iter()
                .filter(|p| p.y >= y0 && p.y <= y1)
                .map(|p| p.x).collect();
            xs.iter().fold(f32::MIN, |a, &b| a.max(b))
                - xs.iter().fold(f32::MAX, |a, &b| a.min(b))
        };
        let leg_old = Mesh::human_leg(1.50, 0.14, 0.78, 1.0, 0.95);
        let leg = Mesh::human_leg(1.50, 0.14, 0.78, 1.0, 0.78);
        let upper = width(&leg, -0.32, -0.16);
        let mid = width(&leg, -0.58, -0.44);
        let knee = width(&leg, -0.90, -0.78);
        assert!(upper < width(&leg_old, -0.32, -0.16) * 0.88,
            "thigh not slimmer {upper}");
        assert!(upper > mid && mid > knee,
            "taper not gradual {upper} {mid} {knee}");
        assert!(knee / upper < 0.72, "knee taper {}", knee / upper);
    }

    #[test]
    fn boots_arms_half_correction() {
        // Boot: foot longer than shaft is wide (foot 0.27
        // class), shaft slim; hair_long has top+side volume;
        // arm elbow band filled (blend, no segment gap).
        let boot = Mesh::boot(0.13, 0.11);
        let (lo, hi) = boot.bounds();
        assert!(hi.z - lo.z > (hi.x - lo.x) * 1.8,
            "boot foot not long {} vs {}", hi.z-lo.z, hi.x-lo.x);
        assert!(hi.x - lo.x < 0.30, "boot shaft wide {}", hi.x-lo.x);
        let hair = Mesh::hair_long(0.20);
        let (lo, hi) = hair.bounds();
        assert!(hi.y > 0.20, "hair top flat {}", hi.y);
        assert!(hi.x - lo.x > 0.49, "hair side volume {}", hi.x-lo.x);
        let arm = Mesh::human_arm(1.30, 0.11, 0.78, 1.0);
        let width = |y0: f32, y1: f32| {
            let xs: Vec<f32> = arm.positions.iter()
                .filter(|p| p.y >= y0 && p.y <= y1)
                .map(|p| p.x).collect();
            xs.iter().fold(f32::MIN, |a, &b| a.max(b))
                - xs.iter().fold(f32::MAX, |a, &b| a.min(b))
        };
        // Elbow band nearly as wide as forearm band: no pinch gap.
        assert!(width(-0.78, -0.62) > width(-0.98, -0.82) * 0.82,
            "elbow gap {} vs {}", width(-0.78,-0.62), width(-0.98,-0.82));
    }

    #[test]
    fn hands_gauntlets_human_proportions() {
        // Hand: palm flat (thin z, longer than wide at palm
        // band), fingers reach well past palm, thumb mirrors
        // with thumb_side, total length ~2.9*size not ball.
        let s = 0.11;
        let hand = Mesh::human_hand(s, 1.0);
        let (lo, hi) = hand.bounds();
        assert!(hi.y - lo.y > s * 3.2 && hi.y - lo.y < s * 3.9,
            "hand length {}", hi.y - lo.y);
        assert!(hi.z - lo.z < (hi.x - lo.x) * 0.55,
            "palm not flat {} vs {}", hi.z - lo.z, hi.x - lo.x);
        // Finger band above palm: separated columns — some
        // x slices in the finger band are empty (gaps).
        let band: Vec<f32> = hand.positions.iter()
            .filter(|p| p.y > s * 1.55).map(|p| p.x).collect();
        assert!(!band.is_empty(), "no fingers above palm");
        let gaps = (0..24).filter(|i| {
            let x = -s * 0.85 + *i as f32 * s * 0.074;
            !band.iter().any(|b| (b - x).abs() < s * 0.03)
        }).count();
        assert!(gaps >= 2, "finger gaps missing ({gaps})");
        // Thumb side mirrors: widest x extent flips sign.
        let (lo_r, hi_r) = Mesh::human_hand(s, -1.0).bounds();
        assert!(hi.x > -lo.x && -lo_r.x > hi_r.x,
            "thumb mirror {} {} / {} {}", lo.x, hi.x, lo_r.x, hi_r.x);
        // Gauntlet: cuff wider than wrist end (taper), and
        // narrower side-to-side than front-to-back (not box).
        let g = Mesh::gauntlet_shell(0.55, 0.143, 0.140, 0.108);
        let band_w = |y0: f32, y1: f32| {
            let xs: Vec<f32> = g.positions.iter()
                .filter(|p| p.y >= y0 && p.y <= y1)
                .map(|p| p.x).collect();
            xs.iter().fold(f32::MIN, |a, &b| a.max(b))
                - xs.iter().fold(f32::MAX, |a, &b| a.min(b))
        };
        assert!(band_w(-0.06, 0.0) > band_w(-0.52, -0.46) * 1.35,
            "gauntlet taper {} vs {}",
            band_w(-0.06, 0.0), band_w(-0.52, -0.46));
        let (lo, hi) = g.bounds();
        // Front plate fuller than back (follows forearm).
        assert!(hi.z > -lo.z * 1.12,
            "gauntlet front fuller {} vs {}", hi.z, lo.z);
    }

    #[test]
    fn boots_v2_visible_full_values() {
        // Short slim shin guard: much narrower than calf leg
        // radius, so navy calf shows around/below it; boot
        // foot long+wide vs slim shaft; hair side volume big.
        let leg_r = 0.143f32;
        let guard = Mesh::armor_shell(0.24, leg_r * 0.92,
            leg_r * 0.84, leg_r * 0.66);
        let (lo, hi) = guard.bounds();
        assert!(hi.x - lo.x < leg_r * 1.75,
            "shin guard wide {}", hi.x - lo.x);
        assert!(hi.y - lo.y < 0.30, "shin guard long {}",
            hi.y - lo.y);
        let boot = Mesh::boot(0.092, leg_r * 0.74);
        let (lo, hi) = boot.bounds();
        assert!(hi.z - lo.z > (hi.x - lo.x) * 2.0,
            "boot foot not big {} vs {}", hi.z - lo.z,
            hi.x - lo.x);
        let hair = Mesh::hair_long(0.22);
        let (lo, hi) = hair.bounds();
        assert!(hi.x - lo.x > 0.58, "hair volume {}",
            hi.x - lo.x);
    }

    #[test]
    fn feet_fix_solid_toe() {
        // Solid rounded toe + vamp: foot long, toe wide,
        // no broken/wire pieces (single welded mesh).
        let boot = Mesh::boot(0.10, 0.085);
        let (lo, hi) = boot.bounds();
        assert!(hi.z - lo.z > 0.22, "foot short {}", hi.z - lo.z);
        assert!(hi.x - lo.x > 0.13, "toe narrow {}", hi.x - lo.x);
        assert!(!boot.positions.is_empty() && !boot.indices.is_empty());
        let hair = Mesh::hair_long(0.22);
        let (lo, hi) = hair.bounds();
        assert!(hi.x - lo.x > 0.42, "girl hair curtains {}", hi.x - lo.x);
    }

    #[test]
    fn boots_mid_middle_values() {
        // Middle values: boot body ankle->calf (longer than
        // V2 short guard, slimmer than old dabba), thin rim
        // (no donut), knee pad 0.042 class.
        let leg_r = 0.143f32;
        let body = Mesh::armor_shell(0.455, leg_r * 1.00,
            leg_r * 0.94, leg_r * 0.72);
        let (lo, hi) = body.bounds();
        assert!(hi.y - lo.y > 0.42, "boot body short {}",
            hi.y - lo.y);
        assert!(hi.x - lo.x < leg_r * 2.05,
            "boot body dabba {}", hi.x - lo.x);
        assert!(hi.x - lo.x > leg_r * 1.80,
            "boot body too slim {}", hi.x - lo.x);
        let rim = Mesh::armor_shell(0.018, leg_r * 1.02,
            leg_r * 1.02, leg_r * 1.01);
        let (lo, hi) = rim.bounds();
        assert!(hi.y - lo.y < 0.035, "rim donut {}",
            hi.y - lo.y);
        assert!(hi.x - lo.x < leg_r * 2.10,
            "rim oversized {}", hi.x - lo.x);
        let knee = Mesh::armor_shell(leg_r * 0.72,
            leg_r * 0.58, leg_r * 0.55, leg_r * 0.44);
        let (lo, hi) = knee.bounds();
        assert!(hi.x - lo.x > leg_r * 0.95,
            "knee pad dot {}", hi.x - lo.x);
    }

    #[test]
    fn phase4_welding_reduces_boundary_edges() {
        let trunk = Mesh::human_trunk(0.97, 0.38, 0.78, 0.42, 0.68);
        assert!(trunk.boundary_edges() < 400,
            "trunk boundary {}", trunk.boundary_edges());
        let mut dup = Mesh::sphere(0.5, 24, 16);
        let before = dup.positions.len();
        dup.weld(0.01);
        assert!(dup.positions.len() < before);
        let skin = Material::preset("skin", Color::rgb(0.8,0.55,0.4));
        assert!(skin.subsurface >= 0.7 && skin.pore >= 0.45);
    }

    #[test]
    fn face_generator_meshes_are_sculpted_and_finite() {
        // Phase 2: nose/lips/ear/beard/mustache/hair/almond eye
        // are real geometry with UVs, bounded near head radius.
        let r = 0.24;
        for mesh in [Mesh::human_nose(r, 1.12), Mesh::human_lips(r, 0.92),
                     Mesh::human_ear(r), Mesh::human_beard(r),
                     Mesh::human_mustache(r), Mesh::human_hair_short(r),
                     Mesh::almond_eye(r * 0.185)] {
            assert!(mesh.positions.len() > 100);
            assert_eq!(mesh.positions.len(), mesh.normals.len());
            assert!(mesh.positions.iter().all(|p|
                p.x.is_finite() && p.y.is_finite() && p.z.is_finite()
                && p.length() < r * 1.65));
            assert!(!mesh.indices.is_empty());
        }
        // Almond eye is wider than tall (pointed corners).
        let eye = Mesh::almond_eye(0.05);
        let (mut mx, mut my) = (0.0f32, 0.0f32);
        for p in &eye.positions { mx = mx.max(p.x.abs()); my = my.max(p.y.abs()); }
        assert!(mx > my * 1.3, "almond {mx} vs {my}");
    }

    #[test]
    fn continuous_human_mesh_is_one_surface() {
        // Phase 1: trunk/arm/leg are single SDF smooth-union
        // surfaces — finite, UVs per vertex, outward volume,
        // near-manifold edges (no holes), pivot balls centred
        // at the origin so joints rotate in their sockets.
        let volume = |m: &Mesh| -> f32 { m.indices.iter().map(|t| {
            let (a, b, c) = (m.positions[t[0] as usize],
                m.positions[t[1] as usize], m.positions[t[2] as usize]);
            a.dot(b.cross(c)) / 6.0 }).sum() };
        let check = |m: &Mesh, name: &str| {
            assert!(m.positions.len() > 800, "{name} verts {}",
                m.positions.len());
            assert_eq!(m.positions.len(), m.normals.len(), "{name}");
            assert_eq!(m.positions.len(), m.uvs.len(), "{name}");
            assert!(m.positions.iter().all(|p| p.x.is_finite()
                && p.y.is_finite() && p.z.is_finite()), "{name}");
            assert!(m.uvs.iter().all(|uv| uv.iter()
                .all(|v| (0.0..=1.0).contains(v))), "{name} uv");
            assert!(volume(m) > 0.01, "{name} vol {}", volume(m));
            // Edge manifoldness: closed surface => every edge
            // shared by exactly 2 triangles (allow <2% from
            // degenerate filtering at the grid surface).
            let mut edges: std::collections::HashMap<(u32, u32), u32> =
                Default::default();
            for t in &m.indices {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    *edges.entry(if a < b { (a, b) } else { (b, a) })
                        .or_insert(0) += 1;
                }
            }
            let bad = edges.values().filter(|&&c| c != 2).count();
            assert!(bad * 50 < edges.len(),
                "{name} non-manifold edges {bad}/{}", edges.len());
        };
        let trunk = Mesh::human_trunk(0.97, 0.38, 0.78, 0.42, 0.68);
        check(&trunk, "trunk");
        let (lo, hi) = trunk.bounds();
        // Shoulder roots reach the arm pivots, neck rises
        // above the torso into the skull, pelvis below hips.
        assert!(hi.x > 0.42 && lo.x < -0.42, "trunk {lo:?} {hi:?}");
        assert!(hi.y > 1.05 && lo.y < -0.05, "trunk y {lo:?} {hi:?}");
        let arm = Mesh::human_arm(1.30, 0.11, 0.78, -1.0);
        check(&arm, "arm");
        let (lo, hi) = arm.bounds();
        assert!(hi.y > 0.10 && lo.y < -1.24, "arm y {lo:?} {hi:?}");
        let leg = Mesh::human_leg(1.50, 0.14, 0.78, 1.0, 0.95);
        check(&leg, "leg");
        let (lo, hi) = leg.bounds();
        assert!(hi.y > 0.12 && lo.y < -1.42, "leg y {lo:?} {hi:?}");
        // Curved armor shell/plate: closed, outward, UVs.
        let shell = Mesh::armor_shell(0.55, 0.20, 0.18, 0.14);
        assert!(volume(&shell) > 0.01
            && shell.uvs.len() == shell.positions.len());
        let plate = Mesh::armor_plate(0.60, 0.52, 0.24);
        assert!(volume(&plate) > 0.005
            && plate.uvs.len() == plate.positions.len());
    }

    #[test]
    fn costume_system_meshes() {
        let volume = |m: &Mesh| -> f32 { m.indices.iter().map(|t| {
            let (a, b, c) = (m.positions[t[0] as usize],
                m.positions[t[1] as usize], m.positions[t[2] as usize]);
            a.dot(b.cross(c)) / 6.0 }).sum() };
        let finite = |m: &Mesh| m.positions.iter().all(|p|
            p.x.is_finite() && p.y.is_finite() && p.z.is_finite())
            && m.uvs.len() == m.positions.len()
            && m.indices.iter().all(|t| t.iter().all(
                |&i| (i as usize) < m.positions.len()));
        // Band: elliptical ring, flat-ish width, outward volume.
        let band = Mesh::costume_band(0.9, 0.75, 0.27, 0.09, 0.01);
        let (lo, hi) = band.bounds();
        assert!(hi.x > 0.95 && hi.z > 0.8 && hi.y < 0.16,
            "band {lo:?} {hi:?}");
        assert!(volume(&band) > 0.05 && finite(&band), "band volume {}", volume(&band));
        // Knot + ribbons: hang down / stream sideways.
        assert!(volume(&Mesh::costume_knot(0.17)) > 0.001);
        let tail = Mesh::costume_ribbon(0.8, 0.25, 0.3, 0.0);
        let (lo, _) = tail.bounds();
        assert!(lo.y < -0.75 && finite(&tail), "tail {lo:?}");
        let fly = Mesh::costume_ribbon(1.3, 0.27, 1.0, 1.0);
        let (_, hi) = fly.bounds();
        assert!(hi.x > 1.25 && finite(&fly), "fly {hi:?}");
        // Cape: widens + sweeps by flow sign, hem below origin.
        let cape = Mesh::costume_cape(1.5, -1.15, 0.0);
        let (lo, hi) = cape.bounds();
        assert!(lo.y < -2.2 && lo.x < -1.4 && finite(&cape),
            "cape {lo:?} {hi:?}");
        let cape_r = Mesh::costume_cape(1.5, 1.15, 1.0);
        assert!(cape_r.bounds().1.x > 1.4);
        // Gi shell + collar: front V opening leaves +Z centre
        // open at chest height, shell wraps the back.
        let gi = Mesh::costume_gi(0.84);
        assert!(finite(&gi));
        assert!(gi.positions.iter().any(|p| p.z < -0.4));
        assert!(!gi.positions.iter().any(|p|
            p.y > 0.35 && p.x.abs() < 0.15 && p.z > 0.3),
            "gi V opening");
        assert!(finite(&Mesh::costume_collar(0.84, -1.0)));
        // Match17: gi closes to chest 15% (front edge near
        // centre), crown six wide blades not grass.
        assert!(gi.positions.iter().any(|p|
            p.y > 0.25 && p.x.abs() < 0.34 && p.z > 0.55),
            "match17 gi close");
        // Leaves + sunglasses + shine.
        let crown = Mesh::costume_leaf_crown(0.8);
        let (lo, hi) = crown.bounds();
        assert!(hi.y > 0.30 && hi.x - lo.x > 1.0 && finite(&crown), "crown droop {lo:?} {hi:?}");
        // Match pass: cape reads as a wide wing, grape leaf
        // droops sideways (wider than tall), gi waist tapers.
        let (clo, chi) = Mesh::costume_cape(1.5, -1.15, 0.0).bounds();
        assert!(chi.x - clo.x > 2.6, "cape wing width {}", chi.x - clo.x);
        let leaf = Mesh::costume_leaf(0.94);
        let (llo, lhi) = leaf.bounds();
        // leaf.shape leaf: pointed blade scale_x 0.58,
        // scale_y 0.30 — taller than wide, apple kaadhu.
        assert!(lhi.y - llo.y > (lhi.x - llo.x) * 0.80
            && lhi.x - llo.x < 1.05,
            "leaf pointed {llo:?} {lhi:?}");
        assert!(finite(&leaf));
        // Match3: leaf curls (z range deep), crown droops
        // wider than tall, banana tip bends further.
        assert!(lhi.z - llo.z > 0.30, "leaf curl {llo:?} {lhi:?}");
        assert!(hi.x - lo.x > (hi.y - lo.y) * 1.15,
            "crown upright fan {lo:?} {hi:?}");
        let banana = Mesh::curved(2.85);
        let (_, bhi) = banana.bounds();
        assert!(bhi.x > 0.85, "banana bend {bhi:?}");
        assert!(finite(&Mesh::costume_leaf_veins(0.98, 0.0)));
        assert!(finite(&Mesh::costume_leaf_veins(0.8, 1.0)));
        // Match4: vein relief mesh has real volume, headband
        // wrap dips at sides (y range > width).
        let veins = Mesh::costume_leaf_veins(0.94, 0.0);
        assert!(veins.positions.len() > 400, "veins {}", veins.positions.len());
        let wrap = Mesh::costume_headband_wrap(0.77, 0.67, 0.26, 0.08);
        let (wlo, whi) = wrap.bounds();
        assert!(whi.y - wlo.y > 0.24, "wrap dip {wlo:?} {whi:?}");
        assert!(finite(&wrap));
        // Rebuild: small lenses, no temple/top sticks —
        // width 0.74x size, height 0.24x, depth inside 0.12x,
        // nothing sweeping back like the old side sticks.
        let shades = Mesh::costume_sunglasses(1.35);
        let (lo, hi) = shades.bounds();
        assert!(hi.x - lo.x < 1.10 && hi.x - lo.x > 0.85 // lens_x 0.21 + 0.32 lens
            && hi.y - lo.y < 0.40 && hi.z - lo.z < 0.22 // frame 0.35x0.26 behind lens
            && lo.z > -0.15 && finite(&shades),
            "rebuilt shades {lo:?} {hi:?}");
        assert!(finite(&Mesh::costume_shine(1.35)));
        // Mouth bowl: concave half-sphere, rim at z~0,
        // back wall a full depth behind, never a plate.
        let bowl = Mesh::mouth_bowl(0.270, 0.203, 0.324); // mouth 0.40x0.30 depth 0.24
        let (blo, bhi) = bowl.bounds();
        assert!(bhi.x - blo.x > 0.52 && bhi.y - blo.y > 0.27
            && blo.z < -0.30 && bhi.z < 0.06 && finite(&bowl),
            "mouth bowl {blo:?} {bhi:?}");
        // Teeth band: full-width band (corners keep most
        // of the height, unlike a sphere oval), bottom
        // edge dips at centre, corners wrap back.
        let band = Mesh::teeth_band(0.16, 0.16);
        let (tlo, thi) = band.bounds();
        let corner_h = band.positions.iter()
            .filter(|p| p.x.abs() > 0.13)
            .map(|p| p.y).fold(f32::MIN, f32::max)
            - band.positions.iter()
            .filter(|p| p.x.abs() > 0.13)
            .map(|p| p.y).fold(f32::MAX, f32::min);
        let centre_bot = band.positions.iter()
            .filter(|p| p.x.abs() < 0.02)
            .map(|p| p.y).fold(f32::MAX, f32::min);
        let corner_bot = band.positions.iter()
            .filter(|p| p.x.abs() > 0.13)
            .map(|p| p.y).fold(f32::MAX, f32::min);
        assert!(thi.x - tlo.x > 0.30 && corner_h > 0.14
            && centre_bot < corner_bot - 0.03
            && finite(&band),
            "teeth band {tlo:?} {thi:?} corner_h {corner_h}");
        // Match6: thin headband, flat short tails, big thumb,
        // smooth subdivided round bodies.
        let thin = Mesh::costume_headband_wrap(0.53, 0.46, 0.10, 0.04);
        let (tlo, thi) = thin.bounds();
        assert!(thi.y - tlo.y < 0.30 && thi.x - tlo.x < 1.25,
            "thin headband {tlo:?} {thi:?}");
        let tail = Mesh::costume_ribbon(0.89, 0.16, 0.65, 1.0);
        let (rlo, rhi) = tail.bounds();
        assert!(rhi.x - rlo.x < 1.05 && rhi.y - rlo.y < 0.55,
            "flat tail {rlo:?} {rhi:?}");
        let (_, hhi) = Mesh::hand(0.40, 1.0, 1.0).bounds();
        assert!(hhi.y > 0.52, "raised thumb shorter match9 {hhi:?}");
        // Match8: thumbs-up wide knuckle row + vinyl gloss.
        let (ulo, uhi) = Mesh::hand(0.40, 1.0, 1.0).bounds();
        assert!(uhi.x - ulo.x > 0.72, "thumbs-up knuckle row wide {ulo:?} {uhi:?}");
        let vm = Material::preset("vinyl", Color::rgb(0.9, 0.1, 0.15));
        assert!(vm.roughness <= 0.25 && vm.specular > 0.60 && vm.clearcoat > 0.65,
            "match8 vinyl gloss {vm:?}");
        // Match7: headband front panel taller than sides,
        // gi shell narrower (wrap fit, not slab), grape leaf
        // big + round.
        let panel = Mesh::costume_headband_wrap(0.63, 0.56, 0.27, 0.06);
        let front_h = panel.positions.iter()
            .filter(|p| p.z > 0.45).map(|p| p.y)
            .fold(f32::MIN, f32::max);
        let side_h = panel.positions.iter()
            .filter(|p| p.x.abs() > 0.55).map(|p| p.y)
            .fold(f32::MIN, f32::max);
        assert!((front_h - side_h).abs() < 0.09,
            "match11 uniform wrap {front_h} vs side {side_h}");
        let (_, ghi) = Mesh::costume_gi(1.28).bounds();
        assert!(ghi.x < 1.30, "gi wrap width {ghi:?}");
        let (llo2, lhi2) = Mesh::costume_leaf(0.95).bounds();
        assert!(lhi2.x - llo2.x > 0.85 && lhi2.x - llo2.x < 1.05, // pointed leaf scale_x 0.58
            "pointed leaf {llo2:?} {lhi2:?}");
        assert!(Mesh::curved(2.65).positions.len() > 3000);
        assert!(Mesh::teardrop(2.20).positions.len() > 3000);
        let straw_top_w = Mesh::teardrop(2.20).positions.iter()
            .filter(|p| p.y > 1.05)
            .map(|p| p.x).fold(f32::MIN, f32::max)
            - Mesh::teardrop(2.20).positions.iter()
            .filter(|p| p.y > 1.05)
            .map(|p| p.x).fold(f32::MAX, f32::min);
        assert!(straw_top_w < 0.85,
            "step1 strawberry round top {straw_top_w}");
        // Match10: banana taper_top (top narrower than belly,
        // tip bend gentler), gi top edge slopes to front V,
        // collar strap wide + proud of body front.
        let (blo, bhi) = Mesh::curved(2.65).bounds();
        let belly_w = Mesh::curved(2.65).positions.iter()
            .filter(|p| p.y.abs() < 0.2)
            .map(|p| p.x).fold(f32::MIN, f32::max)
            - Mesh::curved(2.65).positions.iter()
            .filter(|p| p.y.abs() < 0.2)
            .map(|p| p.x).fold(f32::MAX, f32::min);
        let top_w = Mesh::curved(2.65).positions.iter()
            .filter(|p| p.y > 0.55)
            .map(|p| p.x).fold(f32::MIN, f32::max)
            - Mesh::curved(2.65).positions.iter()
            .filter(|p| p.y > 0.55)
            .map(|p| p.x).fold(f32::MAX, f32::min);
        assert!(top_w < belly_w * 0.80,
            "match10 taper top {top_w} belly {belly_w}");
        assert!(bhi.x - blo.x < 2.2, "match10 tip bend {blo:?} {bhi:?}");
        let gi10 = Mesh::costume_gi(1.06);
        let front_top = gi10.positions.iter()
            .filter(|p| p.z > 0.55).map(|p| p.y)
            .fold(f32::MIN, f32::max);
        let side_top = gi10.positions.iter()
            .filter(|p| p.x.abs() > 0.75).map(|p| p.y)
            .fold(f32::MIN, f32::max);
        assert!(front_top < side_top - 0.08,
            "match10 gi V slope front {front_top} side {side_top}");
        let collar = Mesh::costume_collar(1.06, 1.0);
        let (clo10, chi10) = collar.bounds();
        assert!(chi10.z > 0.66 && chi10.x - clo10.x > 0.30
            && chi10.x - clo10.x < 0.70,
            "match12 collar narrow/hug {clo10:?} {chi10:?}");
        // Match13: gi round hem (front corners lifted above
        // back hem), banana tip shorter + bent sideways.
        let gi13 = Mesh::costume_gi(1.06);
        let corner_y = gi13.positions.iter()
            .filter(|p| p.z > 0.45 && p.x.abs() > 0.45)
            .map(|p| p.y).fold(f32::MAX, f32::min);
        let back_y = gi13.positions.iter()
            .filter(|p| p.z < -0.65)
            .map(|p| p.y).fold(f32::MAX, f32::min);
        assert!(corner_y > back_y + 0.04,
            "match13 gi round hem corner {corner_y} back {back_y}");
        let tip_w = Mesh::curved(2.45).positions.iter()
            .filter(|p| p.y > 0.78)
            .map(|p| p.x).fold(f32::MIN, f32::max)
            - Mesh::curved(2.45).positions.iter()
            .filter(|p| p.y > 0.78)
            .map(|p| p.x).fold(f32::MAX, f32::min);
        assert!(tip_w < 0.78, "match13 blunt tip width {tip_w}");
        // Tip shape 2027-01-02: curved tapered tip, blunt stem
        // seat, leaning +X — not the old squat blob, not a flame.
        let banana_tip = Mesh::curved(2.45);
        let (tlo, thi) = banana_tip.bounds();
        assert!(thi.y > 0.88, "tip tall above band {thi:?}");
        let seat: Vec<f32> = banana_tip.positions.iter()
            .filter(|p| p.y > thi.y - 0.06).map(|p| p.x).collect();
        let seat_w = seat.iter().fold(f32::MIN, |a, &b| a.max(b))
            - seat.iter().fold(f32::MAX, |a, &b| a.min(b));
        let seat_cx = seat.iter().sum::<f32>() / seat.len() as f32;
        assert!(seat_w > 0.10 && seat_w < 0.65,
            "blunt stem seat width {seat_w}");
        assert!(seat_cx > 0.35, "tip leans +X seat cx {seat_cx}");
        let _ = tlo;
    }

    #[test]
    fn carve_sdf_and_validation() {
        let mouth = Carve { shape: CarveShape::Ellipsoid,
            center: Vec3::new(0.0, -0.3, 0.78),
            radii: Vec3::new(0.42, 0.32, 0.30), softness: 0.35,
            interior: Some(Color::rgb(0.30, 0.04, 0.07)) };
        mouth.validate().unwrap();
        // Center deep inside, surface point on the rim, far point out.
        assert!(mouth.sdf_local(mouth.center) < -0.2);
        assert!(mouth.sdf_local(Vec3::new(0.42, -0.3, 0.78)).abs() < 0.01);
        assert!(mouth.sdf_local(Vec3::new(0.0, 0.5, 0.9)) > 0.3);
        // D-smile opening: body surface point in front of the
        // carve center is inside the volume (will be carved).
        assert!(mouth.sdf_local(Vec3::new(0.0, -0.32, 0.90)) < 0.0);
        let slot = Carve { shape: CarveShape::Box, center: Vec3::ZERO,
            radii: Vec3::new(0.3, 0.06, 0.1), softness: 0.2, interior: None };
        slot.validate().unwrap();
        assert!((slot.sdf_local(Vec3::ZERO) + 0.06).abs() < 1e-6);
        assert!((slot.sdf_local(Vec3::new(0.5, 0.0, 0.0)) - 0.2).abs() < 1e-6);
        assert!(slot.sdf_local(Vec3::new(0.3, 0.06, 0.1)).abs() < 1e-6);
        // Validation rejects degenerate radii / softness.
        let bad = Carve { radii: Vec3::new(0.0, 0.2, 0.2), ..mouth };
        assert!(bad.validate().is_err());
        let bad = Carve { softness: 1.5, ..mouth };
        assert!(bad.validate().is_err());
        // Node carries carves; default nodes have none.
        let node = Node::new("Body").with_carve(mouth);
        assert_eq!(node.carves.len(), 1);
        assert!(Node::new("Plain").carves.is_empty());
    }

#[test]
    fn drape_and_curl_geometry() {
        // Drape: folded panel with hem thickness, finite verts,
        // fold wave displaces Z both ways, UV v spans hem to hem.
        let drape = Mesh::drape(1.5, 1.9, 6.0, 0.055);
        assert!(drape.indices.len() > 400);
        assert_eq!(drape.positions.len(), drape.uvs.len());
        assert!(drape.positions.iter().all(|p|
            p.x.is_finite() && p.y.is_finite() && p.z.is_finite()));
        let (lo, hi) = drape.bounds();
        // Back grid offsets along -normal (hem thickness), so
        // bounds exceed width slightly at steep folds.
        assert!((hi.x - lo.x - 1.5).abs() < 0.10);
        assert!(hi.z - lo.z > 0.08, "fold depth {}", hi.z - lo.z);
        assert!(drape.uvs.iter().any(|uv| uv[1] < 0.01));
        assert!(drape.uvs.iter().any(|uv| uv[1] > 0.99));
        // Front normals mostly face +Z.
        let front = drape.normals.iter().filter(|n| n.z > 0.3).count();
        assert!(front > drape.normals.len() / 3);
        // Curl: spiral tube + core, all finite (taper powf NaN
        // regression: sin(pi) < 0 in f32), bounds ~ diameter.
        let curl = Mesh::curl(0.13, 2.0);
        assert!(curl.indices.len() > 500);
        assert!(curl.positions.iter().all(|p|
            p.x.is_finite() && p.y.is_finite() && p.z.is_finite()),
            "curl vertex NaN");
        assert!(curl.normals.iter().all(|n|
            n.x.is_finite() && n.y.is_finite() && n.z.is_finite()));
        let (lo, hi) = curl.bounds();
        assert!(hi.x - lo.x > 0.18 && hi.x - lo.x < 0.34);
        // Pass 3 ringlet is flatter than the step-5 rope.
        assert!(hi.y - lo.y > 0.10 && hi.y - lo.y < hi.x - lo.x);
        // Presets carry cloth/hair shading, defaults stay off.
        let d = Material::preset("drape", Color::rgb(0.3, 0.4, 0.7));
        assert!(d.sheen > 0.4 && d.fold_shade > 0.5 && d.trim == TRIM_NONE);
        let c = Material::preset("curls", Color::rgb(0.7, 0.7, 0.75));
        assert!(c.sheen > 0.2 && c.subsurface > 0.3);
        let plain = Material::shiny(Color::rgb(1.0, 0.0, 0.0));
        assert_eq!(plain.trim, TRIM_NONE);
        assert_eq!(plain.sheen, 0.0);
        assert_eq!(plain.fold_shade, 0.0);
        assert_eq!(plain.curl_shade, 0.0);
        assert_eq!(plain.internal, 0.0);
    }

    #[test]
    fn curl_ringlet_geometry_and_presets() {
        // Pass 3: tighter ringlet — UV u spans the turn count
        // (groove phase), coil is flatter than it is wide, and
        // more turns add geometry without NaNs.
        let curl = Mesh::curl(0.13, 2.75);
        let u_max = curl.uvs.iter().map(|uv| uv[0])
            .fold(0.0f32, f32::max);
        assert!((u_max - 2.75).abs() < 0.01, "u_max {u_max}");
        assert!(curl.uvs.iter().all(|uv|
            (0.0..=1.0).contains(&uv[1])));
        let (lo, hi) = curl.bounds();
        assert!(hi.y - lo.y < hi.x - lo.x,
            "ringlet flatter than wide: {:?} {:?}", lo, hi);
        let loose = Mesh::curl(0.13, 1.0);
        assert!(curl.indices.len() > loose.indices.len());
        assert!(Mesh::curl(0.13, 9.0).positions.iter()
            .all(|p| p.x.is_finite() && p.y.is_finite()));
        // Presets: curls groove-shade on, transmissive internal
        // reflections on (glass weakest, iridescent strongest).
        let c = Material::preset("curls", Color::rgb(0.7, 0.7, 0.75));
        assert!(c.curl_shade > 0.5);
        let g = Material::preset("glass", Color::rgb(0.9, 0.95, 1.0));
        let x = Material::preset("crystal", Color::rgb(0.9, 0.95, 1.0));
        let i = Material::preset("iridescent", Color::rgb(0.9, 0.95, 1.0));
        assert!(g.internal > 0.0 && g.internal < x.internal
            && x.internal < i.internal);
    }

    #[test]
    fn scene_find_and_count() {
        let scene = Scene::magic_forest();
        assert!(scene.root.find("Ground").is_some());
        assert!(scene.root.find("Tree0").is_some());
        assert!(scene.root.count_nodes() > 30);
    }

    #[test]
    fn poster_camera_fit_frames_bounds() {
        // Team-like bounds: wide cast, floor disc excluded.
        let mut root = Node::new("Root");
        root.children.push(Node::new("StudioFloor")
            .with_mesh(Mesh::disc(42.0, 64), Material::matte(Color::rgb(1.0, 1.0, 1.0))));
        for x in [-3.0f32, 3.0] {
            root.children.push(Node::new("Hero")
                .with_mesh(Mesh::sphere(1.0, 12, 8), Material::matte(Color::rgb(1.0, 0.0, 0.0)))
                .at(Vec3::new(x, 1.5, 0.0)));
        }
        let (lo, hi) = root.world_bounds().expect("bounds");
        assert!(lo.x < -3.9 && hi.x > 3.9 && hi.y > 2.4 && lo.y > 0.4,
                "floor excluded, heroes framed: {lo:?} {hi:?}");
        // Fit with 10% margin: every bounds corner projects
        // inside the frame with margin, at least one near it.
        let aspect = 1440.0 / 1080.0;
        let mut cam = Camera::default();
        cam.target = Vec3::new(0.0, 1.55, 0.0);
        cam.orbit(-0.04, 9.4, 0.45);
        cam.fov_degrees = 38.0;
        let pc = PosterCamera { fit_margin: Some(0.10), ..Default::default() };
        pc.apply(&mut cam, Some((lo, hi)), aspect);
        let forward = (cam.target - cam.position).normalize();
        let right = forward.cross(Vec3::Y).normalize();
        let up = right.cross(forward).normalize();
        let tan_half = (cam.fov_degrees.to_radians() * 0.5).tan();
        let mut max_ndc = 0.0f32;
        for cx in [lo.x, hi.x] { for cy in [lo.y, hi.y] { for cz in [lo.z, hi.z] {
            let d = Vec3::new(cx, cy, cz) - cam.position;
            let z = d.dot(forward);
            assert!(z > 0.0, "corner behind camera");
            let nx = (d.dot(right) / z / (tan_half * aspect)).abs();
            let ny = (d.dot(up) / z / tan_half).abs();
            max_ndc = max_ndc.max(nx).max(ny);
            assert!(nx <= 0.801 && ny <= 0.801,
                    "corner outside 10% margin: ndc ({nx}, {ny})");
        } } }
        assert!(max_ndc > 0.7, "fit should be tight, max ndc {max_ndc}");
        // Explicit orbit/distance/fov/target/shift + validation.
        let pc = PosterCamera {
            yaw_degrees: Some(30.0), pitch_degrees: Some(10.0),
            distance: Some(6.0), fov_degrees: Some(30.0),
            target: Some(Vec3::new(0.0, 1.5, 0.0)),
            fit_margin: None, shift: (0.1, -0.05),
        };
        assert!(pc.validate().is_ok());
        let mut cam = Camera::default();
        pc.apply(&mut cam, None, aspect);
        assert!((cam.fov_degrees - 30.0).abs() < 1e-6);
        assert!(((cam.position - cam.target).length() - 6.0).abs() < 1e-4);
        assert!(cam.position.x > 2.0, "yaw orbits camera: {:?}", cam.position);
        for bad in [
            PosterCamera { yaw_degrees: Some(200.0), ..Default::default() },
            PosterCamera { pitch_degrees: Some(90.0), ..Default::default() },
            PosterCamera { distance: Some(0.0), ..Default::default() },
            PosterCamera { fov_degrees: Some(120.0), ..Default::default() },
            PosterCamera { fit_margin: Some(0.6), ..Default::default() },
            PosterCamera { shift: (0.9, 0.0), ..Default::default() },
        ] {
            assert!(bad.validate().is_err(), "should reject {bad:?}");
        }
        // Unset everything = built-in framing untouched.
        let mut cam = Camera::default();
        let before = (cam.position, cam.target, cam.fov_degrees);
        PosterCamera::default().apply(&mut cam, Some((lo, hi)), aspect);
        assert!((cam.position - before.0).length() < 1e-5
            && (cam.target - before.1).length() < 1e-5
            && (cam.fov_degrees - before.2).abs() < 1e-6);
    }
}
