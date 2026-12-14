//! Snapshot scaled images and disjoint copies for Java2D image sampling.
use super::*;
use skia_rs::{
    core::{AlphaType, ColorType, ImageInfo},
    paint::shader::{ImageShader, SamplingOptions, Shader, TileMode},
};

struct Blit {
    shader: ImageShader,
    cubic: bool,
    inverse: Option<affine::Matrix>,
    source: [i32; 2],
    left: i32,
    top: i32,
    width: i32,
    rows: i32,
    x: i32,
    y: i32,
    scale_x: f64,
    scale_y: f64,
}

impl Blit {
    fn pixel(&self, x: i32, y: i32) -> i32 {
        let (x, y) = (x as f64 + 0.5, y as f64 + 0.5);
        let (u, v) = if let Some([a, b, c, d, e, f]) = self.inverse {
            (a * x + c * y + e, b * x + d * y + f)
        } else {
            (x, y)
        };
        let sx = (u - self.x as f64) * self.scale_x;
        let sy = (v - self.y as f64) * self.scale_y;
        if !(sx >= 0. && sx < self.source[0] as f64 && sy >= 0. && sy < self.source[1] as f64) {
            return 0;
        }
        let pixel = if self.cubic {
            self.bicubic(sx, sy)
        } else {
            self.shader.sample(sx as f32, sy as f32)
        };
        pixel.unpremul().to_color().as_u32() as i32
    }
    // Catmull-Rom filtering on premultiplied texels. Use the shader's
    // clamp mode at the boundary and normalize negative lobes before
    // returning to the Java straight-alpha representation.
    fn bicubic(&self, x: f64, y: f64) -> skia_rs::core::Color4f {
        use skia_rs::core::Color4f;
        fn weights(x: f64) -> [f32; 4] {
            let t = x - x.floor();
            let u = 1. - t;
            let w0 = (-128. * t * u * u).round();
            let w3 = (-128. * u * t * t).round();
            let right = (256. * t * (0.5 + 1.5 * t - t * t)).round_ties_even();
            [w0, 256. - right - w0, right - w3, w3].map(|v| v as f32 / 256.)
        }
        let (x, y) = (x - 0.5, y - 0.5);
        let wx = weights(x);
        let wy = weights(y);
        let mut sum = [0f32; 4];
        for (j, b) in wy.into_iter().enumerate() {
            for (i, a) in wx.into_iter().enumerate() {
                let c = self.shader.sample(
                    x.floor() as f32 + i as f32 - 0.5,
                    y.floor() as f32 + j as f32 - 0.5,
                );
                for (out, sample) in sum.iter_mut().zip([c.r, c.g, c.b, c.a]) {
                    *out += sample * a * b
                }
            }
        }
        let alpha = sum[3].clamp(0., 1.);
        let [r, g, b, _] = sum.map(|v| v.clamp(0., alpha));
        Color4f::new(r, g, b, alpha)
    }

    fn span(&self, mut start: i32) -> (i32, i32, i32, i32, i32) {
        while self.width > 0 && start / self.width < self.rows {
            let x = self.left + start % self.width;
            let y = self.top + start / self.width;
            let p = self.pixel(x, y);
            let mut end = x + 1;
            while end < self.left + self.width && self.pixel(end, y) == p {
                end += 1;
            }
            start += end - x;
            if (p as u32) >> 24 != 0 {
                return (x, y, end - x, p, start);
            }
        }
        (0, 0, 0, 0, 0)
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::GraphicsImage.name(),
        |mut c: Caller<'_, T>,
         tw: i32,
         th: i32,
         transform: Option<Handle>,
         flags: i32,
         pixels: GuestArray,
         sw: i32,
         sh: i32,
         x: i32,
         y: i32,
         w: i32,
         h: i32|
         -> Result<Option<Handle>> {
            let Some(n) = sw
                .checked_mul(sh)
                .filter(|&n| n > 0 && n <= 64 * 1024 * 1024)
            else {
                return Ok(None);
            };
            if pixels.len(&c)? != n as u32 || tw.checked_mul(th).is_none() {
                return Ok(None);
            }
            let Ok(info) = ImageInfo::new(sw, sh, ColorType::Rgba8888, AlphaType::Unpremul) else {
                return Ok(None);
            };
            let mut rgba = Vec::with_capacity(n as usize * 4);
            let mut packed = [0; 4096];
            let mut offset = 0;
            while offset < n {
                let count = (n - offset).min(packed.len() as i32) as usize;
                pixels.copy_i32_range_to_slice(&mut c, offset as u32, &mut packed[..count])?;
                for pixel in &packed[..count] {
                    let [a, r, g, b] = pixel.to_be_bytes();
                    rgba.extend_from_slice(&[r, g, b, a]);
                }
                offset += count as i32;
            }
            let shader = ImageShader::with_pixels(
                Arc::new(rgba),
                info,
                TileMode::Clamp,
                TileMode::Clamp,
                if flags & 8 != 0 {
                    SamplingOptions::LINEAR
                } else {
                    SamplingOptions::NEAREST
                },
            );
            let x2 = x.saturating_add(w);
            let y2 = y.saturating_add(h);
            let matrix = affine::load(&c, transform)?;
            let inverse = matrix.and_then(affine::inverse);
            let (px, py, pw, ph) = match matrix {
                Some(_) if inverse.is_none() => (0, 0, 0, 0),
                Some(m) => affine::bounds(
                    m,
                    x.min(x2),
                    y.min(y2),
                    w.saturating_abs(),
                    h.saturating_abs(),
                ),
                None => (x.min(x2), y.min(y2), w.saturating_abs(), h.saturating_abs()),
            };
            let left = px.clamp(0, tw);
            let top = py.clamp(0, th);
            let blit = Blit {
                shader,
                cubic: flags & 16 != 0,
                inverse,
                source: [sw, sh],
                left,
                top,
                width: px.saturating_add(pw).clamp(0, tw) - left,
                rows: py.saturating_add(ph).clamp(0, th) - top,
                x,
                y,
                scale_x: sw as f64 / w as f64,
                scale_y: sh as f64 / h as f64,
            };
            ExternRef::new(&mut c, blit).map(Some)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::GraphicsImageSpan.name(),
        |c: Caller<'_, T>, h: Handle, start: i32| -> Result<_> {
            Ok(get::<Blit, _>(&c, &h)?.span(start))
        },
    )?;
    Ok(())
}
