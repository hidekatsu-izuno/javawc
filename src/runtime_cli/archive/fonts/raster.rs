//! Stream runs of equal coverage to the Java surface compositor. The Java
//! image remains the owner of its raster, including shared subimage storage.
use super::drawing;
use super::*;

struct Mask {
    width: usize,
    pixels: Vec<u8>,
}

impl Mask {
    fn span(&self, start: usize) -> (i32, i32, i32, i32, i32) {
        let Some(offset) = self
            .pixels
            .get(start..)
            .and_then(|row| row.iter().position(|&a| a != 0))
        else {
            return (0, 0, 0, 0, 0);
        };
        let pos = start + offset;
        let x = pos % self.width;
        let y = pos / self.width;
        let alpha = self.pixels[pos];
        let row = &self.pixels[pos..(y + 1) * self.width];
        let len = row.iter().position(|&a| a != alpha).unwrap_or(row.len());
        (
            x as i32,
            y as i32,
            len as i32,
            alpha as i32,
            (pos + len) as i32,
        )
    }
}

fn mask<T>(
    c: &mut Caller<'_, T>,
    width: i32,
    height: i32,
    bytes: Option<Vec<u8>>,
) -> Result<Option<Handle>> {
    let Some(pixels) = bytes else { return Ok(None) };
    if width <= 0
        || height <= 0
        || width.checked_mul(height).map(|n| n as usize) != Some(pixels.len())
    {
        return Ok(None);
    }
    ExternRef::new(
        c,
        Mask {
            width: width as usize,
            pixels,
        },
    )
    .map(Some)
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::GraphicsPath.name(),
        |mut c: Caller<'_, T>,
         width: i32,
         height: i32,
         tx: Option<Handle>,
         flags: i32,
         handle: Handle,
         dx: i32,
         dy: i32,
         fill: i32|
         -> Result<Option<Handle>> {
            use skia_rs::prelude::{PathBuilder, Style};
            let vertices = &get::<clip::Clip, _>(&c, &handle)?.vertices;
            let pixels = drawing::mask(
                width,
                height,
                affine::load(&c, tx)?,
                flags & 1 != 0,
                |canvas, paint| {
                    if vertices.len() < 3 {
                        return;
                    }
                    let mut path = PathBuilder::new();
                    for (i, &[x, y]) in vertices.iter().enumerate() {
                        let (x, y) = ((x + dx as f64) as f32, (y + dy as f64) as f32);
                        if i == 0 {
                            path.move_to(x, y);
                        } else {
                            path.line_to(x, y);
                        }
                    }
                    path.close();
                    if fill == 0 {
                        paint.set_style(Style::Stroke);
                    }
                    canvas.draw_path(&path.build(), paint);
                },
            );
            mask(&mut c, width, height, pixels)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::GraphicsCurve.name(),
        |mut c: Caller<'_, T>,
         width: i32,
         height: i32,
         transform: Option<Handle>,
         flags: i32,
         op: i32,
         x: i32,
         y: i32,
         w: i32,
         h: i32,
         a: i32,
         b: i32| {
            use skia_rs::prelude::{Rect, Style};
            let fill = op & 1 != 0;
            let pixels = drawing::mask(
                width,
                height,
                affine::load(&c, transform)?,
                flags & 1 != 0,
                |canvas, paint| {
                    if w <= 0 || h <= 0 {
                        return;
                    }
                    if !fill {
                        paint.set_style(Style::Stroke);
                    }
                    let shift = if fill { 0. } else { 0.5 };
                    let r = Rect::from_xywh(x as f32 + shift, y as f32 + shift, w as f32, h as f32);
                    if op < 2 {
                        // Java angles increase counterclockwise in screen space.
                        canvas.draw_arc(
                            &r,
                            -((a % 360) as f32),
                            -(b.clamp(-360, 360) as f32),
                            fill,
                            paint,
                        );
                    } else {
                        canvas.draw_round_rect(
                            &r,
                            a.saturating_abs().min(w) as f32 / 2.,
                            b.saturating_abs().min(h) as f32 / 2.,
                            paint,
                        );
                    }
                },
            );
            mask(&mut c, width, height, pixels)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::GraphicsPolygon.name(),
        |mut c: Caller<'_, T>,
         width: i32,
         height: i32,
         transform: Option<Handle>,
         flags: i32,
         kind: i32,
         xs: GuestArray,
         ys: GuestArray,
         n: i32,
         dx: i32,
         dy: i32| {
            use skia_rs::prelude::{FillType, PathBuilder, Style};
            let mut path = PathBuilder::with_fill_type(FillType::EvenOdd);
            let mut x = [0; 1024];
            let mut y = [0; 1024];
            let mut offset = 0;
            while offset < n {
                let count = (n - offset).min(x.len() as i32) as usize;
                xs.copy_i32_range_to_slice(&mut c, offset as u32, &mut x[..count])?;
                ys.copy_i32_range_to_slice(&mut c, offset as u32, &mut y[..count])?;
                for i in 0..count {
                    let shift = if kind == 2 { 0. } else { 0.5 };
                    let px = x[i].wrapping_add(dx) as f32 + shift;
                    let py = y[i].wrapping_add(dy) as f32 + shift;
                    if offset == 0 && i == 0 {
                        path.move_to(px, py);
                    } else {
                        path.line_to(px, py);
                    }
                }
                offset += count as i32;
            }
            if kind != 0 {
                path.close();
            }
            let pixels = drawing::mask(
                width,
                height,
                affine::load(&c, transform)?,
                flags & 1 != 0,
                |canvas, paint| {
                    if kind != 2 {
                        paint.set_style(Style::Stroke);
                    }
                    canvas.draw_path(&path.build(), paint);
                },
            );
            mask(&mut c, width, height, pixels)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::GraphicsShape.name(),
        |mut c: Caller<'_, T>,
         width: i32,
         height: i32,
         transform: Option<Handle>,
         flags: i32,
         op: i32,
         x: i32,
         y: i32,
         a: i32,
         b: i32| {
            let matrix = affine::load(&c, transform)?;
            mask(
                &mut c,
                width,
                height,
                drawing::shape(width, height, matrix, flags & 1 != 0, op, [x, y, a, b]),
            )
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::GraphicsGlyphs.name(),
        |mut c: Caller<'_, T>,
         width: i32,
         height: i32,
         transform: Option<Handle>,
         flags: i32,
         h: Handle,
         size: f32,
         vector: Option<Handle>,
         text: Option<GuestArray>,
         x: f32,
         y: f32| {
            let face = get::<Arc<Face>, _>(&c, &h)?.clone();
            let pixels = if let Some(vector) = vector {
                let (glyphs, _) = get::<(Vec<Glyph>, f32), _>(&c, &vector)?;
                drawing::glyphs(
                    width,
                    height,
                    affine::load(&c, transform)?,
                    flags & 2 != 0,
                    &face,
                    size,
                    glyphs,
                    x,
                    y,
                )
            } else {
                let units =
                    super::super::http::units(&mut c, &text.context("missing glyph input")?)?;
                let (mut glyphs, _, _) = face.layout(&units, size);
                let mut shift = 0.;
                for glyph in &mut glyphs {
                    if flags & 4 != 0 {
                        break;
                    }
                    glyph.x += shift;
                    shift += glyph.advance.round() - glyph.advance;
                }
                drawing::glyphs(
                    width,
                    height,
                    affine::load(&c, transform)?,
                    flags & 2 != 0,
                    &face,
                    size,
                    &glyphs,
                    x,
                    y,
                )
            };
            mask(&mut c, width, height, pixels)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::GraphicsSpan.name(),
        |c: Caller<'_, T>, h: Handle, start: i32| -> Result<_> {
            Ok(get::<Mask, _>(&c, &h)?.span(start as usize))
        },
    )?;
    Ok(())
}
