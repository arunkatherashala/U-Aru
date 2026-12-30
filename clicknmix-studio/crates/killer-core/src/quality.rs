//! K Studios Visual Engine 4.0 — native quality layer.
//!
//! Concepts integrated from the sample Sai received (material
//! presets + validation, cinematic 3-light rig, FAST/STYLIZED/
//! CINEMATIC/ULTRA quality profiles) reimplemented in OUR engine:
//! no Python, no Blender, no external renderer. Values are tuned
//! to this renderer's shading model (e.g. subsurface here is a
//! wrap/SSS amount where fruit skins sit near 0.5, not 0.12), so
//! the presets improve the actual image instead of copying numbers
//! from a different shading system.

use crate::math::Vec3;
use crate::scene::{Color, Light, Material, QualityProfile, Scene};

// ------------------------------------------------------------- materials

impl Material {
    /// Generic fruit skin (sample: roughness .28 / specular .65 /
    /// subsurface .12). Adapted: our SSS wrap needs ~0.55 and
    /// roughness below ~0.4 reads as glossy plastic in this
    /// renderer (VQ2.0 finding), so satin fruit finish.
    pub fn fruit_skin(color: Color) -> Self {
        let mut m = Self::pbr(color, 0.44, 0.0, 0.42, 0.55, 0.20);
        m.normal_strength = 0.42;
        m.variation = 0.14;
        m.noise_scale = 11.0;
        m.detail = 0.70;
        m.pore = 0.45;
        m
    }

    /// Polished metal (sample values kept: they match GGX here).
    pub fn polished_metal(color: Color) -> Self {
        let mut m = Self::pbr(color, 0.16, 1.0, 0.80, 0.0, 0.40);
        m.normal_strength = 0.06;
        m.variation = 0.04;
        m.detail = 0.15;
        m.pore = 0.05;
        m
    }

    /// Castle stone (sample roughness .88 / specular .25) with our
    /// procedural stone-block pattern + mortar detail.
    pub fn castle_stone(color: Color) -> Self {
        let mut m = Self::preset("stone", color);
        m.roughness = 0.88;
        m.specular = 0.25;
        m
    }

    /// Validate every authored channel. The sample asserted four
    /// fields; we check all of them and name the bad field instead
    /// of panicking, so Killer scripts get a readable error.
    pub fn validate(&self) -> Result<(), String> {
        let unit = [
            ("shininess", self.shininess),
            ("clearcoat", self.clearcoat),
            ("subsurface", self.subsurface),
            ("roughness", self.roughness),
            ("metallic", self.metallic),
            ("specular", self.specular),
            ("normal_strength", self.normal_strength),
            ("height", self.height),
            ("ao", self.ao),
            ("variation", self.variation),
            ("detail", self.detail),
            ("pore", self.pore),
            ("alpha", self.alpha),
            ("transmission", self.transmission),
            ("iridescence", self.iridescence),
            ("wear", self.wear),
            ("sheen", self.sheen),
            ("fold_shade", self.fold_shade),
        ];
        for (name, v) in unit {
            if !v.is_finite() || !(0.0..=1.0).contains(&v) {
                return Err(format!("material {name}={v} outside 0..=1"));
            }
        }
        for (name, c) in [("color", self.color), ("emissive", self.emissive),
                          ("sss_color", self.sss_color)] {
            if ![c.r, c.g, c.b].iter().all(|v| v.is_finite() && *v >= 0.0) {
                return Err(format!("material {name} has negative/non-finite channel"));
            }
        }
        if !self.layer.is_finite() || !(0.0..=8.0).contains(&self.layer)
            || self.layer.fract() != 0.0 {
            return Err(format!("material layer={} outside integer 0..=8", self.layer));
        }
        if !self.ior.is_finite() || !(1.0..=2.5).contains(&self.ior) {
            return Err(format!("material ior={} outside 1.0..=2.5", self.ior));
        }
        if !self.noise_scale.is_finite() || self.noise_scale <= 0.0 {
            return Err(format!("material noise_scale={} must be > 0", self.noise_scale));
        }
        if self.pattern > crate::scene::PATTERN_MELON_STRIPES {
            return Err(format!("material pattern={} unknown", self.pattern));
        }
        Ok(())
    }
}

/// Every named preset must validate — regression gate so a preset
/// edit can never ship an out-of-range material.
pub fn validate_all_presets() -> Result<(), String> {
    for name in ["fruit_skin", "polished_metal", "castle_stone",
                 "grape_skin", "apple_skin", "dragon_skin", "melon_rind",
                 "orange_skin", "banana_skin", "strawberry_skin", "stone",
                 "roof_tile", "ground_rock", "leaf", "cloth", "leather",
                 "metal", "gold_metal", "eye_white", "iris", "cornea",
                 "sunglass", "glass", "crystal", "iridescent",
                 "armor", "weathered"] {
        Material::preset(name, Color::rgb(0.8, 0.4, 0.3)).validate()
            .map_err(|e| format!("preset {name}: {e}"))?;
    }
    Ok(())
}

