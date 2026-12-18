//! Keep encoded bytes and straight-alpha RGBA on the host only for the duration
//! of one codec call. Java retains the resulting packed pixels in WasmGC.
mod bmp;
mod cmyk;
use javawc::wasm::archive_runtime::image_storage::CMYK8;
mod gif_codec;
mod gray_png;
mod jpeg;
mod jpeg_huffman;
mod jpeg_tables;
mod png_bands;
mod png_output;
mod reader;
mod tiff;
use super::http::{GuestArray, string};
use crate::runtime_cli::http_io::bytes_array;
use javawc::wasm::archive_runtime::{Import, MODULE};
use skia_rs::core::{AlphaType, ColorType};
use skia_rs_codec::{
    Image, ImageEncoder, ImageFormat, ImageInfo, PngEncoder, WbmpEncoder, decode_image,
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
    linker.func_wrap(MODULE, Import::ImageCmyk.name(), cmyk::convert)?;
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
            let buffer = super::structured::take_bytes(&caller, &input)?;
            let bytes = buffer.as_slice();
            let format = ImageFormat::from_magic(bytes);
            let tiff = release >= 9 && tiff::magic(bytes);
            if format == ImageFormat::Bmp
                && let Some(raster) = bmp::Raster::open(bytes)
            {
                return raster.into_guest(&mut caller, template);
            }
            let (format, bytes) = if format == ImageFormat::Bmp
                && let Some((inner, range)) = bmp::embedded(bytes)
            {
                (inner, &bytes[range])
            } else {
                (format, bytes)
            };
            if format == ImageFormat::Gif {
                return gif_codec::decode(&mut caller, bytes, template);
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
                && let Some(samples) = gray_png::Samples::decode(bytes, false, release != 8)
            {
                return samples.into_guest(&mut caller, template);
            }
            let jpeg_channels = (format == ImageFormat::Jpeg)
                .then(|| jpeg::components(bytes))
                .flatten();
            let image;
            let planes;
            let (rgba, width, height, kind) = if jpeg_channels == Some(4) {
                let Some((w, h)) = get_image_dimensions(bytes).ok() else {
                    return Ok((template, 0, 0, -1));
                };
                let Some(data) = cmyk::decode(bytes, w, h) else {
                    return Ok((template, 0, 0, -1));
                };
                planes = data;
                (planes.as_slice(), w, h, CMYK8)
            } else {
                let decoded = if tiff {
                    match tiff::decode(bytes, 0) {
                        Some(tiff::Decoded::Samples(samples)) => {
                            return samples.into_guest(&mut caller, template);
                        }
                        Some(tiff::Decoded::Color(image)) => Some(image),
                        None => None,
                    }
                } else {
                    get_image_dimensions(bytes)
                        .ok()
                        .filter(|&(w, h)| valid_size(w, h))
                        .and_then(|_| decode_image(bytes).ok())
                };
                let Some(decoded) = decoded else {
                    return Ok((template, 0, 0, -1));
                };
                image = decoded;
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
                let kind = if jpeg_channels == Some(1) {
                    10
                } else if tiff && image.alpha_type() == AlphaType::Premul {
                    7
                } else if format == ImageFormat::Wbmp {
                    12 // TYPE_BYTE_BINARY stores palette indices.
                } else if format == ImageFormat::Png
                    && matches!(bytes.get(24..26), Some([8, 2 | 6]))
                {
                    reader::png_default(bytes[25], !image.is_opaque(), release == 8)
                } else if image.is_opaque() {
                    5
                } else {
                    6
                };
                (rgba, width, height, kind)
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
                        10 => i32::from(r),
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
            let jpeg_name = matches!(name.as_str(), "jpeg" | "jpg" | "JPEG" | "JPG");
            let (bands, table_base) = if jpeg_name || tiff {
                write_bands(&mut caller, options)?
            } else {
                (None, 17)
            };
            if jpeg_name && kind == 11 && bands.as_deref() == Some(&[]) {
                return Ok((template, -2));
            }
            let format = if tiff {
                None
            } else {
                Some(match name.as_str() {
                    "jpeg" | "jpg" | "JPEG" | "JPG"
                        if (opaque || bands.is_some()) && kind != 11 =>
                    {
                        ImageFormat::Jpeg
                    }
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
            if !valid_size(width, height) {
                return Ok((template, -1));
            }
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
            use javawc::wasm::archive_runtime::image_storage::{GRAY_INDEXED, GRAY2, GRAY4};
            use jpeg_encoder::ColorType as Input;
            let gif_raw = format == Some(ImageFormat::Gif)
                && tile_width > 0
                && matches!(kind, 10 | 12 | 13 | GRAY2 | GRAY4 | GRAY_INDEXED);
            let single_kind = if gif_raw
                || (tiff
                    && orientation > 0
                    && matches!(kind, 10..=13 | GRAY2 | GRAY4 | GRAY_INDEXED))
            {
                kind
            } else {
                0
            };
            let tiff_raw = tiff && single_kind != 0
                || (tiff && matches!(kind, 1..=7) && bands.is_some() && orientation > 0);
            let associated = tiff_raw && matches!(kind, 3 | 7);
            let bmp_raw = format == Some(ImageFormat::Bmp) && tile_width > 0;
            let raw = bmp_raw
                || gif_raw
                || tiff_raw
                || (jpeg_name && matches!(kind, 1..=10) && tile_width > 0);
            let packed_jpeg = jpeg_name && raw && matches!(kind, 8 | 9);
            let gray = raw && kind == 10;
            let (stride, base) = if tiff_raw {
                (orientation, progressive)
            } else if raw {
                (tile_width, tile_height)
            } else {
                (width, 0)
            };
            let end =
                i64::from(base) + i64::from(height - 1) * i64::from(stride) + i64::from(width);
            let len = pixels.len(&caller)?;
            if stride < width
                || base < 0
                || end > i64::from(len.min(i32::MAX as u32))
                || (!raw && end != i64::from(len))
            {
                return Ok((template, -1));
            }
            let mut order = [0, 1, 2];
            let mut color = if gray { Input::Luma } else { Input::Rgba };
            let mut tiff_order = [0, 1, 2, 3];
            if single_kind != 0 {
                if bands.as_deref().is_some_and(|list| list != [0]) {
                    return Ok((template, -2));
                }
            } else if tiff_raw {
                let channels = if opaque { 3 } else { 4 };
                if let Some(order) = bands.filter(|v| v.len() == channels) {
                    for (slot, index) in tiff_order.iter_mut().zip(order) {
                        if index as usize >= channels {
                            return Ok((template, -2));
                        }
                        *slot = index as usize;
                    }
                }
            } else if let Some(bands) = bands.filter(|_| jpeg_name && !matches!(kind, 12 | 13)) {
                let channels = if gray {
                    1
                } else if opaque {
                    3
                } else {
                    4
                };
                if bands.len() > channels {
                    return Ok((template, -1));
                }
                if bands.is_empty() || bands.iter().any(|&v| v as usize >= channels) {
                    return Ok((template, -2));
                }
                // DirectColorModel requires all four components for coerceData.
                // ComponentColorModel selects the bands again on the child.
                if (kind == 3 && bands.len() < 4)
                    || (kind == 7 && bands.iter().any(|&v| v as usize >= bands.len()))
                {
                    return Ok((template, -2));
                }
                // A subset has no source color model. JPEG interprets three
                // such samples directly as YCbCr and a single sample as luma.
                color = match bands.len() {
                    1 => Input::Luma,
                    3 if channels == 4 => Input::Ycbcr,
                    3 => Input::Rgba,
                    _ => return Ok((template, -1)),
                };
                for (dst, src) in order.iter_mut().zip(bands) {
                    *dst = src as usize;
                }
            }
            if format.is_none() && matches!(compression, 2..=4) && kind != 12 {
                // CCITT requires a one-bit sample. Do not quantize RGB silently.
                return Ok((template, -1));
            }
            let Some((x, width)) = samples(x, w, width, ox, dx) else {
                return Ok((template, -1));
            };
            let Some((y, height)) = samples(y, h, height, oy, dy) else {
                return Ok((template, -1));
            };
            if format == Some(ImageFormat::Bmp) {
                let output = bmp::Output {
                    // Older Wasm modules pass an array converted by getRGB.
                    kind: if bmp_raw { kind } else { 5 },
                    width,
                    height,
                    top_down: orientation != 0,
                    base: base + y * stride + x,
                    stride,
                    dx,
                    dy,
                };
                let bytes = output.encode(&mut caller, pixels)?;
                return Ok((bytes_array(&mut caller, &template, &bytes)?, 1));
            }
            let components = match color {
                _ if single_kind == 11 => 2,
                _ if single_kind != 0 => 1,
                Input::Luma => 1,
                Input::Ycbcr => 3,
                _ => 4,
            };
            let mut rgba = Vec::with_capacity((width * height * components) as usize);
            let mut packed = [0i32; 4096];
            let mut copy = |mut offset: i32, mut count: i32| -> Result<()> {
                while count > 0 {
                    let n = count.min(1 + (packed.len() as i32 - 1) / dx);
                    let span = ((n - 1) * dx + 1) as usize;
                    pixels.copy_i32_range_to_slice(
                        &mut caller,
                        (base + offset) as u32,
                        &mut packed[..span],
                    )?;
                    for pixel in packed[..span].iter().step_by(dx as usize) {
                        if single_kind != 0 {
                            if single_kind == 11 {
                                rgba.extend((*pixel as u16).to_le_bytes());
                            } else {
                                rgba.push(*pixel as u8);
                            }
                            continue;
                        }
                        if packed_jpeg {
                            jpeg::push_packed(
                                &mut rgba,
                                *pixel,
                                kind,
                                order,
                                matches!(color, Input::Luma),
                            );
                            continue;
                        }
                        let [a, r, g, b] = pixel.to_be_bytes();
                        let samples = if raw && kind == 4 {
                            [b, g, r, a]
                        } else {
                            [r, g, b, a]
                        };
                        match color {
                            Input::Luma => rgba.push(if gray { b } else { samples[order[0]] }),
                            Input::Ycbcr if raw && kind == 7 => {
                                let mut child = order.map(|i| samples[i]);
                                // coerceData treats the child's last band as alpha.
                                if child[2] != 0 {
                                    let inv = 1.0f32 / (child[2] as f32 * (1.0 / 255.0));
                                    for v in &mut child[..2] {
                                        *v = (*v as f32 * inv + 0.5) as u32 as u8;
                                    }
                                }
                                rgba.extend(order.map(|i| child[i]));
                            }
                            Input::Ycbcr => rgba.extend(order.map(|i| samples[i])),
                            _ if tiff_raw => rgba.extend(tiff_order.map(|i| samples[i])),
                            _ if order == [0, 1, 2] => rgba.extend(samples),
                            _ => rgba.extend([
                                samples[order[0]],
                                samples[order[1]],
                                samples[order[2]],
                                a,
                            ]),
                        }
                    }
                    count -= n;
                    if count > 0 {
                        offset += n * dx;
                    }
                }
                Ok(())
            };
            let interlaced = if options.is_some() && progressive != 3 {
                progressive != 0
            } else {
                !(2..=4).contains(&height)
            };
            // An indexed GIF can be collected directly in LZW input order.
            if gif_raw && interlaced {
                for (start, step) in gif_codec::PASSES {
                    for i in (start as i32..height).step_by(step) {
                        copy((y + i * dy) * stride + x, width)?;
                    }
                }
            } else if width == stride && dy == 1 {
                copy(y * stride, width * height)?;
            } else {
                for i in 0..height {
                    copy((y + i * dy) * stride + x, width)?;
                }
            }
            if format == Some(ImageFormat::Gif) {
                let encoded = if gif_raw {
                    gif_codec::encode_samples(width, height, &rgba, interlaced, kind)
                } else {
                    gif_codec::encode(width, height, rgba, interlaced)
                };
                let Some(bytes) = encoded else {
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
                    jpeg::tables(&mut caller, opts, table_base)?
                } else {
                    vec![]
                };
                let mut bytes = Vec::new();
                let mut encoder = jpeg_encoder::Encoder::new(&mut bytes, quality);
                let mut wide = false;
                if !tables.is_empty() && compression_mode == 3 {
                    let Some(q) = jpeg_tables::read_quantizers(&tables, true) else {
                        return Ok((template, -1));
                    };
                    wide = q.iter().flatten().any(|&v| v > 255);
                    if color == Input::Rgba {
                        color = jpeg_tables::prepare_pixels(
                            &mut rgba,
                            w,
                            h,
                            &q,
                            encoder.sampling_factor(),
                        );
                    }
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
            let alpha = if opaque {
                AlphaType::Opaque
            } else if associated {
                AlphaType::Premul
            } else {
                AlphaType::Unpremul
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
                    tiff::Source {
                        width,
                        height,
                        pixels: &rgba,
                        alpha,
                        single_kind,
                    },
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
            let info = ImageInfo::new(width, height, ColorType::Rgba8888, alpha);
            let Some(image) = Image::from_raster_data_owned(info, rgba, width as usize * 4) else {
                return Ok((template, -1));
            };
            let encoded = match format {
                ImageFormat::Png => PngEncoder::new().encode_bytes(&image),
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

// TIFF and JPEG may append the source band list after the common options.
// Old JPEG writers append a table byte count directly at offset 17. A valid
// tables-only stream with DQT or DHT segments is longer than four bytes.
fn write_bands<T>(
    c: &mut Caller<'_, T>,
    opts: Option<GuestArray>,
) -> Result<(Option<Vec<i32>>, u32)> {
    let Some(opts) = opts else {
        return Ok((None, 17));
    };
    let len = opts.len(&*c)?;
    if len > 17 {
        let mut count = [0];
        opts.copy_i32_range_to_slice(&mut *c, 17, &mut count)?;
        let n = count[0] as u32;
        if n <= 4 && len >= 18 + n {
            let mut bands = vec![0; n as usize];
            opts.copy_i32_range_to_slice(&mut *c, 18, &mut bands)?;
            return Ok((Some(bands), 18 + n));
        }
    }
    Ok((None, 17))
}
