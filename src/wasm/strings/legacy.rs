//! Decimal conversion for the FloatingDecimal behavior used by Java 8 through 17.

mod unsigned;

use std::cmp::Ordering::{self, Equal, Greater, Less};

use super::layout_decimal;
use unsigned::Unsigned;

const FRACTION_BITS: u32 = 52;
const IMPLICIT_BIT: u64 = 1 << FRACTION_BITS;

pub(super) fn format(bits: i64, double: bool, compatible: bool) -> String {
    let bits = if double {
        bits as u64
    } else {
        u64::from(bits as u32)
    };
    let (fraction_bits, exponent_mask, bias) = if double {
        (52, 2047, 1023)
    } else {
        (23, 255, 127)
    };
    let negative = bits >> if double { 63 } else { 31 } != 0;
    let sign = if negative { "-" } else { "" };
    let fraction = bits & ((1 << fraction_bits) - 1);
    let exponent_bits = ((bits >> fraction_bits) & exponent_mask) as i32;
    if exponent_bits == exponent_mask as i32 {
        return if fraction == 0 {
            format!("{sign}Infinity")
        } else {
            "NaN".to_owned()
        };
    }
    let (fraction, exponent, precision) = if exponent_bits == 0 {
        if fraction == 0 {
            return format!("{sign}0.0");
        }
        let highest = fraction.ilog2();
        (
            fraction << (FRACTION_BITS - highest),
            1 - bias - (fraction_bits - highest) as i32,
            highest as i32 + 1,
        )
    } else {
        (
            (fraction | (1 << fraction_bits)) << (FRACTION_BITS - fraction_bits),
            exponent_bits - bias,
            fraction_bits as i32 + 1,
        )
    };

    let trailing = fraction.trailing_zeros();
    let significant = (FRACTION_BITS + 1 - trailing) as i32;
    let denominator_bits = (significant - exponent - 1).max(0);
    if denominator_bits == 0 && exponent <= 62 {
        return integer(fraction, exponent, precision, sign);
    }
    let unit_fraction = f64::from_bits(1.0_f64.to_bits() | (fraction & (IMPLICIT_BIT - 1)));
    let decimal_exponent = ((unit_fraction - 1.5) * 0.289529654
        + 0.176091259
        + f64::from(exponent) * 0.301029995663981)
        .floor() as i32;
    let numerator_fives = (-decimal_exponent).max(0) as u32;
    let denominator_fives = decimal_exponent.max(0) as u32;
    let numerator_twos = numerator_fives as i32 + denominator_bits + exponent;
    let denominator_twos = denominator_fives as i32 + denominator_bits;
    // The legacy stopping interval uses the smaller spacing on both sides
    // of an exact power of two.
    let margin_twos = numerator_twos - precision - i32::from(significant == 1);
    let numerator_twos = numerator_twos - significant + 1;
    let common_twos = numerator_twos.min(denominator_twos).min(margin_twos);
    let numerator = Scale {
        twos: (numerator_twos - common_twos) as u32,
        fives: numerator_fives,
    };
    let denominator = Scale {
        twos: (denominator_twos - common_twos) as u32,
        fives: denominator_fives,
    };
    let margin = Scale {
        twos: (margin_twos - common_twos) as u32,
        fives: numerator_fives,
    };
    let mantissa = fraction >> trailing;
    let numerator_bits = numerator.bits() + significant as u32;
    let ten_denominator_bits = denominator.twos + 1 + five_bits(denominator.fives + 1);
    let bits_needed = numerator_bits.max(ten_denominator_bits);
    let notation = Notation {
        exponent: decimal_exponent,
        sign,
        compatible,
    };
    if bits_needed < 64 {
        narrow_digits(
            mantissa,
            numerator,
            denominator,
            margin,
            notation,
            bits_needed < 32,
        )
    } else {
        wide_digits(mantissa, numerator, denominator, margin, notation)
    }
}

fn integer(fraction: u64, exponent: i32, precision: i32, sign: &str) -> String {
    let fraction_bits = FRACTION_BITS as i32;
    let number = if exponent >= fraction_bits {
        fraction << (exponent - fraction_bits)
    } else {
        fraction >> (fraction_bits - exponent)
    };
    let discarded = (exponent - precision - 1).max(0);
    let decimal_places = (1_u64 << discarded).ilog10();
    let factor = 10_u64.pow(decimal_places);
    let rounded = number / factor + u64::from(factor > 1 && number % factor >= factor / 2);
    let digits = rounded.to_string();
    let exponent = digits.len() as i32 + decimal_places as i32 - 1;
    layout_decimal(sign, digits.trim_end_matches('0'), exponent)
}

