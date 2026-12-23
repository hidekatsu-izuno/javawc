//! Java numeric formatter objects over the shared decimal pattern engine.

use super::*;
use crate::wasm::{archive_runtime::decimal_format as abi, bytecode::boxing::Primitive};
const FACTORY: &str = "()Ljava/text/NumberFormat;";
const LOCALIZED: &str = "(Ljava/util/Locale;)Ljava/text/NumberFormat;";
const PARSE: &str = "(Ljava/lang/String;Ljava/text/ParsePosition;)Ljava/lang/Number;";
const INTEGER_ONLY: u32 = 0;
use crate::wasm::bytecode::instant::static_call;

pub(super) const FIELDS: &[ValType] = &[EXTERN, ValType::I32];
const EXACT: u32 = 3;
const PATTERN: u32 = 1;
const SYMBOLS: u32 = 2;
const SYMBOLS_GET: &str = "()Ljava/text/DecimalFormatSymbols;";
const SYMBOLS_SET: &str = "(Ljava/text/DecimalFormatSymbols;)V";
const LONG_BUFFER: &str =
    "(JLjava/lang/StringBuffer;Ljava/text/FieldPosition;)Ljava/lang/StringBuffer;";
const DOUBLE_BUFFER: &str =
    "(DLjava/lang/StringBuffer;Ljava/text/FieldPosition;)Ljava/lang/StringBuffer;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory(i32, bool),
    Compact(bool),
    Styles(bool),
    Currency(bool),
    Setting(i32, bool),
    IntegerOnly(bool),
    BigDecimal(bool),
    Parse,
    ParseObject,
    ParseOne,
    FormatObject,
    Base,
    Abstract,
    Init(u32),
    Apply(i32),
    Pattern,
    Text(i32, bool),
    Compare(bool, bool, bool),
    Clone,
    Describe(bool),
    Symbols(bool),
    One(bool),
    Render(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (NumberFormat, "getCompactNumberInstance", FACTORY | "(Ljava/util/Locale;Ljava/text/NumberFormat$Style;)Ljava/text/NumberFormat;") => Self::Compact(descriptor != FACTORY),
        (NumberStyle, "values", "()[Ljava/text/NumberFormat$Style;") => Self::Styles(true),
        (NumberStyle, "valueOf", "(Ljava/lang/String;)Ljava/text/NumberFormat$Style;") => Self::Styles(false),
        (NumberFormat, "getInstance" | "getNumberInstance", FACTORY | LOCALIZED) => Self::Factory(abi::NUMBER, descriptor == LOCALIZED),
        (NumberFormat, "getIntegerInstance", FACTORY | LOCALIZED) => Self::Factory(abi::INTEGER, descriptor == LOCALIZED),
        (NumberFormat, "getCurrencyInstance", FACTORY | LOCALIZED) => Self::Factory(abi::CURRENCY, descriptor == LOCALIZED),
        (NumberFormat, "getPercentInstance", FACTORY | LOCALIZED) => Self::Factory(abi::PERCENT_STYLE, descriptor == LOCALIZED),
        (NumberFormat | DecimalFormat | CompactNumberFormat, "getMinimumFractionDigits", "()I") => Self::Setting(abi::MIN_FRACTION, false),
        (NumberFormat | DecimalFormat | CompactNumberFormat, "setMinimumFractionDigits", "(I)V") => Self::Setting(abi::MIN_FRACTION, true),
        (NumberFormat | DecimalFormat | CompactNumberFormat, "getMaximumFractionDigits", "()I") => Self::Setting(abi::MAX_FRACTION, false),
        (NumberFormat | DecimalFormat | CompactNumberFormat, "setMaximumFractionDigits", "(I)V") => Self::Setting(abi::MAX_FRACTION, true),
        (NumberFormat | DecimalFormat | CompactNumberFormat, "getMinimumIntegerDigits", "()I") => Self::Setting(abi::MIN_INTEGER, false),
        (NumberFormat | DecimalFormat | CompactNumberFormat, "setMinimumIntegerDigits", "(I)V") => Self::Setting(abi::MIN_INTEGER, true),
        (NumberFormat | DecimalFormat | CompactNumberFormat, "getMaximumIntegerDigits", "()I") => Self::Setting(abi::MAX_INTEGER, false),
        (NumberFormat | DecimalFormat | CompactNumberFormat, "setMaximumIntegerDigits", "(I)V") => Self::Setting(abi::MAX_INTEGER, true),
        (NumberFormat | CompactNumberFormat, "isGroupingUsed", "()Z") => Self::Setting(abi::GROUPING_USED, false),
        (NumberFormat | DecimalFormat | CompactNumberFormat, "setGroupingUsed", "(Z)V") => Self::Setting(abi::GROUPING_USED, true),
        (DecimalFormat | CompactNumberFormat, "getGroupingSize", "()I") => Self::Setting(abi::GROUPING_SIZE, false),
        (DecimalFormat | CompactNumberFormat, "setGroupingSize", "(I)V") => Self::Setting(abi::GROUPING_SIZE, true),
        (DecimalFormat, "isDecimalSeparatorAlwaysShown", "()Z") => Self::Setting(abi::ALWAYS_DECIMAL, false),
        (DecimalFormat, "setDecimalSeparatorAlwaysShown", "(Z)V") => Self::Setting(abi::ALWAYS_DECIMAL, true),
        (NumberFormat | DecimalFormat | CompactNumberFormat, "getRoundingMode", "()Ljava/math/RoundingMode;") => Self::Setting(abi::ROUNDING, false),
        (NumberFormat | DecimalFormat | CompactNumberFormat, "setRoundingMode", "(Ljava/math/RoundingMode;)V") => Self::Setting(abi::ROUNDING, true),
        (NumberFormat | DecimalFormat, "getCurrency", "()Ljava/util/Currency;") => Self::Currency(false),
        (NumberFormat | DecimalFormat, "setCurrency", "(Ljava/util/Currency;)V") => Self::Currency(true),
        (NumberFormat | CompactNumberFormat, "isParseIntegerOnly", "()Z") => Self::IntegerOnly(false),
        (NumberFormat | CompactNumberFormat, "setParseIntegerOnly", "(Z)V") => Self::IntegerOnly(true),
        (NumberFormat | DecimalFormat | CompactNumberFormat, "clone", "()Ljava/lang/Object;")=> Self::Clone,
        (CompactNumberFormat,"clone","()Ljava/text/CompactNumberFormat;")=>Self::Clone,
        (NumberFormat | DecimalFormat | CompactNumberFormat,"equals","(Ljava/lang/Object;)Z")=>Self::Compare(false,class!=NumberFormat,class==DecimalFormat),
        (NumberFormat | DecimalFormat | CompactNumberFormat,"hashCode","()I")=>Self::Compare(true,class!=NumberFormat,class==DecimalFormat),
        (NumberFormat | DecimalFormat | CompactNumberFormat,"isStrict","()Z")=>Self::Setting(abi::STRICT,false),
        (NumberFormat | DecimalFormat | CompactNumberFormat,"setStrict","(Z)V")=>Self::Setting(abi::STRICT,true),
        (DecimalFormat,"getMultiplier","()I")=>Self::Setting(abi::MULTIPLIER,false),
        (DecimalFormat,"setMultiplier","(I)V")=>Self::Setting(abi::MULTIPLIER,true),
        (DecimalFormat,"getPositivePrefix",STRING)=>Self::Text(0,false),
        (DecimalFormat,"getPositiveSuffix",STRING)=>Self::Text(1,false),
        (DecimalFormat,"getNegativePrefix",STRING)=>Self::Text(2,false),
        (DecimalFormat,"getNegativeSuffix",STRING)=>Self::Text(3,false),
        (DecimalFormat,"setPositivePrefix","(Ljava/lang/String;)V")=>Self::Text(0,true),
        (DecimalFormat,"setPositiveSuffix","(Ljava/lang/String;)V")=>Self::Text(1,true),
        (DecimalFormat,"setNegativePrefix","(Ljava/lang/String;)V")=>Self::Text(2,true),
        (DecimalFormat,"setNegativeSuffix","(Ljava/lang/String;)V")=>Self::Text(3,true),
        (DecimalFormat,"toLocalizedPattern",STRING)=>Self::Text(4,false),
        (DecimalFormat|CompactNumberFormat,"toString",STRING)=>Self::Describe(class==CompactNumberFormat),
        (NumberFormat, "parse", PARSE) => Self::Abstract,
        (NumberFormat, "parse", "(Ljava/lang/String;)Ljava/lang/Number;") => Self::ParseOne,
        (NumberFormat, "parseObject", PARSE_OBJECT) => Self::ParseObject,
        (NumberFormat | DecimalFormat | CompactNumberFormat, "format", FORMAT_BUFFER) => Self::FormatObject,
        (DecimalFormat | CompactNumberFormat, "isParseBigDecimal", "()Z") => Self::BigDecimal(false),
        (DecimalFormat | CompactNumberFormat, "setParseBigDecimal", "(Z)V") => Self::BigDecimal(true),
        (DecimalFormat | CompactNumberFormat, "parse", PARSE) => Self::Parse,
        (NumberFormat, "<init>", "()V") => Self::Base,
        (NumberFormat, "format", "(J)Ljava/lang/String;" | "(D)Ljava/lang/String;") =>
            Self::One(descriptor.starts_with("(D")),
        (NumberFormat, "format", LONG_BUFFER | DOUBLE_BUFFER) => Self::Abstract,
        (CompactNumberFormat, "<init>", "(Ljava/lang/String;Ljava/text/DecimalFormatSymbols;[Ljava/lang/String;)V") => Self::Init(3),
        (CompactNumberFormat, "<init>", "(Ljava/lang/String;Ljava/text/DecimalFormatSymbols;[Ljava/lang/String;Ljava/lang/String;)V") => Self::Init(4),
        (DecimalFormat, "<init>", "()V") => Self::Init(0),
        (DecimalFormat, "<init>", "(Ljava/lang/String;)V") => Self::Init(1),
        (DecimalFormat, "<init>", "(Ljava/lang/String;Ljava/text/DecimalFormatSymbols;)V") => Self::Init(2),
        (DecimalFormat, "toPattern", STRING) => Self::Pattern,
        (DecimalFormat, "applyPattern", "(Ljava/lang/String;)V") => Self::Apply(0),
        (DecimalFormat, "applyLocalizedPattern", "(Ljava/lang/String;)V") => Self::Apply(abi::LOCALIZED_PATTERN),
        (DecimalFormat, "getDecimalFormatSymbols", SYMBOLS_GET) => Self::Symbols(false),
        (DecimalFormat, "setDecimalFormatSymbols", SYMBOLS_SET) => Self::Symbols(true),
        (DecimalFormat | CompactNumberFormat, "format", LONG_BUFFER | DOUBLE_BUFFER) => Self::Render(descriptor == DOUBLE_BUFFER),
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Styles(_) => PUBLIC | STATIC,
            Self::Compact(locale) | Self::Factory(_, locale) => {
                PUBLIC | STATIC | if locale { 0 } else { FINAL }
            }
            Self::ParseObject => PUBLIC | FINAL,
            Self::Base => PROTECTED,
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::One(_) => PUBLIC | FINAL,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Styles(true) => {
                crate::wasm::bytecode::enums::values(NumberStyle.builtin(), linker, code)?
            }
            Self::Styles(false) => {
                crate::wasm::bytecode::enums::value_of(NumberStyle.builtin(), linker, code)
            }
            Self::Compact(locale) | Self::Factory(_, locale) => {
                let (kind, style) = match self {
                    Self::Compact(_) => (CompactNumberFormat, abi::COMPACT_SHORT),
                    Self::Factory(style, _) => (DecimalFormat, style),
                    _ => unreachable!(),
                };
                let decimal = linker.builtin_instance(kind.builtin());
                let chars = linker.classes.load("[C")?;
                let with_style = matches!(self, Self::Compact(true));
                let symbols = u32::from(locale) + u32::from(with_style);
                if with_style {
                    nonnull(1, linker, code);
                }
                decimal_symbols::initialize(locale.then_some(0), linker, code);
                code.extend([
                    W::LocalSet(symbols),
                    W::I32Const(i32::from(style == abi::INTEGER)),
                    W::I32Const(0),
                    W::ArrayNewDefault(chars),
                    W::LocalGet(symbols),
                    W::RefAsNonNull,
                    W::I32Const(style),
                ]);
                if with_style {
                    read(
                        linker.classes.load_builtin(NumberStyle.builtin()),
                        1,
                        1,
                        code,
                    );
                    code.push(W::I32Add);
                }
                code.extend([
                    W::Call(linker.import(Import::DecimalFormatCompile)),
                    W::Drop,
                    W::RefAsNonNull,
                    W::LocalGet(symbols),
                    W::I32Const(0),
                    W::StructNew(decimal),
                ]);
                return Ok(vec![EXTERN]);
            }
            Self::Currency(set) => {
                if class == linker.classes.load_builtin(NumberFormat.builtin()) {
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::UnsupportedOperationException),
                    ));
                } else {
                    return decimal_symbols::currency(class, SYMBOLS, set, linker, code);
                }
            }
            Self::Clone => code.extend([W::LocalGet(0), W::Call(linker.object_clone())]),
            Self::Compare(hash, derived, decimal) => {
                return compare(class, hash, derived, decimal, linker, code);
            }
            Self::Describe(compact) => {
                let start = if compact {
                    "CompactNumberFormat [locale: \""
                } else {
                    "DecimalFormat [locale: \""
                };
                let middle = if compact {
                    "\", decimal pattern: \""
                } else {
                    "\", pattern: \""
                };
                code.push(W::Call(concat::word(start, linker)));
                decimal_symbols::locale(class, SYMBOLS, linker, code)?;
                code.extend([
                    W::Call(virtual_call(
                        Builtin::Collections(crate::wasm::bytecode::collections::Class::Locale),
                        "getDisplayName",
                        STRING,
                        linker,
                    )?),
                    W::Call(concat::word(middle, linker)),
                ]);
                text(class, 5, false, linker, code)?;
                code.extend([
                    W::Call(concat::word("\"]\n", linker)),
                    W::Call(linker.concatenate_strings(5)),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Text(key, set) => {
                text(class, key, set, linker, code)?;
                if !set {
                    return Ok(vec![PAYLOAD]);
                }
            }
            Self::Setting(abi::STRICT, _)
                if class == linker.classes.load_builtin(NumberFormat.builtin()) =>
            {
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::UnsupportedOperationException),
                ));
            }
            Self::Setting(key, set) => {
                if set && key == abi::GROUPING_SIZE && linker.classes.target_release() >= 17 {
                    code.extend([
                        W::LocalGet(1),
                        W::I32Const(127),
                        W::I32GtU,
                        W::If(BlockType::Empty),
                    ]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::IllegalArgumentException),
                    ));
                    code.push(W::End);
                }
                if set {
                    code.extend([W::LocalGet(0), cast(class)]);
                }
                read(class, 0, PATTERN, code);
                code.extend([
                    W::I32Const(key),
                    W::I32Const(i32::from(set)),
                    if set { W::LocalGet(1) } else { W::I32Const(0) },
                ]);
                let mode = Builtin::Crypto(crate::wasm::bytecode::crypto::Class::RoundingMode);
                if key == abi::ROUNDING && set {
                    nonnull(1, linker, code);
                    code.push(W::Call(virtual_call(
                        Builtin::Enum,
                        "ordinal",
                        "()I",
                        linker,
                    )?));
                }
                code.push(W::Call(linker.import(Import::DecimalFormatSetting)));
                if set {
                    code.extend([W::Drop, write(class, PATTERN)]);
                } else {
                    code.extend([W::LocalSet(1), W::Drop, W::LocalGet(1)]);
                    if key == abi::ROUNDING {
                        code.push(W::Call(static_call(
                            class,
                            mode,
                            "valueOf",
                            "(I)Ljava/math/RoundingMode;",
                            linker,
                        )?));
                    }
                    return Ok(vec![ValType::I32]);
                }
            }
            Self::BigDecimal(true) => put(class, 0, EXACT, W::LocalGet(1), code),
            Self::BigDecimal(false) => read(class, 0, EXACT, code),
            Self::IntegerOnly(true) => put(class, 0, INTEGER_ONLY, W::LocalGet(1), code),
            Self::IntegerOnly(false) => read(class, 0, INTEGER_ONLY, code),
            Self::Parse => return parse(class, linker, code),
            Self::ParseOne => return parse_one(class, linker, code),
            Self::ParseObject => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(virtual_call(
                        NumberFormat.builtin(),
                        "parse",
                        PARSE,
                        linker,
                    )?),
                ]);
            }
            Self::FormatObject => {
                if class != linker.classes.load_builtin(NumberFormat.builtin()) {
                    exact_numbers(class, linker, code)?;
                    format_object(linker, code)?;
                    return Ok(RENDER_LOCALS.to_vec());
                }
                format_object(linker, code)?;
            }
            Self::Base => {}
            Self::Abstract => code.push(W::Unreachable),
            Self::Init(args) => return compile(class, args, None, linker, code),
            Self::Pattern => {
                let chars = linker.classes.load("[C")?;
                read(class, 0, PATTERN, code);
                code.extend([
                    W::RefAsNonNull,
                    W::I32Const(0),
                    W::ArrayNewDefault(chars),
                    W::Call(linker.import(Import::DecimalPattern)),
                    cast(chars),
                    W::StructNew(linker.runtime_string()),
                ]);
            }
            Self::Apply(style) => return compile(class, 1, Some(style), linker, code),
            Self::Symbols(set) => {
                let symbols = linker.builtin_instance(DecimalSymbols.builtin());
                if set {
                    nonnull(1, linker, code);
                    code.extend([W::LocalGet(0), cast(class)]);
                    read(symbols, 1, 0, code);
                } else {
                    read(class, 0, SYMBOLS, code);
                }
                code.extend([
                    W::RefAsNonNull,
                    W::Call(linker.import(Import::DecimalSymbolsClone)),
                ]);
                code.push(if set {
                    write(class, SYMBOLS)
                } else {
                    W::StructNew(symbols)
                });
            }
            Self::One(double) => {
                let buffer = linker.builtin_instance(Builtin::StringBuffer);
                let position = linker.builtin_instance(FieldPosition.builtin());
                let init = constructor(class, Builtin::StringBuffer, buffer, "()V", linker)?;
                let format = virtual_call(
                    NumberFormat.builtin(),
                    "format",
                    if double { DOUBLE_BUFFER } else { LONG_BUFFER },
                    linker,
                )?;
                let finish = virtual_call(Builtin::StringBuffer, "toString", STRING, linker)?;
                code.extend([
                    W::StructNewDefault(buffer),
                    W::LocalTee(2),
                    W::Call(init),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::StructNewDefault(position),
                    W::Call(format),
                    W::Call(finish),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Render(double) => {
                render_args(class, linker, code)?;
                code.extend([W::RefNull(RefType::EXTERNREF.heap_type), W::LocalGet(1)]);
                if double {
                    code.push(W::I64ReinterpretF64);
                }
                code.extend([W::I32Const(i32::from(double))]);
                append_result(linker, code)?;
                return Ok(RENDER_LOCALS.to_vec());
            }
        }
        Ok(vec![])
    }
}

