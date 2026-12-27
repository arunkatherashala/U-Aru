pub mod light_editor;
pub mod camera_control;
pub mod lighting_presets;
pub mod exposure;
pub mod bokeh;
pub mod render_passes;

pub use light_editor::{
    Light, LightType, ShadowSettings, LightEditor,
};

pub use camera_control::{
    Camera, Lens, LensType, DepthOfField, MotionProperties,
};

pub use lighting_presets::{
    LightingPreset, PresetType, PresetManager,
    create_three_point_lighting,
    create_studio_lighting,
    create_cinematic_lighting,
    create_natural_day_lighting,
    create_natural_night_lighting,
};

pub use exposure::{
    ExposureSettings, ToneMappingOperator, WhiteBalancePreset,
    kelvin_to_rgb,
};

pub use bokeh::{
    BokehShape, BokehProperties, LensFlare, LensFlareElement,
    ChromaticAberration, Vignette,
};

pub use render_passes::{
    RenderPass, RenderPassType, BeautyPass, DiffusePass, CryptomattePass,
    RenderPassCompositor, CryptomatteEntry,
};