// ------------------------------------------------------------- light rig

/// One authored rig light (sample LightingEngine shape).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RigLight {
    pub name: &'static str,
    pub position: Vec3,
    /// Authored intensity (sample scale: key 1200).
    pub intensity: f32,
    pub color: Color,
    /// Emitter radius (area-light softness).
    pub radius: f32,
}

impl RigLight {
    pub fn validate(&self) -> Result<(), String> {
        if !self.intensity.is_finite() || self.intensity < 0.0 {
            return Err(format!("light {} intensity={} must be >= 0",
                               self.name, self.intensity));
        }
        if !self.radius.is_finite() || self.radius <= 0.0 {
            return Err(format!("light {} radius={} must be > 0",
                               self.name, self.radius));
        }
        if ![self.position.x, self.position.y, self.position.z]
            .iter().all(|v| v.is_finite()) {
            return Err(format!("light {} position non-finite", self.name));
        }
        Ok(())
    }

    /// Convert to a renderer light aimed at `target`. Authored
    /// intensity is normalised by 1050 (key 1200 -> ~1.14, tuned
    /// so the rig does not darken Benchmark02) and the
    /// emitter radius maps to our area_radius softness.
    pub fn to_light(&self, target: Vec3) -> Light {
        Light {
            direction: (target - self.position).normalize(),
            color: self.color,
            intensity: (self.intensity / 1050.0).clamp(0.0, 2.0),
            area_radius: (self.radius / 10.0).clamp(0.05, 0.55),
            position: Some(self.position),
        }
    }
}

/// Cinematic 3-point rig: warm key, cool fill, warm rim
/// (sample positions/intensities/colors, native conversion).
pub fn cinematic_rig() -> [RigLight; 3] {
    [
        RigLight { name: "KeyLight", position: Vec3::new(4.0, 6.0, 4.0),
                   intensity: 1200.0, color: Color::rgb(1.0, 0.82, 0.68),
                   radius: 4.0 },
        RigLight { name: "FillLight", position: Vec3::new(-4.0, 3.0, 2.0),
                   intensity: 450.0, color: Color::rgb(0.65, 0.78, 1.0),
                   radius: 5.0 },
        RigLight { name: "RimLight", position: Vec3::new(0.0, 5.0, -4.0),
                   intensity: 1600.0, color: Color::rgb(1.0, 0.9, 0.72),
                   radius: 3.0 },
    ]
}

pub fn validate_rig(rig: &[RigLight]) -> Result<(), String> {
    if rig.is_empty() {
        return Err("light rig is empty".into());
    }
    for light in rig {
        light.validate()?;
    }
    Ok(())
}

impl Scene {
    /// Replace scene lights with the cinematic 3-point rig aimed
    /// at the camera target (Killer: studio.lighting("cinematic")).
    pub fn apply_cinematic_rig(&mut self) {
        let target = self.camera.target;
        self.lights = cinematic_rig().iter().map(|l| l.to_light(target)).collect();
    }
}

// ------------------------------------------------------------- profiles

/// Quality profile spec (sample QualityEngine table). Resolution/
/// samples are the authored production targets; the CPU renderer
/// maps them to detail scale + feature gates below (it does not
/// literally path-trace 256 samples — honest mapping, documented).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QualitySpec {
    pub name: &'static str,
    pub resolution: (u32, u32),
    pub samples: u32,
    pub shadows: bool,
    pub reflections: bool,
    pub ambient_occlusion: bool,
    pub bloom: bool,
}

impl QualitySpec {
    pub fn validate(&self) -> Result<(), String> {
        if self.samples == 0 {
            return Err(format!("profile {} samples must be > 0", self.name));
        }
        if self.resolution.0 == 0 || self.resolution.1 == 0 {
            return Err(format!("profile {} resolution must be > 0", self.name));
        }
        Ok(())
    }
}

impl QualityProfile {
    pub fn spec(self) -> QualitySpec {
        match self {
            QualityProfile::Fast => QualitySpec {
                name: "FAST", resolution: (1280, 720), samples: 32,
                shadows: true, reflections: false,
                ambient_occlusion: true, bloom: false },
            QualityProfile::Stylized => QualitySpec {
                name: "STYLIZED", resolution: (1920, 1080), samples: 64,
                shadows: true, reflections: true,
                ambient_occlusion: true, bloom: true },
            QualityProfile::Cinematic => QualitySpec {
                name: "CINEMATIC", resolution: (2560, 1440), samples: 128,
                shadows: true, reflections: true,
                ambient_occlusion: true, bloom: true },
            QualityProfile::Ultra => QualitySpec {
                name: "ULTRA", resolution: (3840, 2160), samples: 256,
                shadows: true, reflections: true,
                ambient_occlusion: true, bloom: true },
        }
    }

