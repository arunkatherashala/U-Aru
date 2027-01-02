//! Window layout, menus, shortcuts and dialogs.

use crate::editor::Editor;
use crate::killer_panel::KillerUi;
use crate::overview::Overview;
use crate::panels::{self, ScriptPanel, Tab};
use crate::rig_panel::RigPanel;
use crate::shot_edit::Item;
use crate::shot_panel::{self, ShotPanel};
use crate::theme::{self, ERROR, MUTED};
use crate::timeline::TimelinePanel;
use crate::viewport::Viewport;
use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, RichText};
use eframe::egui_wgpu::RenderState;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use studio_core::gizmo::Mode;

/// Command-line options of the app.
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub open: Option<PathBuf>,
    pub import: Option<PathBuf>,
    pub select: Option<String>,
    pub script_tab: bool,
    /// Bottom panel with all shots.
    pub shots_tab: bool,
    /// Right panel with layers, effects and captions.
    pub shot_side: bool,
    /// Opens the n-th caption, or effect when there is none.
    pub item: Option<usize>,
    /// Opens the World tab.
    pub world_tab: bool,
    pub through_camera: bool,
    /// Playhead at the start, in seconds.
    pub time: Option<f32>,
    pub play: bool,
    /// Shows the curve editor.
    pub curves: bool,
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
    pub(crate) timeline: TimelinePanel,
    killer: KillerUi,
    rig: RigPanel,
    pub(crate) overview: Overview,
    shot: ShotPanel,
    /// The right panel shows the shot instead of the object.
    pub(crate) shot_side: bool,
    pub(crate) tab: Tab,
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
const COPY: KeyboardShortcut = KeyboardShortcut::new(COMMAND, Key::C);
const PASTE: KeyboardShortcut = KeyboardShortcut::new(COMMAND, Key::V);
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
        editor.scrub(options.time.unwrap_or(0.0));
        editor.playing = options.play;
        if let Some(i) = options.item {
            editor.choose(Some(Item::Caption(i)));
            if editor.chosen_item().is_none() {
                editor.choose(Some(Item::Effect(i)));
            }
        }
        StudioApp {
            editor,
            viewport: Viewport::default(),
            script: ScriptPanel::default(),
            rig: RigPanel::default(),
            timeline: TimelinePanel::with_curves(options.curves),
            killer: KillerUi::default(),
            overview: Overview::default(),
            shot: ShotPanel::default(),
            shot_side: options.shot_side,
            tab: match (options.script_tab, options.shots_tab, options.world_tab) {
                (true, _, _) => Tab::Script,
                (_, true, _) => Tab::Shots,
                (_, _, true) => Tab::World,
                _ => Tab::Timeline,
            },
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
        self.timeline = TimelinePanel::default();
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

    fn save_moment(&mut self) {
        let dialog = rfd::FileDialog::new().add_filter("Picture", &["png"]).set_file_name("picture.png");
        if let Some(p) = dialog.save_file() {
            match crate::pictures::save_moment(self.editor.project(), self.editor.time(), &p) {
                Ok(()) => self.editor.say(format!("Picture written to {}", p.display())),
                Err(e) => self.editor.fail(e),
            }
        }
    }

    fn save_posters(&mut self) {
        let folder = rfd::FileDialog::new().set_title("Folder for the posters").pick_folder();
        if let Some(d) = folder {
            match crate::pictures::save_posters(self.editor.project(), &d) {
                Ok(n) => self.editor.say(format!("{n} posters written to {}", d.display())),
                Err(e) => self.editor.fail(e),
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
            if !self.editor.keys.keys.is_empty() {
                self.editor.delete_keys();
            } else if let Some(item) = self.editor.chosen_item() {
                self.editor.remove_item(item);
            } else {
                self.editor.delete_selected();
            }
        }
        // The window turns Ctrl+C and Ctrl+V into these events.
        let (copy, paste) = ctx.input(|i| {
            let any = |f: fn(&egui::Event) -> bool| i.events.iter().any(f);
            (any(|e| matches!(e, egui::Event::Copy)), any(|e| matches!(e, egui::Event::Paste(_))))
        });
        if copy {
            self.copy_keys(ctx);
        }
        if paste {
            self.editor.paste_keys();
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
        if key(Key::Space) {
            self.editor.play_or_pause();
        }
        if key(Key::K) {
            self.editor.key_selection();
        }
        let frame = 1.0 / self.editor.fps() as f32;
        for (k, t) in [
            (Key::ArrowLeft, self.editor.time() - frame),
            (Key::ArrowRight, self.editor.time() + frame),
            (Key::Home, 0.0),
            (Key::End, self.editor.film_seconds()),
        ] {
            if key(k) {
                self.editor.scrub(t);
            }
        }
        // Front, side and top view.
        for (k, yaw, pitch) in [(Key::Num1, 0.0, 0.0), (Key::Num3, 90.0f32, 0.0), (Key::Num7, 0.0, 89.0f32)] {
            if key(k) {
                (self.editor.camera.yaw, self.editor.camera.pitch) = (yaw.to_radians(), pitch.to_radians());
                self.editor.through_camera = false;
            }
        }
    }

    /// The keys also go to the clipboard, as Killer text.
    fn copy_keys(&mut self, ctx: &egui::Context) {
        if let Some(text) = self.editor.copy_keys() {
            ctx.copy_text(text);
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
                if item(ui, true, "Save this moment as a picture...", None) {
                    self.save_moment();
                }
                if item(ui, true, "Save all posters...", None) {
                    self.save_posters();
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
                let keys = !self.editor.keys.keys.is_empty();
                if item(ui, keys, "Copy keys", Some(&COPY)) {
                    self.copy_keys(&ctx);
                }
                let copied = self.editor.clipboard.count();
                if item(ui, copied > 0, "Paste keys at the playhead", Some(&PASTE)) {
                    self.editor.paste_keys();
                }
                if item(ui, any, "Delete", Some(&DELETE)) {
                    self.editor.delete_selected();
                }
            });
            ui.menu_button("Add", |ui| match self.editor.library_names() {
                Ok(all) => {
                    for name in all {
                        if item(ui, true, name, None) {
                            self.editor.add_from_library(name);
                        }
                    }
                    ui.separator();
                    crate::light_panel::add_menu(ui, &mut self.editor);
                }
                Err(e) => drop(ui.colored_label(ERROR, e)),
            });
            ui.menu_button("Killer", |ui| self.killer.menu(ui, &mut self.editor));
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
        if self.editor.playing {
            self.editor.tick(ctx.input(|i| i.stable_dt).min(0.25));
            ctx.request_repaint();
        }
        let open_dialog = self.asking.is_some() || self.editor.recovery.is_some();
        if !open_dialog {
            self.shortcuts(&ctx);
        }
        egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui));
        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));
        egui::Panel::bottom("bottom").resizable(true).default_size(250.0).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Timeline, "Timeline");
                ui.selectable_value(&mut self.tab, Tab::Shots, "Shots");
                ui.selectable_value(&mut self.tab, Tab::World, "World");
                ui.selectable_value(&mut self.tab, Tab::Script, "Killer script");
            });
            match self.tab {
                Tab::Timeline => self.timeline.show(ui, &mut self.editor),
                Tab::Shots => {
                    let (view, generation) = (&mut self.viewport, self.generation);
                    self.overview.show(ui, &mut self.editor, view, gpu, generation);
                }
                Tab::World => crate::world_panel::show(ui, &mut self.editor),
                Tab::Script => self.script.show(ui, &mut self.editor, self.generation),
            }
            // Fills the panel, so that it keeps the height the user gave it.
            if ui.available_height() > 0.0 {
                ui.allocate_space(ui.available_size());
            }
        });
        egui::Panel::left("outliner").resizable(true).default_size(230.0).show(ui, |ui| {
            panels::outliner(ui, &mut self.editor, &mut self.filter);
        });
        egui::Panel::right("inspector").resizable(true).default_size(290.0).show(ui, |ui| {
            shot_panel::side_tabs(ui, &mut self.shot_side);
            if self.shot_side {
                self.shot.show(ui, &mut self.editor);
            } else {
                self.rig.show(ui, &mut self.editor);
                panels::inspector(ui, &mut self.editor);
            }
        });
        egui::Panel::top("tools").show(ui, |ui| self.tool_bar(ui));
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            self.viewport.show(ui, &mut self.editor, gpu, self.generation);
        });
        self.killer.window(&ctx, &mut self.editor);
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
pub(crate) mod tests {
    use super::*;

