//! Timeline: transport, shot strip, dope sheet and curve editor.

use crate::editor::{Editor, Here, KeySelection};
use crate::shot_edit::{self, BarPart, Item};
use crate::theme::{ACCENT, AXES, MUTED};
use eframe::egui::{self, Align2, Color32, DragValue, FontId, Pos2, Rect, RichText, Sense, Stroke};
use std::sync::Arc;
use studio_core::animation::{self, moved_time, on_material, on_node};
use studio_core::glam::Quat;
use studio_core::timeline::{self, Ease, Key, Play, Property, Shot, Target, Timeline, TrackId, EASES};
use studio_core::{Command, NodeId, NodeKind, Transform};

const LABELS: f32 = 230.0;
const ROW: f32 = 18.0;
const RULER: f32 = 20.0;
const STRIP: f32 = 24.0;
/// Bezier curve of a key that gets its first handles.
const NEW_BEZIER: Ease = Ease::Bezier([0.4, 0.0, 0.6, 1.0]);

#[derive(Clone)]
enum Drag {
    Playhead,
    Keys {
        base: Arc<Timeline>,
        start: KeySelection,
        /// Clip seconds per film second.
        speed: f32,
        from: Pos2,
    },
    /// One point of the curve editor.
    Point {
        base: Arc<Timeline>,
        clip: String,
        id: TrackId,
        key: Key,
        lane: usize,
        speed: f32,
        from: Pos2,
        scale: CurveScale,
    },
    /// A bezier handle: 0 leaves the key, 1 arrives at the next one.
    Handle {
        base: Arc<Timeline>,
        clip: String,
        id: TrackId,
        key: Key,
        next: Key,
        end: usize,
        lane: usize,
        scale: CurveScale,
        play: Play,
        shot_start: f32,
    },
    ShotEnd {
        name: String,
        shot: Shot,
        from: Pos2,
    },
    /// Start, end or all of a layer, effect or caption.
    Bar {
        base: Arc<Timeline>,
        name: String,
        item: Item,
        part: BarPart,
        from: Pos2,
    },
}

/// Vertical scale of the curve editor.
#[derive(Clone, Copy, Debug, PartialEq)]
struct CurveScale {
    top: f32,
    bottom: f32,
    low: f32,
    high: f32,
}

impl CurveScale {
    fn y(&self, v: f32) -> f32 {
        self.bottom - (v - self.low) / (self.high - self.low) * (self.bottom - self.top)
    }
    fn value(&self, y: f32) -> f32 {
        self.low + (self.bottom - y) / (self.bottom - self.top) * (self.high - self.low)
    }
}

/// A line of the dope sheet.
#[derive(Clone)]
enum Row {
    /// A clip of the shot, with the tracks below it.
    Play(usize),
    Track(usize, TrackId),
    /// An effect or a caption.
    Item(Item),
}

/// A key as drawn, for finding it under the pointer.
#[derive(Clone, Debug)]
pub(crate) struct Mark {
    pub at: Pos2,
    pub clip: String,
    pub id: TrackId,
    pub time: f32,
    /// Lane of the curve editor.
    pub lane: usize,
    speed: f32,
}

#[derive(Default)]
pub struct TimelinePanel {
    pub curves: bool,
    /// Seconds at the left edge, and how many are seen; 0 shows the whole film.
    left: f32,
    span: f32,
    drag: Option<Drag>,
    /// Length of the film when a drag began: the view must not change under the pointer.
    held: f32,
    /// Counts drags, so that each one is its own undo step.
    drags: u64,
    curve_scale: Option<CurveScale>,
    // Where things were drawn last.
    pub(crate) ruler: Option<Rect>,
    pub(crate) shots: Vec<Rect>,
    pub(crate) marks: Vec<Mark>,
    pub(crate) points: Vec<Mark>,
    pub(crate) bars: Vec<(Item, Rect)>,
}

/// Film seconds to pixels.
#[derive(Clone, Copy)]
struct Scale {
    x: f32,
    left: f32,
    per_second: f32,
}

impl Scale {
    fn x(&self, t: f32) -> f32 {
        self.x + (t - self.left) * self.per_second
    }
    fn time(&self, x: f32) -> f32 {
        self.left + (x - self.x) / self.per_second
    }
}

fn clock(t: f32, fps: u32) -> String {
    let frame = (t * fps as f32).round() as u32;
    format!("{:02}:{:02}.{:02}", frame / fps / 60, frame / fps % 60, frame % fps)
}

/// Values as people read them: turns in degrees.
fn shown(p: Property, v: [f32; 4]) -> Vec<f32> {
    match p {
        Property::Rotation => {
            let rotation = Quat::from_array(v);
            Transform { rotation, ..Default::default() }.euler_degrees().to_array().to_vec()
        }
        p => v[..p.width()].to_vec(),
    }
}

fn hidden(p: Property, v: &[f32]) -> [f32; 4] {
    let mut out = [0.0; 4];
    match (p, v) {
        (Property::Rotation, &[x, y, z]) => {
            let mut t = Transform::default();
            t.set_euler_degrees(studio_core::glam::Vec3::new(x, y, z));
            out = t.rotation.to_array();
        }
        _ => out.iter_mut().zip(v).for_each(|(o, v)| *o = *v),
    }
    out
}

fn ease_name(e: Ease) -> &'static str {
    EASES.iter().find(|(_, x)| *x == e).map_or("bezier", |(n, _)| n)
}

