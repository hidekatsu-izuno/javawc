//! Preserve explicitly supplied fields and decimal scale. Plain duration
//! arithmetic only borrows to resolve unlike signs, unlike the specialized
//! year-month and day-time factory methods which normalize every component.
use super::*;

fn unit(scale: usize) -> Result<i128, i32> {
    10i128
        .checked_pow(scale.try_into().map_err(|_| UNSUPPORTED)?)
        .ok_or(UNSUPPORTED)
}
fn scaled(s: &str, places: usize) -> Result<i128, i32> {
    if s.is_empty() {
        return Ok(0);
    }
    let n = s
        .replace('.', "")
        .parse::<i128>()
        .map_err(|_| UNSUPPORTED)?;
    n.checked_mul(unit(places - scale(s))?).ok_or(UNSUPPORTED)
}
fn render(magnitude: i128, places: usize) -> Result<String, i32> {
    if places == 0 {
        return Ok(magnitude.to_string());
    }
    let u = unit(places)?;
    Ok(format!("{}.{:0places$}", magnitude / u, magnitude % u))
}
fn write(v: [i128; 6], defined: [bool; 6], places: usize, negative: bool) -> Output {
    let mut f = Fields::default();
    for (i, value) in v.into_iter().enumerate() {
        if defined[i] || value != 0 {
            f[i] = render(
                value.checked_abs().ok_or(UNSUPPORTED)?,
                if i == 5 { places } else { 0 },
            )?;
        }
    }
    f[6] = if negative { "-1" } else { "1" }.into();
    text(f.join("|"))
}

pub(super) fn multiply(f: &Fields, factor: &str) -> Output {
    let places = scale(factor);
    let u = unit(places)?;
    let n = scaled(factor, places)?;
    let positive = n.checked_abs().ok_or(UNSUPPORTED)?;
    let mut v = [0; 6];
    let mut carry = 0i128;
    for i in 0..6 {
        let scale = scale(&f[i]);
        let value = scaled(&f[i], scale)?
            .checked_mul(positive)
            .ok_or(UNSUPPORTED)?;
        let x = carry
            .checked_mul(unit(scale)?)
            .and_then(|k| value.checked_add(k))
            .ok_or(UNSUPPORTED)?;
        if i == 5 {
            v[i] = x;
            break;
        }
        v[i] = x / u;
        if i == 1 && x % u != 0 {
            return Err(STATE);
        }
        carry = (x % u)
            .checked_mul([12, 0, 24, 60, 60][i])
            .ok_or(UNSUPPORTED)?;
    }
    write(v, mask(f), places + scale(&f[5]), (n < 0) ^ (sign(f) < 0))
}

pub(super) fn add(f: &Fields, g: &Fields, subtract: bool) -> Output {
    let places = scale(&f[5]).max(scale(&g[5]));
    let mut v = [0i128; 6];
    let a = sign(f) as i128;
    let b = sign(g) as i128 * if subtract { -1 } else { 1 };
    for i in 0..6 {
        let scale = if i == 5 { places } else { 0 };
        let x = scaled(&f[i], scale)?.checked_mul(a).ok_or(UNSUPPORTED)?;
        let y = scaled(&g[i], scale)?.checked_mul(b).ok_or(UNSUPPORTED)?;
        v[i] = x.checked_add(y).ok_or(UNSUPPORTED)?;
    }
    let mut direction = 0;
    for range in [0..2, 2..6] {
        let mut total = 0i128;
        let ratio = [
            1,
            12,
            1,
            24,
            60,
            60i128.checked_mul(unit(places)?).ok_or(UNSUPPORTED)?,
        ];
        for i in range.clone() {
            total = total
                .checked_mul(ratio[i])
                .and_then(|n| n.checked_add(v[i]))
                .ok_or(UNSUPPORTED)?;
        }
        let sign = total.signum();
        if direction * sign < 0 {
            return Err(STATE);
        }
        if sign == 0 {
            v[range].fill(0);
            continue;
        }
        direction = sign;
        // Convert a mixed-sign pair by borrowing just enough from its
        // larger component, then carry any remaining debt up the chain.
        for i in (range.start + 1..range.end).rev() {
            if v[i].signum() * sign < 0 {
                let debt = v[i].checked_abs().ok_or(UNSUPPORTED)?;
                let units = debt / ratio[i] + i128::from(debt % ratio[i] != 0);
                v[i] = (ratio[i] - debt % ratio[i]) % ratio[i] * sign;
                v[i - 1] = v[i - 1].checked_sub(units * sign).ok_or(UNSUPPORTED)?;
            }
        }
    }
    write(
        v,
        std::array::from_fn(|i| !f[i].is_empty() || !g[i].is_empty()),
        places,
        direction < 0,
    )
}
