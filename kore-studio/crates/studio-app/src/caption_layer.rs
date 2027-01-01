//! Captions over the picture in the window: the sprites of the final frame.

use eframe::egui::{self, Color32, Pos2, Rect, TextureHandle, TextureOptions};
use std::sync::Arc;
use studio_core::captions::Shown;
use studio_render::{Captions, Sprite};

/// Textures that are kept.
const KEPT: usize = 48;

#[derive(Default)]
pub struct CaptionLayer {
    captions: Captions,
    textures: Vec<(Arc<Sprite>, TextureHandle)>,
}

impl CaptionLayer {
    /// `picture` is where the film's picture lies in the window.
    pub fn paint(&mut self, painter: &egui::Painter, picture: Rect, shown: &[Shown]) {
        if shown.is_empty() {
            return;
        }
        let scale = painter.ctx().pixels_per_point();
        let size = picture.size() * scale;
        let size = (size.x.round().max(1.0) as u32, size.y.round().max(1.0) as u32);
        let painter = painter.with_clip_rect(picture.intersect(painter.clip_rect()));
        for p in self.captions.place(shown, size) {
            let known = self.textures.iter().find(|(s, _)| Arc::ptr_eq(s, &p.sprite)).map(|(_, t)| t.id());
            let texture = known.unwrap_or_else(|| {
                let size = [p.sprite.width as usize, p.sprite.height as usize];
                let image = egui::ColorImage::from_rgba_unmultiplied(size, &p.sprite.rgba);
                let t = painter.ctx().load_texture("caption", image, TextureOptions::LINEAR);
                if self.textures.len() >= KEPT {
                    drop(self.textures.remove(0));
                }
                let id = t.id();
                self.textures.push((p.sprite.clone(), t));
                id
            });
            let at = picture.min + egui::vec2(p.x as f32, p.y as f32) / scale;
            let size = egui::vec2(p.sprite.width as f32, p.sprite.height as f32) / scale;
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            let tint = Color32::WHITE.gamma_multiply(p.opacity as f32 / 256.0);
            painter.image(texture, Rect::from_min_size(at, size), uv, tint);
        }
    }
}
