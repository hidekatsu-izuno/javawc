//! Classic TIFF adapter for Skia raster images. skia-rs-codec 0.6
//! recognizes TIFF magic as camera RAW and has no general TIFF writer.
use super::*;
use std::borrow::Cow;

pub(super) fn magic(b: &[u8]) -> bool {
    b.starts_with(b"II*\0") || b.starts_with(b"MM\0*")
}

mod fax;
use super::jpeg_tables::{self as shared, table_segments};
mod write;
pub(super) use write::encode;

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
    // Read offset/count tables in place. A large tiled image can have one
    // entry per pixel and must not require two extra heap-sized vectors.
    fn values(
        &self,
        tag: u16,
        limit: usize,
        default: u32,
    ) -> Option<impl ExactSizeIterator<Item = u32> + '_> {
        let (bytes, size) =
            if let Some(e) = self.entries.chunks_exact(12).find(|e| self.short(e) == tag) {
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
                (bytes.get(..len)?, size)
            } else {
                (&[][..], 1)
            };
        let n = (bytes.len() / size).max(1);
        Some((0..n).map(move |i| match size {
            2 => u32::from(self.short(&bytes[i * 2..])),
            4 => self.long(&bytes[i * 4..]),
            _ => default,
        }))
    }

    // TIFF Technical Note #2 stores a JPEG tables-only stream in tag 347.
    // No tag means each JPEG block is self-contained.
    fn jpeg_tables(&self) -> Option<&[u8]> {
        let Some(e) = self.entries.chunks_exact(12).find(|e| self.short(e) == 347) else {
            return Some(&[]);
        };
        let len = self.long(&e[4..]) as usize;
        if self.short(&e[2..]) != 7 || len < 4 {
            return None;
        }
        let bytes = if len == 4 {
            &e[8..]
        } else {
            self.data.get(self.long(&e[8..]) as usize..)?.get(..len)?
        };
        table_segments(bytes)
    }

    fn scalar(&self, tag: u16, default: u32) -> Option<u32> {
        self.values(tag, 1, default)?.next()
    }
}

fn unpack(input: &[u8], len: usize, compression: u32) -> Option<Cow<'_, [u8]>> {
    match compression {
        1 => Some(Cow::Borrowed(input.get(..len)?)),
        5 => {
            // TIFF increases LZW code width one entry earlier than GIF.
            // One extra byte distinguishes exact fills from excess output.
            let mut out = vec![0; len + 1];
            let mut decoder =
                weezl::decode::Decoder::with_tiff_size_switch(weezl::BitOrder::Msb, 8);
            let (mut read, mut written) = (0, 0);
            loop {
                let result = decoder.decode_bytes(&input[read..], &mut out[written..]);
                read += result.consumed_in;
                written += result.consumed_out;
                if written > len {
                    return None;
                }
                match result.status.ok()? {
                    weezl::LzwStatus::Done => break,
                    weezl::LzwStatus::NoProgress => return None,
                    weezl::LzwStatus::Ok => {}
                }
            }
            if written != len {
                return None;
            }
            out.truncate(len);
            Some(Cow::Owned(out))
        }
        8 | 32946 => {
            let mut out = vec![0; len];
            let (bytes, status) =
                zlib_rs::inflate::decompress_slice(&mut out, input, Default::default());
            if status != zlib_rs::ReturnCode::Ok || bytes.len() != len {
                return None;
            }
            Some(Cow::Owned(out))
        }
        32773 => {
            let mut out = Vec::with_capacity(len);
            let mut bytes = input;
            while out.len() < len {
                let n = *bytes.split_off_first()? as i8;
                if n == -128 {
                    continue;
                }
                let count = 1 + usize::from(n.unsigned_abs());
                if count > len - out.len() {
                    return None;
                }
                if n < 0 {
                    out.resize(out.len() + count, *bytes.split_off_first()?);
                } else {
                    out.extend_from_slice(bytes.split_off(..count)?);
                }
            }
            Some(Cow::Owned(out))
        }
        _ => None,
    }
}

fn directory(data: &[u8], offset: usize) -> Option<Directory<'_>> {
    if !magic(data) {
        return None;
    }
    let mut d = Directory {
        data,
        entries: &[],
        le: data[0] == b'I',
    };
    let offset = if offset == 0 {
        d.long(data.get(4..8)?) as usize
    } else {
        offset
    };
    let ifd = data.get(offset..)?;
    let n = d.short(ifd.get(..2)?) as usize;
    d.entries = ifd.get(2..2 + 12 * n)?;
    Some(d)
}

