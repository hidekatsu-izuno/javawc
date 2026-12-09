//! Java floating-point string formatting for Wasm archive applications.

mod legacy;

use std::{fmt::LowerExp, str::FromStr};

pub(super) fn legacy_floating_text(bits: i64, double: bool, compatible: bool) -> String {
    legacy::format(bits, double, compatible)
}

pub(super) fn floating_decimal<T: LowerExp + FromStr + PartialEq>(value: T) -> String {
    let shortest = format!("{value:e}");
    let Some((significand, _)) = shortest.split_once('e') else {
        return match shortest.as_str() {
            "inf" => "Infinity".into(),
            "-inf" => "-Infinity".into(),
            _ => shortest,
        };
    };
    let length = significand
        .bytes()
        .filter(u8::is_ascii_digit)
        .count()
        .max(2);
    // Fixed precision chooses the nearest candidate with ties to even. At an
    // asymmetric rounding interval, the shortest valid decimal can lie on the
    // other side from the nearest decimal at this precision.
    let nearest = format!("{value:.precision$e}", precision = length - 1);
    let description = if nearest.parse::<T>().is_ok_and(|parsed| parsed == value) {
        nearest
    } else {
        shortest
    };
    let (decimal, exponent) = description.split_once('e').unwrap();
    let exponent: i32 = exponent.parse().unwrap();
    let (sign, magnitude) = decimal
        .strip_prefix('-')
        .map_or(("", decimal), |s| ("-", s));
    let digits = magnitude.replace('.', "");
    layout_decimal(sign, digits.trim_end_matches('0'), exponent)
}

fn layout_decimal(sign: &str, digits: &str, exponent: i32) -> String {
    if digits.is_empty() {
        format!("{sign}0.0")
    } else if !(-3..7).contains(&exponent) {
        let fractional = if digits.len() == 1 { "0" } else { &digits[1..] };
        format!("{sign}{}.{fractional}E{exponent}", &digits[..1])
    } else if exponent < 0 {
        format!("{sign}0.{}{digits}", "0".repeat((-exponent - 1) as usize))
    } else {
        let point = exponent as usize + 1;
        if point >= digits.len() {
            format!("{sign}{digits}{}.0", "0".repeat(point - digits.len()))
        } else {
            format!("{sign}{}.{}", &digits[..point], &digits[point..])
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::wasm::archive_runtime::{floating_text_for_release, formatter_floating_text};

    #[test]
    fn decimal_conversion_preserves_release_specific_rounding_intervals() {
        for (bits, wide, legacy, modern) in [
            (
                0x44b5_2d02_c7e1_4af6_u64,
                true,
                "9.999999999999999E22",
                "1.0E23",
            ),
            (2, true, "1.0E-323", "9.9E-324"),
            (0x0080_0000, false, "1.17549435E-38", "1.1754944E-38"),
            (0x9080_0000, false, "-5.0487098E-29", "-5.04871E-29"),
            (
                0x7fef_ffff_ffff_ffff,
                true,
                "1.7976931348623157E308",
                "1.7976931348623157E308",
            ),
            (0x8000_0000_0000_0000, true, "-0.0", "-0.0"),
            (0xffc1_2345, false, "NaN", "NaN"),
        ] {
            for release in [8, 11, 17] {
                assert_eq!(
                    floating_text_for_release(bits as i64, wide, release),
                    legacy
                );
            }
            for release in [21, 25] {
                assert_eq!(
                    floating_text_for_release(bits as i64, wide, release),
                    modern
                );
            }
        }
        assert_eq!(formatter_floating_text(1e23, 17), "9.999999999999999E22");
        assert_eq!(formatter_floating_text(1e23, 25), "1.0E23");
    }
}