fn compile<R: Read + Seek>(
    class: u32,
    parameters: u32,
    apply_style: Option<i32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (symbols, pattern, error) = (parameters + 1, parameters + 2, parameters + 3);
    let symbol_type = linker.classes.load_builtin(DecimalSymbols.builtin());
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let compact = parameters >= 3;
    if compact && linker.classes.target_release() >= 17 {
        for (index, name) in [
            "decimalPattern",
            "symbols",
            "compactPatterns",
            "pluralRules",
        ]
        .into_iter()
        .take(parameters as usize)
        .enumerate()
        {
            code.extend([
                W::LocalGet(index as u32 + 1),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ]);
            throw_message(
                Builtin::NullPointerException,
                W::Call(concat::word(name, linker)),
                linker,
                code,
            );
            code.push(W::End);
        }
    } else {
        for index in 1..=parameters {
            nonnull(index, linker, code);
        }
    }
    if apply_style.is_some() {
        read(class, 0, SYMBOLS, code);
    } else if parameters >= 2 {
        read(symbol_type, 2, 0, code);
        code.extend([
            W::RefAsNonNull,
            W::Call(linker.import(Import::DecimalSymbolsClone)),
        ]);
    } else {
        let create = static_call(
            class,
            DecimalSymbols.builtin(),
            "getInstance",
            SYMBOLS_GET,
            linker,
        )?;
        code.extend([
            W::Call(create),
            cast(symbol_type),
            W::StructGet {
                struct_type_index: symbol_type,
                field_index: 0,
            },
        ]);
    }
    code.push(W::LocalSet(symbols));
    if parameters == 0 {
        code.extend([W::I32Const(0), W::ArrayNewDefault(chars)]);
    } else {
        code.extend(standard::text(1, string, chars));
    }
    if compact {
        code.extend([
            W::LocalGet(3),
            cast(linker.classes.load("[Ljava/lang/String;")?),
        ]);
        if parameters == 4 {
            code.extend(standard::text(4, string, chars));
        } else {
            code.push(W::RefNull(HeapType::Concrete(chars)));
        }
        code.extend([
            W::I32Const(i32::from(linker.classes.target_release())),
            W::Call(linker.import(Import::CompactFormatCompile)),
        ]);
    } else {
        code.extend([
            W::LocalGet(symbols),
            W::RefAsNonNull,
            W::I32Const(apply_style.unwrap_or(i32::from(parameters == 0))),
            W::Call(linker.import(Import::DecimalFormatCompile)),
        ]);
    }
    code.extend([
        W::LocalSet(error),
        W::LocalTee(pattern),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(error),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(error),
    ]);
    throw_message(
        Builtin::IllegalArgumentException,
        W::LocalGet(error),
        linker,
        code,
    );
    code.push(W::End);
    put(class, 0, PATTERN, W::LocalGet(pattern), code);
    if apply_style.is_none() {
        put(class, 0, SYMBOLS, W::LocalGet(symbols), code);
    }
    Ok(vec![EXTERN, EXTERN, PAYLOAD])
}

