//! Pattern formatter values and formatting of Java temporal objects.

use super::*;
use crate::wasm::archive_runtime::zoned_date_time::pattern;
use wasm_encoder::{AbstractHeapType, RefType};

pub(super) const PROGRAM: u32 = 1;
const LOCALE: u32 = 2;
const RESOLVER: u32 = 5;
const CHRONOLOGY: u32 = 4;
const ZONE_OVERRIDE: u32 = 3;
const EXTERN_HEAP: HeapType = HeapType::Abstract {
    shared: false,
    ty: AbstractHeapType::Extern,
};
const EXTERN: ValType = ValType::Ref(RefType::EXTERNREF);
pub(super) const FIELDS: &[ValType] = &[ValType::I32, EXTERN, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD];

pub(super) fn constant<R: Read + Seek>(
    value: i32,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::I32Const(value),
        W::RefNull(EXTERN_HEAP),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
    ]);
    if matches!(
        value,
        abi::ISO_TIME | abi::ISO_OFFSET_TIME | abi::ISO_OPTIONAL_TIME
    ) {
        code.push(W::RefNull(NULL_REF));
    } else {
        iso(linker, code);
    }
    push_resolver(
        if value == abi::RFC_1123 {
            "SMART"
        } else {
            "STRICT"
        },
        linker,
        code,
    );
    code.push(W::StructNew(class));
}

pub(super) fn push_resolver<R: Read + Seek>(
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let style = linker.object_constant(ResolverStyle.builtin(), name);
    code.extend([
        W::Call(linker.initialize(style.owner)),
        W::GlobalGet(style.index),
    ]);
}

pub(super) fn resolver<R: Read + Seek>(
    set: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if set {
        require_nonnull(1, "resolverStyle", linker, code);
    }
    field(class, RESOLVER, 0, code);
    if set {
        code.extend([
            W::LocalGet(1),
            W::RefEq,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Return,
            W::End,
        ]);
        for slot in 0..RESOLVER {
            field(class, slot, 0, code);
        }
        code.extend([W::LocalGet(1), W::StructNew(class)]);
    }
}

/// Keep the normal Java signature and checks even when a constant reaches
/// this call through a local. Each invocation builds a fresh formatter.
pub(in crate::wasm::bytecode) fn preset<R: Read + Seek>(
    plan: pattern::Plan,
    with_locale: bool,
    linker: &mut Linker<R>,
) -> (u32, Body) {
    let class = linker.builtin_instance(Formatter.builtin());
    let mut code = Vec::new();
    let mut locals = Vec::new();
    let locale = pattern_locale(with_locale, linker, &mut locals, &mut code);
    code.push(W::I32Const(abi::ISO_LOCAL));
    let import = match plan {
        pattern::Plan::Preset(id) => {
            code.push(W::I32Const(id));
            Import::ZonedPatternPreset
        }
        pattern::Plan::Layout(words) => {
            code.extend(words.map(W::I64Const));
            Import::ZonedPatternLayout
        }
    };
    locale_arguments(locale, linker, &mut code);
    code.push(W::Call(linker.import(import)));
    finish_pattern(locale, linker, &mut code);
    code.push(W::End);
    (class, Body::new(locals, code))
}

fn pattern_locale<R: Read + Seek>(
    with_locale: bool,
    linker: &mut Linker<R>,
    locals: &mut Vec<ValType>,
    code: &mut Vec<W<'static>>,
) -> u32 {
    require_nonnull(0, "pattern", linker, code);
    if with_locale {
        require_nonnull(1, "locale", linker, code);
        1
    } else {
        let slot = 1 + locals.len() as u32;
        locals.push(PAYLOAD);
        code.extend([W::Call(linker.format_locale()), W::LocalSet(slot)]);
        slot
    }
}

fn locale_arguments<R: Read + Seek>(locale: u32, linker: &Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(locale),
        W::RefCastNonNull(HeapType::Abstract {
            shared: false,
            ty: AbstractHeapType::Struct,
        }),
        W::I32Const(i32::from(linker.classes.target_release())),
    ]);
}

