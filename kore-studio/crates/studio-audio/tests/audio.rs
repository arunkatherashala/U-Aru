//! Files, mixing and sync, through Killer text.

use std::path::{Path, PathBuf};
use studio_audio::*;

struct Temp(PathBuf);
impl Temp {
    fn new(name: &str) -> Temp {
        let d = std::env::temp_dir().join(format!("kore-studio-audio-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        Temp(d)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn film(script: &str) -> killer_core::timeline::Timeline {
    killer_vm::run_killer_stage(script).unwrap_or_else(|e| panic!("{e}\n{script}")).timeline
}

fn span(fps: u32, frames: u64) -> Span {
    Span { fps, first: 0, frames, film: frames }
}

fn mixed(script: &str, span: Span, rate: u32) -> Vec<[f32; 2]> {
    mix(&film(script), Path::new("."), span, rate).unwrap().samples
}

// ------------------------------------------------------------------- D3 files

/// Numbers that look random and use every bit.
fn numbers(n: usize, bits: u32) -> Vec<i32> {
    let mut x = 5u64;
    (0..n)
        .map(|_| {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((x >> 32) as i32) >> (32 - bits)
        })
        .collect()
}

#[test]
fn d3_wav_is_read_exactly() {
    let d = Temp::new("wav");
    let file = d.0.join("a.wav");
    for bits in [8u16, 16, 24, 32] {
        for channels in [1u16, 2] {
            let v = numbers(2000, bits.into());
            let spec = hound::WavSpec {
                channels,
                sample_rate: 44_100,
                bits_per_sample: bits,
                sample_format: hound::SampleFormat::Int,
            };
            let mut w = hound::WavWriter::create(&file, spec).unwrap();
            v.iter().for_each(|s| w.write_sample(*s).unwrap());
            w.finalize().unwrap();
            let p = load(&file).unwrap();
            assert_eq!((p.rate, p.len()), (44_100, 2000 / channels as usize));
            for i in 0..p.len() {
                let full = f64::from(bits - 1).exp2();
                let want = |c: usize| v[if channels == 1 { i } else { i * 2 + c }] as f64 / full;
                assert_eq!(p.at(i), [want(0), want(1)], "{bits} bits");
            }
        }
    }
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let v: Vec<f32> = numbers(2000, 32).iter().map(|v| *v as f32 / 3e9).collect();
    let mut w = hound::WavWriter::create(&file, spec).unwrap();
    v.iter().for_each(|s| w.write_sample(*s).unwrap());
    w.finalize().unwrap();
    assert_eq!(load(&file).unwrap().samples, Samples::Float(v.chunks(2).map(|c| [c[0], c[1]]).collect()));
}

/// A FLAC file that stores 16-bit stereo samples without packing them.
fn flac(samples: &[[i16; 2]]) -> Vec<u8> {
    let crc = |d: &[u8], bits: u32, poly: u32| {
        d.iter().fold(0u32, |c, b| {
            (0..8).fold(c ^ (u32::from(*b) << (bits - 8)), |c, _| {
                let top = c >> (bits - 1) & 1;
                ((c << 1) ^ (top * poly)) & ((1 << bits) - 1)
            })
        })
    };
    let block = 1024u16;
    let mut o = b"fLaC\x80\0\0\x22".to_vec();
    o.extend(block.to_be_bytes());
    o.extend(block.to_be_bytes());
    o.extend([0; 6]);
    let info = 44_100u64 << 44 | 1 << 41 | 15 << 36 | samples.len() as u64;
    o.extend(info.to_be_bytes());
    o.extend([0; 16]);
    for (i, part) in samples.chunks(block as usize).enumerate() {
        assert!(i < 128);
        let mut f = vec![0xFF, 0xF8, 0x79, 0x18, i as u8];
        f.extend((part.len() as u16 - 1).to_be_bytes());
        f.push(crc(&f, 8, 0x07) as u8);
        for c in 0..2 {
            f.push(0x02);
            part.iter().for_each(|s| f.extend(s[c].to_be_bytes()));
        }
        f.extend((crc(&f, 16, 0x8005) as u16).to_be_bytes());
        o.extend(f);
    }
    o
}

#[test]
fn d3_flac_is_read_exactly() {
    let d = Temp::new("flac");
    let v: Vec<[i16; 2]> = numbers(10_000, 16).chunks(2).map(|c| [c[0] as i16, c[1] as i16]).collect();
    std::fs::write(d.0.join("a.flac"), flac(&v)).unwrap();
    let p = load(&d.0.join("a.flac")).unwrap();
    assert_eq!((p.rate, p.len()), (44_100, 5000));
    for (i, s) in v.iter().enumerate() {
        assert_eq!(p.at(i), s.map(|v| v as f64 / 32768.0));
    }
}

/// Pitch from the phase at two places, and loudness.
fn pitch(p: &Pcm, channel: usize) -> (f64, f64) {
    let part = |from: usize| {
        let (mut re, mut im) = (0.0, 0.0);
        for k in from..from + 4410 {
            let w = std::f64::consts::TAU * 1000.0 * k as f64 / p.rate as f64;
            re += p.at(k)[channel] * w.cos();
            im += p.at(k)[channel] * w.sin();
        }
        (im.atan2(re), re.hypot(im) / 2205.0)
    };
    let ((a, loud), (b, _)) = (part(4000), part(12_000));
    let turn = (b - a + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
    (1000.0 + turn / std::f64::consts::TAU / (8000.0 / p.rate as f64), loud)
}

/// `tests/data/tone.*`: half a second of a generated 1 kHz sine at 44.1 kHz,
/// left at 0.5 and right at 0.25 of full scale.
#[test]
fn d3_mp3_and_ogg_give_the_tone() {
    for (name, frame) in [("tone.mp3", 1152), ("tone.ogg", 2048)] {
        let p = load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name)).unwrap();
        assert_eq!(p.rate, 44_100);
        println!("{name}: {} samples of 22050, {:?} {:?}", p.len(), pitch(&p, 0), pitch(&p, 1));
        assert!(p.len().abs_diff(22_050) <= frame, "{name}: {}", p.len());
        for (channel, want) in [(0, 0.5), (1, 0.25)] {
            let (hz, loud) = pitch(&p, channel);
            assert!((hz - 1000.0).abs() < 1.0 && (loud - want).abs() < 0.02, "{name}: {hz} Hz {loud}");
        }
    }
}

#[test]
fn d3_broken_files_are_errors() {
    let d = Temp::new("broken");
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let mut good: Vec<(&str, Vec<u8>)> =
        ["tone.mp3", "tone.ogg"].map(|n| (n.rsplit('.').next().unwrap(), std::fs::read(data.join(n)).unwrap())).into();
    good.push(("flac", flac(&vec![[100, -100]; 3000])));
    write_wav(&d.0.join("a.wav"), 48_000, &[[7, 8]; 500]).unwrap();
    good.push(("wav", std::fs::read(d.0.join("a.wav")).unwrap()));
    for (ext, bytes) in &good {
        let file = d.0.join(format!("x.{ext}"));
        let e = load(&d.0.join(format!("none.{ext}"))).unwrap_err().to_string();
        assert!(e.contains(&format!("none.{ext}")), "{e}");
        for junk in [&b""[..], b"hello", &[0xFF; 600]] {
            std::fs::write(&file, junk).unwrap();
            assert!(load(&file).is_err(), "{ext}");
        }
        // Cut and changed files: anything but a panic.
        for seed in 1..60usize {
            let mut b = bytes.clone();
            b.truncate(b.len() * seed / 60);
            let _ = std::fs::write(&file, &b).map(|_| load(&file));
            let mut b = bytes.clone();
            for k in 0..4 {
                let at = (seed * 7919 + k * 104_729) % if seed % 2 == 0 { b.len() } else { b.len().min(120) };
                b[at] ^= (seed * 37 + k) as u8;
            }
            let _ = std::fs::write(&file, &b).map(|_| load(&file));
        }
    }
}

// ------------------------------------------------------------------ D5 mixing

/// A sound that is 1 all the time, 0.1 s long.
const ONE: &str = "sound \"one\" { duration 0.1 tone 1, wave = \"square\" }\n";

fn close(got: [f32; 2], want: [f64; 2]) {
    assert!((0..2).all(|c| (got[c] as f64 - want[c]).abs() <= 1e-6), "{got:?} {want:?}");
}

fn db(v: f64) -> f64 {
    10f64.powf(v / 20.0)
}

#[test]
fn d5_gain_pan_buses_and_master() {
    let at = |script: &str| mixed(&format!("{ONE}{script}"), span(10, 10), 48_000);
    let v = at("audio \"a\" { gain -6 pan 0.5 bus voice play \"one\", gain = -3, pan = -0.25, at = 0.2 }
                mix { voice -1 music -50 master -2 }");
    let all = db(-6.0 - 3.0 - 1.0 - 2.0);
    close(v[9_600], [0.5 * all, 0.75 * all]);
    close(v[14_399], [0.5 * all, 0.75 * all]);
    assert_eq!((v[9_599], v[14_400], v.len()), ([0.0; 2], [0.0; 2], 48_000));
    // Two tracks on two buses add up.
    let v = at("audio \"a\" { bus music play \"one\", gain = -10 }
                audio \"b\" { play \"one\", gain = -20 pan -1 }
                mix { music -6 effects -1 }");
    close(v[100], [db(-16.0) + db(-21.0), db(-16.0)]);
    let v = at("audio \"a\" { gain -120 play \"one\" }");
    assert_eq!(v[100], [0.0; 2], "-120 is silence");
    // Too loud: cut at full scale and counted.
    let t = film(&format!("{ONE}audio \"a\" {{ gain 6 play \"one\" }}"));
    let m = mix(&t, Path::new("."), span(10, 10), 48_000).unwrap();
    assert_eq!((m.samples[5], m.clipped), ([1.0; 2], 4_800));
    assert!((m.peak - db(6.0)).abs() < 1e-6);
}

#[test]
fn d5_fades_loops_and_limits() {
    let at = |script: &str| mixed(&format!("{ONE}audio \"a\" {{ play \"one\", {script} }}"), span(10, 10), 48_000);
    let v = at("loop, at = 0.1, for = 0.5, fade_in = 0.2, fade_out = 0.1");
    let (a, b) = (4_800, 28_800);
    assert_eq!((v[a - 1], v[a], v[b]), ([0.0; 2], [0.0; 2], [0.0; 2]));
    close(v[a + 2_400], [0.25; 2]);
    close(v[a + 9_600], [1.0; 2]);
    close(v[b - 1 - 1_200], [0.25; 2]);
    assert_eq!(v[b - 1], [0.0; 2]);
    // Without an end a loop goes on, and fades out where the film ends.
    let v = at("loop, fade_out = 0.5");
    close(v[23_000], [1.0; 2]);
    close(v[48_000 - 1 - 12_000], [0.5; 2]);
    let v = at("from = 0.04");
    assert_eq!((v[2_879], v[2_880]), ([1.0; 2], [0.0; 2]));
    assert!(at("from = 0.2").iter().all(|s| *s == [0.0; 2]), "nothing is left to play");

    // A loop continues at the start of the sound, not at `from`.
    let ramp = "sound \"ramp\" { duration 0.1 tone 10, wave = \"saw\", gain = -6 }
                audio \"a\" { play \"ramp\", loop, from = 0.05 }";
    let v = mixed(ramp, span(10, 10), 48_000);
    close(v[0], [0.0; 2]);
    close(v[2_400], [-db(-6.0); 2]);
}

#[test]
fn d5_sound_bound_to_a_shot() {
    let v = mixed(
        &format!(
            "{ONE}shot \"A\" {{ duration 1 }}\nshot \"B\" {{ duration 0.7 }}
             movie {{ shot \"A\" dissolve 0.3 shot \"B\" shot \"A\" }}
             audio \"a\" {{ play \"one\", shot = \"A\", at = 0.1 play \"one\", shot = \"B\", gain = -20 }}"
        ),
        span(10, 24),
        48_000,
    );
    // A starts at 0 and 1.4, B at 0.7.
    let begins: Vec<usize> = (1..v.len()).filter(|k| v[k - 1] == [0.0; 2] && v[*k] != [0.0; 2]).collect();
    assert_eq!(begins, [4_800, 33_600, 72_000]);
    close(v[33_600], [0.1; 2]);
}

// --------------------------------------------------------------------- D7 sync

#[test]
fn d7_a_tone_starts_on_the_sample_of_its_frame() {
    for rate in RATES {
        for fps in [24u32, 25, 30, 60, 7] {
            let hour = 3600 * u64::from(fps);
            for n in [0, 1, 2, 3, 10, 99, 1000, 12_345, hour - 1] {
                let want = (n as f64 * rate as f64 / fps as f64).round() as u64;
                assert_eq!(sample_of_frame(n, fps, rate), want);
                // The part of the film around frame n; the start is written as Killer would hold it.
                let first = n.saturating_sub(3);
                let part = Span { fps, first, frames: 8, film: hour };
                let script = format!(
                    "sound \"t\" {{ duration 0.05 tone 1000, wave = \"square\" }}
                     audio \"a\" {{ play \"t\", at = {n} / {fps} }}"
                );
                let v = mixed(&script, part, rate);
                assert_eq!(v.len() as u64, sample_of_frame(8, fps, rate));
                let found = v.iter().position(|s| *s != [0.0; 2]).unwrap() as u64;
                assert_eq!(found + sample_of_frame(first, fps, rate), want, "{fps} fps, {rate} Hz, frame {n}");
            }
        }
    }
}

#[test]
fn d7_shots_start_where_the_picture_changes() {
    // 400 shots with lengths that 32-bit seconds cannot hold.
    let (fps, rate) = (30u32, 48_000);
    let mut script = String::from("sound \"t\" { duration 0.01 tone 1000, wave = \"square\" }\n");
    let mut movie = String::new();
    let mut frame = 0u64;
    let mut starts = Vec::new();
    for i in 0..400u64 {
        let frames = 7 + i * 13 % 50;
        script += &format!("shot \"s{i}\" {{ duration {frames} / 30 }}\n");
        movie += &format!("shot \"s{i}\"\n");
        starts.push(frame);
        frame += frames;
    }
    script += &format!("movie {{\n{movie}}}\naudio \"a\" {{ for i in range(400) {{ play \"t\", shot = \"s\" + i }} }}");
    let t = film(&script);
    let m = mix(&t, Path::new("."), span(fps, frame), rate).unwrap();
    assert_eq!(m.samples.len() as u64, frame * 1600);
    for s in &starts {
        let at = (s * 1600) as usize;
        assert_ne!(m.samples[at], [0.0; 2], "frame {s}");
        assert!(at == 0 || m.samples[at - 1] == [0.0; 2], "frame {s}");
        // The picture of that frame, half a frame inside, is in the same shot.
        let shown = t.locate((*s as f32 + 0.5) / fps as f32).unwrap().cut;
        assert_eq!(starts[shown], *s);
    }
}

#[test]
fn d7_a_part_of_the_film_is_the_same_as_in_the_whole() {
    let script = "audio \"a\" {
        play \"explosion\", at = 0.33, pan = 0.3
        play \"wind\", loop, fade_in = 0.7, fade_out = 0.9
        play \"laser\", at = 1.234
    }";
    let whole = mixed(script, span(24, 72), 48_000);
    let part = mixed(script, Span { fps: 24, first: 20, frames: 30, film: 72 }, 48_000);
    assert!(part[..] == whole[40_000..100_000]);
}

#[test]
fn files_are_found_below_the_project_and_changed_to_the_film_rate() {
    let d = Temp::new("mix");
    std::fs::create_dir_all(d.0.join("sound")).unwrap();
    write_wav(&d.0.join("sound/a.wav"), 24_000, &[[16_384, -8_192]; 24_000]).unwrap();
    let t = film("audio \"a\" { play \"sound/a.wav\", at = 1 }");
    let v = mix(&t, &d.0, span(10, 30), 48_000).unwrap().samples;
    assert_eq!(v[47_999], [0.0; 2]);
    assert!((v[72_000][0] - 0.5).abs() < 1e-4 && (v[72_000][1] + 0.25).abs() < 1e-4);
    assert_eq!(v[96_000], [0.0; 2]);
    let e = mix(&film("audio \"a\" { play \"sound/b.wav\" }"), &d.0, span(10, 30), 48_000).unwrap_err().to_string();
    assert!(e.contains("b.wav"), "{e}");
}