// Directory offsets are absolute, including offsets to shared tag data.
pub(super) fn pages(data: &[u8]) -> Option<Vec<usize>> {
    let mut offsets = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let first = directory(data, 0)?;
    let mut pos = first.long(data.get(4..8)?) as usize;
    while pos != 0 {
        if !seen.insert(pos) {
            return None;
        }
        let d = directory(data, pos)?;
        offsets.push(pos);
        let next = pos + 2 + d.entries.len();
        pos = d.long(data.get(next..next + 4)?) as usize;
    }
    Some(offsets)
}

pub(super) fn block_size(data: &[u8], offset: usize) -> Option<(usize, usize)> {
    let d = directory(data, offset)?;
    let width = d.scalar(256, 0)?;
    let height = d.scalar(257, 0)?;
    let tiled = d.scalar(322, 0)?;
    let (w, h) = if tiled != 0 {
        (tiled, d.scalar(323, 0)?)
    } else {
        (width, d.scalar(278, height)?)
    };
    (w > 0 && h > 0).then_some((w.min(width) as usize, h.min(height) as usize))
}

pub(super) fn dimensions(data: &[u8], offset: usize) -> Option<(i32, i32)> {
    let d = directory(data, offset)?;
    Some((d.scalar(256, 0)? as i32, d.scalar(257, 0)? as i32))
}

