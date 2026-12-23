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
                Less => "elLess",
                Greater => "elGreater",
                LessEqual => "elLessEqual",
                GreaterEqual => "elGreaterEqual",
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
        "elEqual" => 0x99,        // ifeq
        "elLess" => 0x9b,         // iflt
        "elGreater" => 0x9d,      // ifgt
        "elGreaterEqual" => 0x9c, // ifge
        _ => 0x9e,                // ifle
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
    code.op(
        &[
            if matches!(name, "elLess" | "elGreater") {
                0x03
            } else {
                0x04
            },
            0xac,
        ],
        0,
        0,
    )?;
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
        if conversion.is_none() && name != "elEqual" {
            continue;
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
    // EL 1.9.2 gives enum coercion precedence over String coercion.
    // Identity and null were already handled above. An empty string
    // coerces to null. Other names must resolve, even for a negative test.
    if owner == super::wide::CLASS && name == "elEqual" {
        let enumeration = "java/lang/Enum";
        // Normalize a right-hand enum once, sharing the emitted conversion.
        code.op(&[0x2b], 0, 1)?;
        code.indexed(0xc1, pool.class(enumeration)?, 1, 1)?;
        let mut swap = Code::default();
        swap.op(&[0x2a, 0x2b], 0, 2)?;
        swap.op(&[0x4b, 0x4c], 2, 0)?;
        skip(code, 0x99, locals, swap)?;
        let (value, other) = (0x2a, 0x2b);
        code.op(&[value], 0, 1)?;
        code.indexed(0xc1, pool.class(enumeration)?, 1, 1)?;
        let mut matched = Code::default();
        let declaring = pool.member(10, enumeration, "getDeclaringClass", "()Ljava/lang/Class;")?;
        matched.op(&[value], 0, 1)?;
        matched.indexed(0xc0, pool.class(enumeration)?, 1, 1)?;
        matched.indexed(0xb6, declaring, 1, 1)?;
        matched.op(&[other], 0, 1)?;
        matched.indexed(
            0xb6,
            pool.member(10, "java/lang/Class", "isInstance", "(Ljava/lang/Object;)Z")?,
            2,
            1,
        )?;
        // Distinct constants of the same enum are never equal.
        matched.op(&[0x99, 0, 5], 1, 0)?;
        matched.op(&[0x03, 0xac], 0, 0)?;
        frame(&mut matched, locals);
        matched.op(&[other], 0, 1)?;
        matched.indexed(0xc1, pool.class(string)?, 1, 1)?;
        let mut invalid = Code::default();
        super::arithmetic::invalid_number(pool, &mut invalid)?;
        skip(&mut matched, 0x9a, locals, invalid)?;
        matched.op(&[other], 0, 1)?;
        matched.indexed(0xc0, pool.class(string)?, 1, 1)?;
        matched.indexed(0xb6, pool.member(10, string, "isEmpty", "()Z")?, 1, 1)?;
        matched.op(&[0x99, 0, 5], 1, 0)?;
        matched.op(&[0x03, 0xac], 0, 0)?;
        frame(&mut matched, locals);
        matched.op(&[value, value], 0, 2)?;
        matched.indexed(0xc0, pool.class(enumeration)?, 1, 1)?;
        matched.indexed(0xb6, declaring, 1, 1)?;
        matched.op(&[other], 0, 1)?;
        matched.indexed(0xc0, pool.class(string)?, 1, 1)?;
        matched.indexed(
            0xb8,
            pool.member(
                10,
                enumeration,
                "valueOf",
                "(Ljava/lang/Class;Ljava/lang/String;)Ljava/lang/Enum;",
            )?,
            2,
            1,
        )?;
        matched.op(&[0xa5, 0, 5], 2, 0)?;
        matched.op(&[0x03, 0xac], 0, 0)?;
        frame(&mut matched, locals);
        matched.op(&[0x04, 0xac], 0, 0)?;
        skip(code, 0x99, locals, matched)?;
    }
    let enum_end = code.position();
    for load in [0x2a, 0x2b] {
        code.op(&[load], 0, 1)?;
        code.indexed(0xc1, pool.class(string)?, 1, 1)?;
    }
    code.op(&[0x80], 2, 1)?;
    let mut lexical = Code::default();
    let as_string = if owner == super::wide::CLASS {
        super::el_string(pool)?
    } else {
        text
    };
    for load in [0x2a, 0x2b] {
        lexical.op(&[load], 0, 1)?;
        lexical.indexed(0xb8, as_string, 1, 1)?;
    }
    lexical.indexed(
        0xb6,
        pool.member(10, string, "compareTo", "(Ljava/lang/String;)I")?,
        2,
        1,
    )?;
    predicate(&mut lexical, locals, name)?;
    skip(code, 0x99, locals, lexical)?;
    let compare_start = code.position();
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
        let comparable = "java/lang/Comparable";
        for (value, other) in [(0x2a, 0x2b), (0x2b, 0x2a)] {
            code.op(&[value], 0, 1)?;
            code.indexed(0xc1, pool.class(comparable)?, 1, 1)?;
            let mut matched = Code::default();
            matched.op(&[value], 0, 1)?;
            matched.indexed(0xc0, pool.class(comparable)?, 1, 1)?;
            matched.op(&[other], 0, 1)?;
            super::interface(
                &mut matched,
                pool.member(11, comparable, "compareTo", "(Ljava/lang/Object;)I")?,
                2,
                1,
            )?;
            // Reverse the predicate instead of negating Integer.MIN_VALUE.
            let test = match (value, name) {
                (0x2b, "elLess") => "elGreater",
                (0x2b, "elLessEqual") => "elGreaterEqual",
                (0x2b, "elGreater") => "elLess",
                (0x2b, "elGreaterEqual") => "elLessEqual",
                _ => name,
            };
            predicate(&mut matched, locals, test)?;
            skip(code, 0x99, locals, matched)?;
        }
        let compare_end = code.position();
        super::arithmetic::invalid_number(pool, code)?;
        super::catching::typed(
            pool,
            code,
            locals,
            compare_start,
            compare_end,
            "java/lang/Exception",
        )?;
        code.op(&[0x57], 1, 0)?;
        super::arithmetic::invalid_number(pool, code)?;
    }
    if enum_end != numeric_end {
        super::catching::typed(
            pool,
            code,
            locals,
            numeric_end,
            enum_end,
            "java/lang/IllegalArgumentException",
        )?;
        code.op(&[0x57], 1, 0)?;
        super::arithmetic::invalid_number(pool, code)?;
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
