//! Killer-defined commands and panels in the editor.
//!
//! The commands and the panel layouts are Killer text (`killer/studio/commands.killer`); this file only
//! draws the widgets they describe and passes the result to the editor's undo stack.

use crate::editor::{Editor, Message};
use eframe::egui::{self, RichText};
use killer_vm::commands::{CancelToken, Limits, PanelDef, ParamKind, ParamValue, Widget};
use std::collections::BTreeMap;
use std::time::Duration;
use studio_killer::commands::KillerCommands;

pub struct KillerUi {
    pub registry: KillerCommands,
    /// Current parameter values per command, edited by the panel widgets.
    pub values: BTreeMap<String, BTreeMap<String, ParamValue>>,
    /// Name of the panel that is open.
    pub open: Option<String>,
}

impl Default for KillerUi {
    fn default() -> Self {
        let registry = KillerCommands::builtin();
        let values = registry.commands().iter().map(|c| (c.name.clone(), c.defaults())).collect();
        let open = registry.panels().first().map(|p| p.name.clone());
        KillerUi { registry, values, open }
    }
}

impl KillerUi {
    /// Runs a command with its current values as one undo step. Errors (with line numbers) go to the status bar.
    /// The run is synchronous, so a timeout bounds it; the cancel flag is used by tests and by callers
    /// that run commands from a worker thread.
    pub fn run(&mut self, editor: &mut Editor, name: &str) -> bool {
        let args = self.values.get(name).cloned().unwrap_or_default();
        let limits = Limits { timeout: Duration::from_secs(5), ..Limits::default() };
        match self.registry.plan(name, &args, editor.project(), &CancelToken::new(), limits) {
            Ok(planned) => {
                let summary = planned.log.last().cloned().unwrap_or_else(|| planned.label.clone());
                if editor.run(&planned.label, planned.command) {
                    editor.message = Some(Message { text: summary, is_error: false });
                    true
                } else {
                    false
                }
            }
            Err(e) => {
                editor.fail(e.0);
                false
            }
        }
    }

    /// Menu "Killer": every registered command and every panel.
    pub fn menu(&mut self, ui: &mut egui::Ui, editor: &mut Editor) {
        let commands: Vec<_> = self.registry.commands().iter().map(|c| (c.name.clone(), c.label.clone())).collect();
        for (name, label) in commands {
            if ui.button(label).clicked() {
                self.run(editor, &name);
                ui.close();
            }
        }
        ui.separator();
        let panels: Vec<_> = self.registry.panels().iter().map(|p| (p.name.clone(), p.title.clone())).collect();
        for (name, title) in panels {
            if ui.button(format!("Panel: {title}")).clicked() {
                self.open = Some(name);
                ui.close();
            }
        }
    }

    /// The open panel, as a floating window.
    pub fn window(&mut self, ctx: &egui::Context, editor: &mut Editor) {
        let Some(panel) =
            self.open.as_ref().and_then(|n| self.registry.panels().iter().find(|p| &p.name == n)).cloned()
        else {
            return;
        };
        let mut open = true;
        let mut clicked = None;
        egui::Window::new(&panel.title).open(&mut open).resizable(false).show(ctx, |ui| {
            clicked = self.widgets(ui, &panel);
        });
        if !open {
            self.open = None;
        }
        if let Some(command) = clicked {
            self.run(editor, &command);
        }
    }

