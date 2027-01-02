//! Fine light: corner shadows, the soft shadow of the sun, the studio floor and
//! the film colours.

use studio_core::glam::{Vec2, Vec3};
use studio_core::view::View;
use studio_core::{Background, Command, Material, Project};
use studio_render::{AdapterChoice, Image, Offscreen};

const SIZE: (u32, u32) = (480, 360);

fn offscreen() -> Offscreen {
    Offscreen::new(AdapterChoice::default()).unwrap()
}

fn film(text: &str) -> Project {
    studio_killer::project_from_script(text).unwrap()
}

fn luma(c: [u8; 3]) -> f32 {
    c[0] as f32 * 0.2126 + c[1] as f32 * 0.7152 + c[2] as f32 * 0.0722
}

/// Mean brightness around the place in the picture where a point is seen.
fn around(p: &Project, i: &Image, at: Vec3, reach: i32) -> f32 {
    let (id, c) = p.render_camera().unwrap();
    let view = View::new(p.scene().world(id), c, SIZE.0 as f32 / SIZE.1 as f32);
    let q = view.project(at).unwrap() * Vec2::new(SIZE.0 as f32, SIZE.1 as f32);
    let (mut sum, mut n) = (0.0, 0.0);
    for y in -reach..=reach {
        for x in -reach..=reach {
            sum += luma(i.pixel((q.x as i32 + x) as u32, (q.y as i32 + y) as u32));
            n += 1.0;
        }
    }
    sum / n
}

