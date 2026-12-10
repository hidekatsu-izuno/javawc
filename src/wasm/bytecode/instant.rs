//! Immutable java.time.Instant objects and their archive runtime operations.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{BRIDGE, MethodRef, PRIVATE, PUBLIC, STATIC, SYNTHETIC},
    wasm::archive_runtime::{Import, instant as abi},
};

use super::{
    Body,
    concat::word,
    documents::{cast, field, nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    http,
    link::{Linker, NULL_REF},
    temporal,
};

pub(super) const CONSTANTS: &[&str] = &["EPOCH", "MIN", "MAX"];
pub(super) const FIELDS: &[ValType] = &[ValType::I64, ValType::I32];
pub(super) const SECONDS: u32 = 0;
pub(super) const NANOS: u32 = 1;
const INSTANT: &str = "()Ljava/time/Instant;";
const FACTORY: &str = "(J)Ljava/time/Instant;";
const ADJUSTER: &str = "(Ljava/time/temporal/TemporalAdjuster;)Ljava/time/Instant;";
const AMOUNT: &str = "(Ljava/time/temporal/TemporalAmount;)Ljava/time/Instant;";
const AMOUNT_BRIDGE: &str = "(Ljava/time/temporal/TemporalAmount;)Ljava/time/temporal/Temporal;";

#[derive(Clone, Copy)]
pub(super) enum Method {
    Construct,
    Now,
    OfSeconds(bool),
    OfMillis,
    Shift(i32, i32),
    Adjust(bool),
    Amount(bool, bool),
    UntilDuration,
    AtZone(bool),
    Parse,
    From,
    Field(u32),
    EpochMilli,
    Compare(bool),
    Before,
    After,
    Equals,
    Hash,
    Format,
}

impl Method {
    const OPERATIONS: &[(&str, &str, Self)] = &[
        ("<init>", "(JI)V", Self::Construct),
        ("now", INSTANT, Self::Now),
        ("ofEpochSecond", FACTORY, Self::OfSeconds(false)),
        (
            "ofEpochSecond",
            "(JJ)Ljava/time/Instant;",
            Self::OfSeconds(true),
        ),
        ("ofEpochMilli", FACTORY, Self::OfMillis),
        ("plusSeconds", FACTORY, Self::Shift(abi::ADD, abi::SECONDS)),
        ("plusMillis", FACTORY, Self::Shift(abi::ADD, abi::MILLIS)),
        ("plusNanos", FACTORY, Self::Shift(abi::ADD, abi::NANOS)),
        (
            "minusSeconds",
            FACTORY,
            Self::Shift(abi::SUBTRACT, abi::SECONDS),
        ),
        (
            "minusMillis",
            FACTORY,
            Self::Shift(abi::SUBTRACT, abi::MILLIS),
        ),
        (
            "minusNanos",
            FACTORY,
            Self::Shift(abi::SUBTRACT, abi::NANOS),
        ),
        ("with", ADJUSTER, Self::Adjust(false)),
        (
            "with",
            "(Ljava/time/temporal/TemporalAdjuster;)Ljava/time/temporal/Temporal;",
            Self::Adjust(true),
        ),
        ("plus", AMOUNT, Self::Amount(false, false)),
        ("plus", AMOUNT_BRIDGE, Self::Amount(false, true)),
        ("minus", AMOUNT, Self::Amount(true, false)),
        ("minus", AMOUNT_BRIDGE, Self::Amount(true, true)),
        (
            "until",
            "(Ljava/time/Instant;)Ljava/time/Duration;",
            Self::UntilDuration,
        ),
        (
            "atZone",
            "(Ljava/time/ZoneId;)Ljava/time/ZonedDateTime;",
            Self::AtZone(false),
        ),
        (
            "atOffset",
            "(Ljava/time/ZoneOffset;)Ljava/time/OffsetDateTime;",
            Self::AtZone(true),
        ),
        (
            "parse",
            "(Ljava/lang/CharSequence;)Ljava/time/Instant;",
            Self::Parse,
        ),
        (
            "from",
            "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/Instant;",
            Self::From,
        ),
        ("getEpochSecond", "()J", Self::Field(SECONDS)),
        ("getNano", "()I", Self::Field(NANOS)),
        ("toEpochMilli", "()J", Self::EpochMilli),
        ("compareTo", "(Ljava/time/Instant;)I", Self::Compare(false)),
        ("compareTo", "(Ljava/lang/Object;)I", Self::Compare(true)),
        ("isBefore", "(Ljava/time/Instant;)Z", Self::Before),
        ("isAfter", "(Ljava/time/Instant;)Z", Self::After),
        ("equals", "(Ljava/lang/Object;)Z", Self::Equals),
        ("hashCode", "()I", Self::Hash),
        ("toString", "()Ljava/lang/String;", Self::Format),
    ];

    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::OPERATIONS
            .iter()
            .find_map(|&(n, d, method)| ((name, descriptor) == (n, d)).then_some(method))
    }

    pub fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::OPERATIONS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub fn since(self) -> u16 {
        if matches!(self, Self::UntilDuration) {
            23
        } else {
            8
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Construct => PRIVATE,
            Self::Now | Self::OfSeconds(_) | Self::OfMillis | Self::Parse | Self::From => {
                PUBLIC | STATIC
            }
            Self::Compare(true) | Self::Adjust(true) | Self::Amount(_, true) => {
                PUBLIC | BRIDGE | SYNTHETIC
            }
            _ => PUBLIC,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Construct => {
                store(class, SECONDS, 1, &mut code);
                store(class, NANOS, 2, &mut code);
                Vec::new()
            }
            Self::Now => {
                code.extend([
                    W::I32Const(i32::from(linker.classes.target_release())),
                    W::Call(linker.import(Import::InstantNow)),
                    W::LocalSet(1),
                    W::LocalSet(0),
                ]);
                create(class, 0, 1, linker, &mut code);
                FIELDS.to_vec()
            }
            Self::OfSeconds(adjusted) => {
                code.extend([
                    W::I32Const(abi::NORMALIZE),
                    W::LocalGet(0),
                    W::I32Const(0),
                    if adjusted {
                        W::LocalGet(1)
                    } else {
                        W::I64Const(0)
                    },
                    W::I32Const(abi::SECONDS),
                    W::Call(linker.import(Import::InstantMath)),
                ]);
                math_result(class, if adjusted { 2 } else { 1 }, linker, &mut code)
            }
            Self::OfMillis => {
                code.extend([
                    W::I32Const(abi::NORMALIZE),
                    W::LocalGet(0),
                    W::I64Const(1_000),
                    W::I64DivS,
                    W::I32Const(0),
                    W::LocalGet(0),
                    W::I64Const(1_000),
                    W::I64RemS,
                    W::I64Const(1_000_000),
                    W::I64Mul,
                    W::I32Const(abi::SECONDS),
                    W::Call(linker.import(Import::InstantMath)),
                ]);
                math_result(class, 1, linker, &mut code)
            }
            Self::Shift(operation, unit) => {
                code.extend([
                    W::LocalGet(1),
                    W::I64Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Return,
                    W::End,
                    W::I32Const(operation),
                ]);
                instant_fields(class, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(unit),
                    W::Call(linker.import(Import::InstantMath)),
                ]);
                math_result(class, 2, linker, &mut code)
            }
            Self::Adjust(_) => {
                nonnull(1, linker, &mut code);
                let adjust = virtual_call(
                    Builtin::Temporal(temporal::Class::Adjuster),
                    "adjustInto",
                    "(Ljava/time/temporal/Temporal;)Ljava/time/temporal/Temporal;",
                    linker,
                )?;
                code.extend([W::LocalGet(1), W::LocalGet(0), W::Call(adjust)]);
                linker.checked_cast(class, 2, &mut code);
                vec![PAYLOAD]
            }
            Self::Amount(subtract, _) => {
                amount(class, subtract, linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::UntilDuration => {
                require_nonnull(1, "endExclusive", linker, &mut code);
                let duration = static_call(
                    class,
                    Builtin::Http(http::Class::Duration),
                    "ofSeconds",
                    "(JJ)Ljava/time/Duration;",
                    linker,
                )?;
                difference(class, SECONDS, W::I64Sub, &mut code);
                difference(class, NANOS, W::I32Sub, &mut code);
                code.extend([W::I64ExtendI32S, W::Call(duration)]);
                Vec::new()
            }
            Self::AtZone(offset) => {
                use super::zoned_date_time::Class::{OffsetDateTime, Zoned};
                let factory = static_call(
                    class,
                    if offset { OffsetDateTime } else { Zoned }.builtin(),
                    "ofInstant",
                    if offset {
                        "(Ljava/time/Instant;Ljava/time/ZoneId;)Ljava/time/OffsetDateTime;"
                    } else {
                        "(Ljava/time/Instant;Ljava/time/ZoneId;)Ljava/time/ZonedDateTime;"
                    },
                    linker,
                )?;
                code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(factory)]);
                Vec::new()
            }
            Self::Parse => parse(class, linker, &mut code)?,
            Self::From => {
                super::zoned_date_time::instant_from(class, linker, &mut code)?;
                Vec::new()
            }
            Self::Field(slot) => {
                field(class, slot, 0, &mut code);
                Vec::new()
            }
            Self::EpochMilli => {
                epoch_milli_status(class, 0, linker, &mut code);
                code.extend([W::LocalSet(1), W::If(BlockType::Empty)]);
                arithmetic_error(linker, &mut code);
                code.extend([W::End, W::LocalGet(1)]);
                vec![ValType::I64]
            }
            Self::Compare(_) | Self::Before | Self::After | Self::Equals => {
                compare(self, class, linker, &mut code);
                Vec::new()
            }
            Self::Hash => {
                field(class, SECONDS, 0, &mut code);
                field(class, SECONDS, 0, &mut code);
                code.extend([W::I64Const(32), W::I64ShrU, W::I64Xor, W::I32WrapI64]);
                field(class, NANOS, 0, &mut code);
                code.extend([W::I32Const(51), W::I32Mul, W::I32Add]);
                Vec::new()
            }
            Self::Format => {
                let chars = linker.classes.load("[C")?;
                code.extend([W::I32Const(0), W::ArrayNewDefault(chars)]);
                instant_fields(class, 0, &mut code);
                code.extend([
                    W::Call(linker.import(Import::InstantFormat)),
                    cast(chars),
                    W::StructNew(linker.runtime_string()),
                ]);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn constant(name: &str, class: u32, code: &mut Vec<W<'static>>) {
    let (seconds, nanos) = match name {
        "EPOCH" => (0, 0),
        "MIN" => (abi::MIN_SECOND, 0),
        "MAX" => (abi::MAX_SECOND, 999_999_999),
        _ => unreachable!("invalid Instant constant"),
    };
    code.extend([
        W::I64Const(seconds),
        W::I32Const(nanos),
        W::StructNew(class),
    ]);
}

fn store(class: u32, index: u32, local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(local),
        W::StructSet {
            struct_type_index: class,
            field_index: index,
        },
    ]);
}

fn instant_fields(class: u32, local: u32, code: &mut Vec<W<'static>>) {
    field(class, SECONDS, local, code);
    field(class, NANOS, local, code);
}

pub(super) fn epoch_milli_status<R: Read + Seek>(
    class: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    instant_fields(class, local, code);
    code.push(W::Call(linker.import(Import::InstantEpochMilli)));
}

fn create<R: Read + Seek>(
    class: u32,
    seconds: u32,
    nanos: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let epoch = linker.object_constant(Builtin::Instant, "EPOCH").index;
    code.extend([
        W::LocalGet(seconds),
        W::I64Eqz,
        W::LocalGet(nanos),
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::Call(linker.initialize(class)),
        W::GlobalGet(epoch),
        W::Return,
        W::End,
        W::LocalGet(seconds),
        W::LocalGet(nanos),
        W::StructNew(class),
    ]);
}

fn math_result<R: Read + Seek>(
    class: u32,
    base: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let (seconds, nanos, status) = (base, base + 1, base + 2);
    code.extend([
        W::LocalSet(nanos),
        W::LocalSet(seconds),
        W::LocalTee(status),
        W::If(BlockType::Empty),
        W::LocalGet(status),
        W::I32Const(abi::OVERFLOW),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    arithmetic_error(linker, code);
    code.push(W::End);
    let detail = word(abi::INSTANT_RANGE_MESSAGE, linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::DateTimeException),
        W::Call(detail),
        code,
    );
    code.push(W::End);
    create(class, seconds, nanos, linker, code);
    vec![ValType::I64, ValType::I32, ValType::I32]
}

fn arithmetic_error<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let detail = word("long overflow", linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::ArithmeticException),
        W::Call(detail),
        code,
    );
}