    /// Draws the widgets of a panel and returns the command whose button was pressed.
    pub fn widgets(&mut self, ui: &mut egui::Ui, panel: &PanelDef) -> Option<String> {
        let mut pressed = None;
        let defs = self.registry.command(&panel.command).map(|c| c.params.clone()).unwrap_or_default();
        let values = self.values.entry(panel.command.clone()).or_default();
        for w in &panel.widgets {
            match w {
                Widget::Label(t) => {
                    ui.label(t);
                }
                Widget::Separator => {
                    ui.separator();
                }
                Widget::Slider(p) => {
                    let Some(def) = defs.iter().find(|d| &d.name == p) else { continue };
                    let (lo, hi) = def.range.unwrap_or((0.0, 1.0));
                    if let Some(ParamValue::Num(v)) = values.get_mut(p) {
                        let mut slider = egui::Slider::new(v, lo..=hi).text(p.replace('_', " "));
                        if def.kind == ParamKind::Int {
                            slider = slider.integer();
                        }
                        ui.add(slider);
                    }
                }
                Widget::Checkbox(p) => {
                    if let Some(ParamValue::Bool(v)) = values.get_mut(p) {
                        ui.checkbox(v, p.replace('_', " "));
                    }
                }
                Widget::Text(p) => {
                    if let Some(ParamValue::Text(v)) = values.get_mut(p) {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(p.replace('_', " ")));
                            ui.text_edit_singleline(v);
                        });
                    }
                }
                Widget::Button { label, command } => {
                    if ui.button(label).clicked() {
                        pressed = Some(command.clone());
                    }
                }
            }
        }
        pressed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor(name: &str) -> (Editor, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("kore-studio-killer-ui-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        (Editor::new(&dir), dir)
    }

    fn frame(ctx: &egui::Context, f: impl FnOnce(&mut egui::Ui)) -> usize {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let input = egui::RawInput { screen_rect: Some(rect), ..Default::default() };
        let mut f = Some(f);
        let mut out = ctx.run_ui(input, |ui| (f.take().unwrap())(ui));
        out.textures_delta.clear(); // nothing draws them here
        out.shapes.len()
    }

    #[test]
    fn builtin_library_has_a_panel_and_commands() {
        let k = KillerUi::default();
        assert!(k.registry.command("stairs").is_some());
        assert_eq!(k.registry.panels().len(), 1);
        assert_eq!(k.open.as_deref(), Some("stairs_panel"));
    }

    #[test]
    fn panel_draws_widgets_and_button_runs_the_command_as_one_undo_step() {
        let (mut ed, dir) = editor("panel");
        let mut k = KillerUi::default();
        let ctx = egui::Context::default();
        let panel = k.registry.panels()[0].clone();
        let shapes = frame(&ctx, |ui| {
            assert!(k.widgets(ui, &panel).is_none());
        });
        assert!(shapes > 10, "the panel drew {shapes} shapes");
        // A widget edit changes the bound parameter; the model keeps it in range.
        k.values.get_mut("stairs").unwrap().insert("steps".into(), ParamValue::Num(4.0));
        let before = ed.project().scene().len();
        let undo = ed.history().undo_len();
        assert!(k.run(&mut ed, "stairs"));
        assert_eq!(ed.project().scene().len(), before + 1);
        assert_eq!(ed.history().undo_len(), undo + 1);
        assert!(ed.message.as_ref().is_some_and(|m| !m.is_error && m.text.contains("4 steps")));
        ed.undo();
        assert_eq!(ed.project().scene().len(), before);
        // A bad value is reported with a line or a range message and changes nothing.
        k.values.get_mut("stairs").unwrap().insert("steps".into(), ParamValue::Num(9999.0));
        assert!(!k.run(&mut ed, "stairs"));
        assert!(ed.message.as_ref().is_some_and(|m| m.is_error && m.text.contains("outside")));
        assert_eq!(ed.project().scene().len(), before);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_failing_script_shows_its_line_in_the_status_message() {
        let (mut ed, dir) = editor("fail");
        let mut k = KillerUi::default();
        k.registry.add_source("command boom \"Boom\" {\n let a = 1\n let b = nope\n}", "boom.killer").unwrap();
        k.values.insert("boom".into(), BTreeMap::new());
        assert!(!k.run(&mut ed, "boom"));
        let m = ed.message.as_ref().unwrap();
        assert!(m.is_error && m.text.contains("line 3:"), "{}", m.text);
        let _ = std::fs::remove_dir_all(dir);
    }
}
