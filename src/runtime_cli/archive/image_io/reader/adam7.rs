//! Partial reads stop at the last requested Adam7 pass. PNG shares one
//! Deflate stream across passes, so preceding pass rows must be consumed.
use super::*;
use gray_png::Samples;
use javawc::wasm::archive_runtime::image_storage::{SPARSE_RGB, SPARSE_SAMPLE};
use png::ColorType;

// In sampled coordinates the source Adam7 pattern still repeats every
// eight rows and columns, including after cropping and subsampling.
fn pass_mask(x: &Axis, y: &Axis, min: i32, count: i32) -> [i32; 8] {
    let mut mask = [0; 8];
    for (pass, &(x0, y0, dx, dy)) in png_output::ADAM7.iter().enumerate() {
        if (pass as i32) < min || pass as i32 >= min.saturating_add(count) {
            continue;
        }
        for (row, bits) in mask.iter_mut().enumerate() {
            let sy = (y.start + row * (y.step % 8)) % 8;
            if sy % dy != y0 {
                continue;
            }
            for col in 0..8 {
                if (x.start + col * (x.step % 8)) % dx == x0 {
                    *bits |= 1 << col;
                }
            }
        }
    }
    mask
}

pub(super) fn read<T>(
    c: &mut Caller<'_, T>,
    template: GuestArray,
    src: &Source,
    options: &[i32; 14],
    [min, count]: [i32; 2],
    x: &Axis,
    y: &Axis,
    selection: Option<&[i32; 12]>,
    palette: &mut indexed::Output,
) -> Result<ResultImage> {
    let failed = || (template, 0, 0, 0, 0, -1);
    let existing = options[10] > 0;
    let target = options[12];
    let (mut reader, layout) = if let Some((reader, kind, colors)) = Samples::reader(
        &src.data,
        existing,
        gray_png::Layout::use_key(src.java8, target),
        palette.enabled(),
    ) {
        let mut layout = kind;
        if !existing {
            let Some(output) = src.sample_destination(layout.kind, &colors, target) else {
                return Ok(failed());
            };
            layout.kind = output;
            if target == 0 {
                palette.set(c, template, &colors)?;
            }
        }
        (reader, Some(layout))
    } else {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(src.data.as_slice()));
        if selection.is_none() && src.data[25] != 0 {
            decoder.set_transformations(png::Transformations::normalize_to_color8());
        }
        let Ok(reader) = decoder.read_info() else {
            return Ok(failed());
        };
        (reader, None)
    };
    let info = reader.info();
    let (width, height) = (src.width as usize, src.height as usize);
    if info.size() != (width as u32, height as u32)
        || (!info.interlaced && selection.is_none())
        || info.animation_control.is_some()
    {
        return Ok(failed());
    }
    let (color, depth) = reader.output_color_type();
    let raw = layout.is_some();
    let transparency = info.trns.as_deref().and_then(|key| match key {
        [v] => Some(i32::from(*v)),
        [hi, lo] => Some(i32::from(u16::from_be_bytes([*hi, *lo]))),
        _ => None,
    });
    let interlaced = info.interlaced;
    let kind = if selection.is_some() && existing {
        target
    } else if let Some(gray) = layout {
        let kind = gray.kind;
        if existing && !gray.accepts(target) {
            return Ok((template, 0, 0, 0, 0, -2));
        }
        kind
    } else if src.data[24] == 8 && matches!(src.data[25], 2 | 6) {
        match src.png_destination(info.trns.is_some(), existing, target) {
            Ok(kind) => kind,
            Err(status) => return Ok((template, 0, 0, 0, 0, status)),
        }
    } else if matches!(color, ColorType::Rgb) {
        5
    } else {
        6
    };
    let (w, h) = if existing {
        (x.count, y.count)
    } else {
        (x.dst + x.count, y.dst + y.count)
    };
    let mapping = if let Some(extra) = selection {
        match bands::Mapping::new(info, kind, extra, src.java8) {
            Ok(mapping) => Some(mapping),
            Err(status) => return Ok((template, 0, 0, 0, 0, status)),
        }
    } else {
        None
    };
    let direct = mapping.is_some() && existing;
    let (result, base, stride) = if direct {
        let Some((base, stride)) =
            bands::destination(options, selection.unwrap(), template.len(&*c)?)
        else {
            return Ok(failed());
        };
        (template, base, stride)
    } else {
        let ty = template.ty(&*c)?;
        let pre = ArrayRefPre::new(&mut *c, ty);
        let result = ArrayRef::new(
            &mut *c,
            &pre,
            &Val::I32(0),
            (w * h) as u32 + if existing { 8 } else { 0 },
        )?;
        if existing {
            result.copy_i32_range_from_slice(
                &mut *c,
                (w * h) as u32,
                &pass_mask(x, y, min, count),
            )?;
        }
        (result, 0, w)
    };
    let mut chunk = [0i32; 4096];
    let passes: &[_] = if interlaced {
        &png_output::ADAM7
    } else {
        &[(0, 0, 1, 1)]
    };
    for (pass, &(x0, y0, dx, dy)) in passes.iter().enumerate() {
        if pass as i32 >= min.saturating_add(count) {
            break;
        }
        if width <= x0 {
            continue;
        }
        let column = (0..dx.min(x.count)).find(|&i| (x.start + i * x.step) % dx == x0);
        // Adam7 strides are powers of two. Intersect the pass grid with
        // the requested sampling grid in output coordinates.
        let step = (dx >> x.step.trailing_zeros().min(dx.trailing_zeros())).max(1);
        for sy in (y0..height).step_by(dy) {
            let Ok(Some(row)) = reader.next_row() else {
                return Ok(failed());
            };
            if (pass as i32) < min || sy < y.start || !(sy - y.start).is_multiple_of(y.step) {
                continue;
            }
            let Some(column) = column else {
                continue;
            };
            let j = (sy - y.start) / y.step;
            if j >= y.count {
                continue;
            }
            let data = row.data();
            let offset = if direct {
                base + (j + y.dst) * stride + x.dst
            } else if existing {
                j * w
            } else {
                (j + y.dst) * w + x.dst
            };
            // Preserve samples from previous passes in the guest output.
            // At most one short row segment is copied back at a time.
            for first in (column..x.count).step_by(chunk.len()) {
                let len = chunk.len().min(x.count - first);
                let dst = (offset + first) as u32;
                if direct {
                    result.copy_i32_range_to_slice(&mut *c, dst, &mut chunk[..len])?;
                } else if step > 1 {
                    if pass as i32 == min || y0 != 0 {
                        chunk[..len].fill(0);
                    } else {
                        result.copy_i32_range_to_slice(&mut *c, dst, &mut chunk[..len])?;
                    }
                }
                for i in (0..len).step_by(step) {
                    let sx = x.start + (first + i) * x.step;
                    let px = &mut chunk[i];
                    let col = sx / dx;
                    *px = if let Some(ref mapping) = mapping {
                        mapping.transfer(data, col, *px)
                    } else if let Some(gray) = layout {
                        gray.sample(data, col, if existing { target } else { kind })
                    } else {
                        let pos = col * color.samples();
                        let (r, g, b, a) = match color {
                            ColorType::Rgb => (data[pos], data[pos + 1], data[pos + 2], 255),
                            ColorType::Rgba => {
                                (data[pos], data[pos + 1], data[pos + 2], data[pos + 3])
                            }
                            ColorType::GrayscaleAlpha => {
                                (data[pos], data[pos], data[pos], data[pos + 1])
                            }
                            ColorType::Grayscale => {
                                let value = Samples::row_sample(Samples::kind(depth), data, col);
                                let transparent = transparency == Some(value);
                                let v = Samples::scale(Samples::kind(depth), value, 10) as u8;
                                (v, v, v, if transparent { 0 } else { 255 })
                            }
                            _ => return Ok(failed()),
                        };
                        match (existing, kind) {
                            (false, 1 | 5) => i32::from_be_bytes([0, r, g, b]),
                            (false, 4) => i32::from_be_bytes([0, b, g, r]),
                            _ => i32::from_be_bytes([a, r, g, b]),
                        }
                    };
                }
                result.copy_i32_range_from_slice(&mut *c, dst, &chunk[..len])?;
            }
        }
    }
    let status = if !existing {
        kind
    } else if direct {
        javawc::wasm::archive_runtime::image_storage::BANDS_WRITTEN
    } else if raw {
        SPARSE_SAMPLE
    } else {
        SPARSE_RGB
    };
    Ok((
        result,
        x.dst as i32,
        y.dst as i32,
        w as i32,
        h as i32,
        status,
    ))
}
