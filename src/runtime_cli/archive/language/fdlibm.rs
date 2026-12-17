//! FDLIBM rounding used by OpenJDK Math, StrictMath and Random.

/// OpenJDK's FdLibm.Hypot splits the operands into high and low parts
/// before squaring to retain the rounding of the final square root.
pub(super) fn hypot(x: f64, y: f64) -> f64 {
    if x.is_infinite() || y.is_infinite() {
        return f64::INFINITY;
    }
    let (mut a, mut b) = (x.abs(), y.abs());
    if a.is_nan() || b.is_nan() {
        return a + b;
    }
    if a < b {
        std::mem::swap(&mut a, &mut b);
    }
    let high = |v: f64| v.to_bits() >> 32;
    if b == 0.0 || high(a) - high(b) > (60 << 20) {
        return a + b;
    }

    // Scale both operands by the same exact power of two. OpenJDK keeps
    // the original split words when normalizing a subnormal operand.
    let shift = if high(a) > ((1023 + 500) << 20) {
        -600
    } else if b < f64::MIN_POSITIVE {
        1022
    } else if b < f64::from_bits((1023 - 500) << 52) {
        600
    } else {
        0
    };
    let split_shift = if shift == 1022 { 0 } else { shift };
    let split = |v: f64, extra: i32| {
        let word = high(v) as i64 + (i64::from(split_shift + extra) << 20);
        f64::from_bits((word as u64) << 32)
    };
    let power = |n: i32| f64::from_bits(((1023 + n) as u64) << 52);
    let large = split(a, 0);
    let doubled = split(a, 1);
    let small = split(b, 0);
    a *= power(shift);
    b *= power(shift);
    let gap = a - b;
    let square = if gap > b {
        large * large - (b * -b - (a - large) * (a + large))
    } else {
        let correction = doubled * (b - small) + (a + a - doubled) * b;
        doubled * small - (gap * -gap - correction)
    };
    square.sqrt() * power(-shift)
}

/// Follow OpenJDK FdLibm.Cbrt's intermediate rounding. Host cbrt and the
/// newer libm approximation can differ in the final bit.
pub(super) fn cbrt(value: f64) -> f64 {
    if value == 0.0 || !value.is_finite() {
        return value;
    }
    let x = value.abs();
    // For subnormals, normalize by 2^54 and compensate for 2^18 in the
    // cube root's exponent. Keep the normalized low word in the seed.
    let (high, low) = if x < f64::MIN_POSITIVE {
        let normalized = (x * 18_014_398_509_481_984.0).to_bits();
        (
            (normalized >> 32) / 3 + 696_219_795,
            normalized & 0xffff_ffff,
        )
    } else {
        ((x.to_bits() >> 32) / 3 + 715_094_163, 0)
    };
    let estimate = f64::from_bits((high << 32) | low);
    let ratio = 19.0 / 35.0 + (estimate * estimate / x) * estimate;
    let factor = 5.0 / 14.0 + (45.0 / 28.0) / (ratio + 99.0 / 70.0 - (864.0 / 1225.0) / ratio);
    // Round up to a 21-bit significand so the square below is exact.
    let upper = f64::from_bits((((estimate * factor).to_bits() >> 32) + 1) << 32);
    let quotient = x / (upper * upper);
    let correction = (quotient - upper) / ((upper + upper) + quotient);
    (upper + upper * correction).copysign(value)
}

/// Above 22, both hyperbolic functions round as exp(|x|)/2. Near the
/// overflow limit OpenJDK halves the argument and multiplies in stages.
fn large_hyperbolic(magnitude: f64) -> f64 {
    if magnitude < f64::from_bits(0x4086_2e42_0000_0000) {
        0.5 * libm::exp(magnitude)
    } else if magnitude <= f64::from_bits(0x4086_33ce_8fb9_f87d) {
        let root = libm::exp(magnitude * 0.5);
        (0.5 * root) * root
    } else {
        f64::INFINITY
    }
}

