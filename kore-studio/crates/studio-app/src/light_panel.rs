//! Inspector parts for lamps, the lens, the film look and particle emitters.

use crate::editor::Editor;
use crate::panels::{color, fields, key, slider, vector};
use crate::theme::MUTED;
use eframe::egui::{self, DragValue, RichText};
use studio_core::animation::{self, on_node};
use studio_core::glam::Vec3;
use studio_core::timeline::{Effect, EffectKind};
use studio_core::{
    CameraData, Command, FilmLook, Lamp, Lens, Light, LightKind, NodeId, NodeKind, Project, RenderSettings,
};

/// A new spot or area light: always in lumens.
pub fn new_lamp(kind: LightKind) -> (&'static str, Light) {
    let lamp = Lamp { physical: true, kelvin: 4000.0, ..Lamp::default() };
    let light = Light { kind, color: [1.0; 3], intensity: 8000.0, lamp, ..Light::default() };
    (if kind == LightKind::Area { "Area light" } else { "Spot" }, light)
}

/// Changes the kind or the unit; the strength starts anew with a usable value,
/// because lumens and the old relative numbers do not compare.
fn switched(l: &Light, kind: LightKind, physical: bool) -> Light {
    let physical = physical || matches!(kind, LightKind::Spot | LightKind::Area);
    let sun = |k| k == LightKind::Directional;
    let same_unit = physical == l.lamp.physical && (!physical || sun(kind) == sun(l.kind));
    let intensity = match (same_unit, physical, sun(kind)) {
        (true, ..) => l.intensity,
        (_, true, true) => 400.0,
        (_, true, false) => 3000.0,
        (_, false, true) => 1.15,
        (_, false, false) => 3.0,
    };
    Light { kind, intensity, lamp: Lamp { physical, ..l.lamp }, ..*l }
}

pub fn light(ui: &mut egui::Ui, e: &mut Editor, id: NodeId, before: Light) {
    let (mut kind, mut physical) = (before.kind, before.lamp.physical);
    ui.horizontal(|ui| {
        for (k, name) in [
            (LightKind::Directional, "Sun"),
            (LightKind::Point, "Lamp"),
            (LightKind::Spot, "Spot"),
            (LightKind::Area, "Area"),
        ] {
            ui.selectable_value(&mut kind, k, name);
        }
    });
    let free = matches!(kind, LightKind::Directional | LightKind::Point);
    let unit = if kind == LightKind::Directional { "Strength in lux" } else { "Strength in lumens" };
    ui.add_enabled(free, egui::Checkbox::new(&mut physical, unit))
        .on_hover_text("Off: relative strength, as in older films");
    let own = |e: &Editor| match e.project().scene().get(id).map(|n| n.kind) {
        Some(NodeKind::Light(own)) => Some(own),
        _ => None,
    };
    if (kind, physical) != (before.kind, before.lamp.physical) {
        if let Some(own) = own(e) {
            let to = NodeKind::Light(switched(&own, kind, physical));
            e.run("Change light kind", Command::SetKind { node: id, to });
        }
        return;
    }
    let mut l = before;
    fields(ui, "light", |ui| {
        color(ui, "Colour", &mut l.color);
        if l.lamp.physical {
            let mut warm = l.lamp.kelvin > 0.0;
            ui.checkbox(&mut warm, "Kelvin");
            let mut k = if l.lamp.kelvin > 0.0 { l.lamp.kelvin } else { 4000.0 };
            ui.add_enabled(warm, egui::Slider::new(&mut k, 1700.0..=12000.0).clamping(egui::SliderClamping::Edits));
            ui.end_row();
            l.lamp.kelvin = if warm { k } else { 0.0 };
            ui.label(if kind == LightKind::Directional { "Lux" } else { "Lumens" });
            ui.add(egui::Slider::new(&mut l.intensity, 0.0..=200_000.0).logarithmic(true));
            ui.end_row();
        } else {
            slider(ui, "Intensity", &mut l.intensity, 0.0..=20.0);
        }
        if kind != LightKind::Area {
            slider(ui, "Size", &mut l.radius, 0.0..=1.0);
        }
        if kind == LightKind::Spot {
            slider(ui, "Cone", &mut l.lamp.cone, 2.0..=170.0);
            slider(ui, "Soft edge", &mut l.lamp.soft, 0.0..=1.0);
        }
        if kind == LightKind::Area {
            slider(ui, "Width", &mut l.lamp.size[0], 0.05..=10.0);
            slider(ui, "Height", &mut l.lamp.size[1], 0.05..=10.0);
        }
        if l.lamp.physical && kind != LightKind::Directional {
            slider(ui, "Range", &mut l.lamp.range, 0.0..=100.0);
        }
        if kind == LightKind::Directional {
            ui.label("Shadow maps");
            ui.add(egui::Slider::new(&mut l.lamp.cascades, 1..=4))
                .on_hover_text("More maps: finer shadows near the camera in large scenes");
            ui.end_row();
        }
    });
    ui.checkbox(&mut l.specular, "Highlights");
    ui.add_enabled(
        l.lamp.physical || kind == LightKind::Directional,
        egui::Checkbox::new(&mut l.casts_shadow, "Shadow"),
    )
    .on_hover_text("The first sun and lamps in lumens cast shadows");
    let values: Vec<_> = animation::light_changes(&before, &l).into_iter().map(|(p, v)| (on_node(id, p), v)).collect();
    e.edit_values("Edit light", &values, key("light", id.0));
    // What cannot be animated goes into the scene.
    let Some(own) = own(e) else { return };
    let lamp = Lamp { kelvin: own.lamp.kelvin, cone: own.lamp.cone, ..l.lamp };
    let to = Light { specular: l.specular, casts_shadow: l.casts_shadow, lamp, ..own };
    if to != own {
        let to = NodeKind::Light(to);
        e.run_merged("Edit light", Command::SetKind { node: id, to }, key("light kind", id.0));
    }
}

