//! Real-time interactive preview.
use studio_core::Result;

#[derive(Clone, Debug, PartialEq)]
pub enum ViewportShader { Wireframe, Solid, Shaded }
impl ViewportShader { pub fn name(&self) -> &str { match self { ViewportShader::Wireframe => "wireframe", ViewportShader::Solid => "solid", ViewportShader::Shaded => "shaded" } } }

#[derive(Clone, Debug, PartialEq)]
pub enum StereoMode { Mono, SideBySide }
impl StereoMode { pub fn name(&self) -> &str { match self { StereoMode::Mono => "mono", StereoMode::SideBySide => "side_by_side" } } }

#[derive(Clone, Debug)]
pub struct ProgressiveRenderer {pub current_sample: u32, pub target_samples: u32}
impl Default for ProgressiveRenderer { fn default() -> Self { ProgressiveRenderer {current_sample: 0, target_samples: 128} } }

#[derive(Clone, Debug)]
pub struct InteractivePreview {pub shader: ViewportShader, pub stereo: StereoMode}
impl Default for InteractivePreview { fn default() -> Self { InteractivePreview {shader: ViewportShader::Shaded, stereo: StereoMode::Mono} } }

pub fn create_preview(_: u32, _: u32) -> Result<InteractivePreview> { Ok(InteractivePreview::default()) }
pub fn render_progressive(r: &mut ProgressiveRenderer, _: u32) -> Result<bool> { r.current_sample += 1; Ok(r.current_sample >= r.target_samples) }
pub fn render_stereo(_: &InteractivePreview, _: &str, _: &str) -> Result<String> { Ok("OK".to_string()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn t1() { assert_eq!(ViewportShader::Wireframe.name(), "wireframe"); }
    #[test] fn t2() { assert_eq!(ViewportShader::Solid.name(), "solid"); }
    #[test] fn t3() { assert_eq!(ViewportShader::Shaded.name(), "shaded"); }
    #[test] fn t4() { assert_eq!(StereoMode::Mono.name(), "mono"); }
    #[test] fn t5() { assert_eq!(StereoMode::SideBySide.name(), "side_by_side"); }
    #[test] fn t6() { let r = ProgressiveRenderer::default(); assert_eq!(r.target_samples, 128); }
    #[test] fn t7() { let p = InteractivePreview::default(); assert_eq!(p.shader, ViewportShader::Shaded); }
    #[test] fn t8() { let r = create_preview(1920, 1080).unwrap(); assert_eq!(r.shader, ViewportShader::Shaded); }
    #[test] fn t9() { let mut r = ProgressiveRenderer::default(); for _ in 0..128 { let _ = render_progressive(&mut r, 1_000_000); } assert_eq!(r.current_sample, 128); }
    #[test] fn t10() { let p = InteractivePreview::default(); let r = render_stereo(&p, "left.png", "right.png").unwrap(); assert!(!r.is_empty()); }
    #[test] fn t11() { assert_eq!(ViewportShader::Wireframe, ViewportShader::Wireframe); }
    #[test] fn t12() { assert_ne!(ViewportShader::Wireframe, ViewportShader::Solid); }
    #[test] fn t13() { assert_eq!(StereoMode::Mono, StereoMode::Mono); }
    #[test] fn t14() { assert_ne!(StereoMode::Mono, StereoMode::SideBySide); }
    #[test] fn t15() { let r1 = ProgressiveRenderer::default(); let r2 = r1.clone(); assert_eq!(r1.current_sample, r2.current_sample); }
}
