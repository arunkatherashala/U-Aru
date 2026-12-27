//! H.264 pictures from OpenH264.

use openh264::encoder::{
    Complexity, Encoder, EncoderConfig, FrameRate, IntraFramePeriod, QpRange, RateControlMode, UsageType, VuiConfig,
};
use openh264::formats::YUVSlices;
use openh264::{nal_units, OpenH264API};
use studio_render::Image;

/// Sizes that OpenH264 can write (wide or high).
pub const LARGEST: (u32, u32) = (3840, 2160);

/// One coded picture.
pub struct Picture {
    /// Parts of the picture, each after its length in 4 bytes, as MP4 wants them.
    pub data: Vec<u8>,
    /// It can be shown without earlier pictures.
    pub key: bool,
}

/// A picture in the colours of the video: brightness, then two colour planes.
pub type Planes = [Vec<u8>; 3];

/// Pictures that belong together: the first can be shown alone, the others
/// build on it.
#[derive(Default)]
pub struct Group {
    pub pictures: Vec<Picture>,
    /// Stream settings (SPS and PPS), the same for every group of a film.
    pub sps: Vec<u8>,
    pub pps: Vec<u8>,
}

/// Lower numbers are finer; OpenH264 takes 0 to 51. The usual quality of 92
/// gives 24, where more bits hardly show; above it every step is one finer.
fn quantizer(quality: u8) -> u8 {
    match quality.clamp(1, 100) {
        q @ 93.. => 116 - q,
        q => 51 - (u32::from(q) * 27 / 92) as u8,
    }
}

pub fn planes(image: &Image) -> Planes {
    let (w, h) = (image.width as usize, image.height as usize);
    let mut out = [vec![0; w * h], vec![0; w * h / 4], vec![0; w * h / 4]];
    to_yuv(&image.rgb, w, &mut out);
    out
}

/// Codes one group with an encoder of its own. The result depends on nothing
/// but the arguments, so groups can be coded at the same time.
pub fn encode_group(frames: &[Planes], size: (u32, u32), fps: u32, quality: u8) -> Result<Group, String> {
    let q = quantizer(quality);
    let config = EncoderConfig::new()
        // The same quality for every picture: no limit on the bit rate, and
        // no picture is ever left out.
        .rate_control_mode(RateControlMode::Bufferbased)
        .qp(QpRange::new(q, q))
        .bitrate(openh264::encoder::BitRate::from_bps(100_000_000))
        .skip_frames(false)
        .max_frame_rate(FrameRate::from_hz(fps as f32))
        // Only the first picture of a group stands alone.
        .intra_frame_period(IntraFramePeriod::from_num_frames(0))
        .scene_change_detect(false)
        .usage_type(UsageType::CameraVideoRealTime)
        // The slower settings save about 2 % of the size.
        .complexity(Complexity::Low)
        .adaptive_quantization(false)
        .background_detection(false)
        .num_threads(1)
        .vui(VuiConfig::bt709());
    let mut encoder = Encoder::with_api_config(OpenH264API::from_source(), config).map_err(|e| e.to_string())?;
    let (w, h) = (size.0 as usize, size.1 as usize);
    let mut out = Group::default();
    for [y, u, v] in frames {
        let source = YUVSlices::new((y, u, v), (w, h), (w, w / 2, w / 2));
        let stream = encoder.encode(&source).map_err(|e| e.to_string())?.to_vec();
        let picture = split(&stream, &mut out)?;
        out.pictures.push(picture);
    }
    if out.sps.len() < 4 || out.pps.is_empty() || !out.pictures.first().is_some_and(|p| p.key) {
        return Err("OpenH264 gave no picture to start with".into());
    }
    Ok(out)
}

/// Takes the settings out of a coded picture and puts lengths before its parts.
fn split(stream: &[u8], group: &mut Group) -> Result<Picture, String> {
    let mut out = Picture { data: Vec::with_capacity(stream.len() + 16), key: false };
    for part in nal_units(stream) {
        // A start code is "00 00 01", with a zero before it or not.
        let part = part.strip_prefix(&[0, 0, 0, 1]).or(part.strip_prefix(&[0, 0, 1])).unwrap_or(part);
        let Some(first) = part.first() else { continue };
        let settings = match first & 31 {
            7 => &mut group.sps,
            8 => &mut group.pps,
            kind => {
                out.key |= kind == 5;
                out.data.extend((part.len() as u32).to_be_bytes());
                out.data.extend(part);
                continue;
            }
        };
        if settings.is_empty() {
            settings.extend(part);
        } else if settings != part {
            return Err("the settings of the video changed in the middle".into());
        }
    }
    if out.data.is_empty() {
        return Err("OpenH264 left out a picture".into());
    }
    Ok(out)
}

/// RGB to BT.709 with 16 to 235 for brightness; colour at half size. Whole
/// numbers only, so it gives the same everywhere.
fn to_yuv(rgb: &[u8], w: usize, [y, u, v]: &mut [Vec<u8>; 3]) {
    // Factors times 65536; each row adds up to 219 or 0 of 255.
    for (o, p) in y.iter_mut().zip(rgb.chunks_exact(3)) {
        let [r, g, b] = [p[0], p[1], p[2]].map(i32::from);
        *o = ((11_966 * r + 40_254 * g + 4_064 * b + (16 << 16) + (1 << 15)) >> 16) as u8;
    }
    for (row, two) in rgb.chunks_exact(w * 6).enumerate() {
        let (top, below) = two.split_at(w * 3);
        for x in 0..w / 2 {
            let sum = |c: usize| {
                let i = x * 6 + c;
                i32::from(top[i]) + i32::from(top[i + 3]) + i32::from(below[i]) + i32::from(below[i + 3])
            };
            let [r, g, b] = [sum(0), sum(1), sum(2)];
            let half = (128 << 18) + (1 << 17);
            u[row * w / 2 + x] = ((-6_596 * r - 22_189 * g + 28_785 * b + half) >> 18).clamp(16, 240) as u8;
            v[row * w / 2 + x] = ((28_785 * r - 26_145 * g - 2_640 * b + half) >> 18).clamp(16, 240) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_follow_bt709() {
        let color = |rgb: [u8; 3]| {
            let mut planes = [vec![0; 4], vec![0; 1], vec![0; 1]];
            to_yuv(&rgb.repeat(4), 2, &mut planes);
            [planes[0][3], planes[1][0], planes[2][0]]
        };
        for rgb in [[0, 0, 0], [255, 255, 255], [255, 0, 0], [0, 255, 0], [0, 0, 255], [12, 130, 201]] {
            let [r, g, b] = rgb.map(|v| f64::from(v) / 255.0);
            let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            let want = [16.0 + 219.0 * y, 128.0 + 224.0 * (b - y) / 1.8556, 128.0 + 224.0 * (r - y) / 1.5748];
            let got = color(rgb);
            for (g, w) in got.iter().zip(want) {
                assert!((f64::from(*g) - w).abs() <= 0.6, "{rgb:?}: {got:?} {want:?}");
            }
        }
    }

    #[test]
    fn quality_maps_to_the_quantizer() {
        assert_eq!([1, 50, 92, 93, 100].map(quantizer), [51, 37, 24, 23, 16]);
    }
}
