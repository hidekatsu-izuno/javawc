//! Classic little-endian TIFF. Offset and count tables are patched as each
//! independently compressed tile or strip is appended.
use super::*;

pub(in crate::runtime_cli::archive::image_io) fn encode(
    image: &Image,
    opaque: bool,
    compression: i32,
    tw: i32,
    th: i32,
    quality: u8,
    tables: Option<&[u8]>,
) -> Option<Vec<u8>> {
    let (w, h) = image.dimensions();
    let (w, h) = (w as usize, h as usize);
    let jpeg = compression == 7;
    let tables = tables.filter(|_| jpeg);
    let quantizers = tables.and_then(shared::quantizers);
    let mut shared = Vec::new();
    let mut recode = None;
    let fax = matches!(compression, 2..=4);
    if (fax || jpeg) && !opaque {
        return None;
    }
    let channels = if fax {
        1
    } else if opaque {
        3usize
    } else {
        4
    };
    let tiled = tw != 0 || th != 0;
    let tile = |v: i32| -> Option<usize> {
        if v <= 0 {
            return None;
        }
        Some((((v as usize + 8) / 16).max(1)) * 16)
    };
    let (bw, bh) = if tiled {
        (tile(tw)?, tile(th)?)
    } else if jpeg {
        // Non-final strips end on a complete 4:2:0 MCU row.
        (
            w,
            ((8192 / (w * channels)).max(1).next_multiple_of(16)).min(h),
        )
    } else if fax {
        (w, (8192 / w.div_ceil(8)).clamp(1, h))
    } else if compression == 1 {
        (w, h)
    } else {
        (w, (8192 / (w * channels)).clamp(1, h))
    };
    let cols = w.div_ceil(bw);
    let blocks = cols * h.div_ceil(bh);
    if !valid_size(bw as i32, bh as i32) || blocks.checked_mul(bw * bh)? > 4 * MAX_PIXELS as usize {
        return None;
    }
    let count = 10
        + u16::from(tables.is_some())
        + u16::from(compression == 3)
        + u16::from(jpeg)
        + u16::from(!opaque)
        + u16::from(tiled);
    let bits = 8 + 2 + 12 * usize::from(count) + 4;
    let table = bits + if fax { 0 } else { 2 * channels };
    let pixels = table + if blocks > 1 { 8 * blocks } else { 0 };
    let mut out = Vec::with_capacity(
        pixels
            + if compression == 1 {
                bw * bh * blocks * channels
            } else {
                0
            },
    );
    out.extend_from_slice(b"II*\0\x08\0\0\0");
    out.extend(count.to_le_bytes());
    let mut entry = |tag: u16, kind: u16, n: usize, value: usize| {
        out.extend(tag.to_le_bytes());
        out.extend(kind.to_le_bytes());
        out.extend((n as u32).to_le_bytes());
        let pos = out.len();
        out.extend((value as u32).to_le_bytes());
        if n == 1 { pos } else { value }
    };
    entry(256, 4, 1, w);
    entry(257, 4, 1, h);
    entry(258, 3, channels, if fax { 1 } else { bits });
    entry(259, 3, 1, compression as usize);
    entry(
        262,
        3,
        1,
        if fax {
            0
        } else if jpeg {
            6
        } else {
            2
        },
    );
    let (offsets, sizes) = if tiled {
        entry(277, 3, 1, channels);
        entry(284, 3, 1, 1);
        if compression == 3 {
            entry(292, 4, 1, 1);
        }
        entry(322, 4, 1, bw);
        entry(323, 4, 1, bh);
        (
            entry(324, 4, blocks, table),
            entry(325, 4, blocks, table + 4 * blocks),
        )
    } else {
        let offsets = entry(273, 4, blocks, table);
        entry(277, 3, 1, channels);
        entry(278, 4, 1, bh);
        let sizes = entry(279, 4, blocks, table + 4 * blocks);
        entry(284, 3, 1, 1);
        if compression == 3 {
            entry(292, 4, 1, 1);
        }
        (offsets, sizes)
    };
    if !opaque {
        entry(338, 3, 1, 2);
    }
    // Reserve tag 347 and patch its length and offset after all blocks.
    let shared_entry = tables.map(|_| entry(347, 7, 1, 0) - 4);
    if jpeg {
        entry(530, 3, 2, 0x00020002);
    }
    out.extend([0; 4]);
    if !fax {
        for _ in 0..channels {
            out.extend(8u16.to_le_bytes());
        }
    }
    out.resize(pixels, 0);
    let input = image.peek_pixels()?;
    let mut scratch = Vec::new();
    // Edge tiles pad the original image with black. WhiteIsZero reverses
    // both visible and padding samples before CCITT compression.
    let padding = u8::from(fax);
    for i in 0..blocks {
        let (x, y) = (i % cols * bw, i / cols * bh);
        let (width, height) = (bw.min(w - x), bh.min(h - y));
        let stride = bw * channels;
        let start = out.len();
        let block = if compression == 1 {
            &mut out
        } else {
            scratch.clear();
            &mut scratch
        };
        for row in y..y + height {
            let pos = 4 * (row * w + x);
            let data = &input[pos..pos + 4 * width];
            if fax {
                block.extend(data.chunks_exact(4).map(|p| u8::from(p[0] == 0)));
            } else if opaque {
                for pixel in data.chunks_exact(4) {
                    block.extend_from_slice(&pixel[..3]);
                }
            } else {
                block.extend_from_slice(data);
            }
            block.resize(block.len() + (bw - width) * channels, padding);
        }
        if tiled {
            block.resize(block.len() + (bh - height) * stride, padding);
        }
        match compression {
            1 => {}
            2..=4 => fax::encode(&scratch, bw, compression, &mut out),
            5 => out.extend(
                weezl::encode::Encoder::with_tiff_size_switch(weezl::BitOrder::Msb, 8)
                    .encode(&scratch)
                    .ok()?,
            ),
            7 => {
                let mut encoder = jpeg_encoder::Encoder::new(&mut out, quality);
                if let Some(q) = &quantizers {
                    shared::configure(&mut encoder, q);
                }
                encoder.set_sampling_factor(jpeg_encoder::SamplingFactor::F_2_2);
                encoder
                    .encode(
                        &scratch,
                        bw.try_into().ok()?,
                        (if tiled { bh } else { height }).try_into().ok()?,
                        jpeg_encoder::ColorType::Rgb,
                    )
                    .ok()?;
                if let Some(tables) = tables {
                    shared::abbreviate(&mut out, start, &mut shared)?;
                    if i == 0 && shared::table_segments(tables).is_some() {
                        recode = jpeg_huffman::Recode::new(&shared, tables);
                    }
                    if let Some(map) = &recode {
                        map.apply(&mut out, start)?;
                    }
                }
            }
            8 | 32946 => {
                use zlib_rs::deflate::{compress_bound, compress_slice};
                out.resize(start + compress_bound(scratch.len()), 0);
                let (bytes, status) =
                    compress_slice(&mut out[start..], &scratch, Default::default());
                if status != zlib_rs::ReturnCode::Ok {
                    return None;
                }
                let n = bytes.len();
                out.truncate(start + n);
            }
            32773 => {
                for row in scratch.chunks_exact(stride) {
                    packbits(row, &mut out);
                }
            }
            _ => return None,
        }
        let len = out.len() - start;
        for (base, value) in [(offsets, start), (sizes, len)] {
            let at = base + 4 * i;
            out[at..at + 4].copy_from_slice(&u32::try_from(value).ok()?.to_le_bytes());
        }
    }
    if let Some(at) = shared_entry {
        if let Some(map) = recode {
            map.update_tables(&mut shared)?;
        }
        if out.len() % 2 != 0 {
            out.push(0);
        }
        let offset = u32::try_from(out.len()).ok()?;
        out[at..at + 4].copy_from_slice(&u32::try_from(shared.len()).ok()?.to_le_bytes());
        out[at + 4..at + 8].copy_from_slice(&offset.to_le_bytes());
        out.extend_from_slice(&shared);
    }
    Some(out)
}

fn packbits(mut row: &[u8], out: &mut Vec<u8>) {
    while !row.is_empty() {
        let run = row.iter().take(128).take_while(|&&v| v == row[0]).count();
        if run >= 3 {
            out.extend([(257 - run) as u8, row[0]]);
            row = &row[run..];
        } else {
            let n = row
                .windows(3)
                .take(128)
                .position(|p| p[0] == p[1] && p[0] == p[2])
                .unwrap_or(row.len().min(128));
            out.push((n - 1) as u8);
            out.extend_from_slice(&row[..n]);
            row = &row[n..];
        }
    }
}
