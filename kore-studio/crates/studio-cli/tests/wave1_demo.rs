//! The wave 1 demo (skeleton walk, spot lamp, particles, caption, generated tone) exported to MP4
//! and decoded again: the integration smoke test of the merged branches.

#[path = "../../studio-media/tests/readback/mod.rs"]
#[allow(dead_code)]
mod readback;

use readback::{psnr, whole};
use std::path::Path;
use std::process::Command;

#[test]
fn wave1_demo_exports_and_its_frames_decode() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/wave1_demo.killer");
    let dir = std::env::temp_dir().join(format!("kore-studio-wave1-{}", std::process::id()));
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
    // The walker moves, the fire flickers: later frames differ from earlier ones.
    assert!(psnr(&pictures[0].rgb, &pictures[150].rgb) < 40.0);
    assert!(psnr(&pictures[100].rgb, &pictures[200].rgb) < 40.0);
    let _ = std::fs::remove_dir_all(&dir);
}