fn finish_pattern<R: Read + Seek>(locale: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(locale),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
    ]);
    push_resolver("SMART", linker, code);
    code.push(W::StructNew(linker.builtin_instance(Formatter.builtin())));
}

pub(super) fn of_pattern<R: Read + Seek>(
    with_locale: bool,
    linker: &mut Linker<R>,
    locals: &mut Vec<ValType>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let program = if with_locale { 2 } else { 1 };
    let error = 3;
    locals.push(EXTERN);
    let locale = pattern_locale(with_locale, linker, locals, code);
    locals.push(PAYLOAD);
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    code.extend(super::super::standard::text(0, string, chars));
    locale_arguments(locale, linker, code);
    code.extend([
        W::Call(linker.import(Import::ZonedPatternCompile)),
        W::LocalSet(error),
        W::LocalTee(program),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(error),
        W::StructNew(string),
        W::LocalSet(error),
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IllegalArgumentException),
        W::RefNull(NULL_REF),
        W::LocalGet(error),
        false,
    ));
    code.extend([
        W::Throw(TAG),
        W::End,
        W::I32Const(abi::ISO_LOCAL),
        W::LocalGet(program),
    ]);
    finish_pattern(locale, linker, code);
    Ok(())
}

pub(super) fn override_value<R: Read + Seek>(
    chronology: bool,
    set: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let slot = if chronology {
        CHRONOLOGY
    } else {
        ZONE_OVERRIDE
    };
    field(class, slot, 0, code);
    if !set {
        return Ok(());
    }
    code.extend([
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    field(class, slot, 0, code);
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    field(class, slot, 0, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            if chronology {
                Builtin::Object
            } else {
                ZoneId.builtin()
            },
            "equals",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
        W::End,
    ]);
    field(class, STYLE, 0, code);
    field(class, PROGRAM, 0, code);
    field(class, LOCALE, 0, code);
    if chronology {
        field(class, ZONE_OVERRIDE, 0, code);
        code.push(W::LocalGet(1));
    } else {
        code.push(W::LocalGet(1));
        field(class, CHRONOLOGY, 0, code);
    }
    field(class, RESOLVER, 0, code);
    code.push(W::StructNew(class));
    Ok(())
}

pub(super) fn locale<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, LOCALE, 0, code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(linker.format_locale()),
        W::Else,
    ]);
    field(class, LOCALE, 0, code);
    code.push(W::End);
}

pub(super) fn with_locale<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    require_nonnull(1, "locale", linker, code);
    locale(class, linker, code);
    let locale_type = Builtin::Collections(crate::wasm::bytecode::collections::Class::Locale);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            locale_type,
            "equals",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    field(class, STYLE, 0, code);
    field(class, PROGRAM, 0, code);
    code.extend([
        W::LocalGet(1),
        W::RefCastNonNull(HeapType::Abstract {
            shared: false,
            ty: AbstractHeapType::Struct,
        }),
        W::Call(linker.import(Import::ZonedPatternLocale)),
        W::LocalGet(1),
    ]);
    field(class, ZONE_OVERRIDE, 0, code);
    field(class, CHRONOLOGY, 0, code);
    field(class, RESOLVER, 0, code);
    code.push(W::StructNew(class));
    Ok(())
}

pub(super) fn parse_input<R: Read + Seek>(
    format: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.classes.load_builtin(Formatter.builtin());
    field(class, STYLE, format, code);
    field(class, PROGRAM, format, code);
    field(class, RESOLVER, format, code);
    code.push(W::Call(virtual_call(
        Builtin::Enum,
        "ordinal",
        "()I",
        linker,
    )?));
    zone_text(
        |code| field(class, ZONE_OVERRIDE, format, code),
        linker,
        code,
    )
}

fn zone_text<R: Read + Seek>(
    receiver: impl Fn(&mut Vec<W<'static>>),
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = linker.runtime_string();
    receiver(code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
    ]);
    receiver(code);
    code.extend([
        W::Call(zone_id_call(linker)?),
        cast(string),
        W::StructGet {
            struct_type_index: string,
            field_index: 0,
        },
        W::End,
        W::RefCastNullable(ARRAY_HEAP),
    ]);
    Ok(())
}

