//! Matrix/TRC transforms for the runtime's built-in ICC profiles.
//! Keep alpha outside the color transform and preserve the input precision
//! through intermediate profiles until the destination sample is written.
use super::*;
mod photo_ycc;
pub(super) mod plan;
pub(super) mod profile;
use javawc::wasm::archive_runtime::image_storage::{LINEAR8, RGB8, XYZ8};
const SRGB: i32 = 1000;
const XYZ: i32 = 1001;
const PHOTO_YCC: i32 = 1002;
const GRAY: i32 = 1003;
const LINEAR: i32 = 1004;
type Triple = [f64; 3];
type Matrix = [Triple; 3];
// D50-adapted colorants of the built-in sRGB and linear RGB profiles.
const RGB_MATRIX: Matrix = [
    [0.43585205, 0.3853302, 0.14302063],
    [0.22238159, 0.717041, 0.06059265],
    [0.013916016, 0.09713745, 0.71383667],
];
const LINEAR_MATRIX: Matrix = [
    [0.43589783, 0.38529968, 0.14300537],
    [0.22239685, 0.71699524, 0.06059265],
    [0.013900757, 0.09710693, 0.71380615],
];
const XYZ_MAX: f64 = 65535. / 32768.;
const fn inverse(m: Matrix) -> Matrix {
    let [[a, b, c], [d, e, f], [g, h, i]] = m;
    let k = 1. / (a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g));
    [
        [
            (e * i - f * h) * k,
            (c * h - b * i) * k,
            (b * f - c * e) * k,
        ],
        [
            (f * g - d * i) * k,
            (a * i - c * g) * k,
            (c * d - a * f) * k,
        ],
        [
            (d * h - e * g) * k,
            (b * g - a * h) * k,
            (a * e - b * d) * k,
        ],
    ]
}
fn multiply(m: Matrix, v: Triple) -> Triple {
    m.map(|[a, b, c]| a * v[0] + b * v[1] + c * v[2])
}
fn decode(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}
fn encode(v: f64) -> f64 {
    if v <= 0.0031308 {
        12.92 * v
    } else {
        1.055 * v.powf(1. / 2.4) - 0.055
    }
}
fn convert(src: i32, dst: i32, v: Triple) -> Triple {
    if src == dst {
        return v;
    }
    encode_xyz(dst, connect(src, dst, to_xyz(src, v)))
}

// Perceptual rendering into the v4 PhotoYCC profile maps device black
// to the ICC reference medium black point and preserves D50 white.
// Explicit XYZ inputs are already in the profile connection space.
fn connect(src: i32, dst: i32, xyz: Triple) -> Triple {
    if dst == PHOTO_YCC && matches!(src, SRGB | LINEAR | GRAY) {
        const BLACK: Triple = [0.00336, 0.0034731, 0.00287];
        const WHITE: Triple = [0.9642, 1., 0.8249];
        return std::array::from_fn(|i| xyz[i] * (1. - BLACK[i] / WHITE[i]) + BLACK[i]);
    }
    xyz
}
fn to_xyz(src: i32, v: Triple) -> Triple {
    match src {
        SRGB => multiply(RGB_MATRIX, v.map(decode)),
        PHOTO_YCC => photo_ycc::to_xyz(v),
        LINEAR => multiply(LINEAR_MATRIX, v),
        GRAY => [0.9642 * v[0], v[0], 0.8249 * v[0]],
        _ => v.map(|x| x * XYZ_MAX),
    }
}
fn encode_xyz(dst: i32, xyz: Triple) -> Triple {
    const TO_RGB: Matrix = inverse(RGB_MATRIX);
    const TO_LINEAR: Matrix = inverse(LINEAR_MATRIX);
    match dst {
        SRGB => multiply(TO_RGB, xyz).map(encode),
        PHOTO_YCC => photo_ycc::encode_xyz(xyz),
        LINEAR => multiply(TO_LINEAR, xyz),
        GRAY => [xyz[1]; 3],
        _ => xyz.map(|x| x / XYZ_MAX),
    }
    .map(|x| x.clamp(0., 1.))
}

/// ICC_ColorSpace uses unsigned 16-bit samples at both transform boundaries.
/// XYZ is encoded as unsigned 1.15. Java narrows the input through int to
/// short, so values outside the declared range wrap before conversion.
fn input_samples(src: i32, v: [f32; 3]) -> Triple {
    let scale = if src == XYZ { 32768.0 } else { 65535.0 };
    v.map(|x| ((x * scale + 0.5) as i32 as u16) as f64 / 65535.0)
}

fn output_samples(dst: i32, v: Triple) -> [f32; 3] {
    let maximum = if dst == XYZ { XYZ_MAX as f32 } else { 1.0 };
    v.map(|x| (x.clamp(0., 1.) * 65535.0).round() as f32 / 65535.0 * maximum)
}

pub(super) fn color(src: i32, dst: i32, a: f32, b: f32, c: f32) -> (f32, f32, f32) {
    let [x, y, z] = output_samples(dst, convert(src, dst, input_samples(src, [a, b, c])));
    (x, y, z)
}