#[derive(Clone, Copy)]
struct Scale {
    twos: u32,
    fives: u32,
}

impl Scale {
    fn narrow(self, coefficient: u64) -> i64 {
        (coefficient * 5_u64.pow(self.fives) << self.twos) as i64
    }

    fn wide(self, coefficient: u64) -> Unsigned {
        Unsigned::scaled(coefficient, self.fives, self.twos)
    }

    fn bits(self) -> u32 {
        self.twos + five_bits(self.fives)
    }
}

fn five_bits(power: u32) -> u32 {
    match power {
        0 => 0,
        1..=26 => 5_u64.pow(power).ilog2() + 1,
        _ => power * 3,
    }
}

struct Digit {
    value: u8,
    lower: bool,
    upper: bool,
    midpoint: Ordering,
}

struct Notation<'a> {
    exponent: i32,
    sign: &'a str,
    compatible: bool,
}

fn narrow_digits(
    mantissa: u64,
    numerator: Scale,
    denominator: Scale,
    margin: Scale,
    notation: Notation<'_>,
    narrow: bool,
) -> String {
    let wrap = |value: i64| {
        if narrow {
            i64::from(value as i32)
        } else {
            value
        }
    };
    let mut remainder = numerator.narrow(mantissa);
    let divisor = denominator.narrow(1);
    let upper_bound = divisor * 10;
    let mut tolerance = margin.narrow(1);

    // Fixed-width integer arithmetic was part of the legacy stopping rule.
    digits(notation, |first| {
        let quotient = (remainder / divisor) as u8;
        remainder = 10 * (remainder % divisor);
        tolerance = wrap(tolerance.wrapping_mul(10));
        let wrapped = !first && tolerance <= 0;
        Digit {
            value: quotient,
            lower: wrapped || remainder < tolerance,
            upper: wrapped || wrap(remainder.wrapping_add(tolerance)) > upper_bound,
            midpoint: wrap(remainder.wrapping_mul(2).wrapping_sub(upper_bound)).cmp(&0),
        }
    })
}

fn wide_digits(
    mantissa: u64,
    numerator: Scale,
    denominator: Scale,
    margin: Scale,
    notation: Notation<'_>,
) -> String {
    let mut remainder = numerator.wide(mantissa);
    let divisor = denominator.wide(1);
    let mut upper_bound = divisor;
    upper_bound.multiply(10);
    let mut tolerance = margin.wide(1);

    digits(notation, |_| {
        let quotient = remainder.decimal_step(&divisor);
        tolerance.multiply(10);
        let lower = remainder.compare(&tolerance) == Less;
        let mut sum = remainder;
        sum.add(&tolerance);
        let upper = sum.compare(&upper_bound) != Less;
        let midpoint = if lower && upper {
            let mut doubled = remainder;
            doubled.multiply(2);
            doubled.compare(&upper_bound)
        } else {
            Equal
        };
        Digit {
            value: quotient,
            lower,
            upper,
            midpoint,
        }
    })
}

fn digits(notation: Notation<'_>, mut next: impl FnMut(bool) -> Digit) -> String {
    let Notation {
        mut exponent,
        sign,
        compatible,
    } = notation;
    let mut ascii = [b'0'; 20];
    let mut used = 0;
    let mut digit = next(true);
    if digit.value == 0 && !digit.upper {
        exponent -= 1;
    } else {
        ascii[used] += digit.value;
        used += 1;
    }
    // Formatter uses the non-compatible mode to retain a second digit even
    // when the number is in the plain-notation range.
    let mut force_more = !compatible || !(-3..8).contains(&exponent);
    while force_more || !(digit.lower || digit.upper) {
        digit = next(false);
        ascii[used] += digit.value;
        used += 1;
        force_more = false;
    }
    let tail = &mut ascii[..used];
    if digit.upper
        && (!digit.lower
            || digit.midpoint == Greater
            || digit.midpoint == Equal && tail[used - 1] & 1 != 0)
    {
        if let Some(index) = tail.iter().rposition(|&digit| digit != b'9') {
            tail[index] += 1;
            tail[index + 1..].fill(b'0');
        } else {
            tail.fill(b'0');
            tail[0] = b'1';
            exponent += 1;
        }
    }
    layout_decimal(sign, std::str::from_utf8(tail).unwrap(), exponent)
}