const TEXT: u32 = 3;
const STATUS: u32 = 4;
const AVAILABLE: u32 = 5;
const SECONDS_LOCAL: u32 = 6;
const NANOS_LOCAL: u32 = 7;
const OFFSET_LOCAL: u32 = 8;
const ZONE_LOCAL: u32 = 9;
const TIME_LOCAL: u32 = 10;

/// Share the field extraction used by DateTimeFormatter without constructing
/// guest formatter objects for every element of a MessageFormat pattern.
pub(in crate::wasm::bytecode) fn message_temporal<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(crate::wasm::bytecode::Signature, Body)> {
    use crate::wasm::bytecode::text;
    let signature =
        linker.signature("(Ljava/text/MessageFormat;Ljava/lang/Object;I)Ljava/lang/String;")?;
    let mut code = vec![W::LocalGet(1)];
    let accessor = linker
        .classes
        .load_builtin(Builtin::Temporal(temporal::Class::Accessor));
    linker.type_test(accessor, &mut code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(concat::word(
            "Format target must implement TemporalAccessor",
            linker,
        )),
        &mut code,
    );
    let instant = linker.classes.load_builtin(Builtin::Instant);
    code.extend([
        W::End,
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(instant)),
        W::If(BlockType::Empty),
    ]);
    field(instant, instant::SECONDS, 1, &mut code);
    code.push(W::LocalSet(SECONDS_LOCAL));
    field(instant, instant::NANOS, 1, &mut code);
    code.extend([
        W::LocalSet(NANOS_LOCAL),
        W::I32Const(crate::wasm::archive_runtime::message_format::INSTANT_ONLY),
        W::LocalSet(AVAILABLE),
        W::Else,
    ]);
    source(linker, &mut code);
    code.push(W::End);
    let class = linker.builtin_instance(Builtin::Text(text::Class::MessageFormat));
    field(class, text::message::PROGRAM, 0, &mut code);
    code.push(W::RefAsNonNull);
    empty_chars(linker, &mut code)?;
    code.extend([
        W::LocalGet(2),
        W::LocalGet(SECONDS_LOCAL),
        W::LocalGet(NANOS_LOCAL),
        W::LocalGet(OFFSET_LOCAL),
    ]);
    zone_text(|code| code.push(W::LocalGet(ZONE_LOCAL)), linker, &mut code)?;
    code.extend([
        W::LocalGet(AVAILABLE),
        W::Call(linker.import(Import::MessageTemporal)),
        W::LocalSet(STATUS),
        W::StructNew(linker.runtime_string()),
        W::LocalSet(TEXT),
    ]);
    for (status, kind) in [
        (1, Builtin::DateTimeException),
        (2, UnsupportedField.builtin()),
    ] {
        code.extend([
            W::LocalGet(STATUS),
            W::I32Const(status),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::new_throwable(
            linker.exception(kind),
            W::RefNull(NULL_REF),
            W::LocalGet(TEXT),
            false,
        ));
        code.push(W::LocalSet(ZONE_LOCAL));
        code.extend(exceptions::new_throwable(
            linker.exception(Builtin::IllegalArgumentException),
            W::LocalGet(ZONE_LOCAL),
            W::LocalGet(TEXT),
            true,
        ));
        code.extend([W::Throw(TAG), W::End]);
    }
    code.extend([W::LocalGet(TEXT), W::End]);
    Ok((
        signature,
        Body::new(
            [
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                ValType::I64,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                ValType::I64,
            ],
            code,
        ),
    ))
}

