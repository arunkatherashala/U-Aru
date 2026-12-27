//! USD/OpenUSD interchange and schema support for KORE Studio.
//!
//! Comprehensive USD read/write, MaterialX export/import, and animation handling
//! with deterministic export and round-trip fidelity guarantees.

pub mod usd_io;
pub mod usd_schema;
pub mod usd_materials;
pub mod usd_animation;

pub use usd_io::{
    flatten_layer, read_usd_file, write_usd_file, ExportOptions, UsdError, UsdResult,
};
pub use usd_schema::{
    get_prim_property, prim_exists, set_prim_property, Conversion, Prim, Property,
};
pub use usd_materials::{
    export_materialx, import_materialx, MaterialExportOptions, MaterialXError, MaterialXResult,
};
pub use usd_animation::{
    compose_layers, export_keyframes, import_keyframes, AnimationCompositor, KeyframeData,
};
