//! FDLIBM logarithm rounding used by OpenJDK StrictMath and Random.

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
