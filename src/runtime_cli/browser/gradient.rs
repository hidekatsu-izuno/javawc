//! The SVG viewport follows the caption box. Gradient coordinates are in
//! local CSS pixels, before the outer font transform is applied.
use super::*;
use std::fmt::Write;

pub(super) fn caption<T>(
    caller: &mut Caller<'_, T>,
    args: &str,
    fractions: GuestArray,
    palette: GuestArray,
) -> wasmtime::Result<String> {
    let fields: Vec<_> = args.splitn(16, '\t').collect();
    wasmtime::ensure!(fields.len() == 15, "invalid gradient geometry");
    let id = fields[0].parse::<u16>().map_err(wasmtime::Error::new)?;
    let role = fields[1].parse::<u8>().map_err(wasmtime::Error::new)?;
    wasmtime::ensure!(id != 0 && role < 2, "invalid gradient target");
    let spread = match fields[2] {
        "0" => "pad",
        "1" => "reflect",
        "2" => "repeat",
        _ => wasmtime::bail!("invalid gradient cycle"),
    };
    let space = match fields[3] {
        "0" => "sRGB",
        "1" => "linearRGB",
        _ => wasmtime::bail!("invalid gradient color space"),
    };
    let mut geometry = [0.; 11];
    for (value, text) in geometry.iter_mut().zip(&fields[4..]) {
        *value = text.parse::<f64>().map_err(wasmtime::Error::new)?;
    }
    let n = fractions.len(&mut *caller)? as usize;
    wasmtime::ensure!(
        n >= 2 && n == palette.len(&mut *caller)? as usize,
        "invalid gradient stops"
    );
    // Bound the generated image independently of the guest's heap size.
    if n > 65536 || !geometry.iter().all(|v| v.is_finite()) {
        return Ok(format!("gradient\t{id}\t{role}"));
    }
    let mut stops = vec![0.; n];
    let mut colors = vec![0; n];
    fractions.copy_f32_range_to_slice(&mut *caller, 0, &mut stops)?;
    palette.copy_i32_range_to_slice(&mut *caller, 0, &mut colors)?;
    wasmtime::ensure!(
        stops[0] == 0. && stops[n - 1] == 1. && stops.windows(2).all(|w| w[0] < w[1]),
        "invalid gradient fractions"
    );

    // Serialize only parsed numeric values and known SVG keywords.
    let [a, b, c, d, e, f, x, y, ex, ey, r] = geometry;
    let (kind, coords) = if r > 0. {
        // Java2D constrains the focus to just inside the circle.
        let (u, v) = (ex - x, ey - y);
        let length = u.hypot(v);
        let limit = r * 0.99_f64.sqrt();
        let (fx, fy) = if length > limit {
            (x + u * (limit / length), y + v * (limit / length))
        } else {
            (ex, ey)
        };
        (
            "radialGradient",
            format!(r#"cx="{x}" cy="{y}" r="{r}" fx="{fx}" fy="{fy}""#),
        )
    } else {
        (
            "linearGradient",
            format!(r#"x1="{x}" y1="{y}" x2="{ex}" y2="{ey}""#),
        )
    };
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="100%" height="100%"><defs><{kind} id="p" gradientUnits="userSpaceOnUse" {coords} gradientTransform="matrix({a} {b} {c} {d} {e} {f})" spreadMethod="{spread}" color-interpolation="{space}">"#
    );
    for (offset, color) in stops.iter().zip(&colors) {
        let alpha = (*color as u32 >> 24) as f32 / 255.;
        let rgb = color & 0xffffff;
        write!(
            svg,
            r##"<stop offset="{offset}" stop-color="#{rgb:06x}" stop-opacity="{alpha}"/>"##
        )
        .unwrap();
    }
    write!(
        svg,
        r#"</{kind}></defs><rect width="100%" height="100%" fill="url(#p)"/></svg>"#
    )
    .unwrap();
    Ok(format!(
        "gradient\t{id}\t{role}\t{}\t{}",
        colors[0],
        base64::encode_block(svg.as_bytes())
    ))
}
