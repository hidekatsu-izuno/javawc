//! Compile EL arithmetic while retaining numeric types until output.
use super::{Code, Helpers, Pool, Value, VerificationType as Type, functions::skip, literal};
use anyhow::Result;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Arithmetic {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Concat,
}

pub(super) fn constant_double(v: &Value) -> Option<f64> {
    use Value::*;
    match v {
        Integer(n) => Some(*n as f64),
        Double(n) => Some(*n),
        Null => Some(0.0),
        Literal(s) if s.is_empty() => Some(0.0),
        // Restrict folding to decimal syntax accepted by both
        // parsers. Java-specific forms still use Double.parseDouble.
        Literal(s)
            if s.bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'.' | b'-' | b'+' | b'e' | b'E')) =>
        {
            s.parse::<f64>().ok()
        }
        _ => None,
    }
}

pub(super) fn constant_long(v: &Value) -> Option<i64> {
    use Value::*;
    match v {
        Integer(n) => Some(*n),
        Null => Some(0),
        Literal(s) if s.is_empty() => Some(0),
        Literal(s) => s.parse::<i64>().ok(),
        _ => None,
    }
}

impl Arithmetic {
    pub(crate) fn binary(self, left: Value, right: Value) -> Value {
        use Arithmetic::*;
        // JVM long operations wrap. Leave exceptional operations in the page
        // so short-circuit evaluation and c:catch still govern them.
        if self == Concat {
            // Match Value::emit, leaving Double.toString and all lookups to Java.
            fn constant(v: &Value) -> Option<String> {
                match v {
                    Value::Literal(text) => Some(text.clone()),
                    Value::Integer(n) => Some(n.to_string()),
                    Value::Boolean(b) => Some(b.to_string()),
                    Value::Null => Some(String::new()),
                    _ => None,
                }
            }
            if let (Some(mut a), Some(b)) = (constant(&left), constant(&right)) {
                a.push_str(&b);
                // Modified UTF-8 may use two bytes for NUL and six for a pair.
                // Keep separate constants if one classfile entry might overflow.
                if a.len() <= usize::from(u16::MAX) / 2 {
                    return Value::Literal(a);
                }
            }
            return Value::Math(self, Box::new(left), Box::new(right));
        }
        let (left, right) = (left.numeric_operand(), right.numeric_operand());
        self.fold_numbers(&left, &right)
            .unwrap_or_else(|| Value::Math(self, Box::new(left), Box::new(right)))
    }

    fn fold_numbers(self, left: &Value, right: &Value) -> Option<Value> {
        use Arithmetic::*;
        use Value::{Double, Integer, Literal, Null};
        if matches!((left, right), (Null, Null)) {
            return Some(Integer(0));
        }
        // Select the arithmetic type before parsing strings. For instance
        // "-0" must retain its sign when used as a double in division.
        let floating = |v: &Value| {
            matches!(v, Double(_)) || matches!(v, Literal(s) if s.contains(['.', 'e', 'E']))
        };
        if self == Divide || floating(left) || floating(right) {
            let (a, b) = (constant_double(left)?, constant_double(right)?);
            return Some(Double(match self {
                Add => a + b,
                Subtract => a - b,
                Multiply => a * b,
                Divide => a / b,
                Remainder => a % b,
                Concat => unreachable!(),
            }));
        }
        let (a, b) = (constant_long(left)?, constant_long(right)?);
        Some(Integer(match self {
            Add => a.wrapping_add(b),
            Subtract => a.wrapping_sub(b),
            Multiply => a.wrapping_mul(b),
            Remainder if b != 0 => a.wrapping_rem(b),
            _ => return None,
        }))
    }

    pub(super) fn emit(
        self,
        pool: &mut Pool,
        code: &mut Code,
        helpers: &mut Helpers<'_>,
        left: &Value,
        right: &Value,
    ) -> Result<()> {
        let name = match self {
            Self::Add => "elAdd",
            Self::Subtract => "elSubtract",
            Self::Multiply => "elMultiply",
            Self::Divide => "elDivide",
            Self::Remainder => "elRemainder",
            Self::Concat => {
                left.emit(pool, code, helpers)?;
                right.emit(pool, code, helpers)?;
                return code.indexed(
                    0xb6,
                    pool.member(
                        10,
                        "java/lang/String",
                        "concat",
                        "(Ljava/lang/String;)Ljava/lang/String;",
                    )?,
                    2,
                    1,
                );
            }
        };
        left.emit_raw(pool, code, helpers)?;
        right.emit_raw(pool, code, helpers)?;
        helpers.numeric_call(
            pool,
            code,
            name,
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            2,
            left.may_be_wide() || right.may_be_wide(),
        )
    }
}

pub(super) fn is_helper(name: &str) -> bool {
    matches!(
        name,
        "elAdd" | "elSubtract" | "elMultiply" | "elDivide" | "elRemainder" | "elNegate"
    )
}

