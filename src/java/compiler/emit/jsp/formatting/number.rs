//! JSTL numeric attributes use EL strings or boxed numbers. Parse strings
//! before choosing a locale, even when the result falls back to toString.
use super::super::{Code, Helpers, Pool, Value, VerificationType as Type, functions::skip};
use anyhow::Result;

const FORMAT: &str = "java/text/NumberFormat";
const DECIMAL: &str = "java/text/DecimalFormat";
const SYMBOLS: &str = "java/text/DecimalFormatSymbols";
const STRING: &str = "java/lang/String";

pub(crate) struct NumberOptions {
    pub factory: &'static str,
    pub dynamic: Option<Value>,
    pub settings: Vec<(&'static str, Value)>,
    pub code: Option<Value>,
    pub symbol: Option<Value>,
}

pub(in super::super) fn numeric(
    pool: &mut Pool,
    code: &mut Code,
    locals: &mut [Type],
) -> Result<()> {
    locals[0] = Type::Object(pool.class("java/lang/Object")?);
    let string = pool.class(STRING)?;
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xc1, string, 1, 1)?;
    let mut passthrough = Code::default();
    passthrough.op(&[0x2a], 0, 1)?;
    passthrough.op(&[0xb0], 1, 0)?;
    skip(code, 0x9a, locals, passthrough)?;
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xc0, string, 1, 1)?;
    code.op(&[0x4b], 1, 0)?;
    locals[0] = Type::Object(string);
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xb6, pool.member(10, STRING, "isEmpty", "()Z")?, 1, 1)?;
    let mut missing = Code::default();
    missing.op(&[0x01], 0, 1)?;
    missing.op(&[0xb0], 1, 0)?;
    skip(code, 0x99, locals, missing)?;
    let start = code.position();
    code.op(&[0x2a, 0x10, b'.'], 0, 2)?;
    code.indexed(0xb6, pool.member(10, STRING, "indexOf", "(I)I")?, 2, 1)?;
    let mut decimal = Code::default();
    decimal.op(&[0x2a], 0, 1)?;
    decimal.indexed(
        0xb8,
        pool.member(
            10,
            "java/lang/Double",
            "valueOf",
            "(Ljava/lang/String;)Ljava/lang/Double;",
        )?,
        1,
        1,
    )?;
    decimal.op(&[0xb0], 1, 0)?;
    skip(code, 0x9b, locals, decimal)?;
    code.op(&[0x2a], 0, 1)?;
    code.indexed(
        0xb8,
        pool.member(
            10,
            "java/lang/Long",
            "valueOf",
            "(Ljava/lang/String;)Ljava/lang/Long;",
        )?,
        1,
        1,
    )?;
    code.op(&[0xb0], 1, 0)?;
    let end = code.position();
    super::super::catching::typed(
        pool,
        code,
        locals,
        start,
        end,
        "java/lang/NumberFormatException",
    )?;
    let error = "jakarta/servlet/jsp/JspException";
    code.indexed(0xbb, pool.class(error)?, 0, 1)?;
    // Retain the original cause underneath the arguments for the message.
    code.op(&[0x5a, 0x5f, 0x2a], 2, 4)?;
    super::literal(pool, code, "formatNumber")?;
    code.op(&[0x01], 0, 1)?;
    super::message(pool, code)?;
    code.op(&[0x5f], 2, 2)?;
    code.indexed(
        0xb7,
        pool.member(
            10,
            error,
            "<init>",
            "(Ljava/lang/String;Ljava/lang/Throwable;)V",
        )?,
        3,
        0,
    )?;
    code.op(&[0xbf], 1, 0)
}

