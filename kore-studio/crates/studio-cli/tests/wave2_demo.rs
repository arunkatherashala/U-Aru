//! The wave 2 demo (rigged walk on generated terrain, spot lamp, baked falling ball, caption, generated tone) exported to MP4
//! and decoded again: the integration smoke test of the merged branches, with the ball seen to move.

#[path = "../../studio-media/tests/readback/mod.rs"]
#[allow(dead_code)]
mod readback;

use readback::{psnr, whole};
use std::path::Path;
use std::process::Command;

#[test]
fn wave2_demo_exports_and_its_frames_decode() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/wave2_demo.killer");
    let dir = std::env::temp_dir().join(format!("kore-studio-wave2-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("demo.mp4");
    let o = Command::new(env!("CARGO_BIN_EXE_kore-studio-cli"))
        .args(["export", script.to_str().unwrap(), out.to_str().unwrap(), "--size", "320x180"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr);
    assert!(o.status.success(), "{text}");
    assert!(text.contains("300 frames, 10.00 s, with sound"), "{text}");
    let (pictures, sound) = whole(&std::fs::read(&out).unwrap());
    assert_eq!(pictures.len(), 300);
    assert!(sound.len() > 40_000 * 9, "about 10 s of sound: {}", sound.len());
    assert!(sound.iter().any(|s| s[0].abs() > 0.01), "the tone is heard");
    let spread = |rgb: &[u8]| {
        let mean = rgb.iter().map(|v| f64::from(*v)).sum::<f64>() / rgb.len() as f64;
        (rgb.iter().map(|v| (f64::from(*v) - mean).powi(2)).sum::<f64>() / rgb.len() as f64).sqrt()
    };
    for i in [0, 100, 200, 299] {
        assert!(spread(&pictures[i].rgb) > 8.0, "frame {i} has a picture");
    }
    // The walker and the ball move: later frames differ from earlier ones.
    assert!(psnr(&pictures[0].rgb, &pictures[150].rgb) < 40.0);
    assert!(psnr(&pictures[100].rgb, &pictures[200].rgb) < 40.0);
    // The ball falls and bounces (its keys come from the physics run once): bright red pixels,
    // which the walker (orange) and the ground (green) do not have.
    let red = |rgb: &[u8]| rgb.chunks_exact(3).filter(|p| p[0] > 140 && p[1] < 45 && p[2] < 45).count();
    let counts: Vec<usize> = [0, 20, 40, 60, 90, 299].iter().map(|i| red(&pictures[*i].rgb)).collect();
    println!("red pixels at frames 0, 20, 40, 60, 90, 299: {counts:?}");
    assert!(counts[1..4].iter().all(|c| *c > 100), "the ball is seen while it bounces: {counts:?}");
    assert!(counts.iter().max() != counts.iter().min(), "and it moves: {counts:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
