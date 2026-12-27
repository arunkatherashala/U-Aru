//! MP4 files read back by other people's code: `mp4parse` (the parser of
//! Firefox) for the structure, the OpenH264 decoder and `ruaac` for the
//! content, and `symphonia` for the sound track as a whole.

mod readback;

use mp4parse::unstable::{create_sample_table, CheckedInteger};
use mp4parse::{AudioCodecSpecific, SampleEntry, TrackType, VideoCodecSpecific};
use readback::{compare, pictures, pieces, psnr};
use std::io::Cursor;
use studio_media::mp4::{AudioSettings, Mp4Error, Mp4Writer};
use studio_render::Image;

const SIZE: (u32, u32) = (176, 98); // not a multiple of 16: the decoder must crop

fn frame(n: u32) -> Image {
    let (width, height) = SIZE;
    let mut rgb = Vec::new();
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            let ball = (x - 20 - 4 * n as i32).pow(2) + (y - 45).pow(2) < 300;
            rgb.extend(if ball { [230, 120, 40] } else { [(x + 40) as u8, (y * 2) as u8, 110] });
        }
    }
    Image { width, height, rgb }
}

/// A tone that changes its loudness, and clicks: something with a clear place in time.
fn sound(n: usize, rate: u32) -> Vec<[f32; 2]> {
    (0..n)
        .map(|k| {
            let t = k as f64 / rate as f64;
            let tone = (t * 700.0 * std::f64::consts::TAU).sin() * (0.3 + 0.2 * (t * 17.0).sin());
            let ping = (t % 0.25) * 60.0;
            let click = (-ping).exp() * (t * 3100.0 * std::f64::consts::TAU).cos() * 0.3;
            [(tone + click) as f32, (tone * 0.5 - click) as f32]
        })
        .collect()
}

fn write(frames: u32, fps: u32, audio: Option<(u32, &[[f32; 2]])>) -> Vec<u8> {
    let settings = audio.map(|(rate, _)| AudioSettings::new(rate));
    let mut w = Mp4Writer::new(Cursor::new(Vec::new()), SIZE, fps, 92, settings).unwrap();
    let start =
        |f: u32| audio.map_or(0, |(rate, _)| (f as usize * rate as usize * 2 + fps as usize) / (2 * fps as usize));
    for f in 0..frames {
        w.push(&frame(f), audio.map_or(&[], |(_, s)| &s[start(f)..start(f + 1)])).unwrap();
    }
    w.finish().unwrap().into_inner()
}

#[test]
fn d9_structure_pictures_and_sound() {
    for (fps, rate, frames) in [(30u32, 48_000u32, 45u32), (24, 44_100, 40), (7, 44_100, 11)] {
        let count = (frames as usize * rate as usize * 2 + fps as usize) / (2 * fps as usize);
        let pcm = sound(count, rate);
        let file = write(frames, fps, Some((rate, &pcm)));
        let m = mp4parse::read_mp4(&mut Cursor::new(&file)).unwrap();
        assert_eq!(m.tracks.len(), 2);
        let film = m.timescale.unwrap().0;
        assert_eq!(film, u64::from(fps) * 1000);

        // Pictures: exact length, size, a key at the start and every second.
        let v = m.tracks.iter().find(|t| t.track_type == TrackType::Video).unwrap();
        assert_eq!(v.timescale.unwrap().0, film);
        assert_eq!(v.duration.unwrap().0, u64::from(frames) * 1000);
        assert_eq!(v.edited_duration.unwrap().0, u64::from(frames) * 1000);
        assert_eq!(v.media_time.unwrap().0, 0);
        let head = v.tkhd.as_ref().unwrap();
        assert_eq!((head.width >> 16, head.height >> 16), SIZE);
        let table = create_sample_table(v, CheckedInteger(0)).unwrap();
        assert_eq!(table.len(), frames as usize);
        for (i, s) in table.iter().enumerate() {
            assert_eq!(s.start_composition.0, i as i64 * 1000);
            assert_eq!(s.sync, (i as u32).is_multiple_of(fps), "picture {i}");
        }
        let SampleEntry::Video(entry) = &v.stsd.as_ref().unwrap().descriptions[0] else { panic!() };
        assert_eq!((u32::from(entry.width), u32::from(entry.height)), SIZE);
        let VideoCodecSpecific::AVCConfig(settings) = &entry.codec_specific else { panic!() };
        let shown = pictures(settings, &pieces(&file, &table));
        for (i, p) in shown.iter().enumerate() {
            assert_eq!((p.width, p.height), SIZE);
            let quality = psnr(&p.rgb, &frame(i as u32).rgb);
            assert!(quality >= 32.0, "picture {i}: {quality:.1} dB");
        }

        // Sound: exact length after the run-in, and no shift.
        let a = m.tracks.iter().find(|t| t.track_type == TrackType::Audio).unwrap();
        assert_eq!(a.timescale.unwrap().0, u64::from(rate));
        let skip = a.media_time.unwrap().0;
        assert_eq!(a.edited_duration.unwrap().0, u64::from(frames) * 1000);
        assert_eq!(a.duration.unwrap().0 - skip, count as u64);
        let SampleEntry::Audio(entry) = &a.stsd.as_ref().unwrap().descriptions[0] else { panic!() };
        assert_eq!((entry.channelcount, entry.samplerate as u32), (2, rate));
        let AudioCodecSpecific::ES_Descriptor(es) = &entry.codec_specific else { panic!() };
        assert_eq!(
            (es.audio_object_type, es.audio_sample_rate, es.audio_channel_count),
            (Some(2), Some(rate), Some(2))
        );
        let config = ruaac::AudioSpecificConfig::parse(&es.decoder_specific_data).unwrap();
        let mut d = ruaac::AacDecoder::new(&config).unwrap();
        let mut heard = Vec::new();
        let table = create_sample_table(a, CheckedInteger(0)).unwrap();
        for p in pieces(&file, &table) {
            let mut pcm = [0.0f32; 2048];
            d.decode(&p, &mut pcm).unwrap();
            heard.extend((0..1024).map(|k| [pcm[k], pcm[1024 + k]]));
        }
        assert_eq!(table.last().unwrap().end_composition.0 as u64, skip + count as u64);
        let (shift, error) = compare(&heard[skip as usize..], &pcm);
        println!("{fps} fps, {rate} Hz: shift {shift}, error {error:.1} dB, {} bytes", file.len());
        assert_eq!(shift, 0);
        assert!(error <= -20.0, "{error}");
    }
}

