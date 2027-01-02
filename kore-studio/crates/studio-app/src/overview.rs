//! All shots of the film with small pictures.

use crate::caption_layer::CaptionLayer;
use crate::editor::Editor;
use crate::theme::{ACCENT, MUTED};
use crate::viewport::Viewport;
use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, StrokeKind};
use eframe::egui_wgpu::RenderState;
use studio_core::timeline::{Shot, Timeline};
use studio_core::{captions, Background, NodeId};

const PICTURE: egui::Vec2 = egui::vec2(176.0, 99.0);

#[derive(Default)]
pub struct Overview {
    captions: CaptionLayer,
    /// Where the pictures were drawn last.
    pub(crate) cards: Vec<Rect>,
    /// The same for posters that the film does not use.
    pub(crate) posters: Vec<Rect>,
}

/// The moment of a shot that its picture shows.
fn moment(shot: &Shot) -> f32 {
    shot.seconds * 0.5
}

enum Act {
    Go(usize),
    Move(usize, usize),
    Copy(usize),
    Remove(usize),
    TakeOut(usize),
    Save(String),
    PutIn(String),
    Delete(String),
}

impl Overview {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        e: &mut Editor,
        view: &mut Viewport,
        gpu: Option<&RenderState>,
        generation: u64,
    ) {
        self.cards.clear();
        self.posters.clear();
        let t = e.project().shared_timeline();
        let alone = posters(&t);
        if t.cuts.is_empty() && alone.is_empty() {
            ui.label(RichText::new("The film has no shots yet.").color(MUTED));
            if ui.button("Make the first shot").clicked() {
                e.need_a_shot();
            }
            return;
        }
        let here = e.here().map(|h| h.cut);
        let starts = t.starts();
        let mut act = None;
        egui::ScrollArea::vertical().id_salt("overview").auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
                for (i, c) in t.cuts.iter().enumerate() {
                    let Some(shot) = t.shots.get(&c.shot) else { continue };
                    ui.allocate_ui(egui::vec2(PICTURE.x, PICTURE.y + 60.0), |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(4.0, 2.0);
                            let (rect, r) = ui.allocate_exact_size(PICTURE, Sense::click_and_drag());
                            self.cards.push(rect);
                            let s = e.project().settings();
                            let size = (s.width, s.height);
                            self.picture(ui, e, view, gpu, generation, (i, None), size, shot, rect);
                            let line = match (here == Some(i), r.hovered()) {
                                (true, _) => Stroke::new(2.0, ACCENT),
                                (_, true) => Stroke::new(1.0, Color32::from_gray(170)),
                                _ => Stroke::new(1.0, Color32::from_gray(60)),
                            };
                            ui.painter().rect_stroke(rect, 2.0, line, StrokeKind::Outside);
                            r.dnd_set_drag_payload(i);
                            if let Some(from) = r.dnd_release_payload::<usize>() {
                                act = Some(Act::Move(*from, i));
                            }
                            if r.clicked() {
                                act = Some(Act::Go(i));
                            }
                            let name = format!("{}  {}", i + 1, c.shot.replace('\n', " "));
                            ui.add(egui::Label::new(RichText::new(name).strong()).truncate());
                            ui.label(RichText::new(about(e, shot, starts[i])).color(MUTED).small());
                            ui.horizontal(|ui| {
                                let last = i + 1 == t.cuts.len();
                                if ui.add_enabled(i > 0, egui::Button::new("<").small()).clicked() {
                                    act = Some(Act::Move(i, i - 1));
                                }
                                if ui.add_enabled(!last, egui::Button::new(">").small()).clicked() {
                                    act = Some(Act::Move(i, i + 1));
                                }
                                if ui.small_button("Copy").clicked() {
                                    act = Some(Act::Copy(i));
                                }
                                if ui.small_button("Remove").clicked() {
                                    act = Some(Act::Remove(i));
                                }
                                if shot.picture.is_some() {
                                    let hint = "Keep it as a poster only";
                                    if ui.small_button("Take out").on_hover_text(hint).clicked() {
                                        act = Some(Act::TakeOut(i));
                                    }
                                }
                            });
                        });
                    });
                }
            });
            if alone.is_empty() {
                return;
            }
            ui.add_space(8.0);
            ui.strong("Posters");
            ui.label(RichText::new("Pictures that are not in the film").color(MUTED).small());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
                for (i, name) in alone.iter().enumerate() {
                    let shot = &t.shots[name];
                    let Some(size) = shot.picture.map(|p| (p.width, p.height)) else { continue };
                    ui.allocate_ui(egui::vec2(PICTURE.x, PICTURE.y + 60.0), |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(4.0, 2.0);
                            let (rect, _) = ui.allocate_exact_size(PICTURE, Sense::hover());
                            self.posters.push(rect);
                            let slot = (t.cuts.len() + i, Some(name.as_str()));
                            self.picture(ui, e, view, gpu, generation, slot, size, shot, rect);
                            let title = RichText::new(name.replace('\n', " ")).strong();
                            ui.add(egui::Label::new(title).truncate());
                            ui.label(RichText::new(format!("{} x {}", size.0, size.1)).color(MUTED).small());
                            ui.horizontal(|ui| {
                                for (text, hint, what) in [
                                    ("Save...", "As a PNG file", Act::Save(name.clone())),
                                    ("To film", "Put it into the film to change it", Act::PutIn(name.clone())),
                                    ("Remove", "Delete this poster", Act::Delete(name.clone())),
                                ] {
                                    if ui.small_button(text).on_hover_text(hint).clicked() {
                                        act = Some(what);
                                    }
                                }
                            });
                        });
                    });
                }
            });
        });
        match act {
            Some(Act::Go(i)) => e.go_to_shot(i),
            Some(Act::Move(from, to)) => e.move_shot(from, to),
            Some(Act::Copy(i)) => e.duplicate_shot(i),
            Some(Act::Remove(i)) => e.remove_shot(i),
            Some(Act::TakeOut(i)) => e.take_out(i),
            Some(Act::PutIn(name)) => e.put_in(&name),
            Some(Act::Delete(name)) => e.delete_poster(&name),
            Some(Act::Save(name)) => save(e, &name),
            None => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn picture(
        &mut self,
        ui: &egui::Ui,
        e: &Editor,
        view: &mut Viewport,
        gpu: Option<&RenderState>,
        generation: u64,
        slot: (usize, Option<&str>),
        size: (u32, u32),
        shot: &Shot,
        rect: Rect,
    ) {
        let p = ui.painter_at(rect);
        let s = e.project().settings();
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let height = (PICTURE.x / aspect).min(PICTURE.y);
        let inner = Rect::from_center_size(rect.center(), egui::vec2(height * aspect, height));
        p.rect_filled(rect, 0.0, Color32::BLACK);
        match gpu.and_then(|g| view.small_picture(ui, e, g, generation, slot, inner.size())) {
            Some(texture) => {
                let uv = Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0));
                p.image(texture, inner, uv, Color32::WHITE);
            }
            None => {
                // Not drawn yet, or no graphics device: at least the colour.
                let back = shot.backdrop.map_or(s.background, Background::from);
                let (Background::Vertical { top: c, .. } | Background::Radial { center: c, .. }) = back;
                let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
                p.rect_filled(inner, 0.0, Color32::from_rgb(r, g, b));
            }
        }
        let at = slot.1.and(shot.picture).map_or(moment(shot), |p| p.at);
        let shown: Vec<_> = shot.captions.iter().filter_map(|c| captions::shown(c, shot, at, 1.0)).collect();
        self.captions.paint(&p, inner, &shown);
        let length = format!("{:.1} s", shot.seconds);
        let corner = rect.right_bottom() - egui::vec2(4.0, 3.0);
        let font = FontId::proportional(10.5);
        let box_ = Rect::from_min_max(corner - egui::vec2(34.0, 13.0), rect.right_bottom());
        p.rect_filled(box_, 2.0, Color32::from_black_alpha(150));
        p.text(corner, Align2::RIGHT_BOTTOM, length, font, Color32::from_gray(230));
    }
}

