//! Preserve text independently of the reader and its pixel stream. Keep
//! compressed entries compressed between requests for a metadata tree.
use super::super::http::char_array;
use super::*;
use std::io::Write;
use std::sync::Arc;
use wasmtime::error::Context;

const NAMES: [[u8; 4]; 3] = [*b"tEXt", *b"iTXt", *b"zTXt"];
const LIMIT: usize = 262_144;

#[derive(Default)]
pub(super) struct Text {
    pub(super) groups: [Vec<Vec<u8>>; 3],
}

struct Fields<'a> {
    keyword: &'a [u8],
    language: &'a [u8],
    translation: &'a [u8],
    content: &'a [u8],
    compressed: bool,
}

fn terminated<'a>(bytes: &mut &'a [u8]) -> Option<&'a [u8]> {
    let end = bytes.iter().position(|&x| x == 0)?;
    let (head, tail) = bytes.split_at(end);
    *bytes = &tail[1..];
    Some(head)
}

fn fields(group: usize, mut packet: &[u8]) -> Option<Fields<'_>> {
    let keyword = terminated(&mut packet)?;
    if keyword.len() > 79 {
        return None;
    }
    let mut language = &[][..];
    let mut translation = &[][..];
    let compressed = match group {
        0 => false,
        1 => {
            let flag = *packet.first()?;
            packet = packet.get(2..)?;
            language = terminated(&mut packet)?;
            translation = terminated(&mut packet)?;
            flag == 1
        }
        2 => {
            packet = packet.get(1..)?;
            true
        }
        _ => return None,
    };
    Some(Fields {
        keyword,
        language,
        translation,
        content: packet,
        compressed,
    })
}

// Check for an actual zlib stream end: a Read returning EOF by itself
// does not distinguish a truncated stream from a valid empty string.
fn inflated(input: &[u8]) -> Option<Vec<u8>> {
    let mut decoder = flate2::Decompress::new(true);
    let mut block = [0; 8192];
    let mut result = Vec::new();
    loop {
        let before = decoder.total_in() as usize;
        let status = decoder
            .decompress(&input[before..], &mut block, flate2::FlushDecompress::None)
            .ok()?;
        let n = decoder.total_out() as usize - result.len();
        result.extend_from_slice(&block[..n]);
        if status == flate2::Status::StreamEnd || result.len() >= LIMIT {
            return Some(result);
        }
        if n == 0 && decoder.total_in() as usize == before {
            return None;
        }
    }
}

impl Text {
    pub(super) fn parse(
        data: &[u8],
        ignore: bool,
        after_pixels: bool,
    ) -> Option<Option<Arc<Self>>> {
        if ignore && data.get(25) != Some(&3) {
            return Some(None);
        }
        let mut chunks = data.get(8..)?;
        let mut text = Text::default();
        while let Some(header) = chunks.get(..8) {
            let name = &header[4..];
            if name == b"IEND" || (!after_pixels && name == b"IDAT") {
                break;
            }
            let len = u32::from_be_bytes(header[..4].try_into().ok()?) as usize;
            let Some(rest) = chunks[8..].get(len..).and_then(|s| s.get(4..)) else {
                break;
            };
            let packet = &chunks[8..8 + len];
            chunks = rest;
            let Some(group) = NAMES.iter().position(|n| n == name) else {
                continue;
            };
            if ignore && group != 0 {
                continue;
            }
            let entry = fields(group, packet)?;
            if entry.compressed {
                let value = inflated(entry.content)?;
                if value.len() == LIMIT {
                    // Re-saving must not restore bytes beyond the JDK limit.
                    let prefix = packet[..packet.len() - entry.content.len()].to_vec();
                    let mut encoder =
                        flate2::write::ZlibEncoder::new(prefix, flate2::Compression::default());
                    encoder.write_all(&value).ok()?;
                    text.groups[group].push(encoder.finish().ok()?);
                    continue;
                }
            }
            text.groups[group].push(packet.to_vec());
        }
        Some(
            text.groups
                .iter()
                .any(|g| !g.is_empty())
                .then(|| Arc::new(text)),
        )
    }

    pub(super) fn write<W: Write>(&self, writer: &mut png::Writer<W>) -> Result<()> {
        for i in [1, 0, 2] {
            for packet in &self.groups[i] {
                writer.write_chunk(png::chunk::ChunkType(NAMES[i]), packet)?;
            }
        }
        Ok(())
    }
}

pub(super) fn get<T>(
    c: &Caller<'_, T>,
    handle: Option<Rooted<ExternRef>>,
) -> Result<Option<Arc<Text>>> {
    let Some(handle) = handle else {
        return Ok(None);
    };
    let text = handle
        .data(c)?
        .and_then(|v| v.downcast_ref::<Arc<Text>>())
        .context("PNG text handle")?;
    Ok(Some(text.clone()))
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ImagePngTextValue.name(),
        |mut c: Caller<'_, T>,
         handle: Rooted<ExternRef>,
         group: i32,
         index: i32,
         column: i32,
         template: GuestArray|
         -> Result<GuestArray> {
            let text = get(&c, Some(handle))?.context("missing PNG text")?;
            let entry = text
                .groups
                .get(group as usize)
                .and_then(|g| g.get(index as usize))
                .and_then(|packet| fields(group as usize, packet))
                .context("PNG text entry")?;
            let decompressed;
            let data = match column {
                0 => entry.keyword,
                1 if entry.compressed => {
                    decompressed = inflated(entry.content).context("PNG text compression")?;
                    &decompressed[..]
                }
                1 => entry.content,
                2 => entry.language,
                3 => entry.translation,
                4 => {
                    if entry.compressed {
                        &b"TRUE"[..]
                    } else {
                        b"FALSE"
                    }
                }
                5 => {
                    if entry.compressed {
                        &b"zip"[..]
                    } else {
                        b"none"
                    }
                }
                _ => return Err(wasmtime::Error::msg("PNG text field")),
            };
            if group == 1 && column != 0 {
                char_array(
                    &mut c,
                    &template,
                    String::from_utf8_lossy(data).encode_utf16(),
                )
            } else {
                char_array(&mut c, &template, data.iter().copied().map(u16::from))
            }
        },
    )?;
    Ok(())
}
