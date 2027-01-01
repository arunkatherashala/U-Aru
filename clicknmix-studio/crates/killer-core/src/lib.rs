//! ClickNMix Studio core engine.
//!
//! Scene graph, math, procedural characters and animation clips.
//! Scripted from Sai's own language, Killer (see `studio-script`).

pub mod ai_assist;
pub mod carve;
pub mod cinematic;
pub mod core_engine;
pub mod benchmark;
pub mod mansion;
pub mod editor;
pub mod editor_viewport;
pub mod animation;
pub mod contact;
pub mod camera;
pub mod compositing;
pub mod hair;
pub mod modeling;
pub mod sculpting;
pub mod viewport;
pub mod texture;
pub mod gi;
pub mod fluids;
pub mod curves;
pub mod pathtrace;
pub mod production;
pub mod softbody;
pub mod weather;
pub mod crowd;
pub mod retopo;
pub mod assetdb;
pub mod dyntopo;
pub mod bake;
pub mod muscle;
pub mod grooming;
pub mod vehicle;
pub mod worldgen;
pub mod concept;
pub mod capture;
pub mod physics;
pub mod character;
pub mod facial;
pub mod framework;
pub mod vfx;
pub mod math;
pub mod rig;
pub mod scene;
pub mod quality;
pub mod sdf;
pub mod sculpt_mesh;
pub mod sculpture;
pub mod sheet;
pub mod validate;
pub mod planning;
pub mod hero_detail;
pub mod ik;
pub mod gltf;
pub mod procedure;

// Engine side of KORE Studio: films, rigs, sound and worlds that `.killer` files describe.
pub mod audio;
pub mod effects;
pub mod optics;
pub mod particles;
pub mod skeleton;
pub mod timeline;
pub mod world;

pub use animation::{capture_rest, clip_library, find_clip, foot_slide_metric, world_position, AnimState, Clip, StateMachine};
pub use character::watermelon_superhero;
pub use framework::{build_character, standard_clips, standard_rig, CharacterConfig};
pub use vfx::{build_vfx_node, simulate as simulate_vfx, Emitter, Particle, PRESETS as VFX_PRESETS};
pub use facial::{auto_blink, gaze_saccade, viseme_for, FacialController,
                 LipSyncTrack, MorphMesh, CHANNELS, EXPRESSIONS};
pub use modeling::{array_linear, array_radial, beveled_box, boolean_difference_box,
                   boolean_intersect_box, boolean_union, extrude_face,
                   extrude_profile, mirror_x, point_in_mesh, signed_volume, weld};
pub use sculpting::{apply_brush, Brush, SculptSession, BRUSHES};
pub use hero_detail::{apply_hero_detail_v3, apply_muscle_detail,
    apply_normal_detail, detail_density, normal_detail_density,
    sculpted_hero_mesh, sculpted_hero_mesh_v3};
pub use ik::{fabrik_solve, fabrik_solve_pole, mirror_weights_x,
             normalize_weights, prune_weights,
             skin_weights_distance, smooth_weights, weight_report,
             FabrikResult, PaintMode, SkinWeights, WeightBrush,
             WeightReport};
pub use gltf::{export_gltf, export_gltf_full,
               export_gltf_full_with_options, import_gltf,
               import_gltf_full, validate_gltf, GltfExportOptions,
               GltfFull};
pub use hair::{HairStrand, HairSystem};
pub use compositing::{film_look_graph, CompGraph, CompNode, CompStats, Image, RenderPasses};
pub use viewport::{gizmo_rotate, gizmo_scale, gizmo_translate, look_at, orthographic,
                   perspective, pick_spheres, GizmoAxis, GizmoMode, NavAction, Ray,
                   ShadingMode, ViewPreset, Viewport, ViewportCamera};
pub use ai_assist::{parse_instruction, parse_plan, plan_to_killer, validate, Instruction};
pub use math::{Mat4, Quat, Vec3};
pub use rig::{ik_pose, limb_fk, two_bone_ik, Bone, Rig, SkinBinding};
pub use validate::{validate_mesh, validate_scene, MeshReport};
pub use scene::{Camera, Color, Light, Material, Mesh, Node, PostSettings, QualityProfile, RichSettings, Scene, Transform};
pub use quality::{cinematic_rig, validate_all_presets, validate_all_profiles, validate_rig, QualitySpec, RigLight};
pub use sculpt_mesh::{extract_sculpt_mesh, painted_color, painted_fbm, watermelon_sculpt_mesh, SculptMesh, SculptMeshStats};
pub use sdf::{fruit_heroes_sdf_scene, watermelon_solo_sdf_scene, smooth_min, SdfHit, SdfMaterial, SdfOp,
              SdfPattern, SdfPrimitive, SdfScene, SdfShape};