pub(super) fn render<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    locals: &mut Vec<ValType>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    locals.extend([
        ValType::I32,
        ValType::I64,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I64,
    ]);
    field(class, PROGRAM, 0, code);
    code.push(W::RefIsNull);
    field(class, ZONE_OVERRIDE, 0, code);
    code.extend([W::LocalTee(ZONE_LOCAL), W::RefIsNull, W::I32And, W::I32Eqz]);
    // Optional offsets depend on the fields exposed by the source temporal.
    field(class, STYLE, 0, code);
    code.extend([W::I32Const(abi::ISO_OPTIONAL_DATE), W::I32GeS, W::I32Or]);
    // Local time values also need field-aware rendering for fixed ISO
    // formatters. The zoned fast path below cannot supply their fields.
    for value in [
        Builtin::LocalTime,
        Builtin::LocalDateTime,
        OffsetDateTime.builtin(),
        OffsetTime.builtin(),
        local_date::Class::Year.builtin(),
        local_date::Class::YearMonth.builtin(),
        local_date::Class::MonthDay.builtin(),
    ] {
        let value = linker.classes.load_builtin(value);
        code.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(value)),
            W::I32Or,
        ]);
    }
    code.push(W::If(BlockType::Empty));
    adjust_temporal(class, linker, code)?;
    source(linker, code);
    empty_chars(linker, code)?;
    field(class, STYLE, 0, code);
    field(class, PROGRAM, 0, code);
    code.extend([
        W::LocalGet(SECONDS_LOCAL),
        W::LocalGet(NANOS_LOCAL),
        W::LocalGet(OFFSET_LOCAL),
    ]);
    zone_text(|code| code.push(W::LocalGet(ZONE_LOCAL)), linker, code)?;
    code.extend([
        W::LocalGet(AVAILABLE),
        W::Call(linker.import(Import::ZonedPatternFormat)),
        W::LocalSet(STATUS),
        W::StructNew(linker.runtime_string()),
        W::LocalSet(TEXT),
    ]);
    for (status, class) in [
        (1, Builtin::DateTimeException),
        (2, UnsupportedField.builtin()),
    ] {
        code.extend([
            W::LocalGet(STATUS),
            W::I32Const(status),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::new_throwable(
            linker.exception(class),
            W::RefNull(NULL_REF),
            W::LocalGet(TEXT),
            false,
        ));
        code.extend([W::Throw(TAG), W::End]);
    }
    code.extend([W::LocalGet(TEXT), W::Return, W::End]);
    Ok(())
}

fn adjust_temporal<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let instant = linker.classes.load_builtin(Builtin::Instant);
    let zoned = linker.classes.load_builtin(Zoned.builtin());
    let offset_date = linker.classes.load_builtin(OffsetDateTime.builtin());
    code.extend([
        W::LocalGet(ZONE_LOCAL),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(instant)),
        W::If(BlockType::Empty),
    ]);
    let at = instant::static_call(
        class,
        Zoned.builtin(),
        "ofInstant",
        "(Ljava/time/Instant;Ljava/time/ZoneId;)Ljava/time/ZonedDateTime;",
        linker,
    )?;
    code.extend([
        W::LocalGet(1),
        W::LocalGet(ZONE_LOCAL),
        W::Call(at),
        W::LocalSet(1),
        W::Else,
    ]);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(zoned)),
        W::If(BlockType::Empty),
    ]);
    let with_zone = virtual_call(
        Zoned.builtin(),
        "withZoneSameInstant",
        "(Ljava/time/ZoneId;)Ljava/time/ZonedDateTime;",
        linker,
    )?;
    let offset_with_zone = virtual_call(
        OffsetDateTime.builtin(),
        "atZoneSameInstant",
        "(Ljava/time/ZoneId;)Ljava/time/ZonedDateTime;",
        linker,
    )?;
    code.extend([
        W::LocalGet(1),
        W::LocalGet(ZONE_LOCAL),
        W::Call(with_zone),
        W::LocalSet(1),
        W::Else,
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(offset_date)),
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(ZONE_LOCAL),
        W::Call(offset_with_zone),
        W::LocalSet(1),
        W::End,
        W::End,
        W::End,
        W::End,
    ]);
    Ok(())
}

