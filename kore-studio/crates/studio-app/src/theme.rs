//! Dark theme. The grey values are neutral so that they do not tint how the
//! picture is judged.

use eframe::egui::{self, Color32, CornerRadius, Stroke};

pub const ACCENT: Color32 = Color32::from_rgb(255, 148, 41);
pub const MUTED: Color32 = Color32::from_rgb(140, 142, 148);
pub const ERROR: Color32 = Color32::from_rgb(255, 110, 100);
pub const AXES: [Color32; 3] =
    [Color32::from_rgb(232, 72, 80), Color32::from_rgb(120, 200, 64), Color32::from_rgb(72, 132, 240)];

pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 5.0);
        s.spacing.button_padding = egui::vec2(8.0, 3.0);
        let v = &mut s.visuals;
        v.panel_fill = Color32::from_gray(34);
        v.window_fill = Color32::from_gray(40);
        v.extreme_bg_color = Color32::from_gray(22);
        v.faint_bg_color = Color32::from_gray(38);
        v.window_stroke = Stroke::new(1.0, Color32::from_gray(60));
        v.selection.bg_fill = Color32::from_rgb(122, 70, 20);
        v.selection.stroke = Stroke::new(1.0, Color32::from_rgb(255, 220, 185));
        v.hyperlink_color = ACCENT;
        let w = &mut v.widgets;
        w.noninteractive.bg_stroke = Stroke::new(1.0, Color32::from_gray(50));
        w.noninteractive.fg_stroke = Stroke::new(1.0, Color32::from_gray(190));
        for (state, fill, text) in
            [(&mut w.inactive, 52, 205), (&mut w.hovered, 66, 240), (&mut w.active, 80, 255), (&mut w.open, 58, 230)]
        {
            state.bg_fill = Color32::from_gray(fill);
            state.weak_bg_fill = Color32::from_gray(fill);
            state.fg_stroke = Stroke::new(1.0, Color32::from_gray(text));
            state.corner_radius = CornerRadius::same(4);
        }
    });
}
