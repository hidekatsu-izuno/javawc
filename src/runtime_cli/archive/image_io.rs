//! Keep encoded bytes and straight-alpha RGBA on the host only for the duration
//! of one codec call. Java retains the resulting packed pixels in WasmGC.
mod gif_codec;
mod gray_png;
mod jpeg;
mod jpeg_huffman;
mod jpeg_tables;
mod png_output;
mod reader;
mod tiff;
use super::http::{GuestArray, string};
use crate::runtime_cli::http_io::bytes_array;
use javawc::wasm::archive_runtime::{Import, MODULE};
use skia_rs::core::{AlphaType, ColorType};
use skia_rs_codec::{
    BmpEncoder, Image, ImageEncoder, ImageFormat, ImageInfo, PngEncoder, WbmpEncoder, decode_image,
    get_image_dimensions,
};
use wasmtime::{ArrayRef, ArrayRefPre, Caller, ExternRef, Linker, Result, Rooted, Val};

// Do not let a small, compressed input request an unbounded decoder allocation.
const MAX_PIXELS: i32 = 64 * 1024 * 1024;
fn valid_size(width: i32, height: i32) -> bool {
    width > 0 && height > 0 && width.checked_mul(height).is_some_and(|n| n <= MAX_PIXELS)
}

// Intersect the source region with the raster before applying offsets.
// Avoid adding an untrusted extent to its origin or rounding up with step-1.
fn samples(origin: i32, extent: i32, limit: i32, offset: i32, step: i32) -> Option<(i32, i32)> {
    if origin < 0 || origin >= limit || step <= 0 || !(0..step).contains(&offset) {
        return None;
    }
    let available = extent.min(limit - origin);
    if available <= offset {
        return None;
    }
    Some((origin + offset, 1 + (available - offset - 1) / step))
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    reader::link(linker)?;
    jpeg::link(linker)?;
    gray_png::link(linker)?;
    linker.func_wrap(
        MODULE,
        Import::ImageDecode.name(),
        |mut caller: Caller<'_, T>,
         input: Rooted<ExternRef>,
         release: i32,
         template: GuestArray|
         -> Result<(GuestArray, i32, i32, i32)> {
            let bytes = super::structured::take_bytes(&caller, &input)?;
            let format = ImageFormat::from_magic(&bytes);
            let tiff = release >= 9 && tiff::magic(&bytes);
            if format == ImageFormat::Gif {
                return gif_codec::decode(&mut caller, &bytes, template);
            }
            if !tiff
                && !matches!(
                    format,
                    ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Bmp | ImageFormat::Wbmp
                )
            {
                return Ok((template, 0, 0, 0));
            }
            if format == ImageFormat::Png
                && let Some(samples) = gray_png::Samples::decode(&bytes, false)
            {
                return samples.into_guest(&mut caller, template);
            }
            let image = if tiff {
                tiff::decode(&bytes, 0)
            } else {
                get_image_dimensions(&bytes)
                    .ok()
                    .filter(|&(w, h)| valid_size(w, h))
                    .and_then(|_| decode_image(&bytes).ok())
            };
            let Some(image) = image else {
                return Ok((template, 0, 0, -1));
            };
            let (width, height) = image.dimensions();
            let Some(rgba) = image.peek_pixels() else {
                return Ok((template, 0, 0, -1));
            };
            if image.color_type() != ColorType::Rgba8888
                || !valid_size(width, height)
                || rgba.len() != width as usize * height as usize * 4
            {
                return Ok((template, 0, 0, -1));
            }
            // BufferedImage stores TYPE_3BYTE_BGR and TYPE_4BYTE_ABGR as
            // packed 0x00RRGGBB and 0xAARRGGBB values, respectively.
            let kind = if format == ImageFormat::Wbmp {
                12 // TYPE_BYTE_BINARY stores palette indices.
            } else if format == ImageFormat::Png && matches!(bytes.get(24..26), Some([8, 2 | 6])) {
                reader::png_default(bytes[25], !image.is_opaque(), release == 8)
            } else if image.is_opaque() {
                5
            } else {
                6
            };
            let ty = template.ty(&caller)?;
            let pre = ArrayRefPre::new(&mut caller, ty);
            let result = ArrayRef::new(&mut caller, &pre, &Val::I32(0), (width * height) as u32)?;
            let mut packed = [0i32; 4096];
            let mut offset = 0;
            for chunk in rgba.chunks(4 * packed.len()) {
                let dst = &mut packed[..chunk.len() / 4];
                for (pixel, &[r, g, b, a]) in dst.iter_mut().zip(chunk.as_chunks::<4>().0) {
                    *pixel = match kind {
                        12 => i32::from(r != 0),
                        5 => i32::from_be_bytes([0, r, g, b]),
                        _ => i32::from_be_bytes([a, r, g, b]),
                    };
                }
                result.copy_i32_range_from_slice(&mut caller, offset, dst)?;
                offset += dst.len() as u32;
            }
            Ok((result, width, height, kind))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ImageEncode.name(),
        |mut caller: Caller<'_, T>,
         name: GuestArray,
         pixels: GuestArray,
         width: i32,
         height: i32,
         kind: i32,
         release: i32,
         options: Option<GuestArray>,
         template: GuestArray|
         -> Result<(GuestArray, i32)> {
            let name = string(&mut caller, &name)?;
            let opaque = !matches!(kind, 2 | 3 | 6 | 7);
            let tiff = release >= 9 && matches!(name.as_str(), "tiff" | "TIFF" | "TIF" | "tif");
            let format = if tiff {
                None
            } else {
                Some(match name.as_str() {
                    "jpeg" | "jpg" | "JPEG" | "JPG" if opaque && kind != 11 => ImageFormat::Jpeg,
                    // Java 8 tries the writer and reports a codec failure. Later
                    // releases reject images with alpha during writer selection.
                    "jpeg" | "jpg" | "JPEG" | "JPG" if release == 8 && !opaque => {
                        return Ok((template, -1));
                    }
                    "gif" | "GIF" => ImageFormat::Gif,
                    "png" | "PNG" => ImageFormat::Png,
                    "bmp" | "BMP" if opaque && kind != 11 => ImageFormat::Bmp,
                    "wbmp" | "WBMP" if kind == 12 => ImageFormat::Wbmp,
                    _ => return Ok((template, 0)),
                })
            };
            if !valid_size(width, height) || pixels.len(&caller)? != (width * height) as u32 {
                return Ok((template, -1));
            }
            let stride = width;
            let mut params = [1, 0, 0, 0, 0, width, height, 1, 1, 0, 0, 75, 0, 0, 0, 0, 3];
            if let Some(options) = options {
                // Older compiled writers have no BMP orientation slot.
                let len = (options.len(&caller)? as usize).clamp(12, params.len());
                options.copy_i32_range_to_slice(&mut caller, 0, &mut params[..len])?;
            }
            let [
                compression,
                tile_width,
                tile_height,
                x,
                y,
                w,
                h,
                dx,
                dy,
                ox,
                oy,
                quality,
                orientation,
                progressive,
                optimize,
                share_tables,
                compression_mode,
            ] = params;
            if format.is_none() && matches!(compression, 2..=4) && kind != 12 {
                // CCITT requires a one-bit sample. Do not quantize RGB silently.
                return Ok((template, -1));
            }
            let top_down = format == Some(ImageFormat::Bmp) && orientation != 0;
            let Some((x, width)) = samples(x, w, width, ox, dx) else {
                return Ok((template, -1));
            };
            let Some((y, height)) = samples(y, h, height, oy, dy) else {
                return Ok((template, -1));
            };
            let mut rgba = Vec::with_capacity((width * height * 4) as usize);
            let mut packed = [0i32; 4096];
            let mut copy = |mut offset: i32, mut count: i32| -> Result<()> {
                while count > 0 {
                    let n = count.min(1 + (packed.len() as i32 - 1) / dx);
                    let span = ((n - 1) * dx + 1) as usize;
                    pixels.copy_i32_range_to_slice(
                        &mut caller,
                        offset as u32,
                        &mut packed[..span],
                    )?;
                    for pixel in packed[..span].iter().step_by(dx as usize) {
                        let [a, r, g, b] = pixel.to_be_bytes();
                        rgba.extend_from_slice(&[r, g, b, a]);
                    }
                    count -= n;
                    if count > 0 {
                        offset += n * dx;
                    }
                }
                Ok(())
            };
            // The BMP encoder reverses rows. Reverse the sampled input once
            // during transfer so a negative DIB height needs no extra buffer.
            if top_down {
                for i in (0..height).rev() {
                    copy((y + i * dy) * stride + x, width)?;
                }
            } else if width == stride && dy == 1 {
                copy(y * stride, width * height)?;
            } else {
                for i in 0..height {
                    copy((y + i * dy) * stride + x, width)?;
                }
            }
            if format == Some(ImageFormat::Gif) {
                let interlaced = if options.is_some() && progressive != 3 {
                    progressive != 0
                } else {
                    !(2..=4).contains(&height)
                };
                let Some(bytes) = gif_codec::encode(width, height, rgba, interlaced) else {
                    return Ok((template, -1));
                };
                return Ok((bytes_array(&mut caller, &template, &bytes)?, 1));
            }
            let quality = quality.clamp(0, 100) as u8;
            if format == Some(ImageFormat::Jpeg) {
                let (Ok(w), Ok(h)) = (u16::try_from(width), u16::try_from(height)) else {
                    return Ok((template, -1));
                };
                if compression_mode == 0 {
                    return Ok((template, -1));
                }
                let tables = if let Some(opts) = options {
                    jpeg::tables(&mut caller, opts, 17)?
                } else {
                    vec![]
                };
                let mut bytes = Vec::new();
                let mut encoder = jpeg_encoder::Encoder::new(&mut bytes, quality);
                let mut wide = false;
                let mut color = jpeg_encoder::ColorType::Rgba;
                if !tables.is_empty() && compression_mode == 3 {
                    let Some(q) = jpeg_tables::read_quantizers(&tables, true) else {
                        return Ok((template, -1));
                    };
                    wide = q.iter().flatten().any(|&v| v > 255);
                    color =
                        jpeg_tables::prepare_pixels(&mut rgba, w, h, &q, encoder.sampling_factor());
                    jpeg_tables::configure(&mut encoder, &q);
                }
                encoder.set_progressive(progressive != 0);
                encoder.set_optimized_huffman_tables(optimize != 0);
                if encoder.encode(&rgba, w, h, color).is_err() {
                    return Ok((template, -1));
                }
                if !tables.is_empty() {
                    let mut emitted = Vec::new();
                    let keep = progressive != 0 || optimize != 0;
                    if jpeg_tables::separate(&mut bytes, 0, &mut emitted, keep, wide).is_none()
                        || (!keep
                            && jpeg_huffman::Recode::new(&emitted, &tables)
                                .and_then(|map| map.apply(&mut bytes, 0))
                                .is_none())
                    {
                        return Ok((template, -1));
                    }
                }
                return Ok((bytes_array(&mut caller, &template, &bytes)?, 1));
            }
            if format == Some(ImageFormat::Png)
                && (progressive != 0 || matches!(compression_mode, 0 | 2))
            {
                let output = png_output::Output {
                    width: width as usize,
                    height: height as usize,
                    depth: png::BitDepth::Eight,
                    color: if opaque {
                        png::ColorType::Rgb
                    } else {
                        png::ColorType::Rgba
                    },
                    interlaced: progressive != 0,
                    compression: compression_mode,
                    quality: quality.into(),
                };
                let channels = output.color.samples();
                let bytes = output.encode(|x, y, step, _, row| {
                    let start = (y * output.width + x) * 4;
                    for (dst, src) in row
                        .chunks_exact_mut(channels)
                        .zip(rgba[start..].chunks_exact(4).step_by(step))
                    {
                        dst.copy_from_slice(&src[..channels]);
                    }
                    Ok(())
                })?;
                return Ok((bytes_array(&mut caller, &template, &bytes)?, 1));
            }
            let info = ImageInfo::new(
                width,
                height,
                ColorType::Rgba8888,
                if opaque {
                    AlphaType::Opaque
                } else {
                    AlphaType::Unpremul
                },
            );
            let Some(image) = Image::from_raster_data_owned(info, rgba, width as usize * 4) else {
                return Ok((template, -1));
            };
            let Some(format) = format else {
                let tables = if compression == 7 && share_tables != 0 {
                    let mut data = vec![0u8; template.len(&caller)? as usize];
                    template.copy_i8_range_to_slice(&mut caller, 0, &mut data)?;
                    Some(data)
                } else {
                    None
                };
                let Some(bytes) = tiff::encode(
                    &image,
                    opaque,
                    compression,
                    tile_width,
                    tile_height,
                    quality,
                    tables.as_deref(),
                ) else {
                    return Ok((template, -1));
                };
                return Ok((bytes_array(&mut caller, &template, &bytes)?, 1));
            };
            let encoded = match format {
                ImageFormat::Png => PngEncoder::new().encode_bytes(&image),
                ImageFormat::Bmp => BmpEncoder::new().encode_bytes(&image).map(|mut bytes| {
                    opaque_bmp(&mut bytes, width as usize, height as usize);
                    if top_down {
                        bytes[22..26].copy_from_slice(&(-height).to_le_bytes());
                    }
                    bytes
                }),
                ImageFormat::Wbmp => WbmpEncoder::new().encode_bytes(&image),
                _ => return Ok((template, 0)),
            };
            match encoded {
                Ok(bytes) => Ok((bytes_array(&mut caller, &template, &bytes)?, 1)),
                Err(_) => Ok((template, -1)),
            }
        },
    )?;
    Ok(())
}

// The Skia BMP encoder writes bottom-up BGRA with an explicit alpha mask.
// ImageIO's opaque writer uses 24-bit BGR rows. Compact the codec's output in
// place so JDK readers don't report a spurious alpha channel or need V4 support.
fn opaque_bmp(bytes: &mut Vec<u8>, width: usize, height: usize) {
    const HEADER: usize = 54;
    const V4: usize = 122;
    if bytes.len() != V4 + width * height * 4
        || bytes[10..14] != (V4 as u32).to_le_bytes()
        || bytes[28..30] != 32u16.to_le_bytes()
    {
        return;
    }
    let stride = (width * 3).next_multiple_of(4);
    for row in 0..height {
        let src = V4 + row * width * 4;
        let dst = HEADER + row * stride;
        for x in 0..width {
            let start = src + x * 4;
            bytes.copy_within(start..start + 3, dst + x * 3);
        }
        bytes[dst + width * 3..dst + stride].fill(0);
    }
    let pixels = height * stride;
    bytes.truncate(HEADER + pixels);
    bytes[2..6].copy_from_slice(&((HEADER + pixels) as u32).to_le_bytes());
    bytes[10..14].copy_from_slice(&(HEADER as u32).to_le_bytes());
    bytes[14..18].copy_from_slice(&40u32.to_le_bytes());
    bytes[28..30].copy_from_slice(&24u16.to_le_bytes());
    bytes[30..34].fill(0);
    bytes[34..38].copy_from_slice(&(pixels as u32).to_le_bytes());
}
