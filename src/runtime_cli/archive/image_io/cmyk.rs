//! Four-component JPEG data without an embedded color profile.
//! Keep the K sample intact until BufferedImage requests sRGB pixels.
use super::*;
use jpeg_decoder::{Decoder, PixelFormat};

pub(super) fn decode(bytes: &[u8], width: i32, height: i32) -> Option<Vec<u8>> {
    if !valid_size(width, height) {
        return None;
    }
    let len = width as usize * height as usize * 4;
    let mut decoder = Decoder::new(bytes);
    decoder.set_max_decoding_buffer_size(len);
    decoder.read_info().ok()?;
    let info = decoder.info()?;
    if info.pixel_format != PixelFormat::CMYK32
        || (i32::from(info.width), i32::from(info.height)) != (width, height)
    {
        return None;
    }
    decoder.decode().ok().filter(|pixels| pixels.len() == len)
}

// Match the float intermediates of SimpleCMYKColorSpace. Rounding before
// the transfer function changes the dark end of the sRGB ramp.
pub(super) fn convert(pixel: i32, store: i32) -> i32 {
    let [high, a, b, c] = pixel.to_be_bytes();
    let unit = |v: u8| f32::from(v) / 255.0;
    let sample = |v: f32| (v * 255.0 + 0.5) as u8;
    if store == 0 {
        let light = 1.0 - unit(high);
        let rgb = |ink| {
            let linear = light * (1.0 - unit(ink));
            sample(if linear < 0.0031308 {
                12.92 * linear
            } else {
                (1.055 * f64::from(linear).powf(1.0 / 2.4) - 0.055) as f32
            })
        };
        i32::from_be_bytes([255, rgb(a), rgb(b), rgb(c)])
    } else {
        let [cyan, magenta, yellow] = [a, b, c].map(|v| {
            let v = unit(v);
            1.0 - if v < 0.040449936 {
                v / 12.92
            } else {
                ((f64::from(v) + 0.055) / 1.055).powf(2.4) as f32
            }
        });
        let black = cyan.min(magenta).min(yellow);
        if black == 1.0 {
            return i32::from_be_bytes([255, 0, 0, 0]);
        }
        let ink = |v| sample((v - black) / (1.0 - black));
        i32::from_be_bytes([sample(black), ink(cyan), ink(magenta), ink(yellow)])
    }
}
