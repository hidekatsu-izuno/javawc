//! Compare server-painted ARGB pixels with the last frame retained in the
//! guest. Only the bounding box of pixels that actually changed crosses the wire.
use super::*;

pub(super) fn paint<T>(
    caller: &mut Caller<'_, T>,
    output: &mpsc::Sender<Frame>,
    args: &str,
    pixels: GuestArray,
    previous: Option<GuestArray>,
) -> wasmtime::Result<()> {
    let mut words = args.split('\t');
    let mut read = || -> wasmtime::Result<i32> {
        Ok(words
            .next()
            .ok_or_else(|| wasmtime::Error::msg("missing canvas field"))?
            .parse::<i32>()
            .map_err(wasmtime::Error::new)?)
    };
    let id = read()?;
    let (w, h) = (read()?, read()?);
    let (x, y, width, height) = (read()?, read()?, read()?, read()?);
    wasmtime::ensure!(
        (1..=65535).contains(&id)
            && (1..=4096).contains(&w)
            && (1..=4096).contains(&h)
            && words.next().is_none(),
        "invalid canvas dimensions"
    );
    let size = (w * h) as u32;
    wasmtime::ensure!(pixels.len(&mut *caller)? == size, "invalid canvas buffer");
    let (mut left, mut top, mut right, mut bottom) = (0, 0, w, h);
    if let Some(old) = previous {
        wasmtime::ensure!(old.len(&mut *caller)? == size, "invalid previous canvas");
        let end = x.saturating_add(width).min(w);
        let start = x.max(0);
        if start >= end {
            return Ok(());
        }
        let mut before = vec![0; (end - start) as usize];
        let mut after = before.clone();
        (left, top, right, bottom) = (w, h, 0, 0);
        for row in y.max(0)..y.saturating_add(height).min(h) {
            let offset = (row * w + start) as u32;
            old.copy_i32_range_to_slice(&mut *caller, offset, &mut before)?;
            pixels.copy_i32_range_to_slice(&mut *caller, offset, &mut after)?;
            if before == after {
                continue;
            }
            for (i, (a, b)) in before.iter().zip(&after).enumerate() {
                if a != b {
                    left = left.min(start + i as i32);
                    right = right.max(start + i as i32 + 1);
                }
            }
            top = top.min(row);
            bottom = row + 1;
            old.copy_i32_range_from_slice(&mut *caller, offset, &after)?;
        }
        if left >= right {
            return Ok(());
        }
    }
    let png = encode(caller, pixels, w, [left, top, right, bottom], [false; 2])?;
    if (left, top, right, bottom) != (0, 0, w, h) {
        let patch = format!("patch\t{id}\t{w}\t{h}\t{left}\t{top}");
        if output
            .blocking_send((wire::TEXT, patch.into_bytes()))
            .is_err()
        {
            return Ok(());
        }
    }
    let _ = output.blocking_send((wire::BINARY, png));
    Ok(())
}

pub(super) fn icon<T>(
    caller: &mut Caller<'_, T>,
    id: &str,
    pixels: GuestArray,
) -> wasmtime::Result<String> {
    let id = id.parse::<u16>().map_err(wasmtime::Error::new)?;
    wasmtime::ensure!(pixels.len(&mut *caller)? == 256, "invalid icon buffer");
    let png = encode(caller, pixels, 16, [0, 0, 16, 16], [false; 2])?;
    Ok(format!("icon\t{id}\t{}", base64::encode_block(&png)))
}

pub(super) fn tile<T>(
    caller: &mut Caller<'_, T>,
    args: &str,
    pixels: GuestArray,
) -> wasmtime::Result<String> {
    let fields: Vec<_> = args.splitn(9, '\t').collect();
    let [id, role, width, height, x, y, dx, dy] = fields.as_slice() else {
        wasmtime::bail!("invalid tile fields");
    };
    let id = id.parse::<u16>().map_err(wasmtime::Error::new)?;
    let role = role.parse::<u8>().map_err(wasmtime::Error::new)?;
    let (w, h) = (
        width.parse::<i32>().map_err(wasmtime::Error::new)?,
        height.parse::<i32>().map_err(wasmtime::Error::new)?,
    );
    wasmtime::ensure!(
        id != 0
            && role <= 1
            && (1..=4096).contains(&w)
            && (1..=4096).contains(&h)
            && pixels.len(&mut *caller)? == (w * h) as u32,
        "invalid tile dimensions"
    );
    let (x, y, dx, dy) = (
        x.parse::<f64>().map_err(wasmtime::Error::new)?,
        y.parse::<f64>().map_err(wasmtime::Error::new)?,
        dx.parse::<f64>().map_err(wasmtime::Error::new)?,
        dy.parse::<f64>().map_err(wasmtime::Error::new)?,
    );
    if ![x, y, dx, dy].into_iter().all(f64::is_finite) || dx == 0. || dy == 0. {
        return Ok(format!("tile\t{id}\t{role}"));
    }
    let png = encode(caller, pixels, w, [0, 0, w, h], [dx < 0., dy < 0.])?;
    Ok(format!(
        "tile\t{id}\t{role}\t{x}\t{y}\t{}\t{}\t{}",
        dx.abs(),
        dy.abs(),
        base64::encode_block(&png)
    ))
}

fn encode<T>(
    caller: &mut Caller<'_, T>,
    pixels: GuestArray,
    w: i32,
    [left, top, right, bottom]: [i32; 4],
    [flip_x, flip_y]: [bool; 2],
) -> wasmtime::Result<Vec<u8>> {
    let mut rgba = Vec::with_capacity(((right - left) * (bottom - top) * 4) as usize);
    let mut line = vec![0; (right - left) as usize];
    for row in top..bottom {
        let row = if flip_y {
            bottom - 1 - (row - top)
        } else {
            row
        };
        pixels.copy_i32_range_to_slice(&mut *caller, (row * w + left) as u32, &mut line)?;
        if flip_x {
            line.reverse();
        }
        for pixel in &line {
            let [a, r, g, b] = pixel.to_be_bytes();
            rgba.extend_from_slice(&[r, g, b, a]);
        }
    }
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, (right - left) as u32, (bottom - top) as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .map_err(wasmtime::Error::new)?
            .write_image_data(&rgba)
            .map_err(wasmtime::Error::new)?;
    }
    Ok(png)
}