fn parse<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let position = linker.classes.load_builtin(ParsePosition.builtin());
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let long = linker.builtin_instance(Builtin::Wrapper(Primitive::Long));
    let double = linker.builtin_instance(Builtin::Wrapper(Primitive::Double));
    let decimal = linker.builtin_instance(Builtin::Crypto(
        crate::wasm::bytecode::crypto::Class::BigDecimal,
    ));
    let (bits, kind, end, coefficient) = (3, 4, 5, 6);
    nonnull(1, linker, code);
    nonnull(2, linker, code);
    for member in [PATTERN, SYMBOLS] {
        read(class, 0, member, code);
        code.push(W::RefAsNonNull);
    }
    code.extend(standard::text(1, string, chars));
    read(position, 2, 0, code);
    read(class, 0, INTEGER_ONLY, code);
    read(class, 0, EXACT, code);
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::DecimalFormatParse)),
        W::LocalSet(coefficient),
        W::LocalSet(end),
        W::LocalSet(kind),
        W::LocalSet(bits),
        W::LocalGet(kind),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    put(position, 2, 1, W::LocalGet(end), code);
    code.extend([W::RefNull(NULL_REF), W::Return, W::End]);
    put(position, 2, 0, W::LocalGet(end), code);
    code.extend([
        W::LocalGet(kind),
        W::I32Const(2),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(coefficient),
        W::LocalGet(bits),
        W::I32WrapI64,
        W::StructNew(decimal),
        W::Return,
        W::End,
    ]);
    code.extend([
        W::LocalGet(kind),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(bits),
        W::F64ReinterpretI64,
        W::StructNew(double),
        W::Else,
        W::LocalGet(bits),
        W::StructNew(long),
        W::End,
    ]);
    Ok(vec![ValType::I64, ValType::I32, ValType::I32, EXTERN])
}