/// Only light from all sides: what is darker is a corner.
fn corner(look: &str) -> Project {
    film(&format!(
        "studio.world_light(ambient = 0.5, intensity = 0)
        studio.backdrop(\"vertical\", top = [0, 0, 0], bottom = [0, 0, 0])
        studio.object(\"Floor\", shape = \"plane\", size = 30, color = [0.5, 0.5, 0.5], roughness = 1, specular = 0)
        studio.object(\"Box\", shape = \"cube\", size = 2, at = [0, 1, -1], color = [0.5, 0.5, 0.5], roughness = 1, specular = 0)
        studio.stage_camera(\"C\", at = [0, 2.5, 7], look_at = [0, 0.5, 0])
        {look}"
    ))
}

#[test]
fn corners_are_darker_and_open_places_are_not() {
    let mut r = offscreen();
    let mut at = |look: &str| {
        let p = corner(look);
        let i = r.render_camera(&p, SIZE).unwrap();
        [Vec3::new(0.0, 0.0, 0.08), Vec3::new(0.0, 0.0, 0.5), Vec3::new(3.0, 0.0, 2.5)].map(|v| around(&p, &i, v, 2))
    };
    let off = at("studio.film_look(fine_light = true, corners = 0)");
    let on = at("studio.film_look(fine_light = true, corners = 1)");
    assert!(on[0] < off[0] * 0.85, "in the corner: {} of {}", on[0], off[0]);
    assert!(on[0] < on[1] - 2.0 && on[1] < off[1], "fades out: {on:?} {off:?}");
    assert!((on[2] - off[2]).abs() < 2.0, "on the open floor: {} of {}", on[2], off[2]);
}

#[test]
fn a_flat_floor_has_no_dirt_up_to_the_border() {
    let mut r = offscreen();
    let p = film(
        "studio.world_light(ambient = 0.5, intensity = 0)
        studio.object(\"Floor\", shape = \"plane\", size = 200, color = [0.5, 0.5, 0.5], roughness = 1, specular = 0)
        studio.stage_camera(\"C\", at = [0, 5, 7], look_at = [0, 0, 0])
        studio.film_look(fine_light = true, corners = 1)",
    );
    let i = r.render_camera(&p, SIZE).unwrap();
    let all: Vec<f32> =
        (0..SIZE.1).flat_map(|y| (0..SIZE.0).map(move |x| (x, y))).map(|(x, y)| luma(i.pixel(x, y))).collect();
    let (lo, hi) = all.iter().fold((255f32, 0f32), |(a, b), v| (a.min(*v), b.max(*v)));
    assert!(
        hi - lo <= 4.0,
        "{lo} to {hi}: {:?}",
        (0..360).step_by(20).map(|y| (i.pixel(0, y)[1], i.pixel(100, y)[1], i.pixel(240, y)[1])).collect::<Vec<_>>()
    );
}

/// Width of the edge of a shadow that falls from `height`, in steps of 2 cm.
/// The light comes from the left at 45 degrees: the edge is at x = height.
fn edge(r: &mut Offscreen, height: f32, softness: f32) -> usize {
    let p = film(&format!(
        "studio.world_light(ambient = 0.1, intensity = 0)
        studio.object(\"Floor\", shape = \"plane\", size = 30, color = [0.7, 0.7, 0.7], roughness = 1, specular = 0)
        studio.object(\"Roof\", shape = \"plane\", size = 4, at = [-2, {height}, 0], color = [1, 1, 1])
        studio.light(\"Sun\", at = [-10, 10, 0], look_at = [0, 0, 0], intensity = 1, shadow = true)
        studio.stage_camera(\"C\", at = [{height}, 2.5, 5], look_at = [{height}, 0, 1])
        studio.film_look(fine_light = true, corners = 0, softness = {softness})"
    ));
    let i = r.render_camera(&p, SIZE).unwrap();
    let first = (height * 40.0).min(40.0) as i32;
    let line: Vec<f32> =
        (-first..40).map(|k| around(&p, &i, Vec3::new(height + k as f32 * 0.02, 0.0, 1.0), 1)).collect();
    let (lo, hi) = line.iter().fold((255f32, 0f32), |(a, b), v| (a.min(*v), b.max(*v)));
    assert!(hi - lo > 40.0, "no shadow at {height}: {lo} {hi}");
    let part = |v: &f32| (v - lo) / (hi - lo);
    line.iter().filter(|v| (0.1..0.9).contains(&part(v))).count()
}

#[test]
fn shadows_are_sharp_near_and_soft_far_away() {
    let mut r = offscreen();
    let (near, far) = (edge(&mut r, 0.3, 1.0), edge(&mut r, 3.0, 1.0));
    assert!(far >= near * 2 && far >= 6, "near {near}, far {far}");
    let hard = edge(&mut r, 3.0, 0.0);
    assert!(hard < far, "hard {hard}, soft {far}");
}

#[test]
fn the_studio_floor_is_the_backdrop_with_shadows() {
    let mut r = offscreen();
    let mut p = film(
        "studio.world_light(ambient = 0.3, intensity = 0.6)
        studio.object(\"Floor\", shape = \"plane\", size = 60, color = [1, 0, 0])
        studio.object(\"Box\", shape = \"cube\", size = 1, at = [0, 0.5, 0], color = [1, 1, 1])
        studio.light(\"Sun\", at = [-6, 10, 2], look_at = [0, 0, 0], intensity = 1.2, shadow = true)
        studio.stage_camera(\"C\", at = [0, 2, 8], look_at = [0, 0.8, 0])
        studio.film_look(fine_light = true)",
    );
    let (id, floor) = p.materials().iter().find(|(_, m)| m.color[1] < 0.1).map(|(i, m)| (*i, m.clone())).unwrap();
    let pattern = studio_core::asset::PATTERN_NAMES.iter().position(|n| *n == "studio_floor").unwrap() as u8;
    Command::PutMaterial { id, to: Some(Material { pattern, ..floor }) }.apply(&mut p).unwrap();
    let mut s = *p.settings();
    s.background = Background::Vertical { top: [0.3, 0.5, 0.8], bottom: [0.3, 0.5, 0.8] };
    Command::SetSettings(s).apply(&mut p).unwrap();
    let i = r.render_camera(&p, SIZE).unwrap();
    let sky = i.pixel(20, 20);
    for (x, y) in [(20, 340), (460, 340), (60, 200), (20, 175)] {
        let c = i.pixel(x, y);
        assert!(c.iter().zip(sky).all(|(a, b)| a.abs_diff(b) <= 3), "{x},{y}: {c:?}, the wall is {sky:?}");
    }
    let shade = around(&p, &i, Vec3::new(0.8, 0.0, 0.1), 2);
    assert!(shade < luma(sky) * 0.85, "no shadow: {shade} of {}", luma(sky));
}

#[test]
fn saturation_temperature_and_grain_do_what_they_say() {
    let mut r = offscreen();
    let mut shot = |look: &str| {
        let mut p = film(&format!(
            "studio.object(\"Wall\", shape = \"cube\", size = 9, at = [0, 0, -8], color = [0.7, 0.45, 0.3], roughness = 1)
            studio.light(\"Sun\", at = [0, 4, 9], look_at = [0, 0, 0], intensity = 0.8)
            studio.stage_camera(\"C\", at = [0, 0, 3], look_at = [0, 0, -4])
            studio.film_look(fine_light = true{look})"
        ));
        let first = r.render_camera(&p, (160, 120)).unwrap();
        p.shown.frame = 1;
        (first, r.render_camera(&p, (160, 120)).unwrap())
    };
    let middle = |i: &Image| i.pixel(80, 60).map(i32::from);
    let usual = middle(&shot("").0);
    let grey = middle(&shot(", saturation = 0").0);
    assert!(grey.iter().max().unwrap() - grey.iter().min().unwrap() <= 2, "{grey:?}");
    let (warm, cool) = (middle(&shot(", temperature = 1").0), middle(&shot(", temperature = -1").0));
    assert!(warm[0] > usual[0] && warm[2] < usual[2] && cool[0] < usual[0] && cool[2] > usual[2]);
    let (a, b) = shot("");
    assert!(a.rgb == b.rgb, "no grain: the same picture");
    let (a, b) = shot(", grain = 0.5");
    assert!(a.rgb != b.rgb, "grain moves from frame to frame");
    assert!(a.rgb == shot(", grain = 0.5").0.rgb, "and is the same every time");
}

#[test]
fn paint_covers_the_material_and_only_there() {
    let mut r = offscreen();
    let mut at = |paint: &str| {
        let p = film(&format!(
            "studio.backdrop(\"vertical\", top = [0, 0, 0], bottom = [0, 0, 0])
            studio.object(\"Ball\", shape = \"sculpture\", detail = 60, color = [0.05, 0.3, 0.05], roughness = 1,
                forms = [[\"ball\", [0, 0, 0], 1]]{paint})
            studio.light(\"Sun\", at = [0, 2, 6], look_at = [0, 0, 0], intensity = 1)
            studio.stage_camera(\"C\", at = [0, 0, 7], look_at = [0, 0, 0])"
        ));
        r.render_camera(&p, SIZE).unwrap()
    };
    let plain = at("");
    let red = at(", paint = [[[0.7, 0.02, 0.02], 0.05, [[\"ball\", [0, 0, 1], 0.3]]]]");
    let clear = at(", paint = [[[0.7, 0.02, 0.02, 0], 0.05, [[\"ball\", [0, 0, 1], 0.3]]]]");
    let middle = red.pixel(SIZE.0 / 2, SIZE.1 / 2);
    assert!(middle[0] as u32 > middle[1] as u32 * 2, "{middle:?}");
    let beside = (SIZE.0 / 2 + 60, SIZE.1 / 2);
    assert_eq!(red.pixel(beside.0, beside.1), plain.pixel(beside.0, beside.1));
    assert!(clear.rgb == plain.rgb, "paint that covers nothing changes the picture");
}

/// Far things take the colour of the fog, near ones and the picture without fog do not.
#[test]
fn fog_covers_what_is_far_away() {
    let mut r = offscreen();
    let mut shot = |look: &str| {
        let p = film(&format!(
            "studio.object(\"Near\", shape = \"cube\", size = 1, at = [-0.8, 0, 0], color = [0.8, 0.1, 0.1], roughness = 1)
            studio.object(\"Far\", shape = \"cube\", size = 30, at = [30, 0, -95], color = [0.8, 0.1, 0.1], roughness = 1)
            studio.stage_camera(\"C\", at = [0, 0, 5], look_at = [0, 0, 0])
            studio.film_look({look})"
        ));
        let i = r.render_camera(&p, SIZE).unwrap();
        let at = |v: Vec3| {
            let (id, c) = p.render_camera().unwrap();
            let q = View::new(p.scene().world(id), c, SIZE.0 as f32 / SIZE.1 as f32).project(v).unwrap();
            i.pixel((q.x * SIZE.0 as f32) as u32, (q.y * SIZE.1 as f32) as u32).map(i32::from)
        };
        [at(Vec3::new(-0.8, 0.0, 0.5)), at(Vec3::new(30.0, 0.0, -80.0))]
    };
    for fine in ["fine_light = true", "fine_light = false"] {
        let clear = shot(fine);
        let foggy = shot(&format!("{fine}, fog = 0.1, fog_start = 6, fog_color = [0.2, 0.4, 0.8]"));
        assert!(clear[0].iter().zip(foggy[0]).all(|(a, b)| (a - b).abs() <= 2), "near: {clear:?} {foggy:?}");
        // The colour is meant as it looks in the picture.
        assert!(foggy[1].iter().zip([51, 102, 204]).all(|(a, b)| (a - b).abs() <= 4), "far: {clear:?} {foggy:?}");
    }
}

/// A lamp draws a streak to its sides and not upwards, also without glow.
#[test]
fn bright_lamps_draw_streaks_to_the_sides() {
    let mut r = offscreen();
    for size in [0.25, 1.0] {
        let mut shot = |glare: f32| {
            let p = film(&format!(
                "studio.backdrop(\"vertical\", top = [0.1, 0.1, 0.1], bottom = [0.1, 0.1, 0.1])
                studio.object(\"Lamp\", shape = \"sphere\", size = {size}, color = [1, 1, 1], emissive = [6, 6, 6])
                studio.stage_camera(\"C\", at = [0, 0, 6], look_at = [0, 0, 0])
                studio.film_look(glare = {glare})"
            ));
            let i = r.render_camera(&p, SIZE).unwrap();
            let out = size + 0.35;
            [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y].map(|d| around(&p, &i, d * out, 1))
        };
        let (off, on) = (shot(0.0), shot(1.0));
        assert!(on[0] > off[0] + 8.0 && (on[0] - on[1]).abs() < 4.0, "{size}, to the sides: {off:?} {on:?}");
        assert!(on[2] < off[2] + 3.0 && on[3] < off[3] + 3.0, "{size}, up and down: {off:?} {on:?}");
    }
}

/// Mean difference of two pictures, 0 to 255.
fn apart(a: &Image, b: &Image) -> f32 {
    let all = (0..SIZE.1).flat_map(|y| (0..SIZE.0).map(move |x| (x, y)));
    let one = |(x, y)| (0..3).map(|i| a.pixel(x, y)[i].abs_diff(b.pixel(x, y)[i]) as f32).sum::<f32>() / 3.0;
    all.map(one).sum::<f32>() / (SIZE.0 * SIZE.1) as f32
}

/// The cubes of 3, 4 and 5 dimensions, the characters and the sound rings are in
/// the finished picture, and move with the film (with film grain off).
#[test]
fn breach_characters_and_pulse_are_drawn_and_move() {
    let mut r = offscreen();
    let mut shot = |look: &str, t: f32| {
        let p = film(&format!(
            "studio.backdrop(\"vertical\", top = [0.2, 0.2, 0.3], bottom = [0.3, 0.3, 0.4])
            studio.object(\"Ball\", shape = \"sphere\", size = 0.6, color = [0.8, 0.3, 0.2])
            studio.light(\"Sun\", at = [-4, 6, 6], look_at = [0, 0, 0], intensity = 1)
            studio.stage_camera(\"C\", at = [0, 0, 5], look_at = [0, 0, 0])
            sound \"note\" {{
              duration 3
              tone 80, for = 3, attack = 1, release = 0.5
            }}
            audio \"Music\" {{ play \"note\", at = 0 }}
            studio.film_look({look})"
        ));
        r.render_frame(&studio_killer::film::frame_at(&p, t), SIZE).unwrap()
    };
    let plain = shot("fine_light = true", 1.0);
    let mut cubes = Vec::new();
    for dims in 3..=5 {
        let look = format!("fine_light = true, breach = 0.9, breach_dims = {dims}, breach_size = 0.5");
        let (a, b) = (shot(&look, 1.0), shot(&look, 2.0));
        assert!(apart(&plain, &a) > 5.0, "{dims} is not in the picture: {}", apart(&plain, &a));
        assert!(apart(&a, &b) > 2.0, "{dims} does not turn: {}", apart(&a, &b));
        cubes.push(a);
    }
    assert!(apart(&cubes[0], &cubes[1]) > 2.0 && apart(&cubes[1], &cubes[2]) > 2.0, "all dimensions look the same");
    assert!(apart(&plain, &shot("fine_light = true, ascii = 1", 1.0)) > 10.0, "no characters");
    let mut pulse = |t| shot_pair(&mut shot, t);
    let ([quiet_off, quiet_on], [loud_off, loud_on]) = (pulse(0.0), pulse(1.5));
    let (quiet, loud) = (apart(&quiet_off, &quiet_on), apart(&loud_off, &loud_on));
    assert!(loud > 2.0 && loud > quiet * 2.0, "the sound does not move the picture: {quiet} {loud}");
}

fn shot_pair(shot: &mut dyn FnMut(&str, f32) -> Image, t: f32) -> [Image; 2] {
    ["pulse = 0", "pulse = 1"].map(|look| shot(look, t))
}

/// Bars are black and exact, contrast leaves the middle grey alone.
#[test]
fn bars_and_contrast_are_in_the_finished_picture() {
    let mut r = offscreen();
    let mut shot = |look: &str, c: f32, size: (u32, u32)| {
        let p = film(&format!(
            "studio.backdrop(\"vertical\", top = [{c}, {c}, {c}], bottom = [{c}, {c}, {c}])
            studio.stage_camera(\"C\", at = [0, 0, 5], look_at = [0, 0, 0])
            studio.film_look({look})"
        ));
        r.render_frame(&studio_killer::film::frame_at(&p, 0.0), size).unwrap()
    };
    let wide = shot("letterbox = 2", 0.8, (200, 200));
    let dark = |i: &Image, x, y| i.pixel(x, y) == [0, 0, 0];
    assert!(dark(&wide, 100, 49) && !dark(&wide, 100, 50) && !dark(&wide, 100, 149) && dark(&wide, 100, 150));
    let tall = shot("letterbox = 0.5", 0.8, (200, 200));
    assert!(dark(&tall, 49, 100) && !dark(&tall, 50, 100) && !dark(&tall, 149, 100) && dark(&tall, 150, 100));
    let mut at = |look: &str, c: f32| luma(shot(look, c, (64, 64)).pixel(32, 32));
    assert!((at("contrast = 2", 0.5) - at("contrast = 1, letterbox = 1", 0.5)).abs() < 3.0);
    assert!(at("contrast = 1.5", 0.8) > at("contrast = 1, letterbox = 1", 0.8) + 15.0);
    assert!(at("contrast = 1.5", 0.2) < at("contrast = 1, letterbox = 1", 0.2) - 15.0);
}

/// With `blur_steps` a thing that moves gets a soft edge though the camera stands still.
#[test]
fn what_moves_is_blurred_when_the_film_asks_for_steps() {
    let mut r = offscreen();
    let mut shot = |steps: u32| {
        let p = film(&format!(
            "studio.backdrop(\"vertical\", top = \"black\", bottom = \"black\")
            studio.world_light(ambient = 1, intensity = 0)
            let box = studio.object(\"Box\", shape = \"cube\", color = [1, 1, 1])
            let eye = studio.stage_camera(\"C\", at = [0, 0, 5], look_at = [0, 0, 0], shutter = 180)
            studio.film_look(blur_steps = {steps})
            clip \"go\" {{ duration 2  track position of box {{ key 0, [-30, 0, 0]  key 2, [30, 0, 0] }} }}
            movie {{ shot \"a\" {{ duration 2  camera eye  play \"go\" }} }}"
        ));
        let frames = studio_killer::film::frames_at(&p, 1.0);
        assert_eq!(frames.len(), steps as usize);
        let i = r.render_frames(&frames, SIZE).unwrap();
        // How many pixels of the middle row are neither black nor white.
        let row: Vec<f32> = (0..SIZE.0).map(|x| luma(i.pixel(x, SIZE.1 / 2))).collect();
        let most = row.iter().copied().fold(0.0, f32::max);
        row.iter().filter(|v| **v > most * 0.1 && **v < most * 0.9).count()
    };
    let (sharp, soft) = (shot(1), shot(12));
    assert!(soft > sharp + 10, "{sharp} {soft}");
}

/// A shot comes out of black and goes back into it, with its captions.
#[test]
fn shots_fade_from_and_to_black() {
    let p = film(
        "studio.backdrop(\"vertical\", top = \"white\", bottom = \"white\")
        let eye = studio.stage_camera(\"C\", at = [0, 0, 5], look_at = [0, 0, 0])
        movie { shot \"a\" { duration 4  camera eye  fade_in 1  fade_out 2  caption \"Hi\" } }",
    );
    let mut r = offscreen();
    let mut at = |t: f32| {
        let f = studio_killer::film::frame_at(&p, t);
        let shown = f.captions.first().map_or(0.0, |c| c.opacity);
        (luma(r.render_frame(&f, SIZE).unwrap().pixel(SIZE.0 / 2, 4)), shown)
    };
    let (start, half, full, late) = (at(0.0), at(0.5), at(1.5), at(3.0));
    assert!(start.0 < 2.0 && start.1 == 0.0, "{start:?}");
    assert!((half.0 - full.0 * 0.5).abs() < 3.0 && (half.1 - 0.5).abs() < 0.01, "{half:?} {full:?}");
    assert!(full.0 > 200.0 && full.1 == 1.0, "{full:?}");
    assert!((late.0 - half.0).abs() < 2.0, "{late:?}");
}