fn boxed(pool: &mut Pool, code: &mut Code, double: bool) -> Result<()> {
    let (class, desc) = if double {
        ("java/lang/Double", "(D)Ljava/lang/Double;")
    } else {
        ("java/lang/Long", "(J)Ljava/lang/Long;")
    };
    code.indexed(0xb8, pool.member(10, class, "valueOf", desc)?, 2, 1)?;
    code.op(&[0xb0], 1, 0)
}

pub(super) fn calculate(
    owner: &str,
    pool: &mut Pool,
    code: &mut Code,
    name: &str,
    double: bool,
) -> Result<()> {
    let (method, desc) = if double {
        ("elDouble", "(Ljava/lang/Object;)D")
    } else {
        ("elLong", "(Ljava/lang/Object;)J")
    };
    let unary = name == "elNegate";
    for slot in 0..if unary { 1 } else { 2 } {
        code.op(&[0x2a + slot], 0, 1)?;
        code.indexed(0xb8, pool.member(10, owner, method, desc)?, 1, 2)?;
    }
    let opcode = match name {
        "elAdd" => 0x61,
        "elSubtract" => 0x65,
        "elMultiply" => 0x69,
        "elDivide" => 0x6d,
        "elRemainder" => 0x71,
        "elNegate" => 0x75,
        _ => unreachable!(),
    };
    code.op(
        &[opcode + if double { 2 } else { 0 }],
        if unary { 2 } else { 4 },
        2,
    )?;
    boxed(pool, code, double)
}

pub(super) fn helper(
    owner: &str,
    pool: &mut Pool,
    code: &mut Code,
    locals: &[Type],
    name: &str,
) -> Result<()> {
    if owner == super::wide::CLASS {
        super::wide::arithmetic(pool, code, locals, name)?;
    }
    if matches!(name, "elDivide" | "elRemainder") {
        // Two missing operands give Long zero, even for division.
        let mut zero = Code::default();
        zero.op(&[0x09], 0, 2)?;
        boxed(pool, &mut zero, false)?;
        let mut missing = Code::default();
        missing.op(&[0x2b], 0, 1)?;
        skip(&mut missing, 0xc7, locals, zero)?;
        // Both tests share a single continuation frame.
        code.op(&[0x2a], 0, 1)?;
        let [hi, lo] = i16::try_from(missing.position() + 3)?.to_be_bytes();
        code.op(&[0xc7, hi, lo], 1, 0)?;
        code.append(missing)?;
        if name == "elDivide" {
            return calculate(owner, pool, code, name, true);
        }
    }
    if name == "elNegate" {
        // Unary minus parses an empty string, unlike binary arithmetic.
        literal(pool, code, "")?;
        code.op(&[0x2a], 0, 1)?;
        code.indexed(
            0xb6,
            pool.member(10, "java/lang/String", "equals", "(Ljava/lang/Object;)Z")?,
            2,
            1,
        )?;
        let mut empty = Code::default();
        literal(pool, &mut empty, "")?;
        empty.indexed(
            0xb8,
            pool.member(10, "java/lang/Long", "parseLong", "(Ljava/lang/String;)J")?,
            1,
            2,
        )?;
        boxed(pool, &mut empty, false)?;
        skip(code, 0x99, locals, empty)?;
    }
    for slot in 0..locals.len() {
        code.op(&[0x2a + slot as u8], 0, 1)?;
        code.indexed(
            0xb8,
            pool.member(10, owner, "elFloating", "(Ljava/lang/Object;)Z")?,
            1,
            1,
        )?;
    }
    if locals.len() == 2 {
        code.op(&[0x80], 2, 1)?;
    }
    let mut floating = Code::default();
    calculate(owner, pool, &mut floating, name, true)?;
    skip(code, 0x99, locals, floating)?;
    calculate(owner, pool, code, name, false)
}