fn require_nonnull<R: Read + Seek>(
    local: u32,
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let message = word(name, linker);
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(message),
        code,
    );
    code.push(W::End);
}

fn difference(class: u32, index: u32, subtract: W<'static>, code: &mut Vec<W<'static>>) {
    field(class, index, 1, code);
    field(class, index, 0, code);
    code.push(subtract);
}

fn compare<R: Read + Seek>(
    method: Method,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if matches!(method, Method::Equals) {
        code.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(class)),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    } else {
        if matches!(method, Method::Compare(true)) {
            code.push(W::LocalGet(1));
            linker.checked_cast(class, 1, code);
            code.push(W::Drop);
        }
        nonnull(1, linker, code);
    }
    field(class, SECONDS, 0, code);
    field(class, SECONDS, 1, code);
    code.push(W::I64Eq);
    code.push(W::If(BlockType::Result(ValType::I32)));
    field(class, NANOS, 0, code);
    field(class, NANOS, 1, code);
    code.push(match method {
        Method::Equals => W::I32Eq,
        Method::Before => W::I32LtS,
        Method::After => W::I32GtS,
        _ => W::I32Sub,
    });
    code.push(W::Else);
    if matches!(method, Method::Equals) {
        code.push(W::I32Const(0));
    } else {
        field(class, SECONDS, 0, code);
        field(class, SECONDS, 1, code);
        match method {
            Method::Before => code.push(W::I64LtS),
            Method::After => code.push(W::I64GtS),
            _ => code.extend([
                W::I64GtS,
                W::I32Const(2),
                W::I32Mul,
                W::I32Const(1),
                W::I32Sub,
            ]),
        }
    }
    code.push(W::End);
}

