//! Keep encoded bytes and straight-alpha RGBA on the host only for the duration
//! of one codec call. Java retains the resulting packed pixels in WasmGC.
mod gif_codec;
mod tiff;
use super::http::{GuestArray, string};
use crate::runtime_cli::http_io::bytes_array;
use javawc::wasm::archive_runtime::{Import, MODULE};
use skia_rs::core::{AlphaType, ColorType};
use skia_rs_codec::{
    BmpEncoder, EncoderQuality, Image, ImageEncoder, ImageFormat, ImageInfo, JpegEncoder,
    PngEncoder, WbmpEncoder, decode_image, get_image_dimensions,
};
use wasmtime::{ArrayRef, ArrayRefPre, Caller, ExternRef, Linker, Result, Rooted, Val};

// Do not let a small, compressed input request an unbounded decoder allocation.
const MAX_PIXELS: i32 = 64 * 1024 * 1024;
fn valid_size(width: i32, height: i32) -> bool {
    width > 0 && height > 0 && width.checked_mul(height).is_some_and(|n| n <= MAX_PIXELS)
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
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
            let image = if tiff {
                tiff::decode(&bytes)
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
         template: GuestArray|
         -> Result<(GuestArray, i32)> {
            let name = string(&mut caller, &name)?;
            let opaque = !matches!(kind, 2 | 3 | 6 | 7);
            let tiff = release >= 9 && matches!(name.as_str(), "tiff" | "TIFF" | "TIF" | "tif");
            let format = if tiff {
                None
            } else {
                Some(match name.as_str() {
                    "jpeg" | "jpg" | "JPEG" | "JPG" if opaque => ImageFormat::Jpeg,
                    // Java 8 tries the writer and reports a codec failure. Later
                    // releases reject images with alpha during writer selection.
                    "jpeg" | "jpg" | "JPEG" | "JPG" if release == 8 => return Ok((template, -1)),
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
            let mut rgba = Vec::with_capacity((width * height * 4) as usize);
            let mut packed = [0i32; 4096];
            let mut offset = 0;
            while offset < width * height {
                let n = packed.len().min((width * height - offset) as usize);
                pixels.copy_i32_range_to_slice(&mut caller, offset as u32, &mut packed[..n])?;
                for pixel in &packed[..n] {
                    let [a, r, g, b] = pixel.to_be_bytes();
                    rgba.extend_from_slice(&[r, g, b, a]);
                }
                offset += n as i32;
            }
            if format == Some(ImageFormat::Gif) {
                let Some(bytes) = gif_codec::encode(width, height, rgba) else {
                    return Ok((template, -1));
                };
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
                let Some(bytes) = tiff::encode(&image, opaque) else {
                    return Ok((template, -1));
                };
                return Ok((bytes_array(&mut caller, &template, &bytes)?, 1));
            };
            let encoded = match format {
                ImageFormat::Jpeg => {
                    JpegEncoder::with_quality(EncoderQuality::new(75)).encode_bytes(&image)
                }
                ImageFormat::Png => PngEncoder::new().encode_bytes(&image),
                ImageFormat::Bmp => BmpEncoder::new().encode_bytes(&image).map(|mut bytes| {
                    opaque_bmp(&mut bytes, width as usize, height as usize);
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