    pub fn all() -> [QualityProfile; 4] {
        [QualityProfile::Fast, QualityProfile::Stylized,
         QualityProfile::Cinematic, QualityProfile::Ultra]
    }
}

pub fn validate_all_profiles() -> Result<(), String> {
    let mut last_samples = 0;
    for profile in QualityProfile::all() {
        let spec = profile.spec();
        spec.validate()?;
        if spec.samples <= last_samples {
            return Err(format!("profile {} samples not increasing", spec.name));
        }
        last_samples = spec.samples;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_presets_validate_and_differ() {
        let fruit = Material::fruit_skin(Color::rgb(0.9, 0.12, 0.04));
        let metal = Material::polished_metal(Color::rgb(0.9, 0.75, 0.3));
        let stone = Material::castle_stone(Color::rgb(0.45, 0.45, 0.5));
        for m in [fruit, metal, stone] {
            m.validate().unwrap();
        }
        assert!(fruit.subsurface > 0.4, "fruit SSS in our shading scale");
        assert_eq!(metal.metallic, 1.0);
        assert!(metal.roughness < fruit.roughness);
        assert!(stone.roughness > 0.8 && stone.pattern != 0);
        validate_all_presets().unwrap();
        // Preset names resolve through the same table Killer uses.
        assert_eq!(Material::preset("fruit_skin", fruit.color).roughness,
                   fruit.roughness);
        assert_eq!(Material::preset("polished_metal", metal.color).metallic, 1.0);
        assert_eq!(Material::preset("castle_stone", stone.color).roughness, 0.88);
    }

    #[test]
    fn material_validation_names_bad_field() {
        let mut m = Material::fruit_skin(Color::rgb(1.0, 0.2, 0.2));
        m.roughness = 1.5;
        assert!(m.validate().unwrap_err().contains("roughness"));
        m.roughness = f32::NAN;
        assert!(m.validate().is_err());
        m.roughness = 0.4;
        m.alpha = -0.1;
        assert!(m.validate().unwrap_err().contains("alpha"));
    }

    #[test]
    fn cinematic_rig_validates_and_converts() {
        let rig = cinematic_rig();
        validate_rig(&rig).unwrap();
        assert_eq!(rig.len(), 3);
        assert_eq!(rig[0].name, "KeyLight");
        let target = Vec3::new(0.0, 1.6, 0.0);
        let lights: Vec<Light> = rig.iter().map(|l| l.to_light(target)).collect();
        // Key ~1.14, fill dimmer, rim strongest.
        assert!((lights[0].intensity - 1200.0 / 1050.0).abs() < 1e-6);
        assert!(lights[1].intensity < lights[0].intensity);
        assert!(lights[2].intensity > lights[0].intensity);
        // Directions aim at target; area radius from emitter size.
        for (rig_light, light) in rig.iter().zip(&lights) {
            let to_target = (target - rig_light.position).normalize();
            assert!(light.direction.dot(to_target) > 0.999);
            assert!(light.area_radius >= 0.05);
        }
        let mut bad = rig[0];
        bad.radius = 0.0;
        assert!(bad.validate().unwrap_err().contains("radius"));
        // Scene application replaces lights with the rig.
        let mut scene = Scene::new();
        scene.apply_cinematic_rig();
        assert_eq!(scene.lights.len(), 3);
    }

    #[test]
    fn quality_profiles_match_sample_table() {
        validate_all_profiles().unwrap();
        let fast = QualityProfile::Fast.spec();
        assert_eq!(fast.resolution, (1280, 720));
        assert_eq!(fast.samples, 32);
        assert!(!fast.reflections && !fast.bloom && fast.shadows);
        let ultra = QualityProfile::Ultra.spec();
        assert_eq!(ultra.resolution, (3840, 2160));
        assert_eq!(ultra.samples, 256);
        assert!(ultra.reflections && ultra.bloom);
        assert_eq!(QualityProfile::parse("fast"), Some(QualityProfile::Fast));
        assert_eq!(QualityProfile::parse("FAST"), Some(QualityProfile::Fast));
        assert_eq!(QualityProfile::Fast.name(), "FAST");
        assert!(QualityProfile::Fast.detail_scale()
                < QualityProfile::Stylized.detail_scale());
    }
}
