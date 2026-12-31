//! Phase 0 demo: parse voice commands, synthesize hero lines to WAV.
//! Run: cargo run -p killer-voice --example voice_demo [out_dir]

use killer_voice::{parse_command, synthesize_wav, VoiceProfile};

fn main() {
    for text in [
        "banana dance cheyyi mama",
        "melon flex",
        "camera zoom in",
        "movie render cheyyi",
        "score cheppu",
        "quantum ante enti",
    ] {
        println!("{text:?} -> {:?}", parse_command(text));
    }
    let out = std::env::args().nth(1).unwrap_or_else(|| "output_voice".into());
    std::fs::create_dir_all(&out).unwrap();
    for (file, line, voice) in [
        ("melon.wav", "Watermelon Fighter! Never give up!", VoiceProfile::hero()),
        ("banana.wav", "Banana Ninja! Focus!", VoiceProfile::ninja()),
        ("strawberry.wav", "Strawberry Hero! You can do it!", VoiceProfile::bright()),
        ("grapes.wav", "Grapes Hero! Yummy yummy!", VoiceProfile::cool()),
    ] {
        let wav = synthesize_wav(line, voice);
        let path = format!("{out}/{file}");
        std::fs::write(&path, &wav).unwrap();
        println!("wrote {path} ({} bytes) — {line:?}", wav.len());
    }
}
