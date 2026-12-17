//! JVM binary16 conversions and hexadecimal strings, preserving signed zero.
pub(super) fn from_half(bits: u16) -> u32 {
    let sign = u32::from(bits & 0x8000) << 16;
    let fraction = u32::from(bits & 1023);
    sign | match (bits >> 10) & 31 {
        0 => ((fraction as f32) * (1.0 / 16777216.0)).to_bits(),
        31 => 0x7f800000 | (fraction << 13),
        e => ((u32::from(e) + 112) << 23) | (fraction << 13),
    }
}

pub(super) fn to_half(bits: u32) -> u16 {
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 255) as i32 - 127;
    let fraction = bits & 0x7fffff;
    if exponent == 128 && fraction != 0 {
        // Preserve the high payload bits and never turn a NaN into infinity.
        return sign | 0x7e00 | ((fraction >> 13) as u16);
    }
    if exponent > 15 {
        return sign | 0x7c00;
    }
    if exponent < -25 {
        return sign;
    }
    let (significand, shift) = if exponent < -14 {
        (0x800000 | fraction, -exponent - 1)
    } else {
        ((((exponent + 15) as u32) << 23) | fraction, 13)
    };
    let retained = significand >> shift;
    let midpoint = 1 << (shift - 1);
    let lost = significand & ((1 << shift) - 1);
    sign | (retained as u16 + u16::from(lost > midpoint || lost == midpoint && retained & 1 != 0))
}

pub(super) fn hex(bits: i64, double: bool) -> String {
    let (raw, width, bias, digits) = if double {
        (bits as u64, 52, 1023, 13usize)
    } else {
        (bits as u32 as u64, 23, 127, 6usize)
    };
    let sign = if raw >> (width + if double { 11 } else { 8 }) != 0 {
        "-"
    } else {
        ""
    };
    let field = (raw >> width) as i32 & (bias * 2 + 1);
    let fraction = raw & ((1u64 << width) - 1);
    if field == bias * 2 + 1 {
        return if fraction == 0 {
            format!("{sign}Infinity")
        } else {
            "NaN".into()
        };
    }
    let exponent = if field != 0 {
        field - bias
    } else if fraction != 0 {
        1 - bias
    } else {
        0
    };
    let aligned = fraction << (digits * 4 - width);
    let text = format!("{aligned:0digits$x}");
    let tail = if fraction == 0 {
        "0"
    } else {
        text.trim_end_matches('0')
    };
    format!("{sign}0x{}.{tail}p{exponent}", u8::from(field != 0))
}