pub(super) fn pixel(value: i32, kind: i32, store: i32) -> i32 {
    let [alpha, r, g, b] = value.to_be_bytes();
    let space = match kind {
        XYZ8.. => XYZ,
        LINEAR8.. => LINEAR,
        _ => SRGB,
    };
    let (src, dst) = if store != 0 {
        (SRGB, space)
    } else {
        (space, SRGB)
    };
    let [r, g, b] =
        convert(src, dst, [r, g, b].map(|v| v as f64 / 255.)).map(|x| (x * 255.).round() as u8);
    let a = if kind.wrapping_sub(RGB8) & 1 != 0 {
        alpha
    } else if store != 0 {
        0
    } else {
        255
    };
    i32::from_be_bytes([a, r, g, b])
}

#[derive(Clone, Copy)]
struct Layout {
    n: u32,
    colors: u32,
    max: [f64; 4],
    premultiplied: bool,
}
impl Layout {
    fn read<T>(
        c: &mut Caller<'_, T>,
        sizes: GuestArray,
        space: i32,
        flags: i32,
    ) -> Result<Option<Self>> {
        let colors = if space == GRAY { 1 } else { 3 };
        let n = sizes.len(&*c)?;
        if n != colors + ((flags & 1) as u32) {
            return Ok(None);
        }
        let mut max = [1.; 4];
        for i in 0..n {
            let Val::I32(bits) = sizes.get(&mut *c, i)? else {
                return Ok(None);
            };
            if !(1..=31).contains(&bits) {
                return Ok(None);
            }
            max[i as usize] = ((1u32 << bits) - 1) as f64;
        }
        Ok(Some(Self {
            n,
            colors,
            max,
            premultiplied: flags & 2 != 0,
        }))
    }
}
#[allow(clippy::too_many_arguments)]
pub(super) fn row<T>(
    mut c: Caller<'_, T>,
    input: GuestArray,
    output: GuestArray,
    src_sizes: GuestArray,
    dst_sizes: GuestArray,
    chain: GuestArray,
    src: i32,
    dst: i32,
    flags: i32,
) -> Result<i32> {
    let Some(source) = Layout::read(&mut c, src_sizes, src, flags)? else {
        return Ok(0);
    };
    let Some(target) = Layout::read(&mut c, dst_sizes, dst, flags >> 2)? else {
        return Ok(0);
    };
    let valid = |id| matches!(id, GRAY | SRGB | LINEAR | XYZ);
    if !valid(src) || !valid(dst) {
        return Ok(0);
    }
    let mut path = Vec::new();
    let mut last = src;
    for i in 0..chain.len(&c)? {
        let Val::I32(id) = chain.get(&mut c, i)? else {
            return Ok(0);
        };
        if !valid(id) {
            return Ok(0);
        }
        if id != last {
            path.push((last, id));
            last = id;
        }
    }
    if last != dst {
        path.push((last, dst));
    }
    apply(c, input, output, source, target, false, |mut rgb| {
        for &(a, b) in &path {
            rgb = convert(a, b, rgb);
        }
        Some(rgb)
    })
}

fn apply<T>(
    mut c: Caller<'_, T>,
    input: GuestArray,
    output: GuestArray,
    source: Layout,
    target: Layout,
    packed_curve: bool,
    transform: impl Fn(Triple) -> Option<Triple>,
) -> Result<i32> {
    let width = input.len(&c)? / source.n;
    if output.len(&c)? / target.n != width {
        return Ok(0);
    }
    for x in 0..width {
        let mut samples = [1.; 4];
        for i in 0..source.n {
            let Val::I32(value) = input.get(&mut c, x * source.n + i)? else {
                return Ok(0);
            };
            samples[i as usize] = value as f64 / source.max[i as usize];
        }
        let alpha = if source.n > source.colors {
            samples[source.colors as usize]
        } else {
            1.
        };
        let mut rgb = [samples[0], samples[1], samples[2]];
        if source.premultiplied && alpha > 0. {
            rgb = if packed_curve {
                // The OpenJDK 21/25 optimized 8-bit RGB matrix path uses
                // the low byte of the expanded 16-bit sample as its LUT
                // index after fixed-point alpha division.
                let a = (alpha * 255.).round() as u32;
                let fixed = a * 257 + u32::from(a >= 128);
                rgb.map(|v| {
                    let expanded = (v * 255.).round().clamp(0., 255.) as u32 * 257;
                    let straight = ((expanded << 16) / fixed).min(65535);
                    (straight & 255) as f64 / 255.
                })
            } else {
                rgb.map(|v| (v / alpha).min(1.))
            };
        }
        let Some(mut rgb) = transform(rgb) else {
            return Ok(0);
        };
        if target.premultiplied {
            // The optimized RGB transform writes an 8-bit curve result
            // before multiplying by the destination alpha.
            if packed_curve {
                rgb = rgb.map(|v| (v * 255.).round() / 255.);
            }
            rgb = rgb.map(|v| v * alpha);
        }
        for i in 0..target.n {
            let v = if i == target.colors {
                alpha
            } else {
                rgb[i as usize]
            };
            output.set(
                &mut c,
                x * target.n + i,
                Val::I32((v * target.max[i as usize]).round() as i32),
            )?;
        }
    }
    Ok(1)
}