    /// The window without a screen; texts it showed last are kept for tests.
    pub(crate) struct Window {
        ctx: egui::Context,
        pub(crate) app: StudioApp,
        data: PathBuf,
        texts: Vec<(String, egui::Pos2)>,
    }

    fn texts(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<(String, egui::Pos2)>) {
        match shape {
            egui::Shape::Vec(all) => all.iter().for_each(|s| texts(s, clip, out)),
            egui::Shape::Text(t) => {
                let r = t.visual_bounding_rect();
                if clip.contains(r.center()) {
                    out.push((t.galley.text().to_string(), r.center()));
                }
            }
            _ => {}
        }
    }

    impl Window {
        pub(crate) fn new(name: &str) -> Window {
            let data = std::env::temp_dir().join(format!("kore-studio-ui-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&data);
            let ctx = egui::Context::default();
            let app = StudioApp::new(&ctx, &data, Options::default());
            let mut w = Window { ctx, app, data, texts: Vec::new() };
            (0..3).for_each(|_| w.frame(Vec::new()));
            w
        }
        pub(crate) fn find(&self, text: &str) -> Option<egui::Pos2> {
            self.find_all(text).first().copied()
        }
        pub(crate) fn find_all(&self, text: &str) -> Vec<egui::Pos2> {
            self.texts.iter().filter(|(t, _)| t == text).map(|(_, p)| *p).collect()
        }
        pub(crate) fn frame(&mut self, events: Vec<egui::Event>) {
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
            let input = egui::RawInput { screen_rect: Some(rect), events, ..Default::default() };
            let app = &mut self.app;
            let mut out = self.ctx.run_ui(input, |ui| app.draw(ui, None));
            out.textures_delta.clear(); // nothing draws them here
            self.texts.clear();
            out.shapes.iter().for_each(|s| texts(&s.shape, s.clip_rect, &mut self.texts));
        }
        pub(crate) fn press(&mut self, key: Key, modifiers: Modifiers) {
            let event = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
            self.frame(vec![egui::Event::ModifiersChanged(modifiers), event(true)]);
            self.frame(vec![event(false), egui::Event::ModifiersChanged(Modifiers::NONE)]);
        }
        pub(crate) fn pointer(&mut self, pos: egui::Pos2, pressed: Option<bool>) {
            self.pointer_with(pos, pressed, Modifiers::NONE);
        }
        pub(crate) fn pointer_with(&mut self, pos: egui::Pos2, pressed: Option<bool>, modifiers: Modifiers) {
            let mut events = vec![egui::Event::PointerMoved(pos)];
            events.extend(pressed.map(|pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers,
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
    use studio_core::animation::{self, on_node};
    use studio_core::timeline::{Ease, Property};
    use studio_core::{NodeId, Transform};

    impl Window {
        pub(crate) fn drag(&mut self, from: egui::Pos2, by: egui::Vec2) {
            self.pointer(from, None);
            self.pointer(from, Some(true));
            for i in 1..=10 {
                self.pointer(from + by * (i as f32 / 10.0), None);
            }
            self.pointer(from + by, Some(false));
            self.frame(Vec::new());
        }

        /// Cube with keys at 0 s and 2 s, one metre apart; the playhead is at 2 s.
        fn with_keys(name: &str) -> (Window, NodeId) {
            let mut w = Window::new(name);
            let cube = w.app.editor.project().scene().find_by_name("Cube").unwrap();
            let e = &mut w.app.editor;
            e.select(Some(cube), false);
            e.key_selection();
            e.scrub(2.0);
            e.toggle_auto_key();
            let mut t = e.posed().scene().get(cube).unwrap().transform;
            t.translation.x += 1.0;
            e.edit_transforms("Move", &[(cube, t)], &[Property::Position], 1);
            e.end_drag();
            e.toggle_auto_key();
            w.frame(Vec::new());
            (w, cube)
        }

        fn place(&self, id: NodeId, t: f32) -> Transform {
            animation::frame_at(self.app.editor.project(), t).first.scene().get(id).unwrap().transform
        }
    }

    #[test]
    fn the_bottom_panel_keeps_its_height() {
        let (mut w, _) = Window::with_keys("height");
        for (tab, curves) in [(Tab::Timeline, false), (Tab::Timeline, true), (Tab::Script, false)] {
            (w.app.tab, w.app.timeline.curves) = (tab, curves);
            (0..3).for_each(|_| w.frame(Vec::new()));
            let before = w.app.viewport.last_picture;
            (0..20).for_each(|_| w.frame(Vec::new()));
            assert_eq!(w.app.viewport.last_picture, before);
        }
    }

    #[test]
    fn c8_scrub_play_pause_and_loop() {
        let (mut w, cube) = Window::with_keys("scrub");
        let ruler = w.app.timeline.ruler.unwrap();
        let at = |t: f32| egui::pos2(ruler.left() + 240.0 + (ruler.width() - 250.0) * t / 10.0, ruler.center().y);
        w.drag(at(0.5), at(1.0) - at(0.5));
        assert!((w.app.editor.time() - 1.0).abs() < 0.05, "{}", w.app.editor.time());
        assert_eq!((w.app.editor.time() * 30.0).fract(), 0.0, "on a frame");
        let x = |w: &Window| w.app.editor.posed().scene().get(cube).unwrap().transform.translation.x;
        let (start, middle) = (w.place(cube, 0.0).translation.x, x(&w));
        assert!((middle - start - 0.5).abs() < 0.03, "half way: {start} {middle}");
        w.pointer(at(0.2), None);
        w.pointer(at(0.2), Some(true));
        w.pointer(at(0.2), Some(false));
        assert!((w.app.editor.time() - 0.2).abs() < 0.05, "a click jumps");

        w.press(Key::Space, Modifiers::NONE);
        assert!(w.app.editor.playing);
        let before = w.app.editor.time();
        (0..30).for_each(|_| w.frame(Vec::new()));
        assert!(w.app.editor.time() > before + 0.3, "{before} {}", w.app.editor.time());
        w.press(Key::Space, Modifiers::NONE);
        let still = w.app.editor.time();
        (0..5).for_each(|_| w.frame(Vec::new()));
        assert_eq!(w.app.editor.time(), still);

        w.press(Key::End, Modifiers::NONE);
        assert_eq!(w.app.editor.time(), 10.0);
        w.app.editor.playing = true;
        (0..10).for_each(|_| w.frame(Vec::new()));
        assert!(w.app.editor.playing && w.app.editor.time() < 1.0, "loops");
        (w.app.editor.looping, w.app.editor.playing) = (false, false);
        w.press(Key::End, Modifiers::NONE);
        w.app.editor.set_time(9.99);
        w.app.editor.playing = true;
        (0..10).for_each(|_| w.frame(Vec::new()));
        assert!(!w.app.editor.playing && w.app.editor.time() == 10.0, "stops at the end");
        w.press(Key::Home, Modifiers::NONE);
        w.press(Key::ArrowRight, Modifiers::NONE);
        assert!((w.app.editor.time() - 1.0 / 30.0).abs() < 1e-6);
    }

    #[test]
    fn c8_dragging_a_key_is_one_undo_step() {
        let (mut w, cube) = Window::with_keys("keys");
        let before = w.app.editor.project().clone();
        let steps = w.app.editor.history().undo_len();
        let id = on_node(cube, Property::Position);
        let mark = w.app.timeline.marks.iter().find(|m| m.id == id && m.time == 2.0).unwrap().clone();
        let other = w.app.timeline.marks.iter().find(|m| m.id == id && m.time == 0.0).unwrap().at;
        let second = (mark.at.x - other.x) / 2.0;
        w.drag(mark.at, egui::vec2(second * 1.5, 0.0));
        let times = |w: &Window| -> Vec<f32> {
            w.app.editor.project().timeline().clips[&mark.clip].tracks[&id].iter().map(|k| k.time).collect()
        };
        assert_eq!(times(&w), [0.0, 3.5]);
        assert_eq!(w.app.editor.history().undo_len(), steps + 1);
        assert_eq!(w.app.editor.keys.keys, vec![(id, 3.5)], "it stays chosen");
        // The curve of the chosen key, then delete it; the cube itself stays.
        w.app.editor.set_ease(Ease::Step);
        w.press(Key::Delete, Modifiers::NONE);
        assert_eq!(times(&w), [0.0]);
        assert!(w.app.editor.project().scene().contains(cube));
        (0..3).for_each(|_| w.press(Key::Z, Modifiers::COMMAND));
        assert_eq!(*w.app.editor.project(), before);
        // A click beside the keys lets go of them.
        w.pointer(mark.at + egui::vec2(60.0, 0.0), Some(true));
        w.pointer(mark.at + egui::vec2(60.0, 0.0), Some(false));
        w.frame(Vec::new());
        assert!(w.app.editor.keys.keys.is_empty());
        assert_eq!(w.app.editor.track, Some((mark.clip, id)));
    }

    #[test]
    fn c8_a_gizmo_drag_with_auto_key_sets_a_key() {
        let mut w = Window::new("autokey");
        let cube = w.app.editor.project().scene().find_by_name("Cube").unwrap();
        let home = w.place(cube, 0.0);
        w.app.editor.select(Some(cube), false);
        w.app.editor.toggle_auto_key();
        let gizmo = |w: &mut Window| {
            w.frame(Vec::new());
            let picture = w.app.viewport.last_picture.unwrap();
            let view = w.app.editor.view(picture.width() / picture.height());
            let [a, b] = Viewport::handles(&w.app.editor, &view, picture).unwrap().arm(1).unwrap();
            let p = a.lerp(b, 0.8);
            picture.min + egui::vec2(p.x, p.y)
        };
        let steps = w.app.editor.history().undo_len();
        let at = gizmo(&mut w);
        w.drag(at, egui::vec2(0.0, -40.0));
        assert_eq!(w.app.editor.history().undo_len(), steps + 1, "clip, play and key in one step");
        w.app.editor.scrub(4.0);
        let at = gizmo(&mut w);
        w.drag(at, egui::vec2(0.0, -40.0));
        assert_eq!(w.app.editor.history().undo_len(), steps + 2);
        let (first, second) = (w.place(cube, 0.0).translation, w.place(cube, 4.0).translation);
        assert!(first.y > home.translation.y + 0.2 && second.y > first.y + 0.2, "{first} {second}");
        assert!((w.place(cube, 2.0).translation.y - (first.y + second.y) / 2.0).abs() < 1e-3);
        let own = w.app.editor.project().scene().get(cube).unwrap().transform;
        assert_eq!(own, home, "the scene itself is not changed");
        let clip = &w.app.editor.project().timeline().clips["Shot 1 keys"];
        assert_eq!(clip.tracks.len(), 1, "only the place was moved");
        // Without auto-key an animated value is not changed behind the user's back.
        w.app.editor.toggle_auto_key();
        let at = gizmo(&mut w);
        w.drag(at, egui::vec2(0.0, -40.0));
        assert_eq!(w.app.editor.history().undo_len(), steps + 2);
        assert!(w.app.editor.message.as_ref().unwrap().text.contains("Auto-key"));
    }

    #[test]
    fn c8_dragging_a_curve_point_changes_its_value() {
        let (mut w, cube) = Window::with_keys("curve");
        let id = on_node(cube, Property::Position);
        let mark = w.app.timeline.marks.iter().find(|m| m.id == id).unwrap().at;
        w.pointer(mark + egui::vec2(20.0, 0.0), Some(true));
        w.pointer(mark + egui::vec2(20.0, 0.0), Some(false));
        w.app.timeline.curves = true;
        w.frame(Vec::new());
        let steps = w.app.editor.history().undo_len();
        let before = w.place(cube, 2.0).translation;
        let point = w.app.timeline.points.iter().find(|p| p.time == 2.0 && p.lane == 0).unwrap().at;
        w.drag(point, egui::vec2(0.0, -30.0));
        let after = w.place(cube, 2.0).translation;
        assert!(after.x > before.x + 0.1, "{before} {after}");
        assert_eq!((after.y, after.z), (before.y, before.z), "other lanes stay");
        assert_eq!(w.app.editor.history().undo_len(), steps + 1);
        // Handles of a bezier curve.
        w.app.editor.keys.keys = vec![(id, 0.0)];
        w.app.editor.set_ease(Ease::Bezier([0.4, 0.0, 0.6, 1.0]));
        w.frame(Vec::new());
        let ease = |w: &Window| {
            let t = w.app.editor.project().timeline();
            t.clips["Shot 1 keys"].tracks[&id][0].ease
        };
        let lane = |t: f32| w.app.timeline.points.iter().find(|p| p.time == t && p.lane == 0).unwrap().at;
        let (a, b) = (lane(0.0), lane(2.0));
        let handle = egui::pos2(a.x + (b.x - a.x) * 0.4, a.y);
        w.drag(handle, egui::vec2(0.0, (b.y - a.y) * 0.5));
        let Ease::Bezier(c) = ease(&w) else { panic!("{:?}", ease(&w)) };
        assert!((c[0] - 0.4).abs() < 0.05 && (c[1] - 0.5).abs() < 0.1 && c[2] == 0.6, "{c:?}");
    }

    #[test]
    fn c8_the_shot_strip_selects_and_retimes_shots() {
        let (mut w, _) = Window::with_keys("shots");
        w.app.editor.add_from_library("Camera");
        w.app.editor.add_shot();
        w.frame(Vec::new());
        assert_eq!(w.app.editor.here().unwrap().cut, 1, "the new shot is shown");
        let shots = w.app.timeline.shots.clone();
        assert_eq!(shots.len(), 2);
        let click = |w: &mut Window, at: egui::Pos2| {
            w.pointer(at, None);
            w.pointer(at, Some(true));
            w.pointer(at, Some(false));
            w.frame(Vec::new());
        };
        click(&mut w, shots[0].center());
        assert_eq!((w.app.editor.here().unwrap().cut, w.app.editor.time()), (0, 0.0));
        click(&mut w, shots[1].center());
        assert_eq!((w.app.editor.here().unwrap().cut, w.app.editor.time()), (1, 10.0));
        let steps = w.app.editor.history().undo_len();
        let per_second = shots[0].width() / 10.0;
        w.drag(shots[0].right_center() - egui::vec2(3.0, 0.0), egui::vec2(-per_second * 4.0, 0.0));
        let e = &w.app.editor;
        let long = e.project().timeline().shots["Shot 1"].seconds;
        assert!(long < 9.0 && long > 1.0, "{long}");
        assert_eq!(e.history().undo_len(), steps + 1);
        w.app.editor.remove_shot(1);
        assert_eq!(w.app.editor.project().timeline().cuts.len(), 1);
    }

    #[test]
    fn an_imported_movie_plays_and_its_camera_can_be_keyed() {
        let mut w = Window::new("movie");
        let battle = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fruit_wars_battle10s.killer");
        w.app.editor.import(&battle);
        w.frame(Vec::new());
        assert_eq!(w.app.timeline.shots.len(), 6);
        let e = &mut w.app.editor;
        e.scrub(3.2);
        let (camera, _) = e.posed().render_camera().unwrap();
        let before = e.posed().scene().get(camera).unwrap().transform;
        e.toggle_auto_key();
        let mut t = before;
        t.translation.y += 1.0;
        e.edit_transforms("Move", &[(camera, t)], &[Property::Position], 5);
        let after = e.posed().scene().get(camera).unwrap().transform;
        // The hand-held clip lies on top and must not be counted twice.
        assert!((after.translation - t.translation).length() < 1e-3, "{} {}", after.translation, t.translation);
        e.end_drag();
        // Turning moves the aim of the camera.
        let mut t = after;
        t.rotation = studio_core::glam::Quat::from_rotation_y(0.1) * t.rotation;
        e.edit_transforms("Rotate", &[(camera, t)], &[Property::Rotation], 6);
        let turned = e.posed().scene().get(camera).unwrap().transform.rotation;
        assert!(turned.angle_between(t.rotation) < 0.05, "{}", turned.angle_between(t.rotation));
        e.end_drag();
        // Removing the hero also removes what the timeline said about it.
        let hero = e.project().scene().find_by_name("AppleKing2").unwrap();
        e.select(Some(hero), false);
        e.delete_selected();
        assert!(!e.project().scene().contains(hero), "{}", e.message.as_ref().unwrap().text);
        w.frame(Vec::new());
    }

    #[test]
    fn r14_a_character_is_posed_keyed_and_walks() {
        use studio_core::animation::{keys_clip, on_node};
        use studio_core::glam::{Quat, Vec3};
        use studio_core::timeline::Property;
        use studio_core::{NodeId, Transform};
        let mut w = Window::new("rig");
        crate::rig_panel::add_biped(&mut w.app.editor);
        w.frame(Vec::new());
        let rig = w.app.editor.project().rigs()["Walker"].clone();
        let node = |name: &str| NodeId(rig.bones[rig.bone(name).unwrap()].node);
        let head = node("Head");

        // Click on a bone in the picture.
        let picture = w.app.viewport.last_picture.unwrap();
        let view = w.app.editor.view(picture.width() / picture.height());
        let m = w.app.editor.posed().scene().world(head);
        let uv = view.project(m.transform_point3(Vec3::Y * 0.06)).unwrap();
        let at = picture.min + egui::vec2(uv.x * picture.width(), uv.y * picture.height());
        w.app.editor.select(None, false);
        w.pointer(at, None);
        w.pointer(at, Some(true));
        w.pointer(at, Some(false));
        assert_eq!(w.app.editor.selection, [head]);

        // Turn it; one undo brings it back.
        let turn = |w: &Window, n: NodeId| w.app.editor.posed().scene().get(n).unwrap().transform.rotation;
        let before = turn(&w, head);
        w.app.editor.set_euler(head, Vec3::new(0.0, 40.0, 0.0), 7);
        w.app.editor.end_drag();
        assert!(turn(&w, head).angle_between(before) > 0.6);
        w.press(Key::Z, Modifiers::COMMAND);
        assert_eq!(turn(&w, head), before);

        // The foot follows its target only as far as the blend says.
        let k = rig.ik("Foot.L").unwrap().clone();
        let to = Transform::at(Vec3::new(0.1, 0.4, 0.2));
        w.app.editor.edit_transforms("Move", &[(NodeId(k.target), to)], &[Property::Position], 8);
        w.frame(Vec::new());
        let height = |w: &Window| w.app.editor.posed().scene().world(node("Foot.L")).w_axis.y;
        assert!((height(&w) - 0.4).abs() < 1e-3);
        w.app.rig.set_blend(&mut w.app.editor, 0, 0.0);
        w.frame(Vec::new());
        assert!((height(&w) - 0.075).abs() < 1e-3, "{}", height(&w));
        w.press(Key::Z, Modifiers::COMMAND);
        assert!((height(&w) - 0.4).abs() < 1e-3);

        // A pose as keys at one second.
        w.app.editor.need_a_shot();
        w.app.editor.scrub(1.0);
        w.app.rig.pose = "Guard".into();
        w.app.rig.take_pose(&mut w.app.editor, &rig, true);
        let shot = w.app.editor.here().unwrap().name;
        let keys = &w.app.editor.project().timeline().clips[&keys_clip(&shot)];
        let arm = node("Forearm.L");
        assert_eq!(keys.tracks[&on_node(arm, Property::Rotation)][0].time, 1.0);
        assert!(turn(&w, arm).angle_between(Quat::IDENTITY) > 1.7);
        w.press(Key::Z, Modifiers::COMMAND);
        assert!(turn(&w, arm).angle_between(Quat::IDENTITY) < 1e-3);

        // A walk that plays in the shot.
        w.app.rig.kind = "walk".into();
        w.app.rig.make_cycle(&mut w.app.editor, &rig);
        w.frame(Vec::new());
        assert!(w.app.editor.project().timeline().clips.contains_key("Walker walk"));
        let first = turn(&w, node("Thigh.L"));
        w.app.editor.scrub(1.4);
        w.frame(Vec::new());
        assert!(turn(&w, node("Thigh.L")).angle_between(first) > 0.1);
        // The panels also draw with a target and the body chosen.
        for n in [k.target, *rig.skins.keys().next().unwrap()] {
            w.app.editor.select(Some(NodeId(n)), false);
            w.frame(Vec::new());
        }
    }

    /// Runs one edit of the world panel and checks that it is one undo step.
    fn one_step(w: &mut Window, what: &str, edit: impl FnOnce(&mut Editor) -> bool) {
        let (before, steps) = (w.app.editor.project().clone(), w.app.editor.history().undo_len());
        assert!(edit(&mut w.app.editor), "{what}: {:?}", w.app.editor.message.as_ref().map(|m| &m.text));
        (0..2).for_each(|_| w.frame(Vec::new()));
        let after = w.app.editor.project().clone();
        assert_ne!(after, before, "{what}");
        assert_eq!(w.app.editor.history().undo_len(), steps + 1, "{what}: drawing the panel changes nothing");
        w.press(Key::Z, Modifiers::COMMAND);
        assert_eq!(*w.app.editor.project(), before, "{what}");
        w.press(Key::Z, Modifiers::COMMAND.plus(Modifiers::SHIFT));
        assert_eq!(*w.app.editor.project(), after, "{what}");
    }

    #[test]
    fn w17_the_world_panel() {
        use crate::world_panel as panel;
        use studio_core::world::BodyKind;
        let mut w = Window::new("world");
        w.app.tab = Tab::World;
        (0..3).for_each(|_| w.frame(Vec::new()));
        one_step(&mut w, "terrain", |e| panel::set_terrain(e, "meadow"));
        one_step(&mut w, "sky", |e| panel::set_sky(e, "sunset"));
        one_step(&mut w, "scatter", |e| panel::add_scatter(e, "tree"));
        one_step(&mut w, "placed prop", |e| panel::place_prop(e, "house"));
        let shown = |w: &Window, n: &str| w.app.editor.posed().scene().find_by_name(n).is_some();
        assert!(["Ground", "tree field", "house"].iter().all(|n| shown(&w, n)));

        let id = |w: &Window, n: &str| w.app.editor.project().scene().find_by_name(n);
        w.app.editor.select(id(&w, "Sphere"), false);
        let ball = id(&w, "Sphere").unwrap();
        one_step(&mut w, "body", |e| panel::add_bodies(e, BodyKind::Free));
        w.app.editor.select(id(&w, "Cube"), false);
        one_step(&mut w, "break", |e| panel::break_selected(e, 12, 3));
        assert_eq!(w.app.editor.project().world().bodies.len(), 13);
        one_step(&mut w, "bake", panel::run_physics);
        let y = |w: &Window, t: f32| animation::frame_at(w.app.editor.project(), t).first.scene().world(ball).w_axis.y;
        assert!((y(&w, 0.0) - y(&w, 2.0)).abs() > 0.01, "it moved: {} {}", y(&w, 0.0), y(&w, 2.0));
        // Run again: the same keys, so nothing to undo but the step itself.
        let before = w.app.editor.project().clone();
        assert!(panel::run_physics(&mut w.app.editor));
        assert_eq!(*w.app.editor.project(), before);

        // Deleting something with a body takes the body away too.
        w.app.editor.select(Some(ball), false);
        w.press(Key::Delete, Modifiers::NONE);
        assert_eq!(w.app.editor.project().world().bodies.len(), 12);
        w.press(Key::Z, Modifiers::COMMAND);
        assert_eq!(*w.app.editor.project(), before);
    }

    #[test]
    fn w17_a_slider_of_the_world_panel_is_one_undo_step() {
        let mut w = Window::new("world slider");
        w.app.tab = Tab::World;
        crate::world_panel::set_sky(&mut w.app.editor, "day");
        w.app.editor.end_drag();
        (0..3).for_each(|_| w.frame(Vec::new()));
        let (before, steps) = (w.app.editor.project().clone(), w.app.editor.history().undo_len());
        // Finds the handle of any slider of the tab by trying places below it.
        let mut moved = false;
        'search: for x in (320..620).step_by(20) {
            for y in (590..770).step_by(12) {
                w.drag(egui::pos2(x as f32, y as f32), egui::vec2(30.0, 0.0));
                if w.app.editor.project().world() != before.world() {
                    moved = true;
                    break 'search;
                }
            }
        }
        assert!(moved, "a slider was found");
        assert_eq!(w.app.editor.history().undo_len(), steps + 1);
        w.press(Key::Z, Modifiers::COMMAND);
        assert_eq!(*w.app.editor.project(), before);
    }
}