impl NumberOptions {
    pub(super) fn emit(
        &self,
        pool: &mut Pool,
        code: &mut Code,
        helpers: &mut Helpers<'_>,
        parse: bool,
        pattern: Option<&Value>,
        locale: u16,
        input: u16,
    ) -> Result<()> {
        let pattern = pattern.filter(|v| !matches!(v, Value::Literal(s) if s.is_empty()));
        if let Some(pattern) = pattern {
            code.indexed(0xbb, pool.class(DECIMAL)?, 0, 1)?;
            code.op(&[0x59], 1, 2)?;
            pattern.emit(pool, code, helpers)?;
            code.indexed(0xbb, pool.class(SYMBOLS)?, 0, 1)?;
            code.op(&[0x59], 1, 2)?;
            code.local(0x19, locale, 0, 1)?;
            code.indexed(
                0xb7,
                pool.member(10, SYMBOLS, "<init>", "(Ljava/util/Locale;)V")?,
                2,
                0,
            )?;
            code.indexed(
                0xb7,
                pool.member(
                    10,
                    DECIMAL,
                    "<init>",
                    "(Ljava/lang/String;Ljava/text/DecimalFormatSymbols;)V",
                )?,
                3,
                0,
            )?;
        } else if let Some(ty) = &self.dynamic {
            ty.emit(pool, code, helpers)?;
            code.local(0x19, locale, 0, 1)?;
            super::literal(
                pool,
                code,
                if parse { "parseNumber" } else { "formatNumber" },
            )?;
            helpers.call(
                pool,
                code,
                "fmtNumberFactory",
                "(Ljava/lang/String;Ljava/util/Locale;Ljava/lang/String;)Ljava/text/NumberFormat;",
                3,
            )?;
        } else {
            code.local(0x19, locale, 0, 1)?;
            code.indexed(
                0xb8,
                pool.member(
                    10,
                    FORMAT,
                    self.factory,
                    "(Ljava/util/Locale;)Ljava/text/NumberFormat;",
                )?,
                1,
                1,
            )?;
        }
        if pattern.is_some() || self.factory == "getCurrencyInstance" || self.dynamic.is_some() {
            if let Some(currency) = &self.code {
                code.op(&[0x59], 1, 2)?;
                currency.emit(pool, code, helpers)?;
                code.indexed(
                    0xb8,
                    pool.member(
                        10,
                        "java/util/Currency",
                        "getInstance",
                        "(Ljava/lang/String;)Ljava/util/Currency;",
                    )?,
                    1,
                    1,
                )?;
                code.indexed(
                    0xb6,
                    pool.member(10, FORMAT, "setCurrency", "(Ljava/util/Currency;)V")?,
                    2,
                    0,
                )?;
            } else if let Some(symbol) = &self.symbol {
                code.indexed(0xc0, pool.class(DECIMAL)?, 1, 1)?;
                code.op(&[0x59, 0x59], 1, 3)?;
                code.indexed(
                    0xb6,
                    pool.member(
                        10,
                        DECIMAL,
                        "getDecimalFormatSymbols",
                        "()Ljava/text/DecimalFormatSymbols;",
                    )?,
                    1,
                    1,
                )?;
                code.op(&[0x59], 1, 2)?;
                symbol.emit(pool, code, helpers)?;
                code.indexed(
                    0xb6,
                    pool.member(10, SYMBOLS, "setCurrencySymbol", "(Ljava/lang/String;)V")?,
                    2,
                    0,
                )?;
                code.indexed(
                    0xb6,
                    pool.member(
                        10,
                        DECIMAL,
                        "setDecimalFormatSymbols",
                        "(Ljava/text/DecimalFormatSymbols;)V",
                    )?,
                    2,
                    0,
                )?;
            }
        }
        for (setter, value) in &self.settings {
            code.op(&[0x59], 1, 2)?;
            let desc = if matches!(*setter, "setGroupingUsed" | "setParseIntegerOnly") {
                value.test(pool, code, helpers)?;
                "(Z)V"
            } else {
                value.emit_integer_argument(pool, code, helpers)?;
                "(I)V"
            };
            code.indexed(0xb6, pool.member(10, FORMAT, setter, desc)?, 2, 0)?;
        }
        code.local(0x19, input, 0, 1)?;
        let method = if parse {
            pool.member(
                10,
                FORMAT,
                "parse",
                "(Ljava/lang/String;)Ljava/lang/Number;",
            )?
        } else {
            pool.member(
                10,
                "java/text/Format",
                "format",
                "(Ljava/lang/Object;)Ljava/lang/String;",
            )?
        };
        code.indexed(0xb6, method, 2, 1)
    }
}
