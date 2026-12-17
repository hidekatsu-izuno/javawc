//! EL comparison operates on values before the writer converts them to text.
use super::{Code, Helpers, Pool, Value, VerificationType as Type, frame, functions::skip};
use anyhow::Result;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Comparison {
    Equal,
    Unequal,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}

impl Comparison {
    pub(crate) fn binary(self, left: Box<Value>, right: Box<Value>) -> Value {
        use Comparison::*;
        use Value::*;
        // Avoid allocating new boxes on the common path.
        let widen = |v: Box<Value>| {
            if matches!(&*v, Function(..)) {
                Box::new((*v).numeric_operand())
            } else {
                v
            }
        };
        let (left, right) = (widen(left), widen(right));
        // Parse only conversions known not to throw. A failed conversion
        // still belongs inside c:catch or an unselected conditional arm.
        use super::arithmetic::{constant_double, constant_long};
        // Java String.compareTo orders UTF-16 code units, including surrogate pairs.
        let order = match (&*left, &*right) {
            (Integer(_), Integer(_) | Literal(_)) | (Literal(_), Integer(_)) => {
                let (Some(a), Some(b)) = (constant_long(&left), constant_long(&right)) else {
                    return Compare(self, left, right);
                };
                a.cmp(&b)
            }
            (Double(_), Double(_) | Integer(_) | Literal(_))
            | (Integer(_) | Literal(_), Double(_)) => {
                let (Some(a), Some(b)) = (constant_double(&left), constant_double(&right)) else {
                    return Compare(self, left, right);
                };
                // Double.compare distinguishes signed zeros and treats all
                // NaNs as equal, ordered after positive infinity.
                let canonical = |n: f64| if n.is_nan() { f64::NAN } else { n };
                canonical(a).total_cmp(&canonical(b))
            }
            (Boolean(a), Literal(s)) | (Literal(s), Boolean(a))
                if matches!(self, Equal | Unequal) && s.is_ascii() =>
            {
                a.cmp(&s.eq_ignore_ascii_case("true"))
            }
            (Literal(a), Literal(b)) => a.encode_utf16().cmp(b.encode_utf16()),
            (Boolean(a), Boolean(b)) if matches!(self, Equal | Unequal) => a.cmp(b),
            (Null, Null) => std::cmp::Ordering::Equal,
            (Null, Literal(_) | Integer(_) | Boolean(_) | Double(_))
            | (Literal(_) | Integer(_) | Boolean(_) | Double(_), Null) => {
                return Boolean(self == Unequal);
            }
            _ => return Compare(self, left, right),
        };
        Boolean(match self {
            Equal => order.is_eq(),
            Unequal => !order.is_eq(),
            Less => order.is_lt(),
            LessEqual => order.is_le(),
            Greater => order.is_gt(),
            GreaterEqual => order.is_ge(),
        })
    }

    pub(super) fn emit(
        self,
        pool: &mut Pool,
        code: &mut Code,
        helpers: &mut Helpers<'_>,
        left: &Value,
        right: &Value,
    ) -> Result<()> {
        use Comparison::*;
        let wide = left.may_be_wide() || right.may_be_wide();
        if matches!(self, Less | Greater) {
            // A null left operand of a strict comparison skips the right
            // operand. Evaluate the left just once, even for a bean getter.
            return helpers.when_present(
                pool,
                code,
                left,
                right,
                true,
                |helpers, pool, matched| self.apply(pool, matched, helpers, false, wide),
            );
        }
        left.emit_raw(pool, code, helpers)?;
        right.emit_raw(pool, code, helpers)?;
        let string = |v: &Value| {
            matches!(
                v,
                Value::Literal(_)
                    | Value::Parameter(_)
                    | Value::Header(_)
                    | Value::InitParameter(_)
            ) || matches!(v,Value::ServletProperty(g) if g.is_string())
        };
        self.apply(
            pool,
            code,
            helpers,
            matches!(left, Value::Null)
                || matches!(right, Value::Null)
                || (string(left) && string(right)),
            wide,
        )
    }

    fn apply(
        self,
        pool: &mut Pool,
        code: &mut Code,
        helpers: &mut Helpers<'_>,
        direct_equality: bool,
        wide: bool,
    ) -> Result<()> {
        use Comparison::*;
        const DESC: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Z";
        if matches!(self, Greater | GreaterEqual) {
            code.op(&[0x5f], 2, 2)?;
        }
        if direct_equality && matches!(self, Equal | Unequal) {
            code.indexed(
                0xb8,
                pool.member(10, "java/util/Objects", "equals", DESC)?,
                2,
                1,
            )?;
        } else {
            let name = match self {
                Equal | Unequal => "elEqual",
                Less | Greater => "elLess",
                LessEqual | GreaterEqual => "elLessEqual",
            };
            helpers.numeric_call(pool, code, name, DESC, 2, wide)?;
        }
        if self == Unequal {
            code.op(&[0x04], 0, 1)?;
            code.op(&[0x82], 2, 1)?;
        }
        Ok(())
    }
}