fn parse_one<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let position = linker.builtin_instance(ParsePosition.builtin());
    let failure = linker.builtin_instance(ParseException.builtin());
    let init = constructor(class, ParsePosition.builtin(), position, "(I)V", linker)?;
    let exception = constructor(
        class,
        ParseException.builtin(),
        failure,
        "(Ljava/lang/String;I)V",
        linker,
    )?;
    code.extend([
        W::StructNewDefault(position),
        W::LocalTee(2),
        W::I32Const(0),
        W::Call(init),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(virtual_call(
            NumberFormat.builtin(),
            "parse",
            PARSE,
            linker,
        )?),
        W::LocalSet(3),
    ]);
    read(position, 2, 0, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::StructNewDefault(failure),
        W::LocalTee(3),
        W::Call(concat::word("Unparseable number: \"", linker)),
        W::LocalGet(1),
        W::Call(concat::word("\"", linker)),
        W::Call(linker.concatenate_strings(3)),
    ]);
    read(position, 2, 1, code);
    code.extend([
        W::Call(exception),
        W::LocalGet(3),
        W::Throw(TAG),
        W::End,
        W::LocalGet(3),
    ]);
    Ok(vec![PAYLOAD; 2])
}

fn format_object<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let number = linker.classes.load_builtin(Builtin::Number);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(number)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw_message(
        Builtin::IllegalArgumentException,
        W::Call(concat::word(
            "Cannot format given Object as a Number",
            linker,
        )),
        linker,
        code,
    );
    code.push(W::End);
    for (i, p) in [
        Primitive::Long,
        Primitive::Int,
        Primitive::Short,
        Primitive::Byte,
    ]
    .into_iter()
    .enumerate()
    {
        let ty = linker.classes.load_builtin(Builtin::Wrapper(p));
        code.extend([W::LocalGet(1), W::RefTestNonNull(HeapType::Concrete(ty))]);
        if i > 0 {
            code.push(W::I32Or);
        }
    }
    code.push(W::If(BlockType::Result(PAYLOAD)));
    for (name, desc, signature) in [
        ("longValue", "()J", LONG_BUFFER),
        ("doubleValue", "()D", DOUBLE_BUFFER),
    ] {
        if signature == DOUBLE_BUFFER {
            code.push(W::Else);
        }
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(virtual_call(Builtin::Number, name, desc, linker)?),
            W::LocalGet(2),
            W::LocalGet(3),
            W::Call(virtual_call(
                NumberFormat.builtin(),
                "format",
                signature,
                linker,
            )?),
        ]);
    }
    code.push(W::End);
    Ok(())
}