/// Posters that the film does not use.
fn posters(t: &Timeline) -> Vec<String> {
    let alone = |n: &str| !t.cuts.iter().any(|c| c.shot == n);
    t.shots.iter().filter(|(n, s)| s.picture.is_some() && alone(n)).map(|(n, _)| n.clone()).collect()
}

fn save(e: &mut Editor, name: &str) {
    let all = studio_killer::film::stills(e.project());
    let Some((_, file)) = all.iter().find(|(n, _)| n == name) else { return };
    let dialog = rfd::FileDialog::new().add_filter("Picture", &["png"]).set_file_name(file);
    let Some(to) = dialog.save_file() else { return };
    match crate::pictures::save_poster(e.project(), name, &to) {
        Ok(()) => e.say(format!("Picture written to {}", to.display())),
        Err(m) => e.fail(m),
    }
}

/// Time within the film at which a shot's small picture is taken.
pub(crate) fn picture_time(e: &Editor, cut: usize) -> Option<f32> {
    let t = e.project().timeline();
    let shot = t.shots.get(&t.cuts.get(cut)?.shot)?;
    // Behind the dissolve into it, so that only this shot is seen.
    Some(t.starts()[cut] + moment(shot).max(t.cuts[cut].dissolve))
}

fn about(e: &Editor, shot: &Shot, start: f32) -> String {
    let camera = shot.camera.and_then(|c| e.project().scene().get(NodeId(c))).map(|n| n.name.replace('\n', " "));
    let mut text = format!("from {start:.1} s, {}", camera.as_deref().unwrap_or("film camera"));
    for (n, one, many) in [
        (shot.plays.len(), "layer", "layers"),
        (shot.effects.len(), "effect", "effects"),
        (shot.captions.len(), "caption", "captions"),
    ] {
        if n > 0 {
            text += &format!(", {n} {}", if n == 1 { one } else { many });
        }
    }
    text
}
