//! Window layout, menus, shortcuts and dialogs.

use crate::editor::Editor;
use crate::panels::{self, ScriptPanel, Tab};
use crate::theme::{self, ERROR, MUTED};
use crate::viewport::Viewport;
use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, RichText};
use eframe::egui_wgpu::RenderState;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use studio_core::gizmo::Mode;
use studio_core::{LightKind, Primitive};

/// Command-line options of the app.
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub open: Option<PathBuf>,
    pub import: Option<PathBuf>,
    pub select: Option<String>,
    pub script_tab: bool,
    pub through_camera: bool,
    /// Writes a picture of the window, then closes after `exit_after`.
    pub screenshot: Option<PathBuf>,
    pub exit_after: Option<Duration>,
}

/// What to do once unsaved work is dealt with.
#[derive(Clone, Debug, PartialEq)]
enum Next {
    New,
    Open(PathBuf),
    Close,
}

pub struct StudioApp {
    pub editor: Editor,
    viewport: Viewport,
    script: ScriptPanel,
    tab: Tab,
    filter: String,
    /// Counts loaded projects.
    generation: u64,
    asking: Option<Next>,
    may_close: bool,
    options: Options,
    start: Instant,
    screenshot_asked: bool,
    frames: Vec<f32>,
}

const COMMAND: Modifiers = Modifiers::COMMAND;
const NEW: KeyboardShortcut = KeyboardShortcut::new(COMMAND, Key::N);
const OPEN: KeyboardShortcut = KeyboardShortcut::new(COMMAND, Key::O);
const SAVE: KeyboardShortcut = KeyboardShortcut::new(COMMAND, Key::S);
const SAVE_AS: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::S);
const UNDO: KeyboardShortcut = KeyboardShortcut::new(COMMAND, Key::Z);
const REDO: KeyboardShortcut = KeyboardShortcut::new(COMMAND, Key::Y);
const REDO_2: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Z);
const DUPLICATE: KeyboardShortcut = KeyboardShortcut::new(COMMAND, Key::D);
const DELETE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::Delete);
const FRAME: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F);

impl StudioApp {
    pub fn new(ctx: &egui::Context, data: &Path, options: Options) -> StudioApp {
        theme::apply(ctx);
        let mut editor = Editor::new(data);
        if let Some(p) = &options.open {
            editor.open(p);
        }
        if let Some(p) = &options.import {
            editor.import(p);
        }
        if let Some(id) = options.select.as_ref().and_then(|n| editor.project().scene().find_by_name(n)) {
            editor.select(Some(id), false);
        }
        editor.through_camera = options.through_camera;
        StudioApp {
            editor,
            viewport: Viewport::default(),
            script: ScriptPanel::default(),
            tab: if options.script_tab { Tab::Script } else { Tab::Timeline },
            filter: String::new(),
            generation: 0,
            asking: None,
            may_close: false,
            options,
            start: Instant::now(),
            screenshot_asked: false,
            frames: Vec::new(),
        }
    }

    /// Runs `next` now, or after asking about unsaved work.
    fn ask(&mut self, next: Next, ctx: &egui::Context) {
        if self.editor.history().is_dirty() {
            self.asking = Some(next);
        } else {
            self.go(next, ctx);
        }
    }