// EL arithmetic treats a decimal point or exponent in a string as a
// floating-point operand. Comparisons choose types from wrappers alone.
pub(super) fn conversion(
    pool: &mut Pool,
    code: &mut Code,
    locals: &[Type],
    name: &str,
) -> Result<()> {
    let string = "java/lang/String";
    if name == "elFloating" {
        for class in ["java/lang/Double", "java/lang/Float"] {
            code.op(&[0x2a], 0, 1)?;
            code.indexed(0xc1, pool.class(class)?, 1, 1)?;
            let mut yes = Code::default();
            yes.op(&[0x04, 0xac], 0, 0)?;
            skip(code, 0x99, locals, yes)?;
        }
        code.op(&[0x2a], 0, 1)?;
        code.indexed(0xc1, pool.class(string)?, 1, 1)?;
        let mut no = Code::default();
        no.op(&[0x03, 0xac], 0, 0)?;
        skip(code, 0x9a, locals, no)?;
        for marker in [b'.', b'e', b'E'] {
            code.op(&[0x2a], 0, 1)?;
            code.indexed(0xc0, pool.class(string)?, 1, 1)?;
            code.op(&[0x10, marker], 0, 1)?;
            code.indexed(0xb6, pool.member(10, string, "indexOf", "(I)I")?, 2, 1)?;
            let mut yes = Code::default();
            yes.op(&[0x04, 0xac], 0, 0)?;
            skip(code, 0x9b, locals, yes)?;
        }
        return code.op(&[0x03, 0xac], 0, 0);
    }

    let (value, desc, wrapper, parse, parse_desc, constant, ret) = if name == "elDouble" {
        (
            "doubleValue",
            "()D",
            "java/lang/Double",
            "parseDouble",
            "(Ljava/lang/String;)D",
            0x0e,
            0xaf,
        )
    } else {
        (
            "longValue",
            "()J",
            "java/lang/Long",
            "parseLong",
            "(Ljava/lang/String;)J",
            0x09,
            0xad,
        )
    };
    code.op(&[0x2a], 0, 1)?;
    let mut missing = Code::default();
    missing.op(&[constant], 0, 2)?;
    missing.op(&[ret], 2, 0)?;
    skip(code, 0xc7, locals, missing)?;
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xc1, pool.class("java/lang/Number")?, 1, 1)?;
    let mut numeric = Code::default();
    numeric.op(&[0x2a], 0, 1)?;
    numeric.indexed(0xc0, pool.class("java/lang/Number")?, 1, 1)?;
    numeric.indexed(
        0xb6,
        pool.member(10, "java/lang/Number", value, desc)?,
        1,
        2,
    )?;
    numeric.op(&[ret], 2, 0)?;
    skip(code, 0x99, locals, numeric)?;
    // EL converts a Character via its signed short value, never by
    // parsing its printed glyph as a decimal digit.
    let character = "java/lang/Character";
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xc1, pool.class(character)?, 1, 1)?;
    let mut glyph = Code::default();
    glyph.op(&[0x2a], 0, 1)?;
    glyph.indexed(0xc0, pool.class(character)?, 1, 1)?;
    glyph.indexed(0xb6, pool.member(10, character, "charValue", "()C")?, 1, 1)?;
    glyph.op(&[0x93, if name == "elDouble" { 0x87 } else { 0x85 }], 1, 2)?;
    glyph.op(&[ret], 2, 0)?;
    skip(code, 0x99, locals, glyph)?;
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xc1, pool.class(string)?, 1, 1)?;
    let mut invalid = Code::default();
    invalid_number(pool, &mut invalid)?;
    skip(code, 0x9a, locals, invalid)?;
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xc0, pool.class(string)?, 1, 1)?;
    code.indexed(0xb6, pool.member(10, string, "isEmpty", "()Z")?, 1, 1)?;
    let mut zero = Code::default();
    zero.op(&[constant], 0, 2)?;
    zero.op(&[ret], 2, 0)?;
    skip(code, 0x99, locals, zero)?;
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xc0, pool.class(string)?, 1, 1)?;
    code.indexed(0xb8, pool.member(10, wrapper, parse, parse_desc)?, 1, 2)?;
    code.op(&[ret], 2, 0)
}

pub(super) fn invalid_number(pool: &mut Pool, code: &mut Code) -> Result<()> {
    let exception = "jakarta/el/ELException";
    code.indexed(0xbb, pool.class(exception)?, 0, 1)?;
    code.op(&[0x59], 1, 2)?;
    code.indexed(0xb7, pool.member(10, exception, "<init>", "()V")?, 1, 0)?;
    code.op(&[0xbf], 1, 0)
}

#[cfg(test)]
mod tests {
    use super::{Arithmetic::*, Value::*};

    #[test]
    fn binary_constants_preserve_long_and_double_semantics() {
        assert!(matches!(
            Add.binary(Literal("9223372036854775807".into()), Integer(1)),
            Integer(i64::MIN)
        ));
        assert!(matches!(Divide.binary(Null, Null), Integer(0)));
        assert!(matches!(
            Subtract.binary(Null, Literal("3".into())),
            Integer(-3)
        ));
        assert!(
            matches!(Divide.binary(Literal("-0".into()), Integer(2)), Double(n) if n == 0.0 && n.is_sign_negative())
        );
        assert!(
            matches!(Multiply.binary(Literal("1e2".into()), Integer(3)), Double(n) if n == 300.0)
        );
        assert!(matches!(
            Add.binary(Literal("bad".into()), Integer(1)),
            Math(Add, ..)
        ));
        assert!(matches!(
            Remainder.binary(Integer(1), Null),
            Math(Remainder, ..)
        ));
    }
}