pub(super) fn sinh(x: f64) -> f64 {
    let magnitude = x.abs();
    if !x.is_finite() || magnitude < f64::from_bits(0x3e30_0000_0000_0000) {
        return x;
    }
    if magnitude >= 22.0 {
        return large_hyperbolic(magnitude).copysign(x);
    }
    let delta = libm::expm1(magnitude);
    let result = if magnitude < 1.0 {
        2.0 * delta - delta * delta / (delta + 1.0)
    } else {
        delta + delta / (delta + 1.0)
    };
    (0.5 * result).copysign(x)
}

pub(super) fn cosh(x: f64) -> f64 {
    let magnitude = x.abs();
    if !x.is_finite() {
        return magnitude;
    }
    if magnitude < f64::from_bits(0x3fd6_2e43_0000_0000) {
        let delta = libm::expm1(magnitude);
        let exp = 1.0 + delta;
        return 1.0 + delta * delta / (exp + exp);
    }
    if magnitude < 22.0 {
        let exp = libm::exp(magnitude);
        return 0.5 * exp + 0.5 / exp;
    }
    large_hyperbolic(magnitude)
}

/// OpenJDK switches the sign of the expm1 argument at one to keep
/// precision near zero and avoid cancellation near saturation.
pub(super) fn tanh(x: f64) -> f64 {
    let magnitude = x.abs();
    if magnitude < f64::from_bits(0x3c80_0000_0000_0000) || x.is_nan() {
        return x;
    }
    let result = if magnitude >= 22.0 {
        1.0
    } else if magnitude >= 1.0 {
        1.0 - 2.0 / (libm::expm1(2.0 * magnitude) + 2.0)
    } else {
        let delta = libm::expm1(-2.0 * magnitude);
        -delta / (delta + 2.0)
    };
    result.copysign(x)
}

const LN2_HIGH: f64 = f64::from_bits(0x3fe6_2e42_fee0_0000);
const LN2_LOW: f64 = f64::from_bits(0x3dea_39ef_3579_3c76);
const COEFFICIENTS: [f64; 7] = [
    f64::from_bits(0x3fe5_5555_5555_5593),
    f64::from_bits(0x3fd9_9999_9997_fa04),
    f64::from_bits(0x3fd2_4924_9422_9359),
    f64::from_bits(0x3fcc_71c5_1d8e_78af),
    f64::from_bits(0x3fc7_4664_96cb_03de),
    f64::from_bits(0x3fc3_9a09_d078_c69f),
    f64::from_bits(0x3fc2_f112_df3e_5244),
];

pub(super) fn log(mut value: f64) -> f64 {
    if value == 0.0 {
        return f64::NEG_INFINITY;
    }
    if value < 0.0 {
        return f64::NAN;
    }
    if !value.is_finite() {
        return value + value;
    }
    let mut exponent = 0;
    if value < f64::MIN_POSITIVE {
        value *= 18_014_398_509_481_984.0;
        exponent -= 54;
    }

    let bits = value.to_bits();
    let high = (bits >> 32) as i32;
    let fraction = high & 0x000f_ffff;
    let shift = (fraction + 0x9_5f64) & 0x0010_0000;
    exponent += (high >> 20) - 1023 + (shift >> 20);
    let normalized = ((fraction | (shift ^ 0x3ff0_0000)) as u64) << 32;
    let offset = f64::from_bits(normalized | (bits & 0xffff_ffff)) - 1.0;
    let exponent_value = f64::from(exponent);
    let coarse = exponent_value * LN2_HIGH;
    let fine = exponent_value * LN2_LOW;

    if (fraction + 2) & 0x000f_ffff < 3 {
        if offset == 0.0 {
            return if exponent == 0 { 0.0 } else { coarse + fine };
        }
        let correction = offset * offset * (0.5 - (1.0 / 3.0) * offset);
        return if exponent == 0 {
            offset - correction
        } else {
            coarse - ((correction - fine) - offset)
        };
    }

    let ratio = offset / (2.0 + offset);
    let square = ratio * ratio;
    let fourth = square * square;
    let [a, b, c, d, e, f, g] = COEFFICIENTS;
    let odd = square * (a + fourth * (c + fourth * (e + fourth * g)));
    let even = fourth * (b + fourth * (d + fourth * f));
    let remainder = odd + even;
    if ((fraction - 0x6_147a) | (0x6_b851 - fraction)) > 0 {
        let half_square = 0.5 * offset * offset;
        if exponent == 0 {
            offset - (half_square - ratio * (half_square + remainder))
        } else {
            coarse - ((half_square - (ratio * (half_square + remainder) + fine)) - offset)
        }
    } else if exponent == 0 {
        offset - ratio * (offset - remainder)
    } else {
        coarse - ((ratio * (offset - remainder) - fine) - offset)
    }
}