pub fn lens(ui: &mut egui::Ui, e: &mut Editor, id: NodeId, camera: &CameraData) {
    let before = camera.lens;
    let mut l = before;
    ui.separator();
    ui.strong("Lens");
    fields(ui, "lens", |ui| {
        let mut blurred = l.f_stop > 0.0;
        ui.checkbox(&mut blurred, "Aperture f/");
        let mut f = if l.f_stop > 0.0 { l.f_stop } else { 2.8 };
        ui.add_enabled(blurred, egui::Slider::new(&mut f, 0.7..=22.0).logarithmic(true));
        ui.end_row();
        l.f_stop = if blurred { f } else { 0.0 };
        ui.label("Focus (m)");
        ui.add(egui::Slider::new(&mut l.focus, 0.1..=200.0).logarithmic(true).clamping(egui::SliderClamping::Edits));
        ui.end_row();
        slider(ui, "Exposure", &mut l.exposure, -8.0..=8.0);
        slider(ui, "Shutter (deg)", &mut l.shutter, 0.0..=360.0);
        slider(ui, "Vignette", &mut l.vignette, 0.0..=1.0);
        slider(ui, "Sensor (mm)", &mut l.sensor, 5.0..=60.0);
    });
    let place = |p: &Project| {
        // The nearest other selected node, else what the film camera looks at.
        let w = p.scene().world(id);
        let other = e.selection.iter().rev().find(|n| **n != id)?;
        let to = p.scene().world(*other).w_axis.truncate() - w.w_axis.truncate();
        Some(to.dot(-w.z_axis.truncate().normalize_or_zero())).filter(|d| *d > 0.05)
    };
    if let Some(distance) = place(e.posed()) {
        if ui.button("Focus on the other selected item").clicked() {
            l.focus = distance;
        }
    } else {
        let text = "Select an item, then this camera with Ctrl, to focus on it.";
        ui.label(RichText::new(text).color(MUTED).small());
    }
    let values: Vec<_> = animation::lens_changes(&before, &l).into_iter().map(|(p, v)| (on_node(id, p), v)).collect();
    e.edit_values("Edit lens", &values, key("lens", id.0));
    let Some(NodeKind::Camera(own)) = e.project().scene().get(id).map(|n| n.kind) else { return };
    let to = Lens { shutter: l.shutter, vignette: l.vignette, sensor: l.sensor, ..own.lens };
    if to != own.lens {
        let to = NodeKind::Camera(CameraData { lens: to, ..own });
        e.run_merged("Edit lens", Command::SetKind { node: id, to }, key("lens rest", id.0));
    }
}

