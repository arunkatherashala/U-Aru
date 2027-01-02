//! 3D viewport: draws the project, moves the camera, picks and drags.

use crate::caption_layer::CaptionLayer;
use crate::editor::Editor;
use crate::handles::Handles;
use crate::rig_panel;
use crate::theme::{ACCENT, AXES, MUTED};
use eframe::egui::{self, Align2, Color32, FontId, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind};
use eframe::egui_wgpu::RenderState;
use studio_core::gizmo::{self, Drag, Handle, Mode};
use studio_core::glam::{Vec2, Vec3};
use studio_core::timeline::Property;
use studio_core::view::View;
use studio_core::{pick, LightKind, NodeId, NodeKind, Project};
use studio_render::{Overlay, Renderer, Stats, Target};

/// Everything the picture depends on. Equal keys need no new picture.
#[derive(PartialEq)]
struct Key {
    size: (u32, u32),
    view: View,
    content: (u64, u64),
    time: u32,
    grid: bool,
    selection: Vec<NodeId>,
}

struct Picture {
    target: Target,
    texture: egui::TextureId,
}

/// Picture, project state and time.
type Small = (Picture, (u64, u64), u32);

struct Gpu {
    renderer: Renderer,
    first: Picture,
    /// The coming shot during a dissolve.
    second: Option<Picture>,
    key: Option<Key>,
    /// Small pictures of the shots, with what they were made from.
    small: Vec<Option<Small>>,
}

impl Picture {
    fn new(state: &RenderState, size: (u32, u32)) -> Result<Picture, String> {
        let target = Target::new(&state.device, size).map_err(|e| e.to_string())?;
        let filter = studio_render::wgpu::FilterMode::Linear;
        let texture = state.renderer.write().register_native_texture(&state.device, target.view(), filter);
        Ok(Picture { target, texture })
    }