pub use camera::{handheld_offset, lens_fov_degrees, shake_offset, CameraKey, CameraPath, LENS_PRESETS};
pub use physics::{debris_at, debris_node, spawn_debris, Cloth, Constraint, RigidBody, Shape, World, FIXED_DT};

pub use texture::{bake_vertex_colors, uv_coverage, uv_planar, uv_spherical, Texture};
pub use gi::{apply_fog, gi_lambert, hdr_sky, volumetric_scatter, volumetric_transmittance, IrradianceProbe};
pub use fluids::{ocean_height, ocean_normal, SphFluid, SphParticle};
pub use curves::{arc_length, catmull_rom, cubic_bezier, resample_equal,
                 transport_frames, NurbsCurve};
pub use pathtrace::{denoise_bilateral, hit_scene as pt_hit_scene,
                    image_variance, render as pathtrace_render,
                    trace as pathtrace_trace, PtMaterial, PtRay, PtSphere, Rng as PtRng};
pub use production::{parse_screenplay, Animatic, AnimaticPanel,
                     ContinuityTracker, ReferenceBoard, Screenplay, ScriptLine};
pub use dyntopo::{dyntopo_collapse, dyntopo_dab, dyntopo_refine,
                  edge_length_stats, DynTopoStats};
pub use bake::{apply_displacement, bake_displacement, decode_displacement,
               udim_tile, UdimSet};
pub use muscle::{Muscle, MuscleSystem};
pub use contact::{bulge_scale, ground_clamp, muscle_activation, pow_crossed,
    resolve_hit, solve_hit, weight_transfer, ContactKind, ContactPhase,
    ContactPoint, ContactSample, ContactTiming, FootLock, HitSolution};
pub use grooming::{FurStrand, FurSystem, GarmentPattern, PatternPiece};
pub use vehicle::Vehicle;
pub use worldgen::{Building, ChunkCoord, City, District, StreamDelta,
                   WorldStreamer};

pub use concept::{anatomy_landmarks, cad_snap, character_sheet, concept_variants,
    dimension, environment_concept, proportion_error, within_tolerance,
    CharacterSheet, ConceptVariant, DigitalDouble, MatteLayer, MattePainting, PaintCanvas};
pub use capture::{ai_inbetween, audio_declick, beat_grid, cleanup_track, deep_composite,
    foley_footstep, foley_whoosh, foot_lock, hdr_metadata, joint_angle, led_tiles_visible,
    loop_crossfade, markerless_depth, multicam_offset, noise_gate, pq_decode, pq_encode,
    production_schedule, proxy_ladder, proxy_size, smooth_track, solve_blendshapes,
    split_tiles, surround_gains, tile_checksum, track_template, tracked_project,
    usd_export, usd_import, virtual_set_parallax, DeepSample, LedTile, MarkerTrack,
    ProdTask, RenderTile, RotoShape, UsdPrim};

pub use editor::{count_faces, hit_test, layout, panel_definitions, Control, ControlKind, Editor, EditorObject, Panel, PanelDef, QualityReport, Rect, Region};
pub use editor_viewport::{euler_degrees, hierarchy_rows, quat_from_euler_degrees, subtree_bounds, BreakdownPass, GateDisplay, HierarchyRow, PreviewImage, SnapSettings, TransformReadout};
pub use benchmark::{build_benchmark01, build_benchmark02, Benchmark02Report, BenchmarkReport, BENCHMARK01_COMMANDS};

pub use core_engine::{checksum, deserialize_scene, grid_mesh, parallel_map, project_manifest, schedule_levels, serialize_scene, DependencyManager, Ecs, Entity, MemoryManager, NodeGraph, SceneGraph, KSTUDIO_FOLDERS};

pub use planning::{apply_step, clamp_scale, delta_ok, evaluate_gate, half_step, scale_in_clamp, GateResult, IdentityCard, Ledger, LedgerEntry, Pin, Plan, PlanStep, MAX_DELTA, SCALE_MAX, SCALE_MIN};
