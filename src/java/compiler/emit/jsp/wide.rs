//! Jakarta EL 6.0 sections 1.7, 1.9 and 1.25.3. Emit the shared dispatch
//! class only for pages where an operand can carry an arbitrary Number.
//! Actual arithmetic goes through the runtime's java.math implementations.
use super::super::servlet::finish_class;
use super::{
    Code, Helpers, Pool, Value, VerificationType as Type,
    functions::{self, skip},
    literal,
};
use crate::java::classfile::STATIC;
use anyhow::Result;

pub(super) const CLASS: &str = "javawc/pages/Numbers";
const DEC: &str = "java/math/BigDecimal";
const INT: &str = "java/math/BigInteger";
const STRING: &str = "java/lang/String";
const BINARY: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const UNARY: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const COMPARE: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Z";
const FLOATING: &str = "(Ljava/lang/Object;)Z";

impl Value {
    pub(super) fn may_be_wide(&self) -> bool {
        use Value::*;
        match self {
            Lookup(_)
            | Attribute(_)
            | PageAttribute(_)
            | SessionAttribute(_)
            | ApplicationAttribute(_)
            | Member(..)
            | ScopedMember(..)
            | Index(..)
            | Saved(_)
            | LambdaArgument(_)
            | LambdaCall(..)
            | Invoke(..)
            | SqlLookup(_) => true,
            Assign(_, v) | Negate(v) => v.may_be_wide(),
            Sequence(seq) => seq.last().is_some_and(Value::may_be_wide),
            Math(super::Arithmetic::Concat, ..) => false,
            Math(_, a, b) | Select(_, a, b) => a.may_be_wide() || b.may_be_wide(),
            _ => false,
        }
    }
}

impl Helpers<'_> {
    pub(super) fn numeric_call(
        &mut self,
        pool: &mut Pool,
        code: &mut Code,
        name: &str,
        desc: &str,
        count: u16,
        wide: bool,
    ) -> Result<()> {
        if !wide {
            return self.call(pool, code, name, desc, count);
        }
        self.wide_numbers = true;
        code.indexed(0xb8, pool.member(10, CLASS, name, desc)?, count, 1)
    }
}

pub(super) fn generate(release: u16) -> Result<Vec<u8>> {
    let mut pool = Pool::default();
    let mut methods = vec![];
    for (name, desc, n) in [
        ("elDouble", "(Ljava/lang/Object;)D", 1),
        ("elLong", "(Ljava/lang/Object;)J", 1),
        ("elFloating", FLOATING, 1),
        ("elDecimal", "(Ljava/lang/Object;)Ljava/math/BigDecimal;", 1),
        ("elInteger", "(Ljava/lang/Object;)Ljava/math/BigInteger;", 1),
        ("elNegate", UNARY, 1),
        ("elAdd", BINARY, 2),
        ("elSubtract", BINARY, 2),
        ("elMultiply", BINARY, 2),
        ("elDivide", BINARY, 2),
        ("elRemainder", BINARY, 2),
        ("elEqual", COMPARE, 2),
        ("elLess", COMPARE, 2),
        ("elLessEqual", COMPARE, 2),
        ("elGreater", COMPARE, 2),
        ("elGreaterEqual", COMPARE, 2),
    ] {
        let mut method = functions::helper(CLASS, &mut pool, name, desc, n)?;
        method.access = STATIC;
        methods.push(method);
    }
    finish_class(pool, CLASS, "java/lang/Object", release, &[], &methods)
}

fn instance(pool: &mut Pool, code: &mut Code, class: &str, n: usize) -> Result<()> {
    for i in 0..n {
        code.op(&[0x2a + i as u8], 0, 1)?;
        code.indexed(0xc1, pool.class(class)?, 1, 1)?;
    }
    if n == 2 {
        code.op(&[0x80], 2, 1)?;
    }
    Ok(())
}

fn construct(pool: &mut Pool, code: &mut Code, class: &str, from: &str) -> Result<()> {
    code.indexed(0xbb, pool.class(class)?, 0, 1)?;
    code.op(&[0x59, 0x2a], 1, 3)?;
    code.indexed(0xc0, pool.class(from)?, 1, 1)?;
    code.indexed(
        0xb7,
        pool.member(10, class, "<init>", &format!("(L{from};)V"))?,
        2,
        0,
    )?;
    code.op(&[0xb0], 1, 0)
}