pub(super) fn decode(data: &[u8], offset: usize) -> Option<Image> {
    let d = directory(data, offset)?;
    let w = d.scalar(256, 0)? as i32;
    let h = d.scalar(257, 0)? as i32;
    if !valid_size(w, h) || d.scalar(284, 1)? != 1 || d.scalar(274, 1)? != 1 {
        return None;
    }
    let channels = d.scalar(277, 1)? as usize;
    let photo = d.scalar(262, 0)?;
    let compression = d.scalar(259, 1)?;
    let fax = matches!(compression, 2..=4);
    let fill = d.scalar(266, 1)?;
    let options = match compression {
        3 => d.scalar(292, 0)?,
        4 => d.scalar(293, 0)?,
        _ => 0,
    };
    let (bits, palette) = if photo <= 1 && channels == 1 && d.scalar(258, 1)? == 1 {
        if fill != 1 && !(fax && fill == 2) {
            return None;
        }
        let mut colors = vec![[255; 4], [0, 0, 0, 255]];
        if photo == 1 {
            colors.reverse();
        }
        (1, colors)
    } else if fax {
        return None;
    } else if (photo, channels) == (3, 1) {
        // Palette TIFF stores planar 16-bit tables and packed indices.
        let bits = d.scalar(258, 1)? as usize;
        if !matches!(bits, 1 | 2 | 4 | 8) || fill != 1 {
            return None;
        }
        let colors = 1usize << bits;
        let map = d.values(320, 3 * colors, 0)?;
        if map.len() != 3 * colors {
            return None;
        }
        let mut palette = vec![[0, 0, 0, 255]; colors];
        for (i, value) in map.enumerate() {
            palette[i % colors][i / colors] = (u16::try_from(value).ok()? / 257) as u8;
        }
        (bits, palette)
    } else {
        if !(matches!((photo, channels), (2, 3 | 4) | (0 | 1, 1))
            || (compression == 7 && photo == 6 && channels == 3))
            || d.values(258, 4, 1)?.any(|n| n != 8)
        {
            return None;
        }
        (8, Vec::new())
    };

    let predictor = d.scalar(317, 1)?;
    if !(1..=2).contains(&predictor) || (bits != 8 && predictor == 2) {
        return None;
    }
    let (width, height) = (w as usize, h as usize);
    let tiled = d
        .entries
        .chunks_exact(12)
        .any(|e| matches!(d.short(e), 322..=325));
    let (block_width, rows, offset_tag, size_tag) = if tiled {
        (
            d.scalar(322, 0)? as usize,
            d.scalar(323, 0)? as usize,
            324,
            325,
        )
    } else {
        (
            width,
            d.scalar(278, h as u32)?.min(h as u32) as usize,
            273,
            279,
        )
    };
    if !valid_size(block_width as i32, rows as i32) {
        return None;
    }
    let columns = width.div_ceil(block_width);
    let blocks = columns * height.div_ceil(rows);
    // Reject pathological padding (e.g. a huge repeated tile on a narrow image).
    if tiled && blocks.checked_mul(block_width * rows)? > 4 * MAX_PIXELS as usize {
        return None;
    }
    let offsets = d.values(offset_tag, blocks, 0)?;
    let sizes = d.values(size_tag, blocks, 0)?;
    if offsets.len() != blocks || sizes.len() != blocks {
        return None;
    }
    let associated = channels == 4 && d.scalar(338, 2)? == 1;
    let tables = if compression == 7 {
        d.jpeg_tables()?
    } else {
        &[]
    };
    let mut jpeg = Vec::new();
    let mut rgba = vec![0; width * height * 4];
    let stride = (block_width * channels * bits).div_ceil(8);
    for (i, (offset, size)) in offsets.zip(sizes).enumerate() {
        let input = data.get(offset as usize..)?.get(..size as usize)?;
        let x = (i % columns) * block_width;
        let y = (i / columns) * rows;
        let visible_rows = rows.min(height - y);
        let visible_width = block_width.min(width - x);
        // Edge tiles include padding, while the last strip ends at image height.
        let len = stride * if tiled { rows } else { visible_rows };
        if compression == 7 {
            // Retain the same scratch allocation across tiles. Leave ordinary
            // JPEG blocks borrowed and preserve any per-block table overrides.
            let input = if tables.is_empty() {
                input
            } else {
                let body = input.strip_prefix(&[0xff, 0xd8])?;
                jpeg.clear();
                jpeg.try_reserve(tables.len().checked_add(body.len())?)
                    .ok()?;
                jpeg.extend_from_slice(tables);
                jpeg.extend_from_slice(body);
                jpeg.as_slice()
            };
            let expected = (
                block_width as i32,
                if tiled { rows } else { visible_rows } as i32,
            );
            if channels != 3
                || predictor != 1
                || ImageFormat::from_magic(input) != ImageFormat::Jpeg
                || get_image_dimensions(input).ok()? != expected
            {
                return None;
            }
            let image = decode_image(input).ok()?;
            if image.dimensions() != expected || image.color_type() != ColorType::Rgba8888 {
                return None;
            }
            let decoded = image.peek_pixels()?;
            for dy in 0..visible_rows {
                let start = ((y + dy) * width + x) * 4;
                let row = decoded
                    .get(dy * block_width * 4..)?
                    .get(..visible_width * 4)?;
                rgba[start..start + row.len()].copy_from_slice(row);
            }
            continue;
        }
        let mut block = if fax {
            Cow::Owned(fax::decode(
                input,
                block_width,
                len / stride,
                compression,
                options,
                fill == 2,
            )?)
        } else {
            unpack(input, len, compression)?
        };
        let visible_bytes = (visible_width * channels * bits).div_ceil(8);
        if predictor == 2 {
            for row in block.to_mut().chunks_exact_mut(stride).take(visible_rows) {
                for j in channels..visible_bytes {
                    row[j] = row[j].wrapping_add(row[j - channels])
                }
            }
        }
        for (dy, row) in block.chunks_exact(stride).take(visible_rows).enumerate() {
            let start = ((y + dy) * width + x) * 4;
            let target = &mut rgba[start..start + visible_width * 4];
            let row = &row[..visible_bytes];
            if channels == 4 && !associated {
                target.copy_from_slice(row);
                continue;
            }
            if !palette.is_empty() {
                for (x, dst) in target.chunks_exact_mut(4).enumerate() {
                    let bit = x * bits;
                    let index = row[bit / 8] >> (8 - bits - bit % 8);
                    dst.copy_from_slice(&palette[usize::from(index) & (palette.len() - 1)]);
                }
                continue;
            }
            for (pixel, dst) in row.chunks_exact(channels).zip(target.chunks_exact_mut(4)) {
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
                dst.copy_from_slice(&color)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jpeg_tables_are_bounded_and_cannot_contain_image_data() {
        let comment = [0xff, 0xd8, 0xff, 0xfe, 0, 4, 0xff, 0xd9, 0xff, 0xd9];
        assert_eq!(table_segments(&comment), Some(&comment[..8]));
        for n in 0..comment.len() {
            assert!(table_segments(&comment[..n]).is_none());
        }
        for (marker, length) in [(0xda, 4), (0xc0, 4), (0xdb, 0), (0xc4, 1), (0xdb, 5)] {
            let mut bad = comment;
            bad[3] = marker;
            bad[5] = length;
            assert!(table_segments(&bad).is_none());
        }
    }

    #[test]
    fn page_offsets_reject_cycles_and_truncation() {
        let mut data = b"II*\0\x08\0\0\0".to_vec();
        for next in [26u32, 0] {
            data.extend(1u16.to_le_bytes());
            data.extend([0u8; 12]);
            data.extend(next.to_le_bytes());
        }
        assert_eq!(pages(&data), Some(vec![8, 26]));
        assert_eq!(pages(&data[..data.len() - 1]), None);
        for next in [8u32, 26, u32::MAX] {
            data[40..44].copy_from_slice(&next.to_le_bytes());
            assert_eq!(pages(&data), None);
        }
    }

    #[test]
    fn raw_blocks_borrow_and_packbits_checks_runs_before_expanding() {
        assert!(matches!(
            unpack(&[1, 2, 3], 2, 1),
            Some(Cow::Borrowed([1, 2]))
        ));
        assert!(unpack(&[1], 2, 1).is_none());
        let encoded = [128, 1, 1, 2, 254, 3];
        assert_eq!(&*unpack(&encoded, 5, 32773).unwrap(), &[1, 2, 3, 3, 3]);
        for len in [1, 4, 6] {
            assert!(unpack(&encoded, len, 32773).is_none());
        }
        assert!(unpack(&[1, 2], 2, 32773).is_none());
        assert!(unpack(&[255], 2, 32773).is_none());
    }

    #[test]
    fn lzw_is_bounded_by_the_declared_block_size() {
        let raw: Vec<u8> = (0..32768u32)
            .map(|i| (i.wrapping_mul(0x9e3779b9) >> 24) as u8)
            .collect();
        let compressed = weezl::encode::Encoder::with_tiff_size_switch(weezl::BitOrder::Msb, 8)
            .encode(&raw)
            .unwrap();
        assert_eq!(unpack(&compressed, raw.len(), 5).unwrap(), raw);
        for len in [0, 1, raw.len() - 1, raw.len() + 1] {
            assert!(unpack(&compressed, len, 5).is_none());
        }
        for end in [0, 1, compressed.len() / 2, compressed.len() - 1] {
            assert!(unpack(&compressed[..end], raw.len(), 5).is_none());
        }
    }

    #[test]
    fn tiled_predictor_restarts_on_each_row_and_tile() {
        // 3x2 image in two 2x2 grayscale tiles. The fourth column is padding.
        let mut data = b"II*\0\x08\0\0\0".to_vec();
        let tags: [(u16, u32, u32); 9] = [
            (256, 1, 3),
            (257, 1, 2),
            (258, 1, 8),
            (262, 1, 1),
            (317, 1, 2),
            (322, 1, 2),
            (323, 1, 2),
            (324, 2, 122),
            (325, 2, 130),
        ];
        data.extend((tags.len() as u16).to_le_bytes());
        for (tag, count, value) in tags {
            data.extend(tag.to_le_bytes());
            data.extend(4u16.to_le_bytes());
            data.extend(count.to_le_bytes());
            data.extend(value.to_le_bytes());
        }
        for value in [0u32, 138, 142, 4, 4] {
            data.extend(value.to_le_bytes());
        }
        data.extend([250, 10, 30, 40, 100, 0, 120, 0]);
        let image = decode(&data, 0).unwrap();
        let gray: Vec<_> = image
            .peek_pixels()
            .unwrap()
            .chunks_exact(4)
            .map(|pixel| pixel[0])
            .collect();
        assert_eq!(gray, [250, 4, 100, 30, 70, 120]);
        for end in 0..data.len() {
            assert!(decode(&data[..end], 0).is_none(), "prefix {end}");
        }
        // Zero and overflowing dimensions must fail before allocation.
        for size in [0u32, u32::MAX, MAX_PIXELS as u32] {
            data[78..82].copy_from_slice(&size.to_le_bytes());
            assert!(decode(&data, 0).is_none());
        }
    }
}