/// Rows for the film settings.
pub fn look(ui: &mut egui::Ui, s: &mut RenderSettings) {
    let FilmLook {
        bloom,
        threshold,
        sky_light,
        fine_light,
        corners,
        softness,
        temperature,
        saturation,
        grain,
        glare,
        fog,
        fog_start,
        fog_color,
        breach,
        breach_size,
        breach_color,
        breach_dims,
        ascii,
        ascii_cell,
        ascii_color,
        pulse,
        pulse_color,
        contrast,
        letterbox,
        blur_steps,
    } = &mut s.look;
    slider(ui, "Glow", bloom, 0.0..=1.0);
    slider(ui, "Glow from", threshold, 0.0..=4.0);
    slider(ui, "Light streaks", glare, 0.0..=1.0);
    slider(ui, "Fog", fog, 0.0..=0.2);
    if *fog > 0.0 {
        slider(ui, "Fog from", fog_start, 0.0..=100.0);
        ui.label("Fog colour");
        ui.color_edit_button_rgb(fog_color);
        ui.end_row();
    }
    slider(ui, "Contrast", contrast, 0.5..=2.0);
    ui.label("Black bars");
    ui.horizontal(|ui| {
        let mut on = *letterbox > 0.0;
        if ui.checkbox(&mut on, "").on_hover_text("2.39 is the shape of wide cinema films").changed() {
            *letterbox = if on { 2.39 } else { 0.0 };
        }
        if on {
            ui.add(egui::DragValue::new(letterbox).range(0.25..=4.0).speed(0.01));
        }
    });
    ui.end_row();
    ui.label("Motion blur steps");
    ui.add(egui::Slider::new(blur_steps, 1..=16)).on_hover_text(
        "1: only the camera blurs. More: everything that moves, in the finished film. \
         Each step draws the picture once more. Needs a shutter angle on the camera",
    );
    ui.end_row();
    slider(ui, "Dimensional breach", breach, 0.0..=1.0);
    if *breach > 0.0 {
        slider(ui, "Breach size", breach_size, 0.05..=1.5);
        ui.label("Breach dimensions");
        ui.add(egui::Slider::new(breach_dims, 3..=5)).on_hover_text("3 is a cube, 4 a tesseract, 5 a penteract");
        ui.end_row();
        ui.label("Breach colour");
        ui.color_edit_button_rgb(breach_color);
        ui.end_row();
    }
    slider(ui, "ASCII code art", ascii, 0.0..=1.0);
    if *ascii > 0.0 {
        slider(ui, "Character size", ascii_cell, 4.0..=32.0);
        ui.label("Character colour");
        ui.color_edit_button_rgb(ascii_color);
        ui.end_row();
    }
    slider(ui, "Sound pulse", pulse, 0.0..=1.0);
    if *pulse > 0.0 {
        ui.label("Pulse colour");
        ui.color_edit_button_rgb(pulse_color);
        ui.end_row();
    }
    ui.label("Light from sky");
    ui.checkbox(sky_light, "").on_hover_text("The three light colours below work as a sky that lights by direction");
    ui.end_row();
    ui.label("Fine light");
    ui.checkbox(fine_light, "").on_hover_text("Corner shadows, soft shadows, light in skin, film colours");
    ui.end_row();
    if *fine_light {
        slider(ui, "Corner shadows", corners, 0.0..=1.0);
        slider(ui, "Soft shadows", softness, 0.0..=1.0);
        slider(ui, "Cool / warm", temperature, -1.0..=1.0);
        slider(ui, "Saturation", saturation, 0.0..=3.0);
        slider(ui, "Grain", grain, 0.0..=1.0);
    }
}

/// Names of the recipes: the film's own, then the ready ones.
fn recipes(e: &Editor) -> Vec<String> {
    let mut out: Vec<String> = e.project().timeline().recipes.keys().cloned().collect();
    if let Ok(all) = killer_vm::content::recipes() {
        out.extend(all.keys().filter(|n| !e.project().timeline().recipes.contains_key(*n)).cloned());
    }
    out
}

/// Starts an emitter at the playhead, in the middle of the view.
pub fn add_emitter(e: &mut Editor, recipe: &str) {
    let mut effects = e.project().timeline().effects.clone();
    let name = animation::free_name(|n| effects.iter().any(|f| f.name == n), recipe);
    let target = e.camera.target;
    effects.push(Effect {
        name: name.clone(),
        start: e.time(),
        seconds: 3.0,
        seed: effects.len() as u64 + 1,
        at: Vec3::new(target.x, 0.1, target.z).to_array(),
        follow: None,
        kind: EffectKind::Emitter { recipe: recipe.into(), scale: 1.0, strength: 1.0 },
    });
    e.end_drag();
    if e.run("Add particles", Command::SetEffects(effects)) {
        e.say(format!("{name:?} starts at {:.2} s. Its settings are under Particles.", e.time()));
    }
}