fn render_args<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(2, linker, code);
    nonnull(3, linker, code);
    let chars = linker.classes.load("[C")?;
    code.push(W::LocalGet(2));
    read(class, 0, PATTERN, code);
    code.push(W::RefAsNonNull);
    read(class, 0, SYMBOLS, code);
    code.push(W::RefAsNonNull);

    code.extend([W::I32Const(0), W::ArrayNewDefault(chars)]);
    Ok(())
}

// The array, begin/end indices and the original StringBuffer length.
const RENDER_LOCALS: &[ValType] = &[PAYLOAD, ValType::I32, ValType::I32, ValType::I32];
fn append_result<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let append = virtual_call(
        Builtin::StringBuffer,
        "append",
        "(Ljava/lang/String;)Ljava/lang/StringBuffer;",
        linker,
    )?;
    let position = linker.classes.load_builtin(FieldPosition.builtin());
    let attribute = linker.classes.load_builtin(NumberField.builtin());
    // An explicit attribute takes precedence over the numeric field ID.
    read(position, 3, ATTRIBUTE_FIELD, code);
    code.extend([
        W::LocalTee(4),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    read(position, 3, 0, code);
    code.extend([
        W::LocalTee(5),
        W::I32Const(2),
        W::I32LtU,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(5),
        W::Else,
        W::I32Const(-1),
        W::End,
        W::Else,
        W::LocalGet(4),
        W::RefTestNonNull(HeapType::Concrete(attribute)),
        W::If(BlockType::Result(ValType::I32)),
    ]);
    read(attribute, 4, 1, code);
    code.extend([
        W::I32Const(1),
        W::I32Sub,
        W::Else,
        W::I32Const(-1),
        W::End,
        W::End,
    ]);
    attributed::collector(linker, code);
    code.extend([
        W::Call(linker.import(Import::DecimalFields)),
        W::LocalSet(6),
        W::LocalSet(5),
        W::LocalTee(4),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    throw_message(
        Builtin::ArithmeticException,
        W::Call(concat::word(
            "Rounding needed with the rounding mode being set to RoundingMode.UNNECESSARY",
            linker,
        )),
        linker,
        code,
    );
    let length = virtual_call(Builtin::StringBuffer, "length", "()I", linker)?;
    code.extend([W::End, W::LocalGet(2), W::Call(length), W::LocalSet(7)]);
    for (index, local) in [(1, 5), (2, 6)] {
        code.extend([
            W::LocalGet(3),
            cast(position),
            W::LocalGet(local),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(0),
            W::Else,
            W::LocalGet(local),
            W::LocalGet(7),
            W::I32Add,
            W::End,
            write(position, index),
        ]);
    }
    code.extend([
        W::LocalGet(4),
        W::StructNew(linker.runtime_string()),
        W::Call(append),
    ]);

    Ok(())
}

fn exact_numbers<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::bytecode::crypto::Class::{BigDecimal, BigInteger};
    let decimal = linker.classes.load_builtin(Builtin::Crypto(BigDecimal));
    let integer = linker.classes.load_builtin(Builtin::Crypto(BigInteger));
    for ty in [decimal, integer] {
        code.extend([W::LocalGet(1), W::RefTestNonNull(HeapType::Concrete(ty))]);
    }
    code.extend([W::I32Or, W::If(BlockType::Empty)]);
    render_args(class, linker, code)?;
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(decimal)),
        W::If(BlockType::Result(EXTERN)),
    ]);
    read(decimal, 1, 0, code);
    code.push(W::Else);
    read(integer, 1, 0, code);
    code.extend([
        W::End,
        W::RefAsNonNull,
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(decimal)),
        W::If(BlockType::Result(ValType::I32)),
    ]);
    read(decimal, 1, 1, code);
    code.extend([
        W::Else,
        W::I32Const(0),
        W::End,
        W::I64ExtendI32S,
        W::I32Const(2),
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(integer)),
        W::I32Add,
    ]);
    append_result(linker, code)?;
    code.extend([W::Return, W::End]);
    Ok(())
}

