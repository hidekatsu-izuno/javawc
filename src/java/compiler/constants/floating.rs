//! Floating literals and primitive constant arithmetic.

use std::ops::{Add, Div, Mul, Rem, Sub};

use crate::java::compiler::{Number, NumberKind, Symbol};

use super::{Constant, integer_literal};

impl Constant {
    pub(super) fn float(&self) -> Option<f32> {
        Some(match *self {
            Self::Float(bits) => f32::from_bits(bits),
            Self::Double(bits) => f64::from_bits(bits) as f32,
            _ => self.integral()? as f32,
        })
    }

    pub(super) fn double(&self) -> Option<f64> {
        Some(match *self {
            Self::Float(bits) => f64::from(f32::from_bits(bits)),
            Self::Double(bits) => f64::from_bits(bits),
            _ => self.integral()? as f64,
        })
    }
}

pub(in crate::java::compiler) fn number_literal(number: &Number) -> Option<Constant> {
    let wide = match number.kind {
        NumberKind::Int | NumberKind::Long => return integer_literal(number, false),
        NumberKind::Float => false,
        NumberKind::Double => true,
    };
    let bits = crate::java::floating::parse(&number.spelling, wide)?;
    let value = if wide {
        f64::from_bits(bits)
    } else {
        f64::from(f32::from_bits(bits as u32))
    };
    if !value.is_finite() || value == 0.0 && !significand_is_zero(number) {
        return None;
    }
    Some(if wide {
        Constant::Double(bits)
    } else {
        Constant::Float(bits as u32)
    })
}

fn significand_is_zero(number: &Number) -> bool {
    let significand = if number.radix == 16 {
        number.spelling[2..].split(['p', 'P']).next().unwrap()
    } else {
        number
            .spelling
            .trim_end_matches(['f', 'F', 'd', 'D'])
            .split(['e', 'E'])
            .next()
            .unwrap()
    };
    significand.bytes().all(|byte| matches!(byte, b'0' | b'.'))
}

pub(super) fn binary<T>(
    operator: Symbol,
    left: T,
    right: T,
    number: impl FnOnce(T) -> Constant,
) -> Option<Constant>
where
    T: Add<Output = T>
        + Sub<Output = T>
        + Mul<Output = T>
        + Div<Output = T>
        + Rem<Output = T>
        + PartialOrd,
{
    use Symbol::*;
    Some(match operator {
        Plus => number(left + right),
        Minus => number(left - right),
        Multiply => number(left * right),
        Divide => number(left / right),
        Remainder => number(left % right),
        Equal => Constant::Boolean(left == right),
        NotEqual => Constant::Boolean(left != right),
        Less => Constant::Boolean(left < right),
        LessOrEqual => Constant::Boolean(left <= right),
        Greater => Constant::Boolean(left > right),
        GreaterOrEqual => Constant::Boolean(left >= right),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex_bits(spelling: &str, wide: bool) -> Option<u64> {
        let number = Number {
            spelling: if wide {
                spelling.to_owned()
            } else {
                format!("{spelling}f")
            },
            kind: if wide {
                NumberKind::Double
            } else {
                NumberKind::Float
            },
            radix: 16,
        };
        match number_literal(&number)? {
            Constant::Float(bits) => Some(u64::from(bits)),
            Constant::Double(bits) => Some(bits),
            _ => unreachable!("floating literal"),
        }
    }

    #[test]
    fn hexadecimal_literals_round_to_even_at_the_binary_precision() {
        assert_eq!(hex_bits("0x1.000001p0", false), Some(0x3f80_0000));
        assert_eq!(hex_bits("0x1.000003p0", false), Some(0x3f80_0002));
        assert_eq!(
            hex_bits("0x1.00000000000008p0", true),
            Some(0x3ff0_0000_0000_0000)
        );
        assert_eq!(
            hex_bits("0x1.00000000000008001p0", true),
            Some(0x3ff0_0000_0000_0001)
        );
        assert_eq!(hex_bits("0x1.ffffffp0", false), Some(0x4000_0000));
    }

    #[test]
    fn hexadecimal_literals_distinguish_subnormals_from_underflow_and_overflow() {
        assert_eq!(hex_bits("0x1p-150", false), None);
        assert_eq!(hex_bits("0x1.01p-150", false), Some(1));
        assert_eq!(hex_bits("0x1.fffffep-127", false), Some(0x0080_0000));
        assert_eq!(hex_bits("0x1.fffffep127", false), Some(0x7f7f_ffff));
        assert_eq!(hex_bits("0x1.ffffffp127", false), None);
        assert_eq!(hex_bits("0x1p-1074", true), Some(1));
        assert_eq!(hex_bits("0x1p-1075", true), None);
    }
}