fn source<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let zoned = linker.classes.load_builtin(Zoned.builtin());
    let offset_date = linker.classes.load_builtin(OffsetDateTime.builtin());
    let offset_time = linker.classes.load_builtin(OffsetTime.builtin());
    let offset = linker.classes.load_builtin(ZoneOffset.builtin());
    let date = linker
        .classes
        .load_builtin(Builtin::LocalDate(local_date::Class::Date));
    let time = linker.classes.load_builtin(Builtin::LocalTime);
    let date_time = linker.classes.load_builtin(Builtin::LocalDateTime);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(zoned)),
        W::If(BlockType::Empty),
    ]);
    field(zoned, SECONDS, 1, code);
    code.push(W::LocalSet(SECONDS_LOCAL));
    field(zoned, NANOS, 1, code);
    code.push(W::LocalSet(NANOS_LOCAL));
    offset_value(zoned, 1, linker, code);
    code.push(W::LocalSet(OFFSET_LOCAL));
    field(zoned, ZONE, 1, code);
    code.extend([
        W::LocalSet(ZONE_LOCAL),
        W::I32Const(pattern::DATE | pattern::TIME | pattern::ZONE | pattern::OFFSET),
        W::LocalSet(AVAILABLE),
        W::Else,
    ]);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(date_time)),
        W::If(BlockType::Empty),
    ]);
    field(date_time, 0, 1, code);
    read_date(date, code);
    field(date_time, 1, 1, code);
    read_time(time, code);
    code.push(W::Else);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(date)),
        W::If(BlockType::Empty),
        W::LocalGet(1),
    ]);
    read_date(date, code);
    code.extend([
        W::Else,
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(time)),
        W::If(BlockType::Empty),
        W::LocalGet(1),
    ]);
    read_time(time, code);
    code.extend([W::End, W::End, W::End, W::End]);
    for (kind, mask) in [
        (local_date::Class::Year, pattern::YEAR_ONLY),
        (local_date::Class::YearMonth, pattern::YEAR_MONTH),
        (local_date::Class::MonthDay, pattern::MONTH_DAY),
    ] {
        let class = linker.classes.load_builtin(kind.builtin());
        code.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(class)),
            W::If(BlockType::Empty),
        ]);
        field(class, 0, 1, code);
        code.extend([
            W::I64Const(abi::DAY_SECONDS),
            W::I64Mul,
            W::LocalSet(SECONDS_LOCAL),
            W::I32Const(mask),
            W::LocalSet(AVAILABLE),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(offset_date)),
        W::If(BlockType::Empty),
    ]);
    field(offset_date, SECONDS, 1, code);
    code.push(W::LocalSet(SECONDS_LOCAL));
    field(offset_date, NANOS, 1, code);
    code.push(W::LocalSet(NANOS_LOCAL));
    offset_value(offset_date, 1, linker, code);
    code.push(W::LocalSet(OFFSET_LOCAL));
    enable(pattern::DATE | pattern::TIME | pattern::OFFSET, code);
    code.extend([
        W::Else,
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(offset_time)),
        W::If(BlockType::Empty),
    ]);
    field(offset_time, offset_values::CLOCK_TIME, 1, code);
    read_time(time, code);
    field(offset_time, offset_values::CLOCK_OFFSET, 1, code);
    code.extend([
        cast(offset),
        W::StructGet {
            struct_type_index: offset,
            field_index: TOTAL_SECONDS,
        },
        W::LocalSet(OFFSET_LOCAL),
        W::LocalGet(SECONDS_LOCAL),
        W::LocalGet(OFFSET_LOCAL),
        W::I64ExtendI32S,
        W::I64Sub,
        W::LocalSet(SECONDS_LOCAL),
    ]);
    enable(pattern::OFFSET, code);
    code.extend([
        W::End,
        W::End,
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(offset)),
        W::If(BlockType::Empty),
    ]);
    field(offset, TOTAL_SECONDS, 1, code);
    code.push(W::LocalSet(OFFSET_LOCAL));
    enable(pattern::OFFSET, code);
    code.extend([
        W::End,
        W::LocalGet(ZONE_LOCAL),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    enable(pattern::ZONE, code);
    code.push(W::End);
}

fn read_date(class: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index: 0,
        },
        W::I64Const(abi::DAY_SECONDS),
        W::I64Mul,
        W::LocalSet(SECONDS_LOCAL),
    ]);
    enable(pattern::DATE, code);
}