pub fn add_menu(ui: &mut egui::Ui, e: &mut Editor) {
    for (kind, name) in [(LightKind::Spot, "Spot"), (LightKind::Area, "Area light")] {
        if ui.button(name).clicked() {
            e.add_light(kind);
            ui.close();
        }
    }
    ui.menu_button("Particles", |ui| {
        for recipe in recipes(e) {
            if ui.button(recipe.replace('_', " ")).clicked() {
                add_emitter(e, &recipe);
                ui.close();
            }
        }
    });
}

/// All emitters of the film.
pub fn emitters(ui: &mut egui::Ui, e: &mut Editor) {
    let before = e.project().timeline().effects.clone();
    let mut effects = before.clone();
    let mut remove = None;
    let mut shown = 0;
    for (i, f) in effects.iter_mut().enumerate() {
        let EffectKind::Emitter { recipe, scale, strength } = &mut f.kind else { continue };
        shown += 1;
        ui.push_id(("emitter", i), |ui| {
            ui.horizontal(|ui| {
                ui.strong(f.name.replace('\n', " "));
                ui.label(RichText::new(recipe.as_str()).color(MUTED));
                if ui.small_button("Remove").clicked() {
                    remove = Some(i);
                }
            });
            egui::Grid::new("place").num_columns(4).spacing([4.0, 4.0]).show(ui, |ui| {
                let mut at = Vec3::from_array(f.at);
                if vector(ui, "Place", &mut at, 0.02, "") {
                    f.at = at.to_array();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Start");
                ui.add(DragValue::new(&mut f.start).speed(0.02).range(0.0..=1e5).suffix(" s"));
                ui.label("for");
                ui.add(DragValue::new(&mut f.seconds).speed(0.02).range(0.0..=1e5).suffix(" s"));
                ui.label("Seed");
                ui.add(DragValue::new(&mut f.seed).range(0..=1_000_000u64));
            });
            fields(ui, "amount", |ui| {
                slider(ui, "Scale", scale, 0.1..=5.0);
                slider(ui, "Amount", strength, 0.0..=4.0);
            });
        });
        ui.separator();
    }
    if shown == 0 {
        ui.label(RichText::new("None. Add > Particles puts some into the film.").color(MUTED));
    }
    if let Some(i) = remove {
        effects.remove(i);
        e.end_drag();
        e.run("Remove particles", Command::SetEffects(effects));
    } else if effects != before {
        e.run_merged("Edit particles", Command::SetEffects(effects), key("emitters", 0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor(name: &str) -> Editor {
        Editor::new(&std::env::temp_dir().join(format!("studio-light-{name}-{}", std::process::id())))
    }

    #[test]
    fn every_kind_and_unit_gives_a_valid_light() {
        let kinds = [LightKind::Directional, LightKind::Point, LightKind::Spot, LightKind::Area];
        for (from, to) in kinds.iter().flat_map(|a| kinds.map(|b| (*a, b))) {
            for physical in [false, true] {
                let l = switched(&switched(&Light::default(), from, physical), to, physical);
                l.lamp.check(l.kind).unwrap();
                assert_eq!(l.kind, to);
            }
        }
        // The same unit keeps the strength.
        let l = Light { intensity: 777.0, ..new_lamp(LightKind::Spot).1 };
        assert_eq!(switched(&l, LightKind::Area, true).intensity, 777.0);
    }

    #[test]
    fn particles_are_added_shown_and_undone() {
        let mut e = editor("particles");
        let start = e.project().clone();
        assert!(recipes(&e).contains(&"explosion".to_string()));
        add_emitter(&mut e, "explosion");
        add_emitter(&mut e, "explosion");
        let names: Vec<_> = e.project().timeline().effects.iter().map(|f| f.name.clone()).collect();
        assert_eq!(names, ["explosion", "explosion 2"]);
        e.scrub(0.2);
        assert!(e.posed().shown.sprites.len() > 100);
        e.undo();
        e.undo();
        assert_eq!(*e.project(), start);
    }

    #[test]
    fn the_panels_draw_and_change_nothing_by_themselves() {
        let mut e = editor("panels");
        e.add_light(LightKind::Spot);
        let lamp = *e.selection.last().unwrap();
        add_emitter(&mut e, "fire");
        let before = e.project().clone();
        let ctx = egui::Context::default();
        for _ in 0..3 {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let Some(NodeKind::Light(l)) = e.project().scene().get(lamp).map(|n| n.kind) else { panic!() };
                light(ui, &mut e, lamp, l);
                let (id, c) = e.project().render_camera().unwrap();
                lens(ui, &mut e, id, &c);
                emitters(ui, &mut e);
            });
            out.textures_delta.clear();
        }
        assert_eq!(*e.project(), before);
    }
}