#[test]
fn d9_the_sound_track_opens_as_a_sound_file() {
    let pcm = sound(72_000, 48_000);
    let path = std::env::temp_dir().join(format!("kore-studio-media-{}.mp4", std::process::id()));
    std::fs::write(&path, write(45, 30, Some((48_000, &pcm)))).unwrap();
    let p = studio_audio::load(&path);
    let _ = std::fs::remove_file(&path);
    let p = p.unwrap();
    assert_eq!(p.len(), pcm.len());
    let got: Vec<[f32; 2]> = (0..p.len()).map(|k| p.at(k).map(|v| v as f32)).collect();
    let padded: Vec<[f32; 2]> = [got, vec![[0.0; 2]; 200]].concat();
    let (shift, error) = compare(&padded, &pcm);
    assert_eq!(shift, 0, "{error}");
    assert!(error <= -20.0);
}

#[test]
fn d6_the_same_film_gives_the_same_bytes() {
    let pcm = sound(24_000, 48_000);
    let a = write(15, 30, Some((48_000, &pcm)));
    assert!(a == write(15, 30, Some((48_000, &pcm))));
    // Many seconds, coded at the same time in changing order.
    let pcm = sound(48_000 * 12, 48_000);
    let a = write(12 * 6, 6, Some((48_000, &pcm)));
    assert!((0..4).all(|_| a == write(12 * 6, 6, Some((48_000, &pcm)))));
}

#[test]
fn a_film_without_sound_and_wrong_input() {
    let file = write(5, 25, None);
    let m = mp4parse::read_mp4(&mut Cursor::new(&file)).unwrap();
    assert_eq!((m.tracks.len(), m.tracks[0].track_type == TrackType::Video), (1, true));
    let new = |size, fps| Mp4Writer::new(Cursor::new(Vec::new()), size, fps, 90, None);
    assert!(matches!(new((161, 90), 24), Err(Mp4Error::Size(161, 90))));
    assert!(matches!(new((4096, 2160), 24), Err(Mp4Error::Size(..))));
    assert!(matches!(new((160, 90), 0), Err(Mp4Error::FrameRate(0))));
    assert!(matches!(new((160, 90), 24).unwrap().push(&frame(0), &[]), Err(Mp4Error::PictureSize(..))));
    assert!(matches!(new((160, 90), 24).unwrap().finish(), Err(Mp4Error::NoFrames)));
}

#[test]
fn quality_decides_the_size() {
    let size = |quality| {
        let mut w = Mp4Writer::new(Cursor::new(Vec::new()), SIZE, 30, quality, None).unwrap();
        (0..60).for_each(|f| w.push(&frame(f), &[]).unwrap());
        w.finish().unwrap().into_inner().len()
    };
    let sizes = [30, 60, 80, 92, 100].map(size);
    println!("sizes {sizes:?}");
    assert!(sizes.windows(2).all(|w| w[1] > w[0]), "{sizes:?}");
}
