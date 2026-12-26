//! ICC multiProcessElementsType. Samples in the final stage are already
//! in physical PCS units, unlike the normalized AToB integer encodings.
use super::super::super::convert;
use super::{lut, word};
mod curve;

pub(in crate::runtime_cli::archive::image_io) struct Pipeline {
    lab: bool,
    input: Option<Box<[[f64; 256]; 3]>>,
    stages: Vec<Stage>,
}

enum Stage {
    Curves([curve::Curve; 3]),
    Matrix([[f64; 4]; 3]),
    Grid([usize; 3], Box<[f32]>),
}

fn number(bytes: &[u8]) -> Option<f32> {
    let v = f32::from_be_bytes(*bytes.first_chunk()?);
    v.is_finite().then_some(v)
}

impl Pipeline {
    // Unknown operations must not result in a partially applied transform.
    pub(super) fn read(data: &[u8], lab: bool) -> Result<Option<Self>, ()> {
        Self::parse(data, lab, true)
    }

    pub(in crate::runtime_cli::archive::image_io) fn profile(
        data: &[u8],
        lab: bool,
    ) -> Option<Self> {
        Self::parse(data, lab, false).ok().flatten()
    }

    fn parse(data: &[u8], lab: bool, jpeg: bool) -> Result<Option<Self>, ()> {
        if !data.starts_with(b"mpet") || word(data, 8) != Some(0x00030003) {
            return Ok(None);
        }
        let count = word(data, 12).ok_or(())?;
        if count == 0 || count > 4096 {
            return Err(());
        }
        let first = 16 + 8 * count;
        let directory = data.get(16..first).ok_or(())?;
        let mut input = None;
        let mut stages = Vec::with_capacity(count);
        // Bound the total size even when offsets refer to shared elements.
        let mut remaining = super::super::MAX_SIZE;
        for entry in directory.chunks_exact(8) {
            let start = word(entry, 0).ok_or(())?;
            if start < first || start % 4 != 0 {
                return Err(());
            }
            let tail = data.get(start..).ok_or(())?;
            // Accept an inflated size only if the actual payload fits in the tag.
            let bytes = &tail[..word(entry, 4).ok_or(())?.min(tail.len())];
            if word(bytes, 8) != Some(0x00030003) {
                return Ok(None);
            }
            let stage = match &bytes[..4] {
                b"cvst" => {
                    let curves = curve::read(bytes, &mut remaining).ok_or(())?;
                    if jpeg && input.is_none() && stages.is_empty() {
                        // JPEG inputs have only 256 possible values per component.
                        input = Some(Box::new(
                            curves.map(|c| std::array::from_fn(|i| c.eval(i as f64 / 255.))),
                        ));
                        continue;
                    }
                    Stage::Curves(curves)
                }
                b"matf" => {
                    let values = bytes.get(12..60).ok_or(())?;
                    let mut rows = [[0.; 4]; 3];
                    for (i, row) in rows.iter_mut().enumerate() {
                        for (j, out) in row.iter_mut().enumerate() {
                            let index = if j == 3 { 9 + i } else { 3 * i + j };
                            *out = f64::from(number(&values[4 * index..]).ok_or(())?);
                        }
                    }
                    Stage::Matrix(rows)
                }
                b"clut" => {
                    let side = bytes[12..].first_chunk::<3>().ok_or(())?.map(usize::from);
                    if side.contains(&0) || side.contains(&1) {
                        return Err(());
                    }
                    let len = 12 * side.iter().product::<usize>();
                    remaining = remaining.checked_sub(len).ok_or(())?;
                    let samples = bytes.get(28..28 + len).ok_or(())?;
                    let grid = samples
                        .chunks_exact(4)
                        .map(number)
                        .collect::<Option<Box<[_]>>>()
                        .ok_or(())?;
                    Stage::Grid(side, grid)
                }
                _ => return Ok(None),
            };
            stages.push(stage);
        }
        Ok(Some(Self { lab, input, stages }))
    }

    fn evaluate(&self, mut v: [f64; 3]) -> [f64; 3] {
        for stage in &self.stages {
            v = match stage {
                Stage::Curves(curves) => std::array::from_fn(|i| curves[i].eval(v[i])),
                Stage::Matrix(rows) => {
                    let [x, y, z] = v;
                    rows.map(|[a, b, c, d]| a * x + b * y + c * z + d)
                }
                Stage::Grid(side, grid) => convert::interpolate(*side, v, |i| f64::from(grid[i])),
            };
        }
        v
    }

    pub(in crate::runtime_cli::archive::image_io) fn to_xyz(&self, rgb: [f64; 3]) -> [f64; 3] {
        let pcs = self.evaluate(rgb);
        if self.lab { lut::lab_xyz(pcs) } else { pcs }
    }

    pub(in crate::runtime_cli::archive::image_io) fn encode_xyz(&self, xyz: [f64; 3]) -> [f64; 3] {
        self.evaluate(if self.lab { lut::xyz_lab(xyz) } else { xyz })
    }

    pub(super) fn apply(&self, pixels: &mut [u8]) {
        for pixel in pixels.chunks_exact_mut(3) {
            let v = std::array::from_fn(|i| match &self.input {
                Some(tables) => tables[i][usize::from(pixel[i])],
                None => f64::from(pixel[i]) / 255.,
            });
            pixel.copy_from_slice(&convert::srgb_bytes(self.to_xyz(v)));
        }
    }
}