    fn go(&mut self, next: Next, ctx: &egui::Context) {
        match next {
            Next::New => self.editor.new_project(),
            Next::Open(p) => self.editor.open(&p),
            Next::Close => {
                self.may_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
        }
        self.generation += 1;
        self.script = ScriptPanel::default();
    }

    fn choose_and_open(&mut self, ctx: &egui::Context) {
        let file = rfd::FileDialog::new().add_filter("Studio project", &["kore"]).set_title("Open project").pick_file();
        if let Some(p) = file {
            self.ask(Next::Open(p), ctx);
        }
    }

    fn save(&mut self) -> bool {
        if self.editor.dir().is_some() {
            self.editor.save()
        } else {
            self.save_as()
        }
    }

    fn save_as(&mut self) -> bool {
        let folder = rfd::FileDialog::new().set_title("Choose an empty folder for the project").pick_folder();
        folder.is_some_and(|d| self.editor.save_as(&d))
    }

    fn choose_and_import(&mut self) {
        let dialog = rfd::FileDialog::new().add_filter("Models and Killer scenes", &studio_import::EXTENSIONS);
        if let Some(p) = dialog.set_title("Import").pick_file() {
            self.editor.import(&p);
        }
    }

    fn export_script(&mut self) {
        let dialog = rfd::FileDialog::new().add_filter("Killer script", &["killer"]).set_file_name("scene.killer");
        if let Some(p) = dialog.save_file() {
            match std::fs::write(&p, self.editor.script()) {
                Ok(()) => self.editor.say(format!("Script written to {}", p.display())),
                Err(e) => self.editor.fail(format!("{}: {e}", p.display())),
            }
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let pressed = |s: &KeyboardShortcut| ctx.input_mut(|i| i.consume_shortcut(s));
        // The longer shortcuts first: Ctrl+S also matches Ctrl+Shift+S.
        if pressed(&SAVE_AS) {
            self.save_as();
        }
        if pressed(&SAVE) {
            self.save();
        }
        if pressed(&NEW) {
            self.ask(Next::New, ctx);
        }
        if pressed(&OPEN) {
            self.choose_and_open(ctx);
        }
        // Everything below also has a meaning while typing.
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        if pressed(&REDO_2) || pressed(&REDO) {
            self.editor.redo();
        }
        if pressed(&UNDO) {
            self.editor.undo();
        }
        if pressed(&DUPLICATE) {
            self.editor.duplicate_selected();
        }
        if pressed(&DELETE) {
            self.editor.delete_selected();
        }
        if pressed(&FRAME) {
            let selected = !self.editor.selection.is_empty();
            self.editor.frame(selected);
        }
        let key = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        for (k, mode) in [(Key::W, Mode::Move), (Key::E, Mode::Rotate), (Key::R, Mode::Scale)] {
            if key(k) {
                self.editor.mode = mode;
            }
        }
        if key(Key::C) {
            self.editor.through_camera ^= true;
        }
        // Front, side and top view.
        for (k, yaw, pitch) in [(Key::Num1, 0.0, 0.0), (Key::Num3, 90.0f32, 0.0), (Key::Num7, 0.0, 89.0f32)] {
            if key(k) {
                (self.editor.camera.yaw, self.editor.camera.pitch) = (yaw.to_radians(), pitch.to_radians());
                self.editor.through_camera = false;
            }
        }
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let item = |ui: &mut egui::Ui, enabled: bool, text: &str, s: Option<&KeyboardShortcut>| {
            let mut b = egui::Button::new(text);
            if let Some(s) = s {
                b = b.shortcut_text(ui.ctx().format_shortcut(s));
            }
            let clicked = ui.add_enabled(enabled, b).clicked();
            if clicked {
                ui.close();
            }
            clicked
        };
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                if item(ui, true, "New", Some(&NEW)) {
                    self.ask(Next::New, &ctx);
                }
                if item(ui, true, "Open...", Some(&OPEN)) {
                    self.choose_and_open(&ctx);
                }
                if item(ui, true, "Save", Some(&SAVE)) {
                    self.save();
                }
                if item(ui, true, "Save as...", Some(&SAVE_AS)) {
                    self.save_as();
                }
                ui.separator();
                if item(ui, true, "Import model or Killer scene...", None) {
                    self.choose_and_import();
                }
                if item(ui, true, "Export Killer script...", None) {
                    self.export_script();
                }
                ui.separator();
                if item(ui, true, "Quit", None) {
                    self.ask(Next::Close, &ctx);
                }
            });
            ui.menu_button("Edit", |ui| {
                let label = |verb: &str, step: Option<&str>| match step {
                    Some(s) => (true, format!("{verb} {s}")),
                    None => (false, verb.to_string()),
                };
                let (can_undo, undo) = label("Undo", self.editor.history().undo_label());
                let (can_redo, redo) = label("Redo", self.editor.history().redo_label());
                if item(ui, can_undo, &undo, Some(&UNDO)) {
                    self.editor.undo();
                }
                if item(ui, can_redo, &redo, Some(&REDO)) {
                    self.editor.redo();
                }
                ui.separator();
                let any = !self.editor.selection.is_empty();
                if item(ui, any, "Duplicate", Some(&DUPLICATE)) {
                    self.editor.duplicate_selected();
                }
                if item(ui, any, "Delete", Some(&DELETE)) {
                    self.editor.delete_selected();
                }
            });
            ui.menu_button("Add", |ui| {
                for p in [Primitive::DEFAULT_CUBE, Primitive::DEFAULT_SPHERE, Primitive::DEFAULT_PLANE] {
                    if item(ui, true, p.name(), None) {
                        self.editor.add_primitive(p);
                    }
                }
                ui.separator();
                if item(ui, true, "Sun", None) {
                    self.editor.add_light(LightKind::Directional);
                }
                if item(ui, true, "Lamp", None) {
                    self.editor.add_light(LightKind::Point);
                }
                if item(ui, true, "Camera from this view", None) {
                    self.editor.add_camera();
                }
                if item(ui, true, "Group", None) {
                    self.editor.add_group();
                }
            });
            ui.menu_button("View", |ui| {
                if item(ui, true, "Frame selection or all", Some(&FRAME)) {
                    let selected = !self.editor.selection.is_empty();
                    self.editor.frame(selected);
                }
                ui.checkbox(&mut self.editor.grid, "Grid");
                ui.checkbox(&mut self.editor.through_camera, "Look through the film camera (C)");
            });
            let title = format!(
                "{}{}",
                self.editor.project().name().replace('\n', " "),
                if self.editor.history().is_dirty() { " (not saved)" } else { "" }
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(title).color(MUTED));
            });
        });
    }

    fn tool_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let e = &mut self.editor;
            for (mode, text, hint) in [
                (Mode::Move, "Move", "Move (W)"),
                (Mode::Rotate, "Rotate", "Rotate (E)"),
                (Mode::Scale, "Scale", "Scale (R)"),
            ] {
                ui.selectable_value(&mut e.mode, mode, text).on_hover_text(hint);
            }
            ui.separator();
            ui.add_enabled_ui(e.mode != Mode::Scale, |ui| {
                ui.selectable_value(&mut e.local_axes, false, "World").on_hover_text("Axes of the world");
                ui.selectable_value(&mut e.local_axes, true, "Local").on_hover_text("Axes of the object");
            });
            ui.separator();
            ui.toggle_value(&mut e.snap, "Snap").on_hover_text("Steps of 0.25, 15° and 0.1; or hold Ctrl");
            ui.toggle_value(&mut e.grid, "Grid");
            let camera = e.project().render_camera().is_some();
            ui.add_enabled_ui(camera, |ui| ui.toggle_value(&mut e.through_camera, "Film camera"))
                .response
                .on_hover_text("Look through the film camera (C)");
        });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let s = self.viewport.stats;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut text = format!("{} triangles, {} objects, {} draws", s.triangles, s.instances, s.draws);
                if s.lights_dropped > 0 {
                    text += &format!(", {} lights over the limit are off", s.lights_dropped);
                }
                ui.label(RichText::new(text).color(MUTED).small());
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| match &self.editor.message {
                    Some(m) => {
                        let color = if m.is_error { ERROR } else { ui.visuals().text_color() };
                        // Long reports: first line here, all of it on hover.
                        let first = m.text.lines().next().unwrap_or_default();
                        ui.add(egui::Label::new(RichText::new(first).color(color)).truncate()).on_hover_text(&m.text);
                    }
                    None => {
                        let help = "Middle or right drag: turn. With Shift: pan. Wheel: zoom. Click: select. F: frame.";
                        ui.add(egui::Label::new(RichText::new(help).color(MUTED)).truncate());
                    }
                });
            });
        });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if self.editor.recovery.is_some() {
            egui::Modal::new(egui::Id::unique("recovery")).show(ctx, |ui| {
                ui.set_width(360.0);
                ui.heading("Unsaved work found");
                ui.label("The studio did not close normally last time. Continue with the unsaved work?");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Recover").clicked() {
                        self.editor.recover();
                        self.generation += 1;
                    }
                    if ui.button("Delete it").clicked() {
                        self.editor.discard_unsaved();
                    }
                });
            });
        } else if let Some(next) = self.asking.clone() {
            egui::Modal::new(egui::Id::unique("unsaved")).show(ctx, |ui| {
                ui.set_width(360.0);
                ui.heading("Save the changes?");
                ui.label("The project has changes that are not saved.");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() && self.save() {
                        self.asking = None;
                        self.go(next.clone(), ctx);
                    }
                    if ui.button("Do not save").clicked() {
                        self.asking = None;
                        self.editor.discard_unsaved();
                        self.go(next, ctx);
                    }
                    if ui.button("Cancel").clicked() {
                        self.asking = None;
                    }
                });
            });
        }
    }

    /// Everything on screen. Works without a graphics device, for tests.
    pub fn draw(&mut self, ui: &mut egui::Ui, gpu: Option<&RenderState>) {
        let ctx = ui.ctx().clone();
        let open_dialog = self.asking.is_some() || self.editor.recovery.is_some();
        if !open_dialog {
            self.shortcuts(&ctx);
        }
        egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui));
        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));
        egui::Panel::bottom("bottom").resizable(true).default_size(132.0).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Timeline, "Timeline");
                ui.selectable_value(&mut self.tab, Tab::Script, "Killer script");
            });
            match self.tab {
                Tab::Timeline => panels::timeline(ui, &self.editor),
                Tab::Script => self.script.show(ui, &mut self.editor, self.generation),
            }
            // Fills the panel, so that it keeps the height the user gave it.
            ui.allocate_space(ui.available_size());
        });
        egui::Panel::left("outliner").resizable(true).default_size(230.0).show(ui, |ui| {
            panels::outliner(ui, &mut self.editor, &mut self.filter);
        });
        egui::Panel::right("inspector").resizable(true).default_size(290.0).show(ui, |ui| {
            panels::inspector(ui, &mut self.editor);
        });
        egui::Panel::top("tools").show(ui, |ui| self.tool_bar(ui));
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            self.viewport.show(ui, &mut self.editor, gpu, self.generation);
        });
        self.dialogs(&ctx);

        // A released mouse button ends slider drags; text fields end on focus loss.
        if !ctx.input(|i| i.pointer.any_down()) && !ctx.egui_wants_keyboard_input() {
            self.editor.end_drag();
        }
        self.editor.autosave();
        if self.editor.history().is_dirty() {
            // Wakes an idle window for the next autosave.
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }

    /// Screenshot and timed exit, for checks without a person.
    fn unattended(&mut self, ctx: &egui::Context) {
        if self.options.screenshot.is_none() && self.options.exit_after.is_none() {
            return;
        }
        ctx.request_repaint();
        self.frames.push(ctx.input(|i| i.unstable_dt) * 1e3);
        // A few frames, so that sizes have settled.
        if let Some(path) = self.options.screenshot.clone().filter(|_| !self.screenshot_asked && self.frames.len() > 20)
        {
            self.screenshot_asked = true;
            ctx.request_screenshot(move |image| {
                let [width, height] = image.resolution();
                let rgb = image.pixels().iter().flat_map(|p| [p.r(), p.g(), p.b()]).collect();
                let picture = studio_render::Image { width: width as u32, height: height as u32, rgb };
                match picture.save_png(&path) {
                    Ok(()) => log::info!("screenshot written to {}", path.display()),
                    Err(e) => log::error!("screenshot: {e}"),
                }
            });
        }
        if self.options.exit_after.is_some_and(|t| self.start.elapsed() >= t) && !self.may_close {
            self.frames.sort_by(f32::total_cmp);
            let at = |q: usize| self.frames[(self.frames.len() * q / 100).min(self.frames.len() - 1)];
            log::info!(
                "{} window frames in {:.1} s: median {:.1} ms, p95 {:.1} ms",
                self.frames.len(),
                self.start.elapsed().as_secs_f32(),
                at(50),
                at(95)
            );
            self.may_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for StudioApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.viewport().close_requested()) && !self.may_close && self.editor.history().is_dirty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.asking = Some(Next::Close);
        }
        self.draw(ui, frame.wgpu_render_state());
        self.unattended(&ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Window {
        ctx: egui::Context,
        app: StudioApp,
        data: PathBuf,
    }

    impl Window {
        fn new(name: &str) -> Window {
            let data = std::env::temp_dir().join(format!("kore-studio-ui-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&data);
            let ctx = egui::Context::default();
            let app = StudioApp::new(&ctx, &data, Options::default());
            let mut w = Window { ctx, app, data };
            (0..3).for_each(|_| w.frame(Vec::new()));
            w
        }
        fn frame(&mut self, events: Vec<egui::Event>) {
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
            let input = egui::RawInput { screen_rect: Some(rect), events, ..Default::default() };
            let app = &mut self.app;
            let mut out = self.ctx.run_ui(input, |ui| app.draw(ui, None));
            out.textures_delta.clear(); // nothing draws them here
        }
        fn press(&mut self, key: Key, modifiers: Modifiers) {
            let event = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
            self.frame(vec![egui::Event::ModifiersChanged(modifiers), event(true)]);
            self.frame(vec![event(false), egui::Event::ModifiersChanged(Modifiers::NONE)]);
        }
        fn pointer(&mut self, pos: egui::Pos2, pressed: Option<bool>) {
            let mut events = vec![egui::Event::PointerMoved(pos)];
            events.extend(pressed.map(|pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }));
            self.frame(events);
        }
    }

    impl Drop for Window {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.data);
        }
    }

    #[test]
    fn the_whole_window_draws_and_shortcuts_work() {
        let mut w = Window::new("keys");
        let nodes = w.app.editor.project().scene().len();
        let cube = w.app.editor.project().scene().find_by_name("Cube").unwrap();
        w.app.editor.select(Some(cube), false);
        w.press(Key::D, Modifiers::COMMAND);
        assert_eq!(w.app.editor.project().scene().len(), nodes + 1);
        w.press(Key::Delete, Modifiers::NONE);
        w.press(Key::Z, Modifiers::COMMAND);
        w.press(Key::Z, Modifiers::COMMAND);
        assert_eq!(w.app.editor.project().scene().len(), nodes);
        w.press(Key::Z, Modifiers::COMMAND.plus(Modifiers::SHIFT));
        assert_eq!(w.app.editor.project().scene().len(), nodes + 1);
        w.press(Key::E, Modifiers::NONE);
        assert_eq!(w.app.editor.mode, Mode::Rotate);
        w.app.tab = Tab::Script;
        for name in ["Cube", "Sun", "Camera"] {
            let id = w.app.editor.project().scene().find_by_name(name);
            w.app.editor.select(id, false);
            w.frame(Vec::new());
        }
        // New asks first, because of the copy.
        w.press(Key::N, Modifiers::COMMAND);
        assert_eq!(w.app.asking, Some(Next::New));
        w.frame(Vec::new());
    }

    #[test]
    fn b6_a_gizmo_drag_with_the_mouse_is_one_undo_step() {
        let mut w = Window::new("drag");
        let cube = w.app.editor.project().scene().find_by_name("Cube").unwrap();
        let start = w.app.editor.project().clone();
        w.app.editor.select(Some(cube), false);
        w.frame(Vec::new());
        // Find the up arrow the way the viewport draws it.
        let picture = w.app.viewport.last_picture.unwrap();
        let view = w.app.editor.view(picture.width() / picture.height());
        let h = Viewport::handles(&w.app.editor, &view, picture).unwrap();
        let [a, b] = h.arm(1).unwrap();
        let at = |p: studio_core::glam::Vec2| picture.min + egui::vec2(p.x, p.y);
        let from = at(a.lerp(b, 0.8));
        w.pointer(from, None);
        w.pointer(from, Some(true));
        for i in 1..=12 {
            w.pointer(from - egui::vec2(0.0, i as f32 * 5.0), None);
        }
        w.pointer(from - egui::vec2(0.0, 60.0), Some(false));
        w.frame(Vec::new());
        let scene = w.app.editor.project().scene();
        let (old, new) = (start.scene().world(cube).w_axis, scene.world(cube).w_axis);
        assert!(new.y > old.y + 0.3, "{old} -> {new}");
        assert!((new.x - old.x).abs() < 1e-4 && (new.z - old.z).abs() < 1e-4);
        assert_eq!(w.app.editor.history().undo_len(), 1);
        assert_eq!(w.app.editor.selection, vec![cube], "the drag is not a click");
        w.app.editor.undo();
        assert_eq!(*w.app.editor.project(), start);
    }

    #[test]
    fn a_click_selects_what_is_under_the_pointer() {
        let mut w = Window::new("click");
        let picture = w.app.viewport.last_picture.unwrap();
        let sphere = w.app.editor.project().scene().find_by_name("Sphere").unwrap();
        let view = w.app.editor.view(picture.width() / picture.height());
        let uv = view.project(w.app.editor.project().scene().world(sphere).w_axis.truncate()).unwrap();
        let at = picture.min + egui::vec2(uv.x * picture.width(), uv.y * picture.height());
        w.pointer(at, None);
        w.pointer(at, Some(true));
        w.pointer(at, Some(false));
        w.frame(Vec::new());
        assert_eq!(w.app.editor.selection, vec![sphere]);
    }
}