fn read_time(class: u32, code: &mut Vec<W<'static>>) {
    const NANO: i64 = 1_000_000_000;
    code.extend([
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index: 0,
        },
        W::LocalTee(TIME_LOCAL),
        W::I64Const(NANO),
        W::I64RemU,
        W::I32WrapI64,
        W::LocalSet(NANOS_LOCAL),
        W::LocalGet(TIME_LOCAL),
        W::I64Const(NANO),
        W::I64DivU,
        W::LocalGet(SECONDS_LOCAL),
        W::I64Add,
        W::LocalSet(SECONDS_LOCAL),
    ]);
    enable(pattern::TIME, code);
}

fn enable(fields: i32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(AVAILABLE),
        W::I32Const(fields),
        W::I32Or,
        W::LocalSet(AVAILABLE),
    ]);
}

pub(super) const FACTORY: &str =
    "(Ljava/time/format/FormatStyle;)Ljava/time/format/DateTimeFormatter;";
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Localized {
    Date,
    Time,
    Both,
    Pair,
    Pattern,
}

impl Localized {
    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let ordinal = virtual_call(Builtin::Enum, "ordinal", "()I", linker)?;
        let locale = match self {
            Self::Pair => 2,
            Self::Pattern => 3,
            _ => 1,
        };
        if matches!(self, Self::Pattern) {
            require_nonnull(2, "chrono", linker, code);
            require_nonnull(3, "locale", linker, code);
            code.extend([
                W::LocalGet(0),
                W::RefIsNull,
                W::LocalGet(1),
                W::RefIsNull,
                W::I32And,
                W::If(BlockType::Empty),
            ]);
            throw_message(
                Builtin::IllegalArgumentException,
                concat::word("Either dateStyle or timeStyle must be non-null", linker),
                linker,
                code,
            );
            code.push(W::End);
            empty_chars(linker, code)?;
        } else {
            match self {
                Self::Pair => {
                    require_nonnull(0, "dateStyle", linker, code);
                    require_nonnull(1, "timeStyle", linker, code);
                }
                Self::Both => require_nonnull(0, "dateTimeStyle", linker, code),
                Self::Date => require_nonnull(0, "dateStyle", linker, code),
                Self::Time => require_nonnull(0, "timeStyle", linker, code),
                Self::Pattern => unreachable!(),
            }
            code.extend([
                W::I32Const(abi::ISO_LOCAL),
                W::Call(linker.format_locale()),
                W::LocalSet(locale),
            ]);
        }
        code.extend([
            W::LocalGet(locale),
            W::RefCastNonNull(HeapType::Abstract {
                shared: false,
                ty: AbstractHeapType::Struct,
            }),
            W::I32Const(i32::from(linker.classes.target_release())),
        ]);
        // The first eight slots hold individual styles. Pairs follow in date-major order.
        let pair = |time| {
            [
                W::LocalGet(0),
                W::Call(ordinal),
                W::I32Const(4),
                W::I32Mul,
                W::I32Const(8),
                W::I32Add,
                W::LocalGet(time),
                W::Call(ordinal),
                W::I32Add,
            ]
        };
        match self {
            Self::Pattern => {
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                    W::LocalGet(0),
                    W::Call(ordinal),
                    W::Else,
                    W::LocalGet(0),
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                    W::LocalGet(1),
                    W::Call(ordinal),
                    W::I32Const(4),
                    W::I32Add,
                    W::Else,
                ]);
                code.extend(pair(1));
                code.extend([
                    W::End,
                    W::End,
                    W::Call(linker.import(Import::ZonedLocalizedPattern)),
                    W::StructNew(linker.runtime_string()),
                ]);
                return Ok(Vec::new());
            }
            Self::Pair => code.extend(pair(1)),
            Self::Both => code.extend(pair(0)),
            Self::Date => code.extend([W::LocalGet(0), W::Call(ordinal)]),
            Self::Time => {
                code.extend([W::LocalGet(0), W::Call(ordinal), W::I32Const(4), W::I32Add])
            }
        }
        code.extend([
            W::Call(linker.import(Import::ZonedLocalized)),
            W::LocalGet(locale),
            W::RefNull(NULL_REF),
        ]);
        iso(linker, code);
        push_resolver("SMART", linker, code);
        code.push(W::StructNew(linker.builtin_instance(Formatter.builtin())));
        Ok(vec![PAYLOAD])
    }
}
