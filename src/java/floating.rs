//! Floating-point conversion shared by the source compiler and the Java runtime.

struct BinaryFormat {
    fraction: u32,
    bias: i64,
    sign: u64,
}

impl BinaryFormat {
    fn new(wide: bool) -> Self {
        if wide {
            Self {
                fraction: 52,
                bias: 1023,
                sign: 1 << 63,
            }
        } else {
            Self {
                fraction: 23,
                bias: 127,
                sign: 1 << 31,
            }
        }
    }

    fn infinity(&self) -> u64 {
        (2 * self.bias as u64 + 1) << self.fraction
    }

    fn nan(&self) -> u64 {
        self.infinity() | (1 << (self.fraction - 1))
    }
}

/// Parse a Java floating-point string without surrounding whitespace.
/// Returns the IEEE 754 bits, with the low 32 bits used for single precision.
pub fn parse(text: &str, wide: bool) -> Option<u64> {
    let format = BinaryFormat::new(wide);
    let sign = if text.starts_with('-') {
        format.sign
    } else {
        0
    };
    let magnitude = text.strip_prefix(['+', '-']).unwrap_or(text);
    match magnitude {
        "NaN" => return Some(format.nan()),
        "Infinity" => return Some(format.infinity() | sign),
        _ => {}
    }
    let numeric = magnitude
        .strip_suffix(['f', 'F', 'd', 'D'])
        .unwrap_or(magnitude);
    let bits = if let Some(hex) = numeric
        .strip_prefix("0x")
        .or_else(|| numeric.strip_prefix("0X"))
    {
        hexadecimal(hex, &format)?
    } else {
        if !numeric
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-'))
            || numeric.starts_with(['+', '-'])
        {
            return None;
        }
        if wide {
            numeric.parse::<f64>().ok()?.to_bits()
        } else {
            u64::from(numeric.parse::<f32>().ok()?.to_bits())
        }
    };
    Some(bits | sign)
}

fn hexadecimal(input: &str, format: &BinaryFormat) -> Option<u64> {
    let (significand, exponent) = input.split_once(['p', 'P'])?;
    let exponent = signed_exponent(exponent)?;
    let mut value = SignificantBits::default();
    let mut has_point = false;
    let mut digits = 0;
    let mut fractional = 0i64;
    for byte in significand.bytes() {
        if byte == b'.' && !has_point {
            has_point = true;
            continue;
        }
        let digit = char::from(byte).to_digit(16)?;
        digits += 1;
        if has_point {
            fractional += 4;
        }
        value.push(digit);
    }
    if digits == 0 {
        return None;
    }
    if value.length == 0 {
        return Some(0);
    }
    let exponent = exponent.saturating_add(value.length - 1 - fractional);
    let normal_limit = 1 - format.bias;
    let subnormal_limit = normal_limit - i64::from(format.fraction);
    if exponent < subnormal_limit - 1 {
        return Some(0);
    }
    if exponent > format.bias {
        return Some(format.infinity());
    }
    if exponent >= normal_limit {
        let mantissa = value.rounded(format.fraction + 1);
        let base = ((exponent + format.bias) as u64) << format.fraction;
        Some(base + mantissa - (1 << format.fraction))
    } else {
        Some(value.rounded((exponent - subnormal_limit + 1) as u32))
    }
}

fn signed_exponent(text: &str) -> Option<i64> {
    let negative = text.starts_with('-');
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let exponent = digits.bytes().fold(0i64, |value, digit| {
        value
            .saturating_mul(10)
            .saturating_add(i64::from(digit - b'0'))
    });
    Some(if negative { -exponent } else { exponent })
}

#[derive(Default)]
struct SignificantBits {
    length: i64,
    leading: u64,
    stored: u32,
    discarded_nonzero: bool,
}

impl SignificantBits {
    fn push(&mut self, digit: u32) {
        let width = if self.length == 0 {
            u32::BITS - digit.leading_zeros()
        } else {
            4
        };
        self.length += i64::from(width);
        let keep = width.min(64 - self.stored);
        let drop = width - keep;
        self.leading = (self.leading << keep) | u64::from(digit >> drop);
        self.stored += keep;
        self.discarded_nonzero |= digit & ((1 << drop) - 1) != 0;
    }

    fn rounded(&self, keep: u32) -> u64 {
        if keep >= self.stored {
            return self.leading << (keep - self.stored);
        }
        let drop = self.stored - keep;
        let kept = self.leading.checked_shr(drop).unwrap_or(0);
        let halfway = 1 << (drop - 1);
        let rest = self.leading & (halfway | (halfway - 1));
        kept + u64::from(
            rest > halfway || rest == halfway && (self.discarded_nonzero || kept & 1 != 0),
        )
    }
}