fn amount<R: Read + Seek>(
    class: u32,
    subtract: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(1, linker, code);
    let duration = linker
        .classes
        .load_builtin(Builtin::Http(http::Class::Duration));
    let (seconds, nanos, method) = if subtract {
        ("minusSeconds", "minusNanos", "subtractFrom")
    } else {
        ("plusSeconds", "plusNanos", "addTo")
    };
    let seconds = virtual_call(Builtin::Instant, seconds, FACTORY, linker)?;
    let nanos = virtual_call(Builtin::Instant, nanos, FACTORY, linker)?;
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(duration)),
        W::If(BlockType::Empty),
        W::LocalGet(0),
    ]);
    field(duration, 0, 1, code);
    code.push(W::Call(seconds));
    field(duration, 1, 1, code);
    code.extend([W::I64ExtendI32S, W::Call(nanos), W::Return, W::End]);
    let custom = virtual_call(
        Builtin::Temporal(temporal::Class::Amount),
        method,
        "(Ljava/time/temporal/Temporal;)Ljava/time/temporal/Temporal;",
        linker,
    )?;
    code.extend([W::LocalGet(1), W::LocalGet(0), W::Call(custom)]);
    linker.checked_cast(class, 2, code);
    Ok(())
}

fn parse<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TEXT: u32 = 1;
    const SEC: u32 = 2;
    const NANO: u32 = 3;
    const INDEX: u32 = 4;
    const KIND: u32 = 5;
    const MESSAGE: u32 = 6;
    const CAUSE: u32 = 7;
    const CAUSE_TEXT: u32 = 8;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    require_nonnull(0, "text", linker, code);
    let to_string = virtual_call(Builtin::Object, "toString", "()Ljava/lang/String;", linker)?;
    code.extend([W::LocalGet(0), W::Call(to_string), W::LocalSet(TEXT)]);
    field(string, 0, TEXT, code);
    code.extend([
        cast(chars),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::InstantParse)),
        W::LocalSet(CAUSE_TEXT),
        W::LocalSet(MESSAGE),
        W::LocalSet(KIND),
        W::LocalSet(INDEX),
        W::LocalSet(NANO),
        W::LocalSet(SEC),
        W::LocalGet(INDEX),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::LocalGet(MESSAGE),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(MESSAGE),
        W::LocalGet(KIND),
        W::If(BlockType::Empty),
        W::LocalGet(KIND),
        W::I32Const(abi::PARSED_INSTANT_RANGE),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    let date_error = linker.exception(Builtin::DateTimeException);
    let detail = word(abi::INSTANT_RANGE_MESSAGE, linker);
    code.extend(exceptions::new_throwable(
        date_error,
        W::RefNull(NULL_REF),
        W::Call(detail),
        false,
    ));
    code.extend([W::LocalSet(CAUSE), W::End]);
    code.extend([
        W::LocalGet(CAUSE_TEXT),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(CAUSE_TEXT),
    ]);
    code.extend(exceptions::new_throwable(
        date_error,
        W::LocalGet(CAUSE),
        W::LocalGet(CAUSE_TEXT),
        true,
    ));
    code.extend([W::LocalSet(CAUSE), W::End]);
    temporal::throw_parse_error(
        linker.exception(Builtin::DateTimeParseException),
        W::LocalGet(MESSAGE),
        W::LocalGet(TEXT),
        W::LocalGet(INDEX),
        W::LocalGet(CAUSE),
        code,
    );
    code.push(W::End);
    create(class, SEC, NANO, linker, code);
    Ok(vec![
        PAYLOAD,
        ValType::I64,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}

pub(super) fn static_call<R: Read + Seek>(
    caller: u32,
    owner: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        caller,
        &MethodRef {
            class: owner.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        owner.is_interface(),
    )
}