    fn resize(&mut self, state: &RenderState, size: (u32, u32)) -> Result<(), String> {
        if self.target.size() != size {
            self.target = Target::new(&state.device, size).map_err(|e| e.to_string())?;
            let filter = studio_render::wgpu::FilterMode::Linear;
            let (view, mut renderer) = (self.target.view(), state.renderer.write());
            renderer.update_egui_texture_from_wgpu_texture(&state.device, view, filter, self.texture);
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Viewport {
    gpu: Option<Gpu>,
    drag: Option<Drag>,
    /// Counts drags, so that each one is its own undo step.
    drags: u64,
    pub stats: Stats,
    captions: CaptionLayer,
    /// Window frame in which the last small picture was drawn.
    small_frame: Option<u64>,
    /// Where the picture was drawn last.
    pub(crate) last_picture: Option<Rect>,
}

fn vec2(p: egui::Vec2) -> Vec2 {
    Vec2::new(p.x, p.y)
}

impl Viewport {
    /// `generation` changes when another project is loaded.
    pub fn show(&mut self, ui: &mut egui::Ui, e: &mut Editor, gpu: Option<&RenderState>, generation: u64) {
        let area = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(area, Sense::click_and_drag());
        let picture = if e.through_camera { film_frame(area, e) } else { area };
        if picture.width() < 8.0 || picture.height() < 8.0 {
            return;
        }
        self.last_picture = Some(picture);
        let size = vec2(picture.size());
        self.navigate(ui, &response, e, size);
        let view = e.view(size.x / size.y);
        self.edit(ui, &response, e, &view, picture);

        // Edits above changed the project: build the view again.
        let view = e.view(size.x / size.y);
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 0.0, Color32::from_gray(18));
        match gpu {
            Some(state) => match self.draw(ui, e, state, view, picture, generation) {
                Ok((texture, over)) => {
                    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                    painter.image(texture, picture, uv, Color32::WHITE);
                    if let Some((texture, amount)) = over {
                        painter.image(texture, picture, uv, Color32::WHITE.gamma_multiply(amount));
                    }
                }
                Err(error) => {
                    painter.text(picture.center(), Align2::CENTER_CENTER, error, FontId::proportional(14.0), MUTED);
                }
            },
            None => {
                let font = FontId::proportional(14.0);
                painter.text(picture.center(), Align2::CENTER_CENTER, "No graphics device", font, MUTED);
            }
        }
        // Show captions in both film and free viewport views
        let captions = if e.through_camera {
            e.film_frame().captions.clone()
        } else {
            // For free viewport, compute captions at current playhead time
            let timeline = e.posed().timeline();
            timeline.locate(e.time()).map_or(Vec::new(), |moment| studio_core::captions::at(timeline, &moment))
        };
        self.captions.paint(&painter, picture, &captions);

        if e.through_camera {
            painter.rect_stroke(picture, 0.0, Stroke::new(1.0, ACCENT), StrokeKind::Outside);
        } else {
            draw_markers(&painter, e, &view, picture);
            rig_panel::draw_bones(&painter, e, &view, picture);
        }
        self.draw_gizmo(ui, &painter, &response, e, &view, picture);
    }

    fn draw(
        &mut self,
        ui: &egui::Ui,
        e: &Editor,
        state: &RenderState,
        view: View,
        picture: Rect,
        generation: u64,
    ) -> Result<(egui::TextureId, Option<(egui::TextureId, f32)>), String> {
        let scale = ui.ctx().pixels_per_point();
        let limit = state.device.limits().max_texture_dimension_2d;
        let pixels = |v: f32| ((v * scale).round() as u32).clamp(1, limit);
        let size = (pixels(picture.width()), pixels(picture.height()));
        if self.gpu.is_none() {
            let (renderer, first) = (Renderer::new(&state.device), Picture::new(state, size)?);
            self.gpu = Some(Gpu { renderer, first, second: None, key: None, small: Vec::new() });
        }
        let gpu = self.gpu.as_mut().expect("made above");
        gpu.first.resize(state, size)?;
        // Only the film view shows dissolves; the free view shows one shot.
        let over = e.film_frame().second.as_ref().filter(|_| e.through_camera);
        if over.is_some() {
            match &mut gpu.second {
                Some(p) => p.resize(state, size)?,
                None => gpu.second = Some(Picture::new(state, size)?),
            }
        }
        let key = Key {
            size,
            view,
            content: (generation, e.history().state_id()),
            time: e.time().to_bits(),
            grid: e.grid && !e.through_camera,
            selection: e.selection.clone(),
        };
        if gpu.key.as_ref() != Some(&key) {
            let overlay = Overlay { grid: key.grid, selected: key.selection.clone() };
            let mut draw = |p: &Project, view: &View, to: &Picture| {
                let p = &*rig_panel::prepare(&mut gpu.renderer, p);
                gpu.renderer.render(&state.device, &state.queue, p, view, &to.target, &overlay)
            };
            let first = if over.is_some() { &e.film_frame().first } else { e.posed() };
            let aspect = picture.width() / picture.height();
            let film_view =
                |p: &Project| p.render_camera().map_or(key.view, |(id, c)| View::new(p.scene().world(id), c, aspect));
            let view = if over.is_some() { film_view(first) } else { key.view };
            self.stats = draw(first, &view, &gpu.first);
            if let (Some((p, _)), Some(to)) = (over, &gpu.second) {
                draw(p, &film_view(p), to);
            }
            gpu.key = Some(key);
        }
        let over = over.and_then(|(_, amount)| Some((gpu.second.as_ref()?.texture, *amount)));
        Ok((gpu.first.texture, over))
    }

    /// The picture of a shot for the overview: of a place in the film, or of a
    /// poster, whose slot comes after those of the film. At most one is drawn per window
    /// frame, and none while the film plays or something is dragged.
    pub(crate) fn small_picture(
        &mut self,
        ui: &egui::Ui,
        e: &Editor,
        state: &RenderState,
        generation: u64,
        (slot, poster): (usize, Option<&str>),
        size: egui::Vec2,
    ) -> Option<egui::TextureId> {
        let gpu = self.gpu.as_mut()?;
        let scale = ui.ctx().pixels_per_point();
        let size = [size.x, size.y].map(|v| ((v * scale).round() as u32).max(1));
        let size = (size[0], size[1]);
        if gpu.small.len() <= slot {
            gpu.small.resize_with(slot + 1, || None);
        }
        let content = (generation, e.history().state_id());
        let time = match poster {
            Some(_) => 0.0,
            None => crate::overview::picture_time(e, slot)?,
        };
        let made = (content, time.to_bits());
        let fresh = gpu.small[slot].as_ref().is_some_and(|(p, c, t)| (*c, *t) == made && p.target.size() == size);
        if !fresh {
            let frame = ui.ctx().cumulative_frame_nr();
            let busy = e.playing || ui.input(|i| i.pointer.any_down()) || self.small_frame == Some(frame);
            ui.ctx().request_repaint();
            if !busy {
                self.small_frame = Some(frame);
                let shown = match poster {
                    Some(name) => studio_killer::film::still(e.project(), name)?.0.swap_remove(0).first,
                    None => studio_killer::film::frame_at(e.project(), time).first,
                };
                let mut picture = match gpu.small[slot].take() {
                    Some((p, ..)) => p,
                    None => Picture::new(state, size).ok()?,
                };
                picture.resize(state, size).ok()?;
                let (id, camera) = shown.render_camera()?;
                let view = View::new(shown.scene().world(id), camera, size.0 as f32 / size.1 as f32);
                gpu.renderer.render(&state.device, &state.queue, &shown, &view, &picture.target, &Overlay::default());
                gpu.small[slot] = Some((picture, made.0, made.1));
            }
        }
        gpu.small[slot].as_ref().map(|(p, ..)| p.texture)
    }

    fn navigate(&mut self, ui: &egui::Ui, r: &egui::Response, e: &mut Editor, size: Vec2) {
        let (modifiers, scroll) = ui.input(|i| (i.modifiers, i.smooth_scroll_delta().y));
        let turning = r.dragged_by(PointerButton::Middle)
            || r.dragged_by(PointerButton::Secondary)
            || (r.dragged_by(PointerButton::Primary) && modifiers.alt);
        if turning {
            let d = vec2(r.drag_delta());
            if d != Vec2::ZERO {
                e.through_camera = false;
            }
            if modifiers.shift {
                e.camera.pan(d / size.y);
            } else {
                e.camera.orbit(-d.x * 0.008, d.y * 0.008);
            }
        }
        if r.contains_pointer() && scroll != 0.0 {
            e.through_camera = false;
            e.camera.zoom((-scroll * 0.003).exp());
        }
    }

    pub(crate) fn handles(e: &Editor, view: &View, picture: Rect) -> Option<Handles> {
        let scene = e.posed().scene();
        let ids = gizmo::top_level(scene, &e.selection);
        let (origin, axes) = gizmo::frame(scene, &ids, e.local_axes || e.mode == Mode::Scale)?;
        Some(Handles::new(e.mode, origin, axes, *view, vec2(picture.size())))
    }

    /// Clicks and gizmo drags.
    fn edit(&mut self, ui: &egui::Ui, r: &egui::Response, e: &mut Editor, view: &View, picture: Rect) {
        let modifiers = ui.input(|i| i.modifiers);
        let ray = |p: Pos2| view.ray(vec2(p - picture.min) / vec2(picture.size()));
        if r.drag_started_by(PointerButton::Primary) && !modifiers.alt {
            // The pointer has already moved a little: use where it went down.
            let from = ui.input(|i| i.pointer.press_origin());
            if let (Some(p), Some(h)) = (from, Self::handles(e, view, picture)) {
                if let Some(handle) = h.hit(vec2(p - picture.min)) {
                    let scene = e.posed().scene();
                    self.drag = Drag::begin(scene, &e.selection, e.mode, handle, e.local_axes, h.size, ray(p));
                    self.drags += 1;
                }
            }
        }
        if let (Some(drag), Some(p)) = (&mut self.drag, r.interact_pointer_pos()) {
            if let Some(moved) = drag.update(ray(p), e.snap || modifiers.ctrl) {
                let label = match e.mode {
                    Mode::Move => "Move",
                    Mode::Rotate => "Rotate",
                    Mode::Scale => "Scale",
                };
                // One node turns and grows around itself; several also move.
                let properties: &[Property] = match (e.mode, moved.len()) {
                    (Mode::Move, _) => &[Property::Position],
                    (Mode::Rotate, 1) => &[Property::Rotation],
                    (Mode::Rotate, _) => &[Property::Rotation, Property::Position],
                    (Mode::Scale, 1) => &[Property::Scale],
                    (Mode::Scale, _) => &[Property::Scale, Property::Position],
                };
                e.edit_transforms(label, &moved, properties, self.drags);
            }
        }
        if self.drag.is_some() && !r.dragged_by(PointerButton::Primary) {
            self.drag = None;
            e.end_drag();
        }
        if r.clicked() {
            if let Some(p) = r.interact_pointer_pos().filter(|p| picture.contains(*p)) {
                let over_handle = Self::handles(e, view, picture).and_then(|h| h.hit(vec2(p - picture.min)));
                if over_handle.is_none() {
                    let marker = if e.through_camera { None } else { marker_at(e, view, picture, p) };
                    let bone = || rig_panel::bone_at(ui.ctx(), e, view, picture, p).filter(|_| !e.through_camera);
                    let mesh = || pick::pick(&rig_panel::bent(e.posed()), ray(p)).map(|h| h.node);
                    let hit = marker.or_else(bone).or_else(mesh);
                    let add = modifiers.ctrl || modifiers.shift;
                    // Particles and debris are not in the scene.
                    e.select(hit.filter(|id| e.project().scene().contains(*id)), add);
                }
            }
        }
    }

    fn draw_gizmo(
        &self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        r: &egui::Response,
        e: &Editor,
        view: &View,
        picture: Rect,
    ) {
        let Some(h) = Self::handles(e, view, picture) else { return };
        let Some(center) = h.center() else { return };
        let at = |p: Vec2| picture.min + egui::vec2(p.x, p.y);
        let hot = match (&self.drag, r.hover_pos()) {
            (Some(_), _) | (_, None) => None,
            (None, Some(p)) => h.hit(vec2(p - picture.min)),
        };
        if hot.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        let color = |handle: Handle, i: usize| if hot == Some(handle) { Color32::WHITE } else { AXES[i] };
        for i in 0..3 {
            let c = color(Handle::Axis(i), i);
            let line = Stroke::new(2.5, c);
            if h.mode == Mode::Rotate {
                for [a, b] in h.ring(i) {
                    painter.line_segment([at(a), at(b)], line);
                }
                continue;
            }
            if let Some(q) = h.square(i).filter(|_| h.mode == Mode::Move) {
                let c = color(Handle::Plane(i), i);
                let points = q.iter().map(|p| at(*p)).collect();
                painter.add(egui::Shape::convex_polygon(points, c.gamma_multiply(0.45), Stroke::new(1.0, c)));
            }
            let Some([a, b]) = h.arm(i) else { continue };
            painter.line_segment([at(a), at(b)], line);
            if h.mode == Mode::Move {
                let d = (b - a).normalize() * 12.0;
                let side = d.perp() * 0.4;
                let tip = vec![at(b + d), at(b + side), at(b - side)];
                painter.add(egui::Shape::convex_polygon(tip, c, Stroke::NONE));
            } else {
                painter.rect_filled(Rect::from_center_size(at(b), egui::vec2(9.0, 9.0)), 1.0, c);
            }
        }
        let middle = if hot == Some(Handle::Uniform) { ACCENT } else { Color32::from_gray(235) };
        painter.circle_filled(at(center), if h.mode == Mode::Scale { 6.0 } else { 3.5 }, middle);
    }
}

/// Largest rectangle with the film's shape.
fn film_frame(area: Rect, e: &Editor) -> Rect {
    let s = e.project().settings();
    let aspect = s.width as f32 / s.height as f32;
    let room = area.shrink(12.0);
    let width = room.width().min(room.height() * aspect);
    Rect::from_center_size(area.center(), egui::vec2(width, width / aspect))
}

/// Lights and cameras have no surface: they are shown as symbols.
fn markers(e: &Editor, view: &View, picture: Rect) -> Vec<(NodeId, NodeKind, Pos2, Vec3)> {
    let scene = e.posed().scene();
    scene
        .walk()
        .into_iter()
        .filter(|v| v.visible)
        .filter_map(|v| {
            let kind = scene.get(v.id)?.kind;
            if !matches!(kind, NodeKind::Light(_) | NodeKind::Camera(_)) {
                return None;
            }
            let uv = view.project(v.world.w_axis.truncate())?;
            let p = picture.min + egui::vec2(uv.x * picture.width(), uv.y * picture.height());
            Some((v.id, kind, p, -v.world.z_axis.truncate()))
        })
        .collect()
}

fn marker_at(e: &Editor, view: &View, picture: Rect, p: Pos2) -> Option<NodeId> {
    markers(e, view, picture).into_iter().find(|m| m.2.distance(p) < 13.0).map(|m| m.0)
}

fn draw_markers(painter: &egui::Painter, e: &Editor, view: &View, picture: Rect) {
    let scene = e.posed().scene();
    for (id, kind, p, forward) in markers(e, view, picture) {
        let selected = e.selection.contains(&id);
        let color = if selected { ACCENT } else { Color32::from_gray(215) };
        let line = Stroke::new(1.5, color);
        painter.circle_filled(p, 11.0, Color32::from_black_alpha(120));
        match kind {
            NodeKind::Light(l) => {
                painter.circle_stroke(p, 4.0, line);
                for k in 0..8 {
                    let d = egui::Vec2::angled(k as f32 * std::f32::consts::FRAC_PI_4);
                    painter.line_segment([p + d * 6.5, p + d * 9.0], line);
                }
                if l.kind != LightKind::Point {
                    let from = scene.world(id).w_axis.truncate();
                    if let Some(uv) = view.project(from + forward.normalize_or_zero() * 1.5) {
                        let to = picture.min + egui::vec2(uv.x * picture.width(), uv.y * picture.height());
                        painter.line_segment([p, to], Stroke::new(1.0, color.gamma_multiply(0.7)));
                    }
                }
            }
            _ => {
                let body = Rect::from_center_size(p - egui::vec2(2.0, 0.0), egui::vec2(10.0, 8.0));
                painter.rect_stroke(body, 1.0, line, StrokeKind::Middle);
                let lens = vec![p + egui::vec2(3.0, 0.0), p + egui::vec2(8.0, -4.0), p + egui::vec2(8.0, 4.0)];
                painter.add(egui::Shape::closed_line(lens, line));
            }
        }
    }
}
