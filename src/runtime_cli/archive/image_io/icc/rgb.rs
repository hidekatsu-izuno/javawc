//! ICC.1:2022 matrix/TRC input profiles. Both matrices use the same XYZ
//! connection space. Derive the destination from the bundled sRGB profile.
use super::{Entry, PROFILES, directory, word};

type Matrix = [[f32; 3]; 3];
type Curves = [[f32; 256]; 3];

pub(in crate::runtime_cli::archive::image_io) enum Transform {
    Linear,
    Independent(Box<[[u8; 256]; 3]>),
    Matrix(Matrix, Box<Curves>),
}

fn fixed(data: &[u8], offset: usize) -> Option<f32> {
    Some(i32::from_be_bytes(data.get(offset..offset + 4)?.try_into().ok()?) as f32 / 65536.)
}

fn curve(data: &[u8]) -> Option<[f32; 256]> {
    let mut table = [0.; 256];
    match data.get(..4)? {
        b"curv" => {
            let n = word(data, 8)?;
            let values = data.get(12..)?.get(..n.checked_mul(2)?)?;
            let value = |i: usize| u16::from_be_bytes([values[i * 2], values[i * 2 + 1]]) as f32;
            for (i, sample) in table.iter_mut().enumerate() {
                let x = i as f32 / 255.;
                *sample = match n {
                    0 => x,
                    1 => x.powf(value(0) / 256.),
                    _ => {
                        let pos = i * (n - 1);
                        let lo = pos / 255;
                        let a = value(lo);
                        let b = value((lo + 1).min(n - 1));
                        (a + (b - a) * ((pos % 255) as f32 / 255.)) / 65535.
                    }
                };
            }
        }
        b"para" => {
            let typ = u16::from_be_bytes(data.get(8..10)?.try_into().ok()?) as usize;
            let count = *[1, 3, 4, 5, 7].get(typ)?;
            let mut params = [0., 1., 0., 0., 0., 0., 0.];
            for (i, slot) in params[..count].iter_mut().enumerate() {
                *slot = fixed(data, 12 + 4 * i)?;
            }
            let [g, a, b, c, d, e, f] = params;
            if g <= 0. || (typ < 3 && a == 0.) {
                return None;
            }
            for (i, sample) in table.iter_mut().enumerate() {
                let x = i as f32 / 255.;
                *sample = if typ < 3 {
                    (a * x + b).max(0.).powf(g) + c
                } else if x >= d {
                    (a * x + b).powf(g) + e
                } else {
                    c * x + f
                };
                if !sample.is_finite() {
                    return None;
                }
            }
        }
        _ => return None,
    }
    Some(table)
}

fn tag<'a>(tags: &[Entry<'a>], name: &[u8; 4]) -> Option<&'a [u8]> {
    tags.iter().find(|(sig, _)| sig == name).map(|v| v.1)
}

fn primaries(tags: &[Entry<'_>]) -> Option<Matrix> {
    let xyz = |name| {
        let v = tag(tags, name)?;
        if !v.starts_with(b"XYZ ") {
            return None;
        }
        Some([fixed(v, 8)?, fixed(v, 12)?, fixed(v, 16)?])
    };
    Some([xyz(b"rXYZ")?, xyz(b"gXYZ")?, xyz(b"bXYZ")?])
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn inverse_rows([r, g, b]: Matrix) -> Option<Matrix> {
    let cross =
        |[x, y, z]: [f32; 3], [u, v, w]: [f32; 3]| [y * w - z * v, z * u - x * w, x * v - y * u];
    let det = dot(r, cross(g, b));
    if det.abs() < 1e-8 {
        return None;
    }
    Some([cross(g, b), cross(b, r), cross(r, g)].map(|row| row.map(|v| v / det)))
}

fn encode(x: f32) -> u8 {
    (skia_rs::core::linear_to_srgb(x.clamp(0., 1.)) * 255.).round() as u8
}

impl Transform {
    pub(in crate::runtime_cli::archive::image_io) fn from_profile(data: &[u8]) -> Option<Self> {
        // Common profiles need neither curve resampling nor a heap table.
        if data == PROFILES[0] {
            return None;
        }
        if data == PROFILES[4] {
            return Some(Self::Linear);
        }
        if data.get(16..24)? != b"RGB XYZ " {
            return None;
        }
        let tags = directory(data)?;
        // LUT-based profiles can carry fallback matrix tags. Their A-to-B
        // table has priority and cannot be replaced by the fallback matrix.
        if tags
            .iter()
            .any(|(sig, _)| matches!(&sig[..3], b"A2B" | b"D2B"))
        {
            return None;
        }
        let source = primaries(&tags)?;
        static DEST: std::sync::LazyLock<Matrix> = std::sync::LazyLock::new(|| {
            primaries(&directory(PROFILES[0]).expect("sRGB directory")).expect("sRGB primaries")
        });
        let channels = [
            curve(tag(&tags, b"rTRC")?)?,
            curve(tag(&tags, b"gTRC")?)?,
            curve(tag(&tags, b"bTRC")?)?,
        ];
        // The JDK's linear RGB and sRGB colorants differ by a few fixed-point
        // units. Use the byte lookup path for these equivalent primaries.
        if source
            .iter()
            .flatten()
            .zip(DEST.iter().flatten())
            .all(|(a, b)| (a - b).abs() <= 4. / 65536.)
        {
            let tables = channels.map(|c| c.map(encode));
            if tables
                .iter()
                .all(|c| c.iter().enumerate().all(|(i, &v)| i == usize::from(v)))
            {
                return None;
            }
            Some(Self::Independent(Box::new(tables)))
        } else {
            let rows = inverse_rows(*DEST)?.map(|row| source.map(|column| dot(row, column)));
            Some(Self::Matrix(rows, Box::new(channels)))
        }
    }

    pub(in crate::runtime_cli::archive::image_io) fn apply(&self, bytes: &mut [u8]) {
        match self {
            Self::Linear => {
                static TABLE: std::sync::LazyLock<[u8; 256]> =
                    std::sync::LazyLock::new(|| std::array::from_fn(|i| encode(i as f32 / 255.)));
                let table = &*TABLE;
                for sample in bytes {
                    *sample = table[usize::from(*sample)];
                }
            }
            Self::Independent(tables) => {
                for p in bytes.chunks_exact_mut(3) {
                    for i in 0..3 {
                        p[i] = tables[i][usize::from(p[i])];
                    }
                }
            }
            Self::Matrix(rows, tables) => {
                for p in bytes.chunks_exact_mut(3) {
                    let linear = std::array::from_fn(|i| tables[i][usize::from(p[i])]);
                    p.copy_from_slice(&rows.map(|row| encode(dot(row, linear))));
                }
            }
        }
    }
}