pub(super) fn predicate(code: &mut Code, locals: &[Type], name: &str) -> Result<()> {
    let jump = match name {
        "elEqual" => 0x99, // ifeq
        "elLess" => 0x9b,  // iflt
        _ => 0x9e,         // ifle
    };
    code.op(&[jump, 0, 5], 1, 0)?;
    code.op(&[0x03, 0xac], 0, 0)?;
    frame(code, locals);
    code.op(&[0x04, 0xac], 0, 0)
}

pub(super) fn helper(
    owner: &str,
    pool: &mut Pool,
    code: &mut Code,
    locals: &[Type],
    name: &str,
) -> Result<()> {
    let string = "java/lang/String";
    let boolean = "java/lang/Boolean";
    let text = pool.member(
        10,
        string,
        "valueOf",
        "(Ljava/lang/Object;)Ljava/lang/String;",
    )?;
    code.op(&[0x2a, 0x2b], 0, 2)?;
    code.op(&[0xa6, 0, 5], 2, 0)?;
    code.op(&[if name == "elLess" { 0x03 } else { 0x04 }, 0xac], 0, 0)?;
    frame(code, locals);
    for load in [0x2a, 0x2b] {
        code.op(&[load], 0, 1)?;
        code.op(&[0xc7, 0, 5], 1, 0)?;
        code.op(&[0x03, 0xac], 0, 0)?;
        frame(code, locals);
    }
    let numeric_start = code.position();
    // Test floating point before integral wrappers. Preserve all 64 bits
    // when neither operand is floating point.
    for (types, conversion) in [
        (
            &["java/lang/Double", "java/lang/Float"][..],
            Some(("elDouble", "(Ljava/lang/Object;)D")),
        ),
        (
            &[
                "java/lang/Long",
                "java/lang/Integer",
                "java/lang/Short",
                "java/lang/Byte",
                "java/lang/Character",
            ][..],
            Some(("elLong", "(Ljava/lang/Object;)J")),
        ),
        (&[boolean][..], None),
    ] {
        if owner == super::wide::CLASS && conversion.is_some() {
            // Decimal precedes floating point, BigInteger precedes long.
            super::wide::compare(pool, code, locals, name, types[0] == "java/lang/Double")?;
        }
        for (i, ty) in types.iter().enumerate() {
            for load in [0x2a, 0x2b] {
                code.op(&[load], 0, 1)?;
                code.indexed(0xc1, pool.class(ty)?, 1, 1)?;
            }
            code.op(&[0x80], 2, 1)?;
            if i > 0 {
                code.op(&[0x80], 2, 1)?;
            }
        }
        let mut matched = Code::default();
        for load in [0x2a, 0x2b] {
            matched.op(&[load], 0, 1)?;
            if let Some((method, desc)) = conversion {
                matched.indexed(0xb8, pool.member(10, owner, method, desc)?, 1, 2)?;
            } else {
                matched.indexed(0xb8, text, 1, 1)?;
                matched.indexed(
                    0xb8,
                    pool.member(10, boolean, "parseBoolean", "(Ljava/lang/String;)Z")?,
                    1,
                    1,
                )?;
            }
        }
        match conversion {
            None => matched.op(&[0x64], 2, 1)?,
            Some(("elDouble", _)) => matched.indexed(
                0xb8,
                pool.member(10, "java/lang/Double", "compare", "(DD)I")?,
                4,
                1,
            )?,
            Some(_) => matched.op(&[0x94], 4, 1)?,
        }
        predicate(&mut matched, locals, name)?;
        skip(code, 0x99, locals, matched)?;
    }
    let numeric_end = code.position();
    if name == "elEqual" {
        code.op(&[0x2a, 0x2b], 0, 2)?;
        code.indexed(
            0xb8,
            pool.member(
                10,
                "java/util/Objects",
                "equals",
                "(Ljava/lang/Object;Ljava/lang/Object;)Z",
            )?,
            2,
            1,
        )?;
        code.op(&[0xac], 1, 0)?;
    } else {
        for load in [0x2a, 0x2b] {
            code.op(&[load], 0, 1)?;
            code.indexed(0xb8, text, 1, 1)?;
        }
        code.indexed(
            0xb6,
            pool.member(10, string, "compareTo", "(Ljava/lang/String;)I")?,
            2,
            1,
        )?;
        predicate(code, locals, name)?;
    }
    // Comparison coercion reports ELException without a cause. Arithmetic
    // intentionally leaves the same parse failure as NumberFormatException.
    super::catching::typed(
        pool,
        code,
        locals,
        numeric_start,
        numeric_end,
        "java/lang/NumberFormatException",
    )?;
    code.op(&[0x57], 1, 0)?;
    super::arithmetic::invalid_number(pool, code)
}
