//! Preserve grayscale precision and palette indices in single-band PNGs.
use super::*;
use javawc::wasm::archive_runtime::image_storage::{GRAY2, GRAY4};

// BufferedImage.TYPE_BYTE_INDEXED uses a 6x6x6 cube followed by 40 grays.
// Generate the PLTE once on the host. No palette is embedded in application Wasm.
pub(super) static DEFAULT_PALETTE: std::sync::LazyLock<[u8; 768]> =
    std::sync::LazyLock::new(|| {
        let mut palette = [0; 768];
        for (i, rgb) in palette.chunks_exact_mut(3).enumerate() {
            if i < 216 {
                rgb.copy_from_slice(&[
                    (i / 36 * 51) as u8,
                    (i / 6 % 6 * 51) as u8,
                    (i % 6 * 51) as u8,
                ]);
            } else {
                rgb.fill(((i - 216 + 3) * 6) as u8);
            }
        }
        palette
    });

pub(super) struct Samples {
    pub width: i32,
    pub height: i32,
    pub kind: i32,
    data: Vec<u8>,
    stride: usize,
}

impl Samples {
    // A caller-provided raster already owns its color model. When creating
    // a new image, preserve indices only if the entire palette matches.
    pub fn reader(
        bytes: &[u8],
        existing: bool,
    ) -> Option<(png::Reader<std::io::Cursor<&[u8]>>, i32)> {
        if !matches!(
            bytes.get(24..26),
            Some([1 | 2 | 4 | 8 | 16, 0] | [1 | 2 | 4 | 8, 3])
        ) {
            return None;
        }
        let reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .ok()?;
        let info = reader.info();
        if !valid_size(info.width as i32, info.height as i32) || info.animation_control.is_some() {
            return None;
        }
        let mut kind = Self::kind(info.bit_depth);
        if info.color_type == png::ColorType::Indexed {
            let palette = info.palette.as_deref()?;
            if info.bit_depth == png::BitDepth::Eight {
                kind = 13;
            }
            if !existing {
                if info.trns.is_some() {
                    return None;
                }
                if kind == 13 {
                    if palette != &DEFAULT_PALETTE[..] {
                        return None;
                    }
                } else {
                    let count = 1usize << (info.bit_depth as usize);
                    if palette.len() != 3 * count
                        || !palette
                            .chunks_exact(3)
                            .enumerate()
                            .all(|(i, rgb)| rgb == [(255 * i / (count - 1)) as u8; 3])
                    {
                        return None;
                    }
                }
            }
        } else if info.trns.is_some() {
            return None;
        }
        Some((reader, kind))
    }
    pub fn decode(bytes: &[u8], existing: bool) -> Option<Self> {
        let (mut reader, kind) = Self::reader(bytes, existing)?;
        let (width, height) = (reader.info().width as i32, reader.info().height as i32);
        let mut data = vec![0; reader.output_buffer_size()?];
        let frame = reader.next_frame(&mut data).ok()?;
        Some(Self {
            width,
            height,
            kind,
            data,
            stride: frame.line_size,
        })
    }
    pub fn kind(depth: png::BitDepth) -> i32 {
        match depth {
            png::BitDepth::One => 12,
            png::BitDepth::Two => GRAY2,
            png::BitDepth::Four => GRAY4,
            png::BitDepth::Eight => 10,
            png::BitDepth::Sixteen => 11,
        }
    }
    pub fn sample(&self, x: usize, y: usize) -> i32 {
        let row = &self.data[y * self.stride..];
        Self::row_sample(self.kind, row, x)
    }
    pub fn row_sample(kind: i32, row: &[u8], x: usize) -> i32 {
        match kind {
            12 => i32::from((row[x / 8] >> (7 - x % 8)) & 1),
            GRAY2 => i32::from((row[x / 4] >> (6 - 2 * (x % 4))) & 3),
            GRAY4 => i32::from((row[x / 2] >> (4 - 4 * (x % 2))) & 15),
            10 | 13 => i32::from(row[x]),
            _ => i32::from(u16::from_be_bytes([row[2 * x], row[2 * x + 1]])),
        }
    }
    pub fn scaled_sample(&self, x: usize, y: usize, target: i32) -> i32 {
        Self::scale(self.kind, self.sample(x, y), target)
    }
    pub fn scale(kind: i32, value: i32, target: i32) -> i32 {
        if kind == target {
            return value;
        }
        let max = |kind| match kind {
            11 => 65535u32,
            12 => 1,
            GRAY2 => 3,
            GRAY4 => 15,
            _ => 255,
        };
        let from = max(kind);
        ((value as u32 * max(target) + from / 2) / from) as i32
    }
    pub fn into_guest<T>(
        self,
        c: &mut Caller<'_, T>,
        template: GuestArray,
    ) -> Result<(GuestArray, i32, i32, i32)> {
        let ty = template.ty(&*c)?;
        let pre = ArrayRefPre::new(&mut *c, ty);
        let count = (self.width * self.height) as usize;
        let result = ArrayRef::new(&mut *c, &pre, &Val::I32(0), count as u32)?;
        let mut packed = [0i32; 4096];
        for start in (0..count).step_by(packed.len()) {
            let n = packed.len().min(count - start);
            for (index, px) in packed[..n].iter_mut().enumerate() {
                let i = start + index;
                *px = self.sample(i % self.width as usize, i / self.width as usize);
            }
            result.copy_i32_range_from_slice(&mut *c, start as u32, &packed[..n])?;
        }
        Ok((result, self.width, self.height, self.kind))
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ImagePngSamples.name(),
        |mut c: Caller<'_, T>,
         pixels: GuestArray,
         width: i32,
         height: i32,
         kind: i32,
         stride: i32,
         base: i32,
         options: Option<GuestArray>,
         template: GuestArray|
         -> Result<(GuestArray, i32)> {
            let depth = match kind {
                12 => png::BitDepth::One,
                GRAY2 => png::BitDepth::Two,
                GRAY4 => png::BitDepth::Four,
                10 | 13 => png::BitDepth::Eight,
                11 => png::BitDepth::Sixteen,
                _ => return Ok((template, -1)),
            };
            if !valid_size(width, height)
                || stride < width
                || base < 0
                || i64::from(base) + i64::from(height - 1) * i64::from(stride) + i64::from(width)
                    > i64::from(pixels.len(&c)?)
            {
                return Ok((template, -1));
            }
            let mut params = [0, 0, width, height, 1, 1, 0, 0];
            if let Some(opts) = options {
                opts.copy_i32_range_to_slice(&mut c, 3, &mut params)?;
            }
            let [x, y, w, h, dx, dy, ox, oy] = params;
            let (Some((x, w)), Some((y, h))) =
                (samples(x, w, width, ox, dx), samples(y, h, height, oy, dy))
            else {
                return Ok((template, -1));
            };
            let bits = depth as usize;
            let mut settings = [75, 0, 0, 0, 0, 3];
            if let Some(opts) = options {
                opts.copy_i32_range_to_slice(&mut c, 11, &mut settings)?;
            }
            let output = png_output::Output {
                width: w as usize,
                height: h as usize,
                depth,
                color: if kind == 13 {
                    png::ColorType::Indexed
                } else {
                    png::ColorType::Grayscale
                },
                interlaced: settings[2] != 0,
                compression: settings[5],
                quality: settings[0],
            };
            let mut chunk = [0i32; 4096];
            let bytes = output.encode(|x0, j, pass_step, ncols, row| {
                let step = if ncols == 1 {
                    1
                } else {
                    dx as usize * pass_step
                };
                let capacity = 1 + (chunk.len() - 1) / step;
                let start = base as usize
                    + (y as usize + j * dy as usize) * stride as usize
                    + x as usize
                    + x0 * dx as usize;
                for first in (0..ncols).step_by(capacity) {
                    let n = capacity.min(ncols - first);
                    let span = (n - 1) * step + 1;
                    pixels.copy_i32_range_to_slice(
                        &mut c,
                        (start + first * step) as u32,
                        &mut chunk[..span],
                    )?;
                    for (i, &value) in chunk[..span].iter().step_by(step).enumerate() {
                        let col = first + i;
                        match bits {
                            16 => row[2 * col..2 * col + 2]
                                .copy_from_slice(&(value as u16).to_be_bytes()),
                            8 => row[col] = value as u8,
                            _ => {
                                let bit = col * bits;
                                row[bit / 8] |=
                                    (value as u8 & ((1 << bits) - 1)) << (8 - bits - bit % 8);
                            }
                        }
                    }
                }
                Ok(())
            })?;
            Ok((bytes_array(&mut c, &template, &bytes)?, 1))
        },
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binary_rows_skip_padding_and_rescale_before_transfer() {
        let mut file = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut file, 9, 2);
            encoder.set_color(png::ColorType::Grayscale);
            encoder.set_depth(png::BitDepth::One);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[0, 0xff, 0x80, 0]).unwrap();
        }
        let gray = Samples::decode(&file, false).unwrap();
        assert_eq!(gray.sample(8, 0), 1);
        assert_eq!(gray.sample(8, 1), 0);
        assert_eq!(gray.scaled_sample(0, 1, 10), 255);
        assert_eq!(gray.scaled_sample(0, 1, 11), 65535);
        assert!(Samples::decode(&file[..file.len() / 2], false).is_none());
    }

    #[test]
    fn round_short_samples_to_nearest_destination_level() {
        let gray = Samples {
            width: 4,
            height: 1,
            kind: 11,
            stride: 8,
            data: vec![0, 128, 0, 129, 127, 255, 128, 0],
        };
        assert_eq!(gray.scaled_sample(0, 0, 10), 0);
        assert_eq!(gray.scaled_sample(1, 0, 10), 1);
        assert_eq!(gray.scaled_sample(2, 0, 12), 0);
        assert_eq!(gray.scaled_sample(3, 0, 12), 1);
    }
}