fn text<R: Read + Seek>(
    class: u32,
    key: i32,
    set: bool,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = l.classes.load("[C")?;
    let string = l.runtime_string();
    if set {
        nonnull(1, l, b);
        b.extend([W::LocalGet(0), cast(class)]);
    }
    for slot in [PATTERN, SYMBOLS] {
        read(class, 0, slot, b);
        b.push(W::RefAsNonNull);
    }
    b.push(W::I32Const(key));
    if set {
        b.extend(standard::text(1, string, chars));
    } else {
        b.push(W::RefNull(HeapType::Concrete(chars)));
    }
    b.extend([
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(l.import(Import::DecimalFormatText)),
    ]);
    if set {
        b.extend([W::Drop, write(class, PATTERN)]);
    } else {
        b.extend([
            W::LocalSet(1),
            W::Drop,
            W::LocalGet(1),
            cast(chars),
            W::StructNew(string),
        ]);
    }
    Ok(())
}

fn compare<R: Read + Seek>(
    class: u32,
    hash: bool,
    derived: bool,
    decimal: bool,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if hash {
        let number = NumberFormat.builtin();
        for getter in ["getMaximumIntegerDigits", "getMaximumFractionDigits"] {
            b.extend([
                W::LocalGet(0),
                W::Call(virtual_call(number, getter, "()I", l)?),
            ]);
            if getter == "getMaximumIntegerDigits" {
                b.extend([W::I32Const(37), W::I32Mul]);
            } else {
                b.push(W::I32Add);
            }
        }
        if decimal {
            b.extend([W::I32Const(37), W::I32Mul]);
            text(class, 0, false, l, b)?;
            b.extend([
                W::Call(virtual_call(Builtin::String, "hashCode", "()I", l)?),
                W::I32Add,
            ]);
            return Ok(vec![PAYLOAD]);
        } else if derived {
            b.extend([W::I32Const(31), W::I32Mul]);
            read(class, 0, SYMBOLS, b);
            b.extend([
                W::RefAsNonNull,
                W::RefNull(RefType::EXTERNREF.heap_type),
                W::Call(l.import(Import::DecimalSymbolsCompare)),
                W::I32Add,
            ]);
        }
    } else {
        collator::exact_class(l, b)?;
        read(class, 0, PATTERN, b);
        read(class, 1, PATTERN, b);
        b.push(W::Call(l.import(Import::DecimalFormatEqual)));
        read(class, 0, INTEGER_ONLY, b);
        read(class, 1, INTEGER_ONLY, b);
        b.extend([W::I32Eq, W::I32And]);
        if derived {
            read(class, 0, EXACT, b);
            read(class, 1, EXACT, b);
            b.extend([W::I32Eq, W::I32And]);
            read(class, 0, SYMBOLS, b);
            b.push(W::RefAsNonNull);
            read(class, 1, SYMBOLS, b);
            b.extend([W::Call(l.import(Import::DecimalSymbolsCompare)), W::I32And]);
        }
    }
    Ok(vec![])
}
