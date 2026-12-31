//! cargo run -p killer-render --features gpu-wgpu --example gpu_probe
use killer_core::scene::{Color, Material, Mesh, Node, Scene};
use killer_core::math::Vec3;
use killer_core::viewport::Viewport;
fn main() {
    let mut scene = Scene::studio(Color::rgb(0.5,0.3,0.7),
        Color::rgb(0.1,0.05,0.2), Color::rgb(0.2,0.1,0.3));
    scene.root.children.push(Node::new("Apple")
        .with_mesh(Mesh::sphere(1.0,16,12),
            Material::shiny(Color::rgb(0.9,0.1,0.15)))
        .at(Vec3::new(0.0,1.6,0.0)));
    println!("probe_backend: {:?}", killer_render::gpu::probe_backend());
    #[cfg(feature = "gpu-wgpu")]
    match killer_render::gpu::render_scene_wgpu(&scene, &Viewport::default(), 320, 200) {
        Ok(g) => println!("GPU EXECUTED on '{}': {} triangles, {}x{} frame",
                           g.adapter_name, g.triangles, g.frame.width, g.frame.height),
        Err(e) => println!("GPU not executed here: {e}"),
    }
    #[cfg(not(feature = "gpu-wgpu"))]
    println!("built without gpu-wgpu feature");
}
