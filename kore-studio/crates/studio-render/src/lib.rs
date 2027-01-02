//! wgpu renderer for the viewport and for offscreen frames.
//!
//! The viewport and the final render use the same code, so what the editor
//! shows is what the renderer writes (editor overlays aside).

mod gpu;
mod image;
mod lights;
mod occlusion;
mod particles;
mod pipelines;
mod post_dof;
mod renderer;
mod shadows;
mod skin;
mod text;

pub use gpu::{AdapterChoice, Gpu};
pub use image::{sha256_hex, Image};
pub use renderer::{Overlay, Renderer, Stats, Target};
pub use skin::SkinDraw;
pub use text::{font_names, Captions, Placed, Sprite};
pub use wgpu;

use studio_core::animation::Frame;
use studio_core::Project;

#[derive(Debug)]
pub enum RenderError {
    NoAdapter(String),
    Device(String),
    Readback(String),
    Image(String),
    /// The project has no camera to render from.
    NoCamera,
    Size(u32, u32),
}

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RenderError::NoAdapter(e) => write!(f, "no usable graphics adapter: {e}"),
            RenderError::Device(e) => write!(f, "graphics device: {e}"),
            RenderError::Readback(e) => write!(f, "reading the frame back failed: {e}"),
            RenderError::Image(e) => write!(f, "image: {e}"),
            RenderError::NoCamera => f.write_str("the project has no camera"),
            RenderError::Size(w, h) => write!(f, "picture size {w}x{h} is not supported by this adapter"),
        }
    }
}

impl std::error::Error for RenderError {}

pub type Result<T> = std::result::Result<T, RenderError>;

/// Renders still frames without a window.
pub struct Offscreen {
    pub gpu: Gpu,
    renderer: Renderer,
    target: Option<Target>,
    captions: Captions,
}

impl Offscreen {
    pub fn new(choice: AdapterChoice) -> Result<Self> {
        let gpu = Gpu::headless(choice)?;
        let renderer = Renderer::new(&gpu.device);
        Ok(Offscreen { gpu, renderer, target: None, captions: Captions::default() })
    }

    /// Renders through a given view.
    pub fn render(
        &mut self,
        project: &Project,
        view: &studio_core::view::View,
        (width, height): (u32, u32),
        overlay: &Overlay,
    ) -> Result<Image> {
        self.draw(project, view, (width, height), overlay)?;
        self.target.as_ref().expect("draw made the target").read(&self.gpu)
    }

    /// Skins of the next picture; see [`Renderer::set_skins`].
    pub fn set_skins(&mut self, skins: Vec<SkinDraw>) {
        self.renderer.set_skins(skins);
    }

    /// The picture before exposure and tone curve: linear light and, as fourth
    /// number, the distance. Rows from the top.
    pub fn render_linear(
        &mut self,
        project: &Project,
        view: &studio_core::view::View,
        size: (u32, u32),
    ) -> Result<Vec<[f32; 4]>> {
        self.renderer.always_linear = true;
        let drawn = self.draw(project, view, size, &Overlay::default());
        self.renderer.always_linear = false;
        drawn?;
        self.renderer.read_linear(&self.gpu)
    }

    /// Renders and waits for the GPU, without reading the picture back.
    pub fn draw(
        &mut self,
        project: &Project,
        view: &studio_core::view::View,
        size: (u32, u32),
        overlay: &Overlay,
    ) -> Result<Stats> {
        if self.target.as_ref().is_none_or(|t| t.size() != size) {
            self.target = Some(Target::new(&self.gpu.device, size)?);
        }
        let target = self.target.as_ref().expect("target was just made");
        let stats = self.renderer.render(&self.gpu.device, &self.gpu.queue, project, view, target, overlay);
        self.gpu.wait()?;
        Ok(stats)
    }

    /// Renders a moment of the film; both shots of a dissolve are mixed, and
    /// captions lie on top.
    pub fn render_frame(&mut self, frame: &Frame, size: (u32, u32)) -> Result<Image> {
        let first = self.render_camera(&frame.first, size)?;
        let mut image = match &frame.second {
            Some((p, amount)) => first.mixed(&self.render_camera(p, size)?, *amount),
            None => first,
        };
        self.captions.draw(&mut image, &frame.captions);
        Ok(image)
    }

    /// Renders what was seen while the shutter was open, as one picture.
    pub fn render_frames(&mut self, frames: &[Frame], size: (u32, u32)) -> Result<Image> {
        Image::joined(frames.iter().map(|f| self.render_frame(f, size)))?.ok_or(RenderError::NoCamera)
    }

    /// Renders the project's own camera at the given size.
    pub fn render_camera(&mut self, project: &Project, size: (u32, u32)) -> Result<Image> {
        let (id, camera) = project.render_camera().ok_or(RenderError::NoCamera)?;
        let view =
            studio_core::view::View::new(project.scene().world(id), camera, size.0 as f32 / size.1.max(1) as f32);
        self.render(project, &view, size, &Overlay::default())
    }
}
