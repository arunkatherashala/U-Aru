//! Edits of shots, and the window with simulated mouse and keys (D1, D8, D10).

use crate::app::tests::Window;
use crate::editor::{Editor, KeySelection};
use crate::panels::Tab;
use crate::shot_edit::{bar, Item};
use eframe::egui::{self, vec2, Key, Modifiers};
use std::collections::BTreeMap;
use studio_core::animation::{on_node, KeyClipboard};
use studio_core::glam::Vec3;
use studio_core::timeline::{Backdrop, Caption, Play, Property, Shot};
use studio_core::{NodeId, Project};

fn editor(name: &str) -> (Editor, std::path::PathBuf) {
    let d = std::env::temp_dir().join(format!("kore-studio-shot-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    (Editor::new(&d), d)
}

/// The project's text gives the project back.
fn text_is_stable(e: &Editor) {
    let text = e.script();
    let stage = killer_vm::run_killer_stage(&text).unwrap_or_else(|x| panic!("{}\n{text}", x.0));
    assert_eq!(stage.to_killer(), text);
    assert_eq!(studio_killer::build(&stage, BTreeMap::new()).unwrap(), *e.project());
}

fn shot(e: &Editor) -> Shot {
    e.shot(&e.here().unwrap().name).unwrap().clone()
}

fn node(e: &Editor, name: &str) -> NodeId {
    e.project().scene().find_by_name(name).unwrap()
}

type Edit = Box<dyn Fn(&mut Editor)>;

/// Every kind of edit of the new panels, one undo step each.
fn all_edits() -> Vec<(&'static str, Edit)> {
    fn b(f: impl Fn(&mut Editor) + 'static) -> Edit {
        Box::new(f)
    }
    vec![
        ("empty layer", b(|e| e.add_layer(None))),
        (
            "same clip again",
            b(|e| {
                let clip = shot(e).plays[0].clip.clone();
                e.add_layer(Some(&clip));
            }),
        ),
        (
            "layer settings",
            b(|e| {
                e.change_shot("Edit layer", None, |s| {
                    let p = &mut s.plays[1];
                    *p = Play { weight: 0.3, add: true, at: 0.5, seconds: Some(2.0), fade_in: 0.1, ..p.clone() };
                });
            }),
        ),
        ("layer down", b(|e| e.move_item(Item::Layer(1), false))),
        ("layer away", b(|e| e.remove_item(Item::Layer(2)))),
        ("effect", b(|e| e.add_effect("Rubble"))),
        ("cape", b(|e| e.add_effect("Cape"))),
        (
            "effect settings",
            b(|e| {
                let mut x = e.effect(Item::Effect(0)).unwrap().clone();
                (x.start, x.seconds) = (1.25, 2.5);
                e.put_effect(Item::Effect(0), x, 1);
                e.end_drag();
            }),
        ),
        ("effect to the film", b(|e| e.change_effect_owner(Item::Effect(0)))),
        ("effect to the shot", b(|e| e.change_effect_owner(Item::FilmEffect(0)))),
        ("sky", b(|e| e.set_sky("Sunset"))),
        ("environment", b(|e| e.set_environment("dark_castle"))),
        ("caption", b(|e| e.add_caption("Hello \"you\"\nand you", "title"))),
        ("second caption", b(|e| e.add_caption("దూకు", "speech"))),
        ("caption up", b(|e| e.move_item(Item::Caption(0), true))),
        ("caption away", b(|e| e.remove_item(Item::Caption(0)))),
        ("card", b(|e| e.add_card("title", "FRUIT WARS", "", true))),
        ("end card", b(|e| e.add_card("end", "The End", "Bye", false))),
        ("copy of a shot", b(|e| e.duplicate_shot(1))),
        ("order of shots", b(|e| e.move_shot(0, 2))),
        (
            "surface",
            b(|e| {
                let m = *e.project().materials().keys().next().unwrap();
                e.set_surface(m, "gold_metal");
            }),
        ),
        (
            "surface with a pattern",
            b(|e| {
                let m = *e.project().materials().keys().next().unwrap();
                e.set_surface(m, "watermelon_skin");
                assert_eq!(e.project().materials()[&m].pattern, 10);
            }),
        ),
        (
            "pattern",
            b(|e| {
                let m = *e.project().materials().keys().next().unwrap();
                e.end_drag();
                e.set_pattern(m, 15);
                e.end_drag();
            }),
        ),
    ]
}

#[test]
fn d8_every_new_edit_is_one_undo_step_and_stays_text() {
    let (mut e, data) = editor("steps");
    e.need_a_shot();
    let start = e.project().clone();
    let first = e.history().undo_len();
    let mut states: Vec<Project> = vec![start];
    for (i, (name, edit)) in all_edits().into_iter().enumerate() {
        edit(&mut e);
        assert!(!e.message.as_ref().is_some_and(|m| m.is_error), "{name}: {}", e.message.as_ref().unwrap().text);
        assert_eq!(e.history().undo_len(), first + i + 1, "{name}");
        assert_ne!(*e.project(), *states.last().unwrap(), "{name}");
        text_is_stable(&e);
        states.push(e.project().clone());
    }
    for want in states.iter().rev().skip(1) {
        e.undo();
        assert_eq!(e.project(), want);
    }
    for want in states.iter().skip(1) {
        e.redo();
        assert_eq!(e.project(), want);
    }
    let _ = std::fs::remove_dir_all(&data);
}

#[test]
fn d10_keys_go_into_the_chosen_layer() {
    let (mut e, data) = editor("layer");
    let cube = node(&e, "Cube");
    let set = |e: &mut Editor, x: f32| {
        let mut t = e.posed().scene().get(cube).unwrap().transform;
        t.translation = Vec3::new(x, 1.0, 2.0);
        t.rotation = studio_core::glam::Quat::from_rotation_y(x);
        e.edit_transforms("Move", &[(cube, t)], &[Property::Position, Property::Rotation], x.to_bits() as u64);
        e.end_drag();
        assert!(!e.message.as_ref().is_some_and(|m| m.is_error), "{}", e.message.as_ref().unwrap().text);
        let now = e.posed().scene().get(cube).unwrap().transform;
        assert!((now.translation - t.translation).length() < 1e-4, "{} {}", now.translation, t.translation);
        assert!(now.rotation.angle_between(t.rotation) < 1e-3);
    };
    e.toggle_auto_key();
    set(&mut e, 0.5);
    let below = e.project().timeline().clips["Shot 1 keys"].clone();
    for add in [false, true] {
        e.add_layer(None);
        let Some(Item::Layer(i)) = e.chosen_item() else { panic!("the new layer is chosen") };
        e.change_shot("Blend", None, |s| s.plays[i].add = add);
        // Twice, so that a key that is there is also changed.
        set(&mut e, 0.9);
        set(&mut e, 1.4);
        let clip = &e.project().timeline().clips[&shot(&e).plays[i].clip];
        assert_eq!(clip.tracks.len(), 2, "place and turn");
        assert_eq!(e.project().timeline().clips["Shot 1 keys"], below, "the layer below is not changed");
    }
    let id = on_node(cube, Property::Position);
    let top = &e.project().timeline().clips[&shot(&e).plays[2].clip].tracks[&id];
    assert!((top[0].value[0] - 0.0).abs() < 1e-5, "only the difference: {:?}", top[0].value);
    let _ = std::fs::remove_dir_all(&data);
}

#[test]
fn d10_copied_keys_go_to_the_playhead_and_to_another_object() {
    let (mut e, data) = editor("keys");
    e.select(Some(node(&e, "Cube")), false);
    e.key_selection();
    let id = on_node(node(&e, "Cube"), Property::Position);
    let clip = "Shot 1 keys".to_string();
    e.keys = KeySelection { clip: clip.clone(), keys: vec![(id, 0.0)] };
    let text = e.copy_keys().unwrap();
    assert!(text.contains("track position of 2 {"), "{text}");
    e.scrub(1.5);
    e.paste_keys();
    let times = |e: &Editor, id| -> Vec<f32> {
        e.project().timeline().clips[&clip].tracks.get(&id).map_or(vec![], |k| k.iter().map(|k| k.time).collect())
    };
    assert_eq!(times(&e, id), [0.0, 1.5]);
    assert_eq!(e.keys.keys, vec![(id, 1.5)]);
    let sphere = node(&e, "Sphere");
    e.select(Some(sphere), false);
    e.paste_keys();
    assert_eq!(times(&e, on_node(sphere, Property::Position)), [1.5]);
    // Off the frames, and back on them.
    e.snap_frames = false;
    e.scrub(2.013);
    assert_eq!(e.time(), 2.013);
    e.paste_keys();
    let last = |e: &Editor| *times(e, on_node(sphere, Property::Position)).last().unwrap();
    assert!((last(&e) - 2.013).abs() < 1e-6);
    e.snap_keys();
    assert!((last(&e) - 2.0).abs() < 1e-6);
    text_is_stable(&e);
    e.clipboard = KeyClipboard::default();
    e.paste_keys();
    assert!(e.message.as_ref().unwrap().text.contains("Copy some keys"));
    let _ = std::fs::remove_dir_all(&data);
}

#[test]
fn d4_the_add_menu_comes_from_the_library() {
    let (mut e, data) = editor("menu");
    let names = e.library_names().unwrap();
    assert_eq!(names, ["Cube", "Sphere", "Plane", "Sun", "Lamp", "Camera", "Group"]);
    e.camera.target = Vec3::new(3.0, 1.0, -2.0);
    for name in names {
        e.add_from_library(name);
        let n = e.project().scene().get(e.selection[0]).unwrap();
        assert_eq!(n.name, name);
        let at = n.transform.translation;
        match name {
            "Cube" | "Sphere" => assert_eq!(at, Vec3::new(3.0, 0.5, -2.0)),
            "Lamp" => assert_eq!(at, Vec3::new(5.0, 5.0, 0.0)),
            "Camera" => assert_eq!(at, e.camera.eye()),
            _ => {}
        }
        text_is_stable(&e);
    }
    e.add_from_library("Teapot");
    assert!(e.message.as_ref().unwrap().text.contains("libs/primitives.killer"));
    let _ = std::fs::remove_dir_all(&data);
}

impl Window {
    fn click(&mut self, at: egui::Pos2) {
        self.pointer(at, None);
        self.pointer(at, Some(true));
        self.pointer(at, Some(false));
        self.frame(Vec::new());
    }

    /// Clicks the first text of that name in the window, as a person finds it.
    fn click_text(&mut self, text: &str) {
        let at = self.find(text).unwrap_or_else(|| panic!("no {text:?} in the window"));
        self.click(at);
    }

    fn bar(&self, item: Item) -> egui::Rect {
        self.app.timeline.bars.iter().find(|(i, _)| *i == item).unwrap_or_else(|| panic!("no bar {item:?}")).1
    }
}

#[test]
fn d10_effects_and_captions_are_dragged_on_the_timeline() {
    let mut w = Window::new("bars");
    w.app.editor.need_a_shot();
    w.app.editor.add_effect("Rubble");
    w.app.editor.add_caption("Hello", "subtitle");
    w.frame(Vec::new());
    let length = |w: &Window, item| {
        let e = &w.app.editor;
        bar(e.project().timeline(), &shot(e), item).unwrap()
    };
    let steps = w.app.editor.history().undo_len();
    let item = Item::Effect(0);
    let r = w.bar(item);
    let second = r.width() / length(&w, item).1;
    let on_frame = |t: f32| assert!((t * 30.0 - (t * 30.0).round()).abs() < 1e-3, "{t}");
    // All of it, then its end, then its start.
    w.drag(r.center(), vec2(second * 2.02, 0.0));
    let (at, long) = length(&w, item);
    assert!((at - 2.02).abs() < 0.05 && (long - 4.0).abs() < 1e-3, "{at} {long}");
    on_frame(at);
    assert_eq!(w.app.editor.chosen_item(), Some(item));
    let r = w.bar(item);
    w.drag(egui::pos2(r.right() - 2.0, r.center().y), vec2(-second, 0.0));
    assert!((length(&w, item).1 - 3.0).abs() < 0.05);
    let r = w.bar(item);
    w.drag(egui::pos2(r.left() + 2.0, r.center().y), vec2(second, 0.0));
    let (at, long) = length(&w, item);
    assert!((at - 3.02).abs() < 0.07 && (long - 2.0).abs() < 0.07, "{at} {long}");
    assert_eq!(w.app.editor.history().undo_len(), steps + 3, "a drag is one step");
    // Without snapping a time may lie between frames.
    w.app.editor.snap_frames = false;
    let caption = Item::Caption(0);
    let r = w.bar(caption);
    w.drag(r.center(), vec2(second * 0.51, 0.0));
    let at = length(&w, caption).0;
    assert!((at - 0.51).abs() < 0.03 && (at * 30.0).fract() != 0.0, "{at}");
    // Del removes the chosen one, not the selected object.
    w.app.editor.select(None, false);
    w.app.editor.choose(Some(item));
    let nodes = w.app.editor.project().scene().len();
    w.press(Key::Delete, Modifiers::NONE);
    assert!(shot(&w.app.editor).effects.is_empty());
    assert_eq!(w.app.editor.project().scene().len(), nodes);
}

#[test]
fn d10_the_shot_panel_edits_layers_backdrop_and_captions() {
    let mut w = Window::new("panel");
    w.app.editor.need_a_shot();
    w.click_text("Shot");
    // The menu of the timeline has that name too: make sure of the side.
    w.app.shot_side = true;
    w.frame(Vec::new());
    w.click_text("Add empty layer");
    assert_eq!(shot(&w.app.editor).plays.len(), 2);
    w.click_text("Add");
    let i = shot(&w.app.editor).plays.len() - 1;
    if !shot(&w.app.editor).plays[i].add {
        // "Add" of the menu bar comes first in the window: the one of the panel is further right.
        w.press(Key::Escape, Modifiers::NONE);
        let at = w.find_all("Add").into_iter().find(|p| p.x > 900.0).unwrap();
        w.click(at);
    }
    assert!(shot(&w.app.editor).plays[i].add, "blend");
    w.app.editor.choose(None);
    w.frame(Vec::new());
    w.click_text("Gradient");
    let b = shot(&w.app.editor).backdrop.unwrap();
    assert!(!b.radial);
    w.click_text("Round");
    assert_eq!(shot(&w.app.editor).backdrop.unwrap(), Backdrop { radial: true, ..b });
    w.click_text("Hide the scene");
    assert!(shot(&w.app.editor).empty);
    w.click_text("Film");
    assert_eq!(shot(&w.app.editor).backdrop, None);
    // Through the menus.
    w.click_text("Add caption");
    w.click_text("Typewriter");
    let c: Caption = shot(&w.app.editor).captions[0].clone();
    assert_eq!((c.text.as_str(), c.font.as_str()), ("New text", "mono"));
    assert!(w.app.editor.through_camera, "captions are seen through the film camera");
    text_is_stable(&w.app.editor);
    let steps = w.app.editor.history().undo_len();
    w.press(Key::Z, Modifiers::COMMAND);
    assert!(shot(&w.app.editor).captions.is_empty());
    assert_eq!(w.app.editor.history().undo_len(), steps - 1);
    // Every kind of entry open, with all its fields.
    for name in ["Shockwave", "Rubble", "Cape"] {
        w.app.editor.add_effect(name);
        w.frame(Vec::new());
    }
    assert_eq!(w.app.editor.chosen_item(), Some(Item::Effect(2)));
    let before = w.app.editor.project().clone();
    let left = w.find("Layers").unwrap().x;
    (0..10).for_each(|_| w.frame(Vec::new()));
    assert_eq!(w.find("Layers").unwrap().x, left, "the panel keeps its width");
    assert_eq!(*w.app.editor.project(), before, "drawing the fields changes nothing");
}

#[test]
fn d10_the_overview_selects_and_orders_shots() {
    let mut w = Window::new("overview");
    w.app.editor.need_a_shot();
    w.app.editor.add_card("title", "FILM", "by us", true);
    w.app.editor.add_card("end", "The End", "", false);
    let names =
        |w: &Window| -> Vec<String> { w.app.editor.project().timeline().cuts.iter().map(|c| c.shot.clone()).collect() };
    assert_eq!(names(&w), ["Title card", "End card", "Shot 1"]);
    w.app.tab = Tab::Shots;
    w.frame(Vec::new());
    w.frame(Vec::new());
    assert_eq!(w.app.overview.cards.len(), 3);
    let at = w.app.overview.cards[2].center();
    w.click(at);
    assert_eq!(w.app.editor.here().unwrap().name, "Shot 1");
    w.app.editor.move_shot(1, 2);
    w.frame(Vec::new());
    assert_eq!(names(&w), ["Title card", "Shot 1", "End card"]);
    // A picture that is dropped on another one takes its place.
    let (from, to) = (w.app.overview.cards[2].center(), w.app.overview.cards[0].center());
    w.drag(from, to - from);
    assert_eq!(names(&w), ["End card", "Title card", "Shot 1"]);
}

#[test]
fn d10_keys_are_copied_with_ctrl_c_and_ctrl_v() {
    let mut w = Window::new("clipboard");
    let cube = node(&w.app.editor, "Cube");
    w.app.editor.select(Some(cube), false);
    w.app.editor.key_selection();
    w.frame(Vec::new());
    let mark = w.app.timeline.marks[0].clone();
    w.click(mark.at);
    assert_eq!(w.app.editor.keys.keys.len(), 1);
    w.frame(vec![egui::Event::Copy]);
    w.app.editor.scrub(3.0);
    w.frame(vec![egui::Event::Paste("anything".into())]);
    let keys = &w.app.editor.project().timeline().clips[&mark.clip].tracks[&mark.id];
    assert_eq!(keys.iter().map(|k| k.time).collect::<Vec<_>>(), [0.0, 3.0]);
}

#[test]
fn d2_shift_stretches_a_shot_with_everything_in_it() {
    let mut w = Window::new("stretch");
    w.app.editor.need_a_shot();
    w.app.editor.scrub(2.0);
    w.app.editor.add_effect("Rubble");
    w.app.editor.scrub(0.0);
    w.frame(Vec::new());
    let r = w.app.timeline.shots[0];
    let from = r.right_center() - vec2(3.0, 0.0);
    let steps = w.app.editor.history().undo_len();
    w.frame(vec![egui::Event::ModifiersChanged(Modifiers::SHIFT)]);
    w.pointer_with(from, Some(true), Modifiers::SHIFT);
    for i in 1..=5 {
        w.pointer_with(from - vec2(r.width() * 0.1 * i as f32, 0.0), None, Modifiers::SHIFT);
    }
    w.pointer_with(from - vec2(r.width() * 0.5, 0.0), Some(false), Modifiers::SHIFT);
    w.frame(vec![egui::Event::ModifiersChanged(Modifiers::NONE)]);
    let s = shot(&w.app.editor);
    assert!((s.seconds - 5.0).abs() < 0.2, "{}", s.seconds);
    assert!((s.effects[0].start / s.seconds - 0.2).abs() < 1e-3, "{}", s.effects[0].start);
    assert_eq!(w.app.editor.history().undo_len(), steps + 1);
}

#[test]
fn a_moment_becomes_a_poster_beside_the_film() {
    let mut w = Window::new("posters");
    w.app.editor.need_a_shot();
    w.app.editor.scrub(1.0);
    let film = w.app.editor.project().clone();
    w.app.editor.make_poster();
    let name = "Shot 1 poster";
    let made = w.app.editor.shot(name).unwrap().picture.unwrap();
    assert!((made.at - 1.0).abs() < 1e-3);
    assert_eq!(w.app.editor.project().timeline().cuts, film.timeline().cuts);
    text_is_stable(&w.app.editor);
    w.app.tab = Tab::Shots;
    (0..3).for_each(|_| w.frame(Vec::new()));
    assert_eq!((w.app.overview.cards.len(), w.app.overview.posters.len()), (1, 1));

    // Into the film to change it, and out again.
    w.app.editor.put_in(name);
    assert_eq!(w.app.editor.here().unwrap().name, name);
    (0..3).for_each(|_| w.frame(Vec::new()));
    assert_eq!((w.app.overview.cards.len(), w.app.overview.posters.len()), (2, 0));
    assert!(w.find("Take out").is_some());
    w.app.editor.take_out(1);
    assert_eq!(w.app.editor.project().timeline().cuts, film.timeline().cuts);
    assert!(w.app.editor.shot(name).is_some());
    w.app.editor.delete_poster(name);
    assert_eq!(w.app.editor.project(), &film);
    (0..4).for_each(|_| w.app.editor.undo());
    assert_eq!(w.app.editor.project(), &film);
}