pub(super) fn convert(
    pool: &mut Pool,
    code: &mut Code,
    locals: &[Type],
    decimal: bool,
) -> Result<()> {
    let class = if decimal { DEC } else { INT };
    instance(pool, code, class, 1)?;
    let mut same = Code::default();
    same.op(&[0x2a], 0, 1)?;
    same.indexed(0xc0, pool.class(class)?, 1, 1)?;
    same.op(&[0xb0], 1, 0)?;
    skip(code, 0x99, locals, same)?;
    if decimal {
        instance(pool, code, INT, 1)?;
        let mut integer = Code::default();
        construct(pool, &mut integer, DEC, INT)?;
        skip(code, 0x99, locals, integer)?;
    }
    instance(pool, code, STRING, 1)?;
    literal(pool, code, "")?;
    code.op(&[0x2a], 0, 1)?;
    code.indexed(
        0xb6,
        pool.member(10, STRING, "equals", "(Ljava/lang/Object;)Z")?,
        2,
        1,
    )?;
    code.op(&[0x04], 0, 1)?;
    code.op(&[0x82], 2, 1)?;
    code.op(&[0x7e], 2, 1)?;
    let mut parse = Code::default();
    construct(pool, &mut parse, class, STRING)?;
    skip(code, 0x99, locals, parse)?;
    if decimal {
        code.indexed(0xbb, pool.class(DEC)?, 0, 1)?;
        code.op(&[0x59, 0x2a], 1, 3)?;
        code.indexed(
            0xb8,
            pool.member(10, CLASS, "elDouble", "(Ljava/lang/Object;)D")?,
            1,
            2,
        )?;
        code.indexed(0xb7, pool.member(10, DEC, "<init>", "(D)V")?, 3, 0)?;
    } else {
        code.op(&[0x2a], 0, 1)?;
        code.indexed(
            0xb8,
            pool.member(10, CLASS, "elLong", "(Ljava/lang/Object;)J")?,
            1,
            2,
        )?;
        code.indexed(
            0xb8,
            pool.member(10, INT, "valueOf", "(J)Ljava/math/BigInteger;")?,
            2,
            1,
        )?;
    }
    code.op(&[0xb0], 1, 0)
}

fn operands(pool: &mut Pool, code: &mut Code, class: &str, n: usize) -> Result<()> {
    let method = if class == DEC {
        "elDecimal"
    } else {
        "elInteger"
    };
    let desc = format!("(Ljava/lang/Object;)L{class};");
    for i in 0..n {
        code.op(&[0x2a + i as u8], 0, 1)?;
        code.indexed(0xb8, pool.member(10, CLASS, method, &desc)?, 1, 1)?;
    }
    Ok(())
}

pub(super) fn compare(
    pool: &mut Pool,
    code: &mut Code,
    locals: &[Type],
    name: &str,
    decimal: bool,
) -> Result<()> {
    let class = if decimal { DEC } else { INT };
    instance(pool, code, class, 2)?;
    let mut matched = Code::default();
    operands(pool, &mut matched, class, 2)?;
    if name == "elEqual" {
        matched.indexed(
            0xb6,
            pool.member(10, class, "equals", "(Ljava/lang/Object;)Z")?,
            2,
            1,
        )?;
        matched.op(&[0xac], 1, 0)?;
    } else {
        matched.indexed(
            0xb6,
            pool.member(10, class, "compareTo", &format!("(L{class};)I"))?,
            2,
            1,
        )?;
        super::comparison::predicate(&mut matched, locals, name)?;
    }
    skip(code, 0x99, locals, matched)
}

pub(super) fn arithmetic(
    pool: &mut Pool,
    code: &mut Code,
    locals: &[Type],
    name: &str,
) -> Result<()> {
    let n = locals.len();
    let method = match name {
        "elNegate" => "negate",
        "elAdd" => "add",
        "elSubtract" => "subtract",
        "elMultiply" => "multiply",
        "elDivide" => "divide",
        "elRemainder" => "remainder",
        _ => unreachable!(),
    };
    for class in [DEC, INT] {
        instance(pool, code, class, n)?;
        if name == "elDivide" {
            instance(pool, code, INT, n)?;
            code.op(&[0x80], 2, 1)?;
        }
        let mut matched = Code::default();
        if class == INT && n == 2 {
            // Only inspect string operand syntax here if a BigInteger is
            // present. Ordinary numbers take the original conversion path.
            for load in [0x2a, 0x2b] {
                matched.op(&[load], 0, 1)?;
                matched.indexed(0xb8, pool.member(10, CLASS, "elFloating", FLOATING)?, 1, 1)?;
            }
            matched.op(&[0x80], 2, 1)?;
            let mut promoted = Code::default();
            operation(pool, &mut promoted, DEC, method, n)?;
            skip(&mut matched, 0x99, locals, promoted)?;
        }
        operation(pool, &mut matched, class, method, n)?;
        skip(code, 0x99, locals, matched)?;
        if name == "elDivide" {
            break;
        }
    }
    Ok(())
}

fn operation(pool: &mut Pool, code: &mut Code, class: &str, method: &str, n: usize) -> Result<()> {
    if class == DEC && method == "remainder" {
        return super::arithmetic::calculate(CLASS, pool, code, "elRemainder", true);
    }
    operands(pool, code, class, n)?;
    let desc = if n == 1 {
        format!("()L{class};")
    } else if method == "divide" {
        code.op(&[0x07], 0, 1)?; // ROUND_HALF_UP
        format!("(L{class};I)L{class};")
    } else {
        format!("(L{class};)L{class};")
    };
    code.indexed(
        0xb6,
        pool.member(10, class, method, &desc)?,
        n as u16 + u16::from(method == "divide"),
        1,
    )?;
    code.op(&[0xb0], 1, 0)
}