impl TimelinePanel {
    pub fn with_curves(curves: bool) -> Self {
        TimelinePanel { curves, ..Default::default() }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, e: &mut Editor) {
        self.transport(ui, e);
        // Taken as a whole and drawn into by hand, so that the panel keeps its height.
        let area = ui.available_rect_before_wrap();
        ui.allocate_rect(area, Sense::hover());
        if area.width() < LABELS + 60.0 || area.height() < RULER + STRIP + 4.0 {
            return;
        }
        let film = e.film_seconds().max(1e-3);
        let lanes =
            Rect::from_min_max(egui::pos2(area.left() + LABELS, area.top()), area.max).shrink2(egui::vec2(10.0, 0.0));
        let span = match (self.span > 0.0, &self.drag) {
            (true, _) => self.span,
            (_, Some(_)) => self.held,
            _ => film,
        };
        self.held = span;
        let left = if self.span > 0.0 { self.left } else { 0.0 };
        let scale = Scale { x: lanes.left(), left, per_second: lanes.width() / span };
        self.zoom(ui, area, scale, film);

        let ruler = Rect::from_min_size(area.min, egui::vec2(area.width(), RULER));
        self.draw_ruler(ui, e, ruler, scale);
        let strip = Rect::from_min_size(ruler.left_bottom(), egui::vec2(area.width(), STRIP));
        self.shot_strip(ui, e, strip, scale);
        let body = Rect::from_min_max(strip.left_bottom(), area.max);
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(body));
        if self.curves {
            self.curve_editor(&mut inner, e, body, scale);
        } else {
            self.dope_sheet(&mut inner, e, scale);
        }
        let x = scale.x(e.time());
        if x >= lanes.left() - 1.0 && x <= lanes.right() + 1.0 {
            let p = ui.painter_at(area);
            p.vline(x, area.top() + 6.0..=area.bottom(), Stroke::new(1.5, ACCENT));
            let tip = [egui::vec2(-5.0, 4.0), egui::vec2(5.0, 4.0), egui::vec2(0.0, 12.0)];
            let tip = tip.map(|d| egui::pos2(x, area.top()) + d).to_vec();
            p.add(egui::Shape::convex_polygon(tip, ACCENT, Stroke::NONE));
        }
        if self.drag.is_some() && !ui.input(|i| i.pointer.primary_down()) {
            self.drag = None;
            e.end_drag();
        }
    }

    fn begin(&mut self, drag: Drag) {
        self.drag = Some(drag);
        self.drags += 1;
    }

    fn drag_key(&self) -> u64 {
        egui::Id::unique(("timeline", self.drags)).value()
    }

    // -------------------------------------------------------- transport

    fn transport(&mut self, ui: &mut egui::Ui, e: &mut Editor) {
        ui.horizontal(|ui| {
            if ui.button("Start").on_hover_text("Home").clicked() {
                e.scrub(0.0);
            }
            let text = if e.playing { "Pause" } else { "Play" };
            if ui.add(egui::Button::new(text).min_size(egui::vec2(52.0, 0.0))).on_hover_text("Space").clicked() {
                e.play_or_pause();
            }
            ui.toggle_value(&mut e.looping, "Loop");
            let fps = e.fps();
            ui.monospace(format!("{} / {}", clock(e.time(), fps), clock(e.film_seconds(), fps)));
            ui.separator();
            let auto = egui::Button::selectable(e.auto_key, RichText::new("Auto-key"));
            let hint = "Every change of an object, light, camera or material becomes a key at the playhead";
            if ui.add(auto).on_hover_text(hint).clicked() {
                e.toggle_auto_key();
            }
            if ui.button("Set key").on_hover_text("Key for place, turn and size of the selection (K)").clicked() {
                e.key_selection();
            }
            self.key_tools(ui, e);
            ui.toggle_value(&mut e.snap_frames, "Snap to frames")
                .on_hover_text("Playhead, keys and bars go to whole frames");
            ui.separator();
            ui.selectable_value(&mut self.curves, false, "Keys");
            ui.selectable_value(&mut self.curves, true, "Curves");
            ui.separator();
            self.shot_menu(ui, e);
            if ui.button("Whole film").clicked() {
                self.span = 0.0;
            }
        });
    }

    fn key_tools(&mut self, ui: &mut egui::Ui, e: &mut Editor) {
        let n = e.keys.keys.len();
        ui.add_enabled_ui(n > 0, |ui| {
            let current = e.keys.keys.first().and_then(|(id, time)| {
                let keys = e.project().timeline().clips.get(&e.keys.clip)?.tracks.get(id)?;
                keys.iter().find(|k| k.time == *time).map(|k| k.ease)
            });
            let text = current.map_or("curve", ease_name);
            egui::ComboBox::from_id_salt("ease").selected_text(text).width(92.0).show_ui(ui, |ui| {
                let all = EASES.iter().copied().chain([("bezier", NEW_BEZIER)]);
                for (name, ease) in all {
                    if ui.selectable_label(text == name, name).clicked() {
                        e.set_ease(ease);
                    }
                }
            });
            if ui.button("To frames").on_hover_text("Move the chosen keys to the nearest frames").clicked() {
                e.snap_keys();
            }
            if ui.button("Delete").on_hover_text(format!("Delete {n} keys (Del)")).clicked() {
                e.delete_keys();
            }
        });
    }

    fn shot_menu(&mut self, ui: &mut egui::Ui, e: &mut Editor) {
        ui.menu_button("Shot", |ui| {
            ui.set_min_width(230.0);
            let Some(here) = e.here() else {
                if ui.button("Make the first shot").clicked() {
                    e.need_a_shot();
                    ui.close();
                }
                return;
            };
            let Some(mut shot) = e.shot(&here.name).cloned() else { return };
            let id = |what: &str| egui::Id::unique(("shot", what, here.cut)).value();
            let mut name = here.name.clone();
            if ui.text_edit_singleline(&mut name).changed() {
                e.rename_shot(&here.name, &name, id("name"));
                return;
            }
            egui::Grid::new("shot").num_columns(2).show(ui, |ui| {
                ui.label("Seconds");
                if ui.add(DragValue::new(&mut shot.seconds).range(0.05..=3600.0).speed(0.02)).changed() {
                    e.put_shot("Shot length", &here.name, shot.clone(), id("seconds"));
                }
                ui.end_row();
                ui.label("Camera");
                self.camera_choice(ui, e, &here, &shot);
                ui.end_row();
                let cuts = e.project().timeline().cuts.clone();
                if here.cut > 0 {
                    ui.label("Dissolve");
                    let mut seconds = cuts[here.cut].dissolve;
                    if ui.add(DragValue::new(&mut seconds).range(0.0..=30.0).speed(0.01).suffix(" s")).changed() {
                        let mut cuts = cuts;
                        cuts[here.cut].dissolve = seconds;
                        e.run_merged("Dissolve", Command::SetCuts(cuts), id("dissolve"));
                    }
                    ui.end_row();
                }
            });
            ui.separator();
            if ui.button("Add a shot after this one").clicked() {
                e.add_shot();
                ui.close();
            }
            for (text, to) in [("Move earlier", here.cut.checked_sub(1)), ("Move later", Some(here.cut + 1))] {
                let to = to.filter(|t| *t < e.project().timeline().cuts.len());
                if ui.add_enabled(to.is_some(), egui::Button::new(text)).clicked() {
                    e.move_shot(here.cut, to.unwrap_or(here.cut));
                    ui.close();
                }
            }
            if ui.button("Duplicate").clicked() {
                e.duplicate_shot(here.cut);
                ui.close();
            }
            if ui.button("Remove from the film").clicked() {
                e.remove_shot(here.cut);
                ui.close();
            }
        });
    }

    fn camera_choice(&self, ui: &mut egui::Ui, e: &mut Editor, here: &Here, shot: &Shot) {
        let cameras: Vec<(u64, String)> = e
            .project()
            .scene()
            .iter()
            .filter(|(_, n)| matches!(n.kind, NodeKind::Camera(_)))
            .map(|(id, n)| (id.0, n.name.clone()))
            .collect();
        let name = |id: Option<u64>| {
            id.and_then(|i| cameras.iter().find(|(c, _)| *c == i)).map_or("film camera", |(_, n)| n.as_str())
        };
        egui::ComboBox::from_id_salt("camera").selected_text(name(shot.camera)).show_ui(ui, |ui| {
            for id in std::iter::once(None).chain(cameras.iter().map(|(id, _)| Some(*id))) {
                if ui.selectable_label(shot.camera == id, name(id)).clicked() {
                    let to = Shot { camera: id, ..shot.clone() };
                    e.run("Shot camera", Command::PutShot { name: here.name.clone(), to: Some(Box::new(to)) });
                }
            }
        });
    }

    // -------------------------------------------------------- ruler and shots

    /// Ctrl + wheel zooms at the pointer, Shift + wheel moves.
    fn zoom(&mut self, ui: &egui::Ui, area: Rect, scale: Scale, film: f32) {
        let Some(p) = ui.input(|i| i.pointer.hover_pos()).filter(|p| area.contains(*p)) else { return };
        let (zoom, scroll, shift) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta(), i.modifiers.shift));
        let span = if self.span > 0.0 { self.span } else { film };
        if zoom != 1.0 {
            let t = scale.time(p.x);
            let new = (span / zoom).clamp(0.1, film * 1.5);
            self.left = (t - (t - scale.left) * new / span).max(0.0);
            self.span = if new >= film { 0.0 } else { new };
        }
        let pan = scroll.x + if shift { scroll.y } else { 0.0 };
        if pan != 0.0 && self.span > 0.0 {
            self.left = (self.left - pan / scale.per_second).clamp(0.0, (film - self.span * 0.5).max(0.0));
        }
    }

    fn draw_ruler(&mut self, ui: &mut egui::Ui, e: &mut Editor, rect: Rect, scale: Scale) {
        self.ruler = Some(rect);
        let r = ui.interact(rect, ui.scope_id().with("ruler"), Sense::click_and_drag());
        if r.drag_started() || r.clicked() {
            self.begin(Drag::Playhead);
        }
        if let (Some(Drag::Playhead), Some(p)) = (&self.drag, r.interact_pointer_pos()) {
            e.scrub(scale.time(p.x));
        }
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, Color32::from_gray(26));
        let steps = [0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0];
        let step = steps.into_iter().find(|s| s * scale.per_second > 52.0).unwrap_or(1800.0);
        let clip = p.with_clip_rect(Rect::from_x_y_ranges(rect.left() + LABELS..=rect.right(), rect.y_range()));
        let mut i = (scale.left / step).floor().max(0.0) as u32;
        while scale.x(i as f32 * step) < rect.right() {
            let x = scale.x(i as f32 * step);
            clip.vline(x, rect.bottom() - 5.0..=rect.bottom(), Stroke::new(1.0, Color32::from_gray(90)));
            let text = if step < 1.0 { format!("{:.1}s", i as f32 * step) } else { format!("{}s", i as f32 * step) };
            clip.text(
                egui::pos2(x + 3.0, rect.center().y - 1.0),
                Align2::LEFT_CENTER,
                text,
                FontId::proportional(10.5),
                MUTED,
            );
            i += 1;
        }
    }

    fn shot_strip(&mut self, ui: &mut egui::Ui, e: &mut Editor, rect: Rect, scale: Scale) {
        self.shots.clear();
        let painter = ui.painter_at(rect);
        let text = |p: &egui::Painter, at: Pos2, t: &str, c: Color32| {
            p.text(at, Align2::LEFT_CENTER, t, FontId::proportional(11.5), c);
        };
        text(&painter, rect.left_center() + egui::vec2(6.0, 0.0), "Shots", MUTED);
        let area = Rect::from_x_y_ranges(rect.left() + LABELS..=rect.right(), rect.y_range());
        let timeline = e.project().shared_timeline();
        if timeline.cuts.is_empty() {
            let hint = "No shots yet: turn on Auto-key, or Shot > Make the first shot.";
            text(&painter, egui::pos2(area.left() + 12.0, rect.center().y), hint, MUTED);
            return;
        }
        let here = e.here();
        let starts = timeline.starts();
        for (i, c) in timeline.cuts.iter().enumerate() {
            let Some(shot) = timeline.shots.get(&c.shot) else { continue };
            let x = scale.x(starts[i])..=scale.x(starts[i] + shot.seconds);
            let r = Rect::from_x_y_ranges(x, rect.top() + 2.0..=rect.bottom() - 2.0);
            self.shots.push(r);
            let visible = r.intersect(area);
            if visible.width() <= 1.0 {
                continue;
            }
            let current = here.as_ref().is_some_and(|h| h.cut == i);
            let response = ui.interact(visible, ui.scope_id().with(("shot", i)), Sense::click());
            let edge = Rect::from_center_size(r.right_center() - egui::vec2(3.0, 0.0), egui::vec2(8.0, r.height()));
            let end = ui.interact(edge.intersect(area), ui.scope_id().with(("shot end", i)), Sense::drag());
            let gray = if current { 74 } else { 50 } + if response.hovered() { 10 } else { 0 };
            let p = painter.with_clip_rect(visible.shrink2(egui::vec2(1.0, 0.0)));
            p.rect_filled(r.shrink2(egui::vec2(1.0, 0.0)), 3.0, Color32::from_gray(gray));
            if c.dissolve > 0.0 {
                let to = scale.x(starts[i] + c.dissolve);
                let wedge = vec![r.left_bottom(), egui::pos2(to, r.top()), egui::pos2(to, r.bottom())];
                p.add(egui::Shape::convex_polygon(wedge, ACCENT.gamma_multiply(0.35), Stroke::NONE));
            }
            let camera = shot.camera.and_then(|c| e.project().scene().get(NodeId(c))).map(|n| n.name.as_str());
            let label = format!("{}   {}", c.shot.replace('\n', " "), camera.unwrap_or("film camera"));
            text(
                &p,
                r.left_center() + egui::vec2(7.0, 0.0),
                &label,
                Color32::from_gray(if current { 245 } else { 190 }),
            );
            if current {
                p.hline(r.x_range(), r.bottom() - 1.0, Stroke::new(2.0, ACCENT));
            }
            if end.hovered() || end.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            if let Some(from) = end.interact_pointer_pos().filter(|_| end.drag_started()) {
                self.begin(Drag::ShotEnd { name: c.shot.clone(), shot: shot.clone(), from });
            }
            if response
                .on_hover_text(format!(
                    "{}\n{:.2} s\nDrag its end; with Shift everything in it is stretched",
                    c.shot, shot.seconds
                ))
                .clicked()
            {
                // Behind the dissolve, where this shot is the one that is seen.
                e.scrub(starts[i] + c.dissolve);
            }
        }
        if let (Some(Drag::ShotEnd { name, shot, from }), Some(p)) = (self.drag.clone(), pointer(ui)) {
            let seconds = moved_time(shot.seconds, (p.x - from.x) / scale.per_second, e.snap_fps());
            let seconds = seconds.max(1.0 / e.fps() as f32);
            let stretch = ui.input(|i| i.modifiers.shift);
            let new = if stretch { shot.stretched(seconds) } else { Shot { seconds, ..shot } };
            e.put_shot(if stretch { "Stretch shot" } else { "Shot length" }, &name, new, self.drag_key());
        }
    }

    // -------------------------------------------------------- dope sheet

    /// Tracks of the current shot: of the selection, or all.
    fn rows(&self, e: &Editor, shot: &Shot) -> Vec<Row> {
        let mut wanted: Vec<Target> = Vec::new();
        for id in &e.selection {
            wanted.push(on_node(*id, Property::Position).target);
            if let Some(NodeKind::Mesh { material, .. }) = e.project().scene().get(*id).map(|n| n.kind) {
                wanted.push(on_material(material, Property::Color).target);
            }
        }
        let mut out = Vec::new();
        // Text and effects first, as they lie on top; of a selected object only its own effects.
        if wanted.is_empty() {
            out.extend((0..shot.captions.len()).rev().map(|i| Row::Item(Item::Caption(i))));
        }
        let own =
            |e: &timeline::Effect| wanted.is_empty() || e.follow.is_some_and(|n| wanted.contains(&Target::Node(n)));
        let effects = shot.effects.iter().enumerate().filter(|(_, x)| own(x));
        out.extend(effects.map(|(i, _)| Row::Item(Item::Effect(i))));
        if let Some(from) = e.here().and_then(|h| e.project().timeline().starts().get(h.cut).copied()) {
            let here = |x: &timeline::Effect| x.start < from + shot.seconds && x.start + x.seconds > from;
            let film = e.project().timeline().effects.iter().enumerate();
            out.extend(film.filter(|(_, x)| own(x) && here(x)).map(|(i, _)| Row::Item(Item::FilmEffect(i))));
        }
        for (i, p) in shot.plays.iter().enumerate() {
            let Some(c) = e.project().timeline().clips.get(&p.clip) else { continue };
            let tracks: Vec<Row> = c
                .tracks
                .keys()
                .filter(|id| wanted.is_empty() || wanted.contains(&id.target))
                .map(|id| Row::Track(i, *id))
                .collect();
            // Of several rounds of one clip the first one shows the keys.
            let again = shot.plays[..i].iter().any(|o| o.clip == p.clip);
            if !tracks.is_empty() || c.tracks.is_empty() {
                out.push(Row::Play(i));
                out.extend(tracks.into_iter().filter(|_| !again));
            }
        }
        out
    }

    fn dope_sheet(&mut self, ui: &mut egui::Ui, e: &mut Editor, scale: Scale) {
        self.marks.clear();
        self.bars.clear();
        let Some(here) = e.here() else { return };
        let timeline = e.project().shared_timeline();
        let Some(shot) = timeline.shots.get(&here.name) else { return };
        let start = timeline.starts()[here.cut];
        let rows = self.rows(e, shot);
        if rows.is_empty() {
            let text = if e.selection.is_empty() {
                "No keys, effects or captions in this shot."
            } else {
                "No keys for the selection in this shot."
            };
            ui.add_space(6.0);
            ui.label(RichText::new(text).color(MUTED));
            return;
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, ROW, rows.len(), |ui, range| {
            for i in range {
                let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW), Sense::click_and_drag());
                let lanes = Rect::from_x_y_ranges(rect.left() + LABELS..=rect.right(), rect.y_range());
                match &rows[i] {
                    Row::Play(p) => self.bar_row(ui, e, &timeline, &here, Item::Layer(*p), rect, lanes, scale, start),
                    Row::Item(item) => self.bar_row(ui, e, &timeline, &here, *item, rect, lanes, scale, start),
                    Row::Track(p, id) => {
                        self.track_row(ui, e, &timeline, &shot.plays[*p], *id, rect, lanes, scale, start);
                        self.track_input(ui, e, &timeline, &shot.plays[*p], *id, &r, lanes, scale, start);
                    }
                }
            }
        });
        if let (Some(Drag::Keys { base, start, speed, from }), Some(p)) = (self.drag.clone(), pointer(ui)) {
            let by = (p.x - from.x) / scale.per_second * speed;
            let fps = e.snap_fps();
            match animation::move_keys(&base, &start.clip, &start.keys, by, fps) {
                Ok(c) => {
                    e.run_merged("Move keys", c, self.drag_key());
                    let time = |t: f32| moved_time(t, by, fps);
                    let keys = start.keys.iter().map(|(id, t)| (*id, time(*t))).collect();
                    e.keys = KeySelection { clip: start.clip, keys };
                }
                Err(error) => e.fail(error.to_string()),
            }
        }
        if let (Some(Drag::Bar { base, name, item, part, from }), Some(p)) = (self.drag.clone(), pointer(ui)) {
            let Some(shot) = base.shots.get(&name) else { return };
            let Some(bar) = shot_edit::bar(&base, shot, item) else { return };
            let new = shot_edit::dragged(bar, part, (p.x - from.x) / scale.per_second, e.snap_fps());
            let (key, label) = (self.drag_key(), if part == BarPart::All { "Move" } else { "Change length" });
            match (item, item_effect(&base, shot, item)) {
                (Item::FilmEffect(i), Some(old)) => {
                    let mut all = base.effects.clone();
                    all[i] = timeline::Effect { start: new.0, seconds: new.1, ..old.clone() };
                    e.run_merged(label, Command::SetEffects(all), key);
                }
                _ => e.put_shot(label, &name, shot_edit::with_bar(shot, item, new, part), key),
            }
        }
    }

    /// Name and bar of a layer, an effect or a caption. The bar can be dragged,
    /// also at its ends.
    #[allow(clippy::too_many_arguments)]
    fn bar_row(
        &mut self,
        ui: &egui::Ui,
        e: &mut Editor,
        t: &Arc<Timeline>,
        here: &Here,
        item: Item,
        rect: Rect,
        lanes: Rect,
        scale: Scale,
        start: f32,
    ) {
        let Some(shot) = t.shots.get(&here.name) else { return };
        let Some((at, length)) = shot_edit::bar(t, shot, item) else { return };
        let chosen = e.chosen_item() == Some(item);
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, Color32::from_gray(if chosen { 56 } else { 40 }));
        let (label, color) = match item {
            Item::Layer(i) => {
                let play = &shot.plays[i];
                let mut label = play.clip.clone();
                for (on, text) in [(play.looped, "loop"), (play.add, "added on top")] {
                    if on {
                        label += &format!("  ({text})");
                    }
                }
                (label, if play.add { Color32::from_rgb(96, 84, 130) } else { Color32::from_rgb(70, 98, 124) })
            }
            Item::Caption(i) => (format!("Text  {}", shot.captions[i].text), Color32::from_rgb(150, 128, 62)),
            Item::Effect(i) => (format!("Effect  {}", shot.effects[i].name), Color32::from_rgb(150, 78, 60)),
            Item::FilmEffect(i) => (format!("Effect  {}  (film)", t.effects[i].name), Color32::from_rgb(110, 76, 68)),
        };
        let names = p.with_clip_rect(Rect::from_x_y_ranges(rect.left()..=lanes.left() - 6.0, rect.y_range()));
        let gray = Color32::from_gray(if chosen { 255 } else { 220 });
        let place = egui::pos2(rect.left() + 6.0, rect.center().y);
        names.text(place, Align2::LEFT_CENTER, label.replace('\n', " "), FontId::proportional(11.5), gray);

        let zero = if matches!(item, Item::FilmEffect(_)) { 0.0 } else { start };
        // Only what is seen of it in this shot.
        let from = (zero + at).max(start);
        let to = (zero + at + length).min(start + shot.seconds).max(from);
        let y = rect.top() + 4.0..=rect.bottom() - 4.0;
        let bar = Rect::from_x_y_ranges(scale.x(from)..=scale.x(to).max(scale.x(from) + 3.0), y);
        self.bars.push((item, bar));
        let lane = p.with_clip_rect(lanes);
        lane.rect_filled(bar, 2.0, color);
        if chosen {
            lane.rect_stroke(bar, 2.0, Stroke::new(1.0, ACCENT), egui::StrokeKind::Inside);
        }

        let id = ui.scope_id().with(("bar", item));
        let line = ui.interact(rect, id.with("line"), Sense::click());
        let grip = ui.interact(bar.expand2(egui::vec2(3.0, 3.0)).intersect(lanes), id, Sense::click_and_drag());
        // Short bars can only be moved; their length is in the panel.
        let edge = if bar.width() > 18.0 { 6.0 } else { 0.0 };
        let part = |x: f32| match x {
            x if x < bar.left() + edge => BarPart::Start,
            x if x > bar.right() - edge => BarPart::End,
            _ => BarPart::All,
        };
        if let Some(p) = grip.hover_pos().filter(|p| part(p.x) != BarPart::All) {
            let _ = p;
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if grip.drag_started() {
            if let Some(from) = ui.input(|i| i.pointer.press_origin()) {
                e.choose(Some(item));
                let part = part(from.x);
                self.begin(Drag::Bar { base: t.clone(), name: here.name.clone(), item, part, from });
            }
        } else if line.clicked() || grip.clicked() {
            e.choose(Some(item));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn track_row(
        &mut self,
        ui: &egui::Ui,
        e: &Editor,
        t: &Timeline,
        play: &Play,
        id: TrackId,
        rect: Rect,
        lanes: Rect,
        scale: Scale,
        start: f32,
    ) {
        let open = e.track.as_ref().is_some_and(|(c, i)| *c == play.clip && *i == id);
        let p = ui.painter_at(rect);
        if open {
            p.rect_filled(rect, 0.0, Color32::from_gray(48));
        }
        p.hline(lanes.x_range(), rect.center().y, Stroke::new(1.0, Color32::from_gray(46)));
        let label = format!("{}  {}", target_name(e, id.target), id.property.name());
        let names = p.with_clip_rect(Rect::from_x_y_ranges(rect.left()..=lanes.left() - 6.0, rect.y_range()));
        let color = Color32::from_gray(if open { 240 } else { 185 });
        names.text(
            egui::pos2(rect.left() + 18.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(11.5),
            color,
        );
        let Some(keys) = t.clips.get(&play.clip).and_then(|c| c.tracks.get(&id)) else { return };
        let p = p.with_clip_rect(lanes);
        for k in keys {
            let at = egui::pos2(scale.x(start + play.shot_time(k.time)), rect.center().y);
            let chosen = e.keys.clip == play.clip && e.keys.keys.contains(&(id, k.time));
            let size = if chosen { 5.5 } else { 4.5 };
            let color = if chosen { ACCENT } else { Color32::from_gray(200) };
            let diamond =
                [egui::vec2(0.0, -size), egui::vec2(size, 0.0), egui::vec2(0.0, size), egui::vec2(-size, 0.0)];
            let line = Stroke::new(1.0, Color32::from_gray(20));
            p.add(egui::Shape::convex_polygon(diamond.map(|d| at + d).to_vec(), color, line));
            self.marks.push(Mark { at, clip: play.clip.clone(), id, time: k.time, lane: 0, speed: play.speed });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn track_input(
        &mut self,
        ui: &egui::Ui,
        e: &mut Editor,
        t: &Timeline,
        play: &Play,
        id: TrackId,
        r: &egui::Response,
        lanes: Rect,
        scale: Scale,
        start: f32,
    ) {
        let near = |marks: &[Mark], p: Pos2| {
            let own = marks.iter().filter(|m| m.id == id && m.clip == play.clip && (m.at - p).length() < 8.0);
            own.min_by(|a, b| (a.at - p).length().total_cmp(&(b.at - p).length())).cloned()
        };
        if r.drag_started() {
            let from = ui.input(|i| i.pointer.press_origin());
            if let Some((from, m)) = from.and_then(|p| Some((p, near(&self.marks, p)?))) {
                let chosen = e.keys.clip == m.clip && e.keys.keys.contains(&(m.id, m.time));
                if !chosen {
                    e.keys = KeySelection { clip: m.clip.clone(), keys: vec![(m.id, m.time)] };
                }
                e.track = Some((m.clip, m.id));
                let base = e.project().shared_timeline();
                self.begin(Drag::Keys { base, start: e.keys.clone(), speed: m.speed, from });
            }
        }
        let Some(p) = r.interact_pointer_pos() else { return };
        if r.double_clicked() && lanes.contains(p) && near(&self.marks, p).is_none() {
            // A new key on the curve: it does not change the movement yet.
            let time = moved_time(play.from + (scale.time(p.x) - start - play.at) * play.speed, 0.0, e.snap_fps());
            let value = t.clips.get(&play.clip).and_then(|c| timeline::sample(id.property, c.tracks.get(&id)?, time));
            if let Some(v) = value {
                if let Ok(c) = animation::insert_keys(t, &play.clip, time, &[(id, v)], Ease::InOut) {
                    e.run("Add key", c);
                }
            }
        } else if r.clicked() {
            e.track = Some((play.clip.clone(), id));
            let hit = near(&self.marks, p);
            let add = ui.input(|i| i.modifiers.ctrl || i.modifiers.shift) && e.keys.clip == play.clip;
            match hit {
                Some(m) if add => match e.keys.keys.iter().position(|k| *k == (m.id, m.time)) {
                    Some(i) => drop(e.keys.keys.remove(i)),
                    None => e.keys.keys.push((m.id, m.time)),
                },
                Some(m) => e.keys = KeySelection { clip: m.clip, keys: vec![(m.id, m.time)] },
                None if !add => e.keys = KeySelection::default(),
                None => {}
            }
        }
    }

    // -------------------------------------------------------- curves

    fn curve_editor(&mut self, ui: &mut egui::Ui, e: &mut Editor, rect: Rect, scale: Scale) {
        self.points.clear();
        let timeline = e.project().shared_timeline();
        let found = e.here().and_then(|here| {
            let shot = timeline.shots.get(&here.name)?;
            let chosen = e.track.clone().filter(|(c, _)| shot.plays.iter().any(|p| p.clip == *c));
            // Without a choice: the first track of the selection.
            let (clip, id) = chosen.or_else(|| {
                self.rows(e, shot).iter().find_map(|r| match r {
                    Row::Track(p, id) => Some((shot.plays[*p].clip.clone(), *id)),
                    _ => None,
                })
            })?;
            let play = shot.plays.iter().find(|p| p.clip == clip)?.clone();
            let keys = timeline.clips.get(&clip)?.tracks.get(&id)?.clone();
            Some((here, clip, id, play, keys))
        });
        let Some((here, clip, id, play, keys)) = found else {
            ui.add_space(6.0);
            ui.label(RichText::new("Click a track in the Keys view to see its curve.").color(MUTED));
            return;
        };
        let start = timeline.starts()[here.cut];
        let painter = ui.painter_at(rect);
        let label = |y: f32, text: String, c: Color32| {
            painter.text(egui::pos2(rect.left() + 8.0, y), Align2::LEFT_CENTER, text, FontId::proportional(11.5), c);
        };
        label(rect.top() + 12.0, target_name(e, id.target), Color32::from_gray(230));
        label(rect.top() + 28.0, format!("{}  ({clip})", id.property.name()), MUTED);
        let lanes = Rect::from_x_y_ranges(rect.left() + LABELS..=rect.right(), rect.y_range());
        painter.rect_filled(lanes, 0.0, Color32::from_gray(26));

        // The scale stays while something is dragged.
        let fresh = curve_scale(id.property, &keys, lanes);
        let held = self.curve_scale.filter(|_| matches!(self.drag, Some(Drag::Point { .. } | Drag::Handle { .. })));
        let cs = held.unwrap_or(fresh);
        self.curve_scale = Some(cs);

        let count = shown(id.property, keys[0].value).len();
        let color = |lane: usize| if count == 1 { ACCENT } else { AXES[lane.min(2)] };
        let p = painter.with_clip_rect(lanes);
        for v in [cs.low, (cs.low + cs.high) / 2.0, cs.high] {
            let y = cs.y(v).clamp(lanes.top() + 7.0, lanes.bottom() - 7.0);
            p.hline(lanes.x_range(), cs.y(v), Stroke::new(1.0, Color32::from_gray(42)));
            p.text(
                egui::pos2(lanes.left() + 3.0, y),
                Align2::LEFT_CENTER,
                format!("{v:.2}"),
                FontId::proportional(10.0),
                MUTED,
            );
        }
        let x_of = |time: f32| scale.x(start + play.shot_time(time));
        let to_clip = |x: f32| play.from + (scale.time(x) - start - play.at) * play.speed;
        let now =
            timeline::sample(id.property, &keys, to_clip(scale.x(e.time())).max(0.0)).map(|v| shown(id.property, v));
        for lane in 0..count {
            if let Some(v) = now.as_ref().and_then(|v| v.get(lane)) {
                let names = if count == 1 { [""; 3] } else { ["X ", "Y ", "Z "] };
                label(rect.top() + 48.0 + 15.0 * lane as f32, format!("{}{v:.3}", names[lane.min(2)]), color(lane));
            }
            let mut line = Vec::new();
            let mut x = lanes.left();
            while x <= lanes.right() {
                let v = timeline::sample(id.property, &keys, to_clip(x).max(0.0)).map(|v| shown(id.property, v));
                line.extend(v.and_then(|v| v.get(lane).copied()).map(|v| egui::pos2(x, cs.y(v))));
                x += 2.0;
            }
            p.add(egui::Shape::line(line, Stroke::new(1.5, color(lane).gamma_multiply(0.85))));
            for k in &keys {
                let at = egui::pos2(x_of(k.time), cs.y(shown(id.property, k.value)[lane]));
                let chosen = e.keys.clip == clip && e.keys.keys.contains(&(id, k.time));
                p.circle_filled(at, if chosen { 5.0 } else { 3.5 }, if chosen { Color32::WHITE } else { color(lane) });
                self.points.push(Mark { at, clip: clip.clone(), id, time: k.time, lane, speed: play.speed });
            }
        }
        let handles = self.handles(e, &keys, id, &clip, cs, &x_of);
        for (key, at, _, _) in &handles {
            let from = egui::pos2(x_of(key.time), cs.y(shown(id.property, key.value)[handles[0].3]));
            p.line_segment([from, *at], Stroke::new(1.0, Color32::from_gray(150)));
            p.rect_filled(Rect::from_center_size(*at, egui::vec2(7.0, 7.0)), 1.0, Color32::from_gray(235));
        }
        self.curve_input(ui, e, lanes, &keys, &handles, (&clip, id, &play), cs, start);
        self.curve_drag(ui, e, scale);
    }

    /// Bezier handles of the one chosen key: key, place, end and lane.
    fn handles(
        &self,
        e: &Editor,
        keys: &[Key],
        id: TrackId,
        clip: &str,
        cs: CurveScale,
        x_of: &dyn Fn(f32) -> f32,
    ) -> Vec<(Key, Pos2, usize, usize)> {
        let [(chosen, time)] = e.keys.keys.as_slice() else { return Vec::new() };
        let Some(i) = keys.iter().position(|k| *chosen == id && e.keys.clip == clip && k.time == *time) else {
            return Vec::new();
        };
        let (Some(next), Ease::Bezier(c)) = (keys.get(i + 1), keys[i].ease) else { return Vec::new() };
        let (a, b) = (shown(id.property, keys[i].value), shown(id.property, next.value));
        // All numbers of a key share one curve: show it on the one that moves most.
        let lane = (0..a.len()).max_by(|x, y| (b[*x] - a[*x]).abs().total_cmp(&(b[*y] - a[*y]).abs())).unwrap_or(0);
        let place = |x: f32, y: f32| {
            egui::pos2(x_of(keys[i].time + (next.time - keys[i].time) * x), cs.y(a[lane] + (b[lane] - a[lane]) * y))
        };
        vec![(keys[i], place(c[0], c[1]), 0, lane), (keys[i], place(c[2], c[3]), 1, lane)]
    }

    #[allow(clippy::too_many_arguments)]
    fn curve_input(
        &mut self,
        ui: &mut egui::Ui,
        e: &mut Editor,
        lanes: Rect,
        keys: &[Key],
        handles: &[(Key, Pos2, usize, usize)],
        (clip, id, play): (&str, TrackId, &Play),
        scale: CurveScale,
        shot_start: f32,
    ) {
        let r = ui.interact(lanes, ui.scope_id().with("curves"), Sense::click_and_drag());
        let near = |marks: &[Mark], p: Pos2| {
            let close = marks.iter().filter(|m| (m.at - p).length() < 9.0);
            close.min_by(|a, b| (a.at - p).length().total_cmp(&(b.at - p).length())).cloned()
        };
        if r.drag_started() {
            let Some(from) = ui.input(|i| i.pointer.press_origin()) else { return };
            let base = e.project().shared_timeline();
            let clip = clip.to_string();
            if let Some((key, _, end, lane)) = handles.iter().find(|h| (h.1 - from).length() < 9.0) {
                let Some(next) = keys.iter().find(|k| k.time > key.time) else { return };
                let (end, lane, play) = (*end, *lane, play.clone());
                self.begin(Drag::Handle { base, clip, id, key: *key, next: *next, end, lane, scale, play, shot_start });
            } else if let Some(m) = near(&self.points, from) {
                let Some(key) = keys.iter().find(|k| k.time == m.time) else { return };
                e.keys = KeySelection { clip: clip.clone(), keys: vec![(id, m.time)] };
                e.track = Some((clip.clone(), id));
                self.begin(Drag::Point { base, clip, id, key: *key, lane: m.lane, speed: m.speed, from, scale });
            }
        } else if r.clicked() {
            let hit = r.interact_pointer_pos().and_then(|p| near(&self.points, p));
            e.keys =
                hit.map_or_else(KeySelection::default, |m| KeySelection { clip: m.clip, keys: vec![(m.id, m.time)] });
        }
    }

    fn curve_drag(&mut self, ui: &egui::Ui, e: &mut Editor, view: Scale) {
        let (Some(drag), Some(p)) = (self.drag.clone(), pointer(ui)) else { return };
        let (base, clip, id, old, new) = match drag {
            Drag::Point { base, clip, id, key, lane, speed, from, scale } => {
                let mut v = shown(id.property, key.value);
                v[lane] += scale.value(p.y) - scale.value(from.y);
                // Small sideways movements of the hand do not change the time.
                let by = if (p.x - from.x).abs() < 6.0 { 0.0 } else { (p.x - from.x) / view.per_second * speed };
                let time = if by == 0.0 { key.time } else { moved_time(key.time, by, e.snap_fps()) };
                (base, clip, id, key, Key { time, value: hidden(id.property, &v), ..key })
            }
            Drag::Handle { base, clip, id, key, next, end, lane, scale, play, shot_start } => {
                let Ease::Bezier(mut c) = key.ease else { return };
                let time = play.from + (view.time(p.x) - shot_start - play.at) * play.speed;
                let (a, b) = (shown(id.property, key.value)[lane], shown(id.property, next.value)[lane]);
                c[end * 2] = ((time - key.time) / (next.time - key.time)).clamp(0.0, 1.0);
                if (b - a).abs() > 1e-6 {
                    c[end * 2 + 1] = ((scale.value(p.y) - a) / (b - a)).clamp(-5.0, 6.0);
                }
                (base, clip, id, key, Key { ease: Ease::Bezier(c), ..key })
            }
            _ => return,
        };
        match animation::replace_key(&base, &clip, id, old.time, new) {
            Ok(c) => {
                e.run_merged("Edit curve", c, self.drag_key());
                e.keys = KeySelection { clip, keys: vec![(id, new.time)] };
            }
            Err(error) => e.fail(error.to_string()),
        }
    }
}

fn pointer(ui: &egui::Ui) -> Option<Pos2> {
    ui.input(|i| i.pointer.interact_pos())
}

fn curve_scale(p: Property, keys: &[Key], lanes: Rect) -> CurveScale {
    let values = keys.iter().flat_map(|k| shown(p, k.value));
    let (low, high) = values.fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
    let room = ((high - low) * 0.15).max(0.05);
    CurveScale { top: lanes.top() + 4.0, bottom: lanes.bottom() - 4.0, low: low - room, high: high + room }
}

fn target_name(e: &Editor, t: Target) -> String {
    let name = match t {
        Target::Node(n) => e.project().scene().get(NodeId(n)).map(|n| n.name.clone()),
        Target::Material(m) => {
            e.project().materials().get(&studio_core::AssetId(m)).map(|m| format!("material {}", m.name))
        }
    };
    name.unwrap_or_default().replace('\n', " ")
}

fn item_effect<'a>(t: &'a Timeline, shot: &'a Shot, item: Item) -> Option<&'a timeline::Effect> {
    match item {
        Item::Effect(i) => shot.effects.get(i),
        Item::FilmEffect(i) => t.effects.get(i),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angles_are_shown_in_degrees_and_come_back() {
        let v = hidden(Property::Rotation, &[10.0, -40.0, 5.0]);
        let back = shown(Property::Rotation, v);
        assert!(back.iter().zip([10.0, -40.0, 5.0]).all(|(a, b)| (a - b).abs() < 1e-3), "{back:?}");
        assert_eq!(shown(Property::Fov, hidden(Property::Fov, &[30.0])), [30.0]);
        assert_eq!(clock(61.5, 30), "01:01.15");
    }
}
