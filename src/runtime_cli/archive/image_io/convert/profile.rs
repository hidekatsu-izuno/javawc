//! Matrix and tone response curves for profiles supplied by the application.
//! All tag slices borrow the WasmGC array for the duration of one host call.
use super::*;

fn sample(table: &[u8], i: usize) -> f64 {
    u16::from_be_bytes([table[2 * i], table[2 * i + 1]]) as f64
}

fn curve(data: &[u8], x: f64, reverse: bool) -> Option<f64> {
    if !data.starts_with(b"curv") {
        return None;
    }
    let n = u32::from_be_bytes(data.get(8..12)?.try_into().ok()?) as usize;
    let table = data.get(12..)?.get(..n.checked_mul(2)?)?;
    let x = x.clamp(0., 1.);
    match n {
        0 => Some(x),
        1 => {
            let gamma = sample(table, 0) / 256.;
            if gamma == 0. {
                return None;
            }
            Some(x.powf(if reverse { 1. / gamma } else { gamma }))
        }
        _ if !reverse => {
            let pos = x * (n - 1) as f64;
            let i = (pos as usize).min(n - 2);
            let a = sample(table, i);
            Some((a + (sample(table, i + 1) - a) * (pos - i as f64)) / 65535.)
        }
        _ => {
            // Invert a monotone sampled curve by bracketing the output and
            // interpolating the two adjacent input positions.
            let y = x * 65535.;
            if y <= sample(table, 0) {
                return Some(0.);
            }
            if y >= sample(table, n - 1) {
                return Some(1.);
            }
            let (mut low, mut high) = (0, n - 1);
            while high - low > 1 {
                let mid = (low + high) / 2;
                if sample(table, mid) < y {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            let a = sample(table, low);
            Some((low as f64 + (y - a) / (sample(table, high) - a)) / (n - 1) as f64)
        }
    }
}

// A scalar call borrows the WasmGC data. A row plan owns only the curves
// and matrix it needs, so the same arithmetic serves both call paths.
pub(super) enum Profile<B> {
    Gray(B),
    Rgb { matrix: Matrix, curves: [B; 3] },
}

impl<'a> Profile<&'a [u8]> {
    pub(super) fn parse(data: &'a [u8], id: i32) -> Option<Self> {
        let tags = icc::directory(data)?;
        let get = |key: &[u8; 4]| tags.iter().find(|(k, _)| k == key).map(|(_, body)| *body);
        if id == GRAY {
            return Some(Self::Gray(get(b"kTRC")?));
        }
        let mut matrix = [[0.; 3]; 3];
        for (j, key) in [b"rXYZ", b"gXYZ", b"bXYZ"].into_iter().enumerate() {
            let column = get(key)?;
            for (i, row) in matrix.iter_mut().enumerate() {
                let offset = 8 + 4 * i;
                row[j] = i32::from_be_bytes(column.get(offset..offset + 4)?.try_into().ok()?)
                    as f64
                    / 65536.;
            }
        }
        Some(Self::Rgb {
            matrix,
            curves: [get(b"rTRC")?, get(b"gTRC")?, get(b"bTRC")?],
        })
    }

    pub(super) fn owned(self) -> Profile<Vec<u8>> {
        match self {
            Self::Gray(trc) => Profile::Gray(trc.to_vec()),
            Self::Rgb { matrix, curves } => Profile::Rgb {
                matrix,
                curves: curves.map(<[u8]>::to_vec),
            },
        }
    }
}
impl<B: AsRef<[u8]>> Profile<B> {
    pub(super) fn to_xyz(&self, v: Triple) -> Option<Triple> {
        match self {
            Self::Gray(trc) => {
                let y = curve(trc.as_ref(), v[0], false)?;
                Some([0.9642 * y, y, 0.8249 * y])
            }
            Self::Rgb { matrix, curves } => {
                let mut rgb = v;
                for i in 0..3 {
                    rgb[i] = curve(curves[i].as_ref(), rgb[i], false)?;
                }
                Some(multiply(*matrix, rgb))
            }
        }
    }
    pub(super) fn encode_xyz(&self, xyz: Triple) -> Option<Triple> {
        match self {
            Self::Gray(trc) => Some([curve(trc.as_ref(), xyz[1], true)?; 3]),
            Self::Rgb { matrix, curves } => {
                let inv = inverse(*matrix);
                if !inv.iter().flatten().all(|x| x.is_finite()) {
                    return None;
                }
                let mut rgb = multiply(inv, xyz);
                for i in 0..3 {
                    rgb[i] = curve(curves[i].as_ref(), rgb[i], true)?;
                }
                Some(rgb)
            }
        }
    }
}

fn transform(data: &[u8], src: i32, dst: i32, reverse: bool, v: Triple) -> Option<Triple> {
    let id = if reverse { dst } else { src };
    if matches!(id, XYZ | PHOTO_YCC) {
        return Some(convert(src, dst, v));
    }
    let profile = Profile::parse(data, id)?;
    if reverse {
        // ComponentColorModel has already computed the 16-bit luminance.
        let xyz = if src == GRAY {
            [0., v[0], 0.]
        } else {
            to_xyz(src, v)
        };
        profile.encode_xyz(xyz)
    } else {
        Some(encode_xyz(dst, profile.to_xyz(v)?))
    }
}
#[allow(clippy::too_many_arguments)]
pub(in crate::runtime_cli::archive::image_io) fn color<T>(
    mut caller: Caller<'_, T>,
    profile: Option<GuestArray>,
    src: i32,
    dst: i32,
    reverse: i32,
    a: f32,
    b: f32,
    c: f32,
) -> Result<(f32, f32, f32, i32)> {
    let Some(profile) = profile else {
        let (x, y, z) = super::color(src, dst, a, b, c);
        return Ok((x, y, z, 1));
    };
    let len = profile.len(&caller)? as usize;
    let v = input_samples(src, [a, b, c]);
    let result = profile.with_i8_range(&mut caller, 0, len, |bytes| {
        transform(bytes, src, dst, reverse != 0, v)
    })?;
    let Some(values) = result else {
        return Ok((0., 0., 0., 0));
    };
    let [x, y, z] = output_samples(dst, values);
    Ok((x, y, z, 1))
}
