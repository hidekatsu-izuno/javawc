//! Classic TIFF adapter for Skia raster images. skia-rs-codec 0.6
//! recognizes TIFF magic as camera RAW and has no general TIFF writer.
use super::*;

pub(super) fn magic(b: &[u8]) -> bool {
    b.starts_with(b"II*\0") || b.starts_with(b"MM\0*")
}

// Single-strip chunky RGB or RGBA. Values up to four bytes reside in the
// directory entry itself, larger arrays follow the next-IFD link.
pub(super) fn encode(image: &Image, opaque: bool) -> Option<Vec<u8>> {
    let (w, h) = image.dimensions();
    let channels = if opaque { 3u32 } else { 4 };
    let count = if opaque { 10u16 } else { 11 };
    let bits = 8 + 2 + 12 * u32::from(count) + 4;
    let pixels = bits + 2 * channels;
    let len = w as u32 * h as u32 * channels;
    let mut out = Vec::with_capacity((pixels + len) as usize);
    out.extend_from_slice(b"II*\0\x08\0\0\0");
    out.extend(count.to_le_bytes());
    let mut entry = |tag: u16, kind: u16, n: u32, v: u32| {
        out.extend(tag.to_le_bytes());
        out.extend(kind.to_le_bytes());
        out.extend(n.to_le_bytes());
        out.extend(v.to_le_bytes());
    };
    entry(256, 4, 1, w as u32);
    entry(257, 4, 1, h as u32);
    entry(258, 3, channels, bits);
    entry(259, 3, 1, 1);
    entry(262, 3, 1, 2);
    entry(273, 4, 1, pixels);
    entry(277, 3, 1, channels);
    entry(278, 4, 1, h as u32);
    entry(279, 4, 1, len);
    entry(284, 3, 1, 1);
    if !opaque {
        entry(338, 3, 1, 2)
    }
    out.extend([0; 4]);
    for _ in 0..channels {
        out.extend(8u16.to_le_bytes())
    }
    for pixel in image.peek_pixels()?.chunks_exact(4) {
        out.extend_from_slice(&pixel[..channels as usize])
    }
    Some(out)
}

struct Directory<'a> {
    data: &'a [u8],
    entries: &'a [u8],
    le: bool,
}
impl Directory<'_> {
    fn short(&self, b: &[u8]) -> u16 {
        let a = [b[0], b[1]];
        if self.le {
            u16::from_le_bytes(a)
        } else {
            u16::from_be_bytes(a)
        }
    }
    fn long(&self, b: &[u8]) -> u32 {
        let a = [b[0], b[1], b[2], b[3]];
        if self.le {
            u32::from_le_bytes(a)
        } else {
            u32::from_be_bytes(a)
        }
    }
    fn values(&self, tag: u16, limit: usize, default: u32) -> Option<Vec<u32>> {
        let Some(e) = self.entries.chunks_exact(12).find(|e| self.short(e) == tag) else {
            return Some(vec![default]);
        };
        let size = match self.short(&e[2..]) {
            3 => 2,
            4 => 4,
            _ => return None,
        };
        let n = self.long(&e[4..]) as usize;
        if n == 0 || n > limit {
            return None;
        }
        let len = size * n;
        let bytes = if len <= 4 {
            &e[8..]
        } else {
            self.data.get(self.long(&e[8..]) as usize..)?
        };
        Some(
            bytes
                .get(..len)?
                .chunks_exact(size)
                .map(|v| {
                    if size == 2 {
                        self.short(v) as u32
                    } else {
                        self.long(v)
                    }
                })
                .collect(),
        )
    }
    fn scalar(&self, tag: u16, default: u32) -> Option<u32> {
        Some(self.values(tag, 1, default)?[0])
    }
}

fn unpack(input: &[u8], len: usize, compression: u32) -> Option<Vec<u8>> {
    match compression {
        1 => Some(input.get(..len)?.to_vec()),
        8 | 32946 => {
            let mut out = vec![0; len];
            let (bytes, status) =
                zlib_rs::inflate::decompress_slice(&mut out, input, Default::default());
            if status != zlib_rs::ReturnCode::Ok || bytes.len() != len {
                return None;
            }
            Some(out)
        }
        32773 => {
            let mut out = Vec::with_capacity(len);
            let mut bytes = input.iter().copied();
            while out.len() < len {
                match bytes.next()? as i8 {
                    -128 => {}
                    n if n >= 0 => {
                        for _ in 0..=n {
                            out.push(bytes.next()?)
                        }
                    }
                    n => out.resize(out.len() + 1 + usize::from(n.unsigned_abs()), bytes.next()?),
                }
            }
            (out.len() == len).then_some(out)
        }
        _ => None,
    }
}

pub(super) fn decode(data: &[u8]) -> Option<Image> {
    if !magic(data) {
        return None;
    }
    let mut d = Directory {
        data,
        entries: &[],
        le: data[0] == b'I',
    };
    let offset = d.long(data.get(4..8)?) as usize;
    let ifd = data.get(offset..)?;
    let n = d.short(ifd.get(..2)?) as usize;
    d.entries = ifd.get(2..2 + 12 * n)?;
    let w = d.scalar(256, 0)? as i32;
    let h = d.scalar(257, 0)? as i32;
    if !valid_size(w, h) || d.scalar(284, 1)? != 1 || d.scalar(274, 1)? != 1 {
        return None;
    }
    let channels = d.scalar(277, 1)? as usize;
    let photo = d.scalar(262, 0)?;
    if !matches!((photo, channels), (2, 3 | 4) | (0 | 1, 1))
        || d.values(258, 4, 1)?.iter().any(|&n| n != 8)
    {
        return None;
    }
    let compression = d.scalar(259, 1)?;
    let predictor = d.scalar(317, 1)?;
    if !(1..=2).contains(&predictor) {
        return None;
    }
    let rows = d.scalar(278, h as u32)?.min(h as u32) as usize;
    if rows == 0 {
        return None;
    }
    let strips = (h as usize).div_ceil(rows);
    let offsets = d.values(273, strips, 0)?;
    let sizes = d.values(279, strips, 0)?;
    if offsets.len() != strips || sizes.len() != strips {
        return None;
    }
    let associated = channels == 4 && d.scalar(338, 2)? == 1;
    let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
    let stride = w as usize * channels;
    for (i, (&offset, &size)) in offsets.iter().zip(&sizes).enumerate() {
        let input = data.get(offset as usize..)?.get(..size as usize)?;
        let len = stride * rows.min(h as usize - i * rows);
        let mut strip = unpack(input, len, compression)?;
        for row in strip.chunks_exact_mut(stride) {
            if predictor == 2 {
                for j in channels..row.len() {
                    row[j] = row[j].wrapping_add(row[j - channels])
                }
            }
            for pixel in row.chunks_exact(channels) {
                let color = match *pixel {
                    [g] => {
                        let g = if photo == 0 { 255 - g } else { g };
                        [g, g, g, 255]
                    }
                    [r, g, b] => [r, g, b, 255],
                    [r, g, b, a] if associated && a > 0 => {
                        let unpremul = |c: u8| {
                            ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8
                        };
                        [unpremul(r), unpremul(g), unpremul(b), a]
                    }
                    [r, g, b, a] => [r, g, b, a],
                    _ => return None,
                };
                rgba.extend(color)
            }
        }
    }
    let info = ImageInfo::new(
        w,
        h,
        ColorType::Rgba8888,
        if channels == 4 {
            AlphaType::Unpremul
        } else {
            AlphaType::Opaque
        },
    );
    Image::from_raster_data_owned(info, rgba, w as usize * 4)
}