/// FdLibm keeps the mantissa on the same side of one as the input.
/// The two contributions to log10(2) must be added in this order.
pub(super) fn log10(mut x: f64) -> f64 {
    const INV_LN10: f64 = f64::from_bits(0x3fdb_cb7b_1526_e50e);
    const HIGH: f64 = f64::from_bits(0x3fd3_4413_509f_6000);
    const LOW: f64 = f64::from_bits(0x3d59_fef3_11f1_2b36);
    if x <= 0.0 || !x.is_finite() {
        return log(x);
    }
    let mut exponent = 0;
    if x.is_subnormal() {
        x *= 18_014_398_509_481_984.0;
        exponent -= 54;
    }
    let bits = x.to_bits();
    exponent += (bits >> 52) as i32 - 1023;
    let shift = i32::from(exponent < 0);
    let mantissa = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (((1023 - shift) as u64) << 52));
    let scale = f64::from(exponent + shift);
    (scale * LOW + INV_LN10 * log(mantissa)) + scale * HIGH
}

/// Preserve the rounding error in 1 + x during argument reduction.
/// The logarithm uses the same coefficients as log but a different
/// evaluation order, which matters for StrictMath's final bit.
pub(super) fn log1p(x: f64) -> f64 {
    if x == -1.0 {
        return f64::NEG_INFINITY;
    }
    if x < -1.0 {
        return f64::NAN;
    }
    if !x.is_finite() || x.abs() < f64::from_bits(0x3c90_0000_0000_0000) {
        return x;
    }
    if x.abs() < f64::from_bits(0x3e20_0000_0000_0000) {
        return x - x * x * 0.5;
    }

    let high = (x.to_bits() >> 32) as u32;
    let (offset, exponent, correction, small) =
        if high < 0x3fda_827a || (0x8000_0000..=0xbfd2_bec3).contains(&high) {
            (x, 0, 0.0, false)
        } else {
            let large = x >= 9_007_199_254_740_992.0;
            let sum = if large { x } else { 1.0 + x };
            let bits = sum.to_bits();
            let exponent = (bits >> 52) as i32 - 1023;
            let error = if large {
                0.0
            } else if exponent > 0 {
                1.0 - (sum - x)
            } else {
                x - (sum - 1.0)
            };
            let fraction = bits & 0x000f_ffff_ffff_ffff;
            let word = fraction >> 32;
            let halve = word >= 0x6_a09e;
            let bias = if halve { 1022 } else { 1023 };
            let reduced = f64::from_bits(fraction | (bias << 52));
            (
                reduced - 1.0,
                exponent + i32::from(halve),
                error / sum,
                word == 0 || word > 0x000f_fffc,
            )
        };
    let coarse = f64::from(exponent) * LN2_HIGH;
    let fine = f64::from(exponent) * LN2_LOW + correction;
    let half_square = 0.5 * offset * offset;
    if small {
        if offset == 0.0 {
            return coarse + fine;
        }
        let remainder = half_square * (1.0 - (2.0 / 3.0) * offset);
        return if exponent == 0 {
            offset - remainder
        } else {
            coarse - ((remainder - fine) - offset)
        };
    }
    let ratio = offset / (2.0 + offset);
    let z = ratio * ratio;
    let [a, b, c, d, e, f, g] = COEFFICIENTS;
    let polynomial = a + z * (b + z * (c + z * (d + z * (e + z * (f + z * g)))));
    let tail = ratio * (half_square + z * polynomial);
    if exponent == 0 {
        offset - (half_square - tail)
    } else {
        coarse - ((half_square - (tail + fine)) - offset)
    }
}
