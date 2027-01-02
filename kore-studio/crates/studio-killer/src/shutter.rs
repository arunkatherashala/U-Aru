//! Where the film camera was when the shutter opened, for motion blur.

use studio_core::animation::{self, Frame};
use studio_core::{NodeKind, Project};

pub(crate) fn open(project: &Project, t: f32, frame: &mut Frame) {
    let timeline = project.timeline();
    let (found, settings) = (timeline.locate(t), project.settings());
    let look = &settings.look;
    // Effects that move by the number of the picture also do so without shots.
    let moving = [look.breach, look.ascii, look.pulse].iter().any(|v| *v > 0.0);
    if moving || (look.grain > 0.0 && found.is_some()) {
        let number = (t * settings.fps as f32).round().max(0.0) as u32;
        frame.first.shown.frame = number;
        if let Some((p, _)) = &mut frame.second {
            p.shown.frame = number;
        }
    }
    let Some(moment) = found else { return };
    let before = |p: &mut Project, cut: usize, local: f32| {
        let Some((id, camera)) = p.render_camera() else { return };
        if camera.lens.shutter <= 0.0 {
            return;
        }
        let Some(shot) = timeline.cuts.get(cut).and_then(|c| timeline.shots.get(&c.shot)) else { return };
        let open = camera.lens.shutter / 360.0 / project.settings().fps as f32;
        let posed = animation::pose(project, shot, (local - open).max(0.0));
        if let Some(NodeKind::Camera(c)) = posed.scene().get(id).map(|n| n.kind) {
            p.shown.camera_before = Some((posed.scene().world(id), c));
        }
    };
    before(&mut frame.first, moment.cut, moment.local);
    if let (Some((p, _)), Some((cut, local, _))) = (&mut frame.second, moment.next) {
        before(p, cut, local);
    }
}
