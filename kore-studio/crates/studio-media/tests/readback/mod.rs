//! Reads MP4 files back with other people's code. Also used by the tests of
//! studio-cli.

use mp4parse::unstable::{create_sample_table, CheckedInteger, Indice};
use mp4parse::{AudioCodecSpecific, SampleEntry, TrackType, VideoCodecSpecific};
use openh264::formats::YUVSource;
use std::io::Cursor;
use studio_render::Image;

pub fn pieces(file: &[u8], table: &[Indice]) -> Vec<Vec<u8>> {
    table.iter().map(|i| file[i.start_offset.0 as usize..i.end_offset.0 as usize].to_vec()).collect()
}

/// Decoded pictures as BT.709 RGB.
pub fn pictures(settings: &[u8], coded: &[Vec<u8>]) -> Vec<Image> {
    let mut d = openh264::decoder::Decoder::new().unwrap();
    // avcC: SPS after 6 bytes and a length, then a count, a length and the PPS.
    let word = |at: usize| u16::from_be_bytes([settings[at], settings[at + 1]]) as usize;
    let sps = &settings[8..8 + word(6)];
    let pps_at = 8 + sps.len() + 1;
    let pps = &settings[pps_at + 2..pps_at + 2 + word(pps_at)];
    let mut head: Vec<u8> = [&[0, 0, 0, 1], sps, &[0, 0, 0, 1], pps].concat();
    let mut out = Vec::new();
    for c in coded {
        let mut stream = std::mem::take(&mut head);
        let mut rest = &c[..];
        while !rest.is_empty() {
            let n = u32::from_be_bytes(rest[..4].try_into().unwrap()) as usize;
            stream.extend([0, 0, 0, 1]);
            stream.extend(&rest[4..4 + n]);
            rest = &rest[4 + n..];
        }
        let yuv = d.decode(&stream).unwrap().expect("one picture per piece");
        let (w, h) = yuv.dimensions();
        let (sy, su, sv) = yuv.strides();
        let mut rgb = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            for x in 0..w {
                let luma = (f64::from(yuv.y()[y * sy + x]) - 16.0) * 255.0 / 219.0;
                let u = (f64::from(yuv.u()[y / 2 * su + x / 2]) - 128.0) * 255.0 / 224.0;
                let v = (f64::from(yuv.v()[y / 2 * sv + x / 2]) - 128.0) * 255.0 / 224.0;
                rgb.extend(
                    [luma + 1.5748 * v, luma - 0.1873 * u - 0.4681 * v, luma + 1.8556 * u].map(|c| c.round() as u8),
                );
            }
        }
        out.push(Image { width: w as u32, height: h as u32, rgb });
    }
    out
}

pub fn psnr(a: &[u8], b: &[u8]) -> f64 {
    let sum: f64 = a.iter().zip(b).map(|(x, y)| (*x as f64 - *y as f64).powi(2)).sum();
    10.0 * (255.0f64.powi(2) / (sum / a.len() as f64)).log10()
}

/// The shift with the best agreement, and the error there in decibels of the sound.
pub fn compare(got: &[[f32; 2]], want: &[[f32; 2]]) -> (i64, f64) {
    let error = |shift: i64| {
        let (mut e, mut p) = (0.0f64, 0.0f64);
        for k in 100..want.len() as i64 - 100 {
            let g = got[(k + shift) as usize];
            for c in 0..2 {
                e += f64::from(g[c] - want[k as usize][c]).powi(2);
                p += f64::from(want[k as usize][c]).powi(2);
            }
        }
        10.0 * (e / p).log10()
    };
    (-60..=60).map(|s| (s, error(s))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap()
}

/// All pictures, and the sound as the file says it is heard.
#[allow(dead_code)]
pub fn whole(file: &[u8]) -> (Vec<Image>, Vec<[f32; 2]>) {
    let m = mp4parse::read_mp4(&mut Cursor::new(file)).unwrap();
    let (mut images, mut sound) = (Vec::new(), Vec::new());
    for t in m.tracks.iter() {
        let coded = pieces(file, &create_sample_table(t, CheckedInteger(0)).unwrap());
        match (&t.track_type, &t.stsd.as_ref().unwrap().descriptions[0]) {
            (TrackType::Video, SampleEntry::Video(e)) => {
                let VideoCodecSpecific::AVCConfig(settings) = &e.codec_specific else { panic!() };
                images = pictures(settings, &coded);
            }
            (_, SampleEntry::Audio(e)) => {
                let AudioCodecSpecific::ES_Descriptor(es) = &e.codec_specific else { panic!() };
                let config = ruaac::AudioSpecificConfig::parse(&es.decoder_specific_data).unwrap();
                let mut d = ruaac::AacDecoder::new(&config).unwrap();
                for p in coded {
                    let mut pcm = [0.0f32; 2048];
                    d.decode(&p, &mut pcm).unwrap();
                    sound.extend((0..1024).map(|k| [pcm[k], pcm[1024 + k]]));
                }
                sound.drain(..t.media_time.unwrap().0 as usize);
            }
            _ => panic!("unknown track"),
        }
    }
    (images, sound)
}
