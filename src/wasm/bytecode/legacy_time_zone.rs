//! Managed TimeZone instances with independently cloneable native rules.

mod display;
mod simple;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::{ABSTRACT, PUBLIC, STATIC},
    wasm::archive_runtime::{Import, legacy_time_zone as abi},
};

use super::{
    Body,
    arrays::ARRAY_HEAP,
    concat::word,
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::Linker,
    zoned_date_time,
};

const ID: u32 = 0;
const STATE: u32 = 1;
const TEXT: &str = "()Ljava/lang/String;";
const LOCAL_OFFSET: &str = "(IIIIII)I";
const ZONE: &str = "()Ljava/util/TimeZone;";
const ZONE_ID: &str = "()Ljava/time/ZoneId;";
const DATE_MILLIS: &str = "()J";
const DST: &str = "(Ljava/util/Date;)Z";
const EXTERN: ValType = ValType::Ref(RefType::EXTERNREF);
const DATA: wasm_encoder::HeapType = RefType::EXTERNREF.heap_type;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    Zone,
    Info,
    Simple,
}

impl Class {
    pub(super) const ALL: [Self; 3] = [Self::Zone, Self::Info, Self::Simple];

    pub fn builtin(self) -> Builtin {
        Builtin::LegacyTimeZone(self)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Zone => "java/util/TimeZone",
            Self::Info => "sun/util/calendar/ZoneInfo",
            Self::Simple => "java/util/SimpleTimeZone",
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            Self::Zone => Builtin::Object,
            Self::Info | Self::Simple => Self::Zone.builtin(),
        }
    }

    pub fn access(self) -> u16 {
        PUBLIC | if self == Self::Zone { ABSTRACT } else { 0 }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Self::Zone => &[PAYLOAD, EXTERN],
            Self::Info | Self::Simple => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Constructor,
    Rule(i32, u32),
    InfoText,
    Description,
    Abstract,
    Create(i32),
    Available { filtered: bool, stream: bool },
    SetDefault,
    Id,
    SetId,
    ToZoneId,
    Display { styled: bool, locale: bool },
    Query(i32),
    LocalOffset,
    BaseOffset,
    BaseSavings,
    BaseObserves,
    Clone,
    SameRules(bool),
    Equals,
}

use Class::*;
use display::FULL;
use abi::simple as op;

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, desc => Self;
        (Zone, "<init>", "()V") => Self::Constructor,
        (Zone, "getTimeZone", "(Ljava/lang/String;)Ljava/util/TimeZone;") => Self::Create(abi::FROM_STRING),
        (Zone, "getTimeZone", "(Ljava/time/ZoneId;)Ljava/util/TimeZone;") => Self::Create(abi::FROM_ZONE_ID),
        (Zone, "getAvailableIDs", "()[Ljava/lang/String;" | "(I)[Ljava/lang/String;") =>
            Self::Available { filtered: desc.starts_with("(I)"), stream: false },
        (Zone, "availableIDs", "()Ljava/util/stream/Stream;" | "(I)Ljava/util/stream/Stream;") =>
            Self::Available { filtered: desc.starts_with("(I)"), stream: true },
        (Zone, "getDefault", ZONE) => Self::Create(abi::DEFAULT),
        (Zone, "setDefault", "(Ljava/util/TimeZone;)V") => Self::SetDefault,
        (Zone, "getDisplayName", TEXT | "(Ljava/util/Locale;)Ljava/lang/String;" | "(ZI)Ljava/lang/String;" | FULL) =>
            Self::Display { styled: desc.starts_with("(ZI"), locale: desc.contains("Ljava/util/Locale;") },
        (Zone, "getID", TEXT) => Self::Id,
        (Zone, "setID", "(Ljava/lang/String;)V") => Self::SetId,
        (Zone, "toZoneId", ZONE_ID) => Self::ToZoneId,
        (Zone, "getOffset", LOCAL_OFFSET) => Self::Abstract,
        (Zone, "getOffset", "(J)I") => Self::BaseOffset,
        (Zone, "getRawOffset", "()I") => Self::Abstract,
        (Zone, "setRawOffset", "(I)V") => Self::Abstract,
        (Zone, "useDaylightTime", "()Z") => Self::Abstract,
        (Zone, "inDaylightTime", DST) => Self::Abstract,
        (Zone, "observesDaylightTime", "()Z") => Self::BaseObserves,
        (Zone, "getDSTSavings", "()I") => Self::BaseSavings,
        (Simple, "<init>", "(ILjava/lang/String;)V") => Self::Rule(op::INIT, 0),
        (Simple, "<init>", "(ILjava/lang/String;IIIIIIII)V") => Self::Rule(op::INIT, 8),
        (Simple, "<init>", "(ILjava/lang/String;IIIIIIIII)V") => Self::Rule(op::INIT, 9),
        (Simple, "<init>", "(ILjava/lang/String;IIIIIIIIIII)V") => Self::Rule(op::INIT, 11),
        (Simple, "setStartRule", "(III)V") => Self::Rule(op::START, 3),
        (Simple, "setStartRule", "(IIII)V") => Self::Rule(op::START, 4),
        (Simple, "setStartRule", "(IIIIZ)V") => Self::Rule(op::START, 5),
        (Simple, "setEndRule", "(III)V") => Self::Rule(op::END, 3),
        (Simple, "setEndRule", "(IIII)V") => Self::Rule(op::END, 4),
        (Simple, "setEndRule", "(IIIIZ)V") => Self::Rule(op::END, 5),
        (Simple, "setStartYear", "(I)V") => Self::Rule(op::YEAR, 1),
        (Simple, "setDSTSavings", "(I)V") => Self::Rule(op::SAVINGS, 1),
        (Simple, "toString", TEXT) => Self::Description,
        (Simple, "hashCode", "()I") => Self::Query(abi::SIMPLE_HASH),
        (Zone | Info | Simple, "clone", "()Ljava/lang/Object;") => Self::Clone,
        (Zone | Info | Simple, "hasSameRules", "(Ljava/util/TimeZone;)Z") => Self::SameRules(class != Zone),
        (Info | Simple, "getOffset", "(J)I") => Self::Query(abi::OFFSET),
        (Info | Simple, "getOffset", LOCAL_OFFSET) => Self::LocalOffset,
        (Info | Simple, "getRawOffset", "()I") => Self::Query(abi::RAW),
        (Info | Simple, "setRawOffset", "(I)V") => Self::Query(abi::SET_RAW),
        (Info | Simple, "useDaylightTime", "()Z") => Self::Query(abi::USES_DAYLIGHT),
        (Info | Simple, "observesDaylightTime", "()Z") => Self::Query(abi::OBSERVES_DAYLIGHT),
        (Info | Simple, "inDaylightTime", DST) => Self::Query(abi::IN_DAYLIGHT),
        (Info | Simple, "getDSTSavings", "()I") => Self::Query(abi::SAVINGS),
        (Info, "toString", TEXT) => Self::InfoText,
        (Info, "hashCode", "()I") => Self::Query(abi::RAW),
        (Info | Simple, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Create(_) | Self::SetDefault | Self::Available { .. } => STATIC,
                Self::Display { styled: true, locale: true } => 0,
                Self::Display { .. } => crate::java::classfile::FINAL,
                Self::Abstract => ABSTRACT,
                _ => 0,
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Constructor => Vec::new(),
            Self::Rule(op, count) => simple::rule(op, count, linker, &mut code)?,
            Self::InfoText => {
                handle(0, linker, &mut code);
                code.extend([
                    W::I32Const(i32::from(linker.classes.target_release())),
                    W::I32Const(0), W::ArrayNewDefault(linker.classes.load("[C")?),
                    W::Call(linker.import(Import::ZoneInfoText)),
                    W::StructNew(linker.runtime_string()),
                ]);
                Vec::new()
            }
            Self::Description => {
                simple::description(linker, &mut code)?;
                Vec::new()
            }
            Self::Abstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::Create(mode) => create(mode, linker, &mut code)?,
            Self::Available { filtered, stream } => {
                let mode = if filtered {
                    abi::BY_RAW_OFFSET
                } else {
                    abi::ALL_IDS
                };
                available_ids(mode, linker, &mut code)?;
                if stream {
                    code.push(W::Call(static_call(
                        class,
                        Builtin::Streams(super::streams::Class::Arrays),
                        "stream",
                        "([Ljava/lang/Object;)Ljava/util/stream/Stream;",
                        linker,
                    )?));
                }
                Vec::new()
            }
            Self::SetDefault => {
                code.extend([
                    W::LocalGet(0),
                    W::RefIsNull,
                    W::If(BlockType::Result(EXTERN)),
                    W::RefNull(DATA),
                    W::Else,
                ]);
                state(0, linker, &mut code);
                code.extend([
                    W::End,
                    W::I32Const(i32::from(linker.classes.target_release())),
                    W::Call(linker.import(Import::LegacyZoneSetDefault)),
                ]);
                Vec::new()
            }
            Self::Display { styled, locale } => {
                display::emit(class, styled, locale, linker, &mut code)?
            }
            Self::Id => {
                field(class, ID, 0, &mut code);
                Vec::new()
            }
            Self::SetId => {
                nonnull(1, linker, &mut code);
                state(0, linker, &mut code);
                code.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::RefAsNonNull,
                ]);
                string_chars(1, linker, &mut code);
                code.extend([
                    W::I32Const(0),
                    W::Call(linker.import(Import::LegacyZoneId)),
                    W::Drop,
                    W::End,
                ]);
                put(class, ID, 0, W::LocalGet(1), &mut code);
                vec![EXTERN]
            }
            Self::ToZoneId => {
                field(class, ID, 0, &mut code);
                code.push(W::LocalSet(1));
                state(0, linker, &mut code);
                code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                handle(0, linker, &mut code);
                string_chars(1, linker, &mut code);
                code.extend([
                    W::I32Const(1),
                    W::Call(linker.import(Import::LegacyZoneId)),
                    W::StructNew(linker.runtime_string()),
                    W::LocalSet(1),
                    W::End,
                    W::LocalGet(1),
                    W::Call(static_call(
                        class,
                        zoned_date_time::Class::ZoneId.builtin(),
                        "of",
                        "(Ljava/lang/String;)Ljava/time/ZoneId;",
                        linker,
                    )?),
                ]);
                vec![PAYLOAD]
            }
            Self::Query(op) => {
                handle(0, linker, &mut code);
                code.push(W::I32Const(op));
                match op {
                    abi::OFFSET => code.push(W::LocalGet(1)),
                    abi::SIMPLE_HASH => code.push(W::I64Const(i64::from(linker.classes.target_release()))),
                    abi::SET_RAW => code.extend([W::LocalGet(1), W::I64ExtendI32S]),
                    abi::IN_DAYLIGHT => {
                        nonnull(1, linker, &mut code);
                        code.extend([
                            W::LocalGet(1),
                            W::Call(virtual_call(Builtin::Date, "getTime", DATE_MILLIS, linker)?),
                        ]);
                    }
                    _ => code.push(W::I64Const(0)),
                }
                code.push(W::Call(linker.import(Import::LegacyZoneOp)));
                if op == abi::SET_RAW {
                    code.push(W::Drop);
                }
                Vec::new()
            }
            Self::LocalOffset => {
                handle(0, linker, &mut code);
                code.extend((1..=6).map(W::LocalGet));
                code.extend([
                    W::Call(linker.import(Import::LegacyZoneLocalOffset)),
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::IllegalArgumentException, linker, &mut code);
                code.push(W::End);
                Vec::new()
            }
            Self::BaseOffset => {
                let raw = virtual_call(Zone.builtin(), "getRawOffset", "()I", linker)?;
                let savings = virtual_call(Zone.builtin(), "getDSTSavings", "()I", linker)?;
                let daylight = virtual_call(Zone.builtin(), "inDaylightTime", DST, linker)?;
                let date = linker.builtin_instance(Builtin::Date);
                code.extend([
                    W::LocalGet(0),
                    W::Call(raw),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    crate::wasm::bytecode::date::EMPTY_PENDING,
                    W::StructNew(date),
                    W::Call(daylight),
                    W::If(BlockType::Result(ValType::I32)),
                    W::LocalGet(0),
                    W::Call(savings),
                    W::Else,
                    W::I32Const(0),
                    W::End,
                    W::I32Add,
                ]);
                Vec::new()
            }
            Self::BaseSavings | Self::BaseObserves => {
                let uses = virtual_call(Zone.builtin(), "useDaylightTime", "()Z", linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(uses),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                if matches!(self, Self::BaseSavings) {
                    code.extend([W::I32Const(3_600_000), W::Else, W::I32Const(0)]);
                } else {
                    let daylight = virtual_call(Zone.builtin(), "inDaylightTime", DST, linker)?;
                    let date = linker.builtin_instance(Builtin::Date);
                    code.extend([
                        W::I32Const(1),
                        W::Else,
                        W::LocalGet(0),
                        W::I32Const(0),
                        W::Call(linker.import(Import::SystemTime)),
                        crate::wasm::bytecode::date::EMPTY_PENDING,
                        W::StructNew(date),
                        W::Call(daylight),
                    ]);
                }
                code.push(W::End);
                Vec::new()
            }
            Self::Clone => {
                let zone = linker.classes.load_builtin(Zone.builtin());
                code.extend([
                    W::LocalGet(0),
                    W::Call(linker.object_clone()),
                    W::LocalSet(1),
                ]);
                state(0, linker, &mut code);
                code.extend([
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    cast(zone),
                ]);
                handle(0, linker, &mut code);
                code.extend([
                    W::Call(linker.import(Import::LegacyZoneCopy)),
                    W::StructSet {
                        struct_type_index: zone,
                        field_index: STATE,
                    },
                    W::End,
                    W::LocalGet(1),
                ]);
                vec![PAYLOAD]
            }
            Self::SameRules(known) => {
                if linker.classes.builtin(class) == Some(Simple.builtin()) {
                    code.extend([
                        W::LocalGet(1),
                        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(class)),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                }
                same_rules(known, linker, &mut code)?;
                Vec::new()
            }
            Self::Equals => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(wasm_encoder::HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                handle(0, linker, &mut code);
                handle(1, linker, &mut code);
                code.extend([
                    W::I32Const(1),
                    W::Call(linker.import(Import::LegacyZoneCompare)),
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn state<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let zone = linker.classes.load_builtin(Zone.builtin());
    field(zone, STATE, local, code);
}

pub(super) fn handle<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    state(local, linker, code);
    code.push(W::RefAsNonNull);
}

pub(super) fn default_zone<R: Read + Seek>(caller: u32, linker: &mut Linker<R>) -> Result<u32> {
    static_call(caller, Zone.builtin(), "getDefault", ZONE, linker)
}

fn string_chars<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let string = linker.runtime_string();
    field(string, 0, local, code);
    code.push(W::RefCastNonNull(ARRAY_HEAP));
}

fn put(class: u32, index: u32, receiver: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(receiver),
        cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: index,
        },
    ]);
}

pub(super) fn available_ids<R: Read + Seek>(
    mode: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    let strings = linker.classes.load("[Ljava/lang/String;")?;
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        W::I32Const(mode),
        if mode == abi::BY_RAW_OFFSET {
            W::LocalGet(0)
        } else {
            W::I32Const(0)
        },
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::I32Const(0),
        W::ArrayNewDefault(strings),
        W::StructNewDefault(linker.runtime_string()),
        W::Call(linker.import(Import::LegacyZoneIds)),
    ]);
    Ok(())
}

fn create<R: Read + Seek>(
    mode: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let local = u32::from(mode != abi::DEFAULT);
    let chars = linker.classes.load("[C")?;
    if mode == abi::DEFAULT {
        code.extend([W::I32Const(0), W::ArrayNewDefault(chars)]);
    } else {
        let release = linker.classes.target_release();
        code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
        let detail = if mode == abi::FROM_ZONE_ID {
            (release >= 17)
                .then_some(if release == 17 {
                    "<parameter1>"
                } else {
                    "zoneId"
                })
                .map(|parameter| {
                    format!(
                        "Cannot invoke \"java.time.ZoneId.getId()\" because \"{parameter}\" is null"
                    )
                })
        } else {
            match release {
                17 => Some(
                    "Cannot invoke \"String.length()\" because \"<parameter1>\" is null".into(),
                ),
                21 => Some("Cannot invoke \"String.length()\" because \"id\" is null".into()),
                _ => None,
            }
        };
        if let Some(detail) = detail {
            let detail = word(&detail, linker);
            exceptions::throw_new_with_message(
                linker.exception(Builtin::NullPointerException),
                W::Call(detail),
                code,
            );
        } else {
            throw(Builtin::NullPointerException, linker, code);
        }
        code.push(W::End);
        if mode == abi::FROM_ZONE_ID {
            let accessor = virtual_call(
                zoned_date_time::Class::ZoneId.builtin(),
                "getId",
                TEXT,
                linker,
            )?;
            code.extend([W::LocalGet(0), W::Call(accessor), W::LocalSet(0)]);
        }
        string_chars(0, linker, code);
    }
    code.extend([
        W::I32Const(mode | (i32::from(linker.classes.target_release()) << abi::RELEASE_SHIFT)),
        W::Call(linker.import(Import::LegacyZoneNew)),
        W::LocalSet(local),
        W::StructNew(linker.runtime_string()),
    ]);
    if mode == abi::DEFAULT {
        code.extend([
            W::LocalGet(local),
            W::RefAsNonNull,
            W::I32Const(abi::IS_SIMPLE),
            W::I64Const(0),
            W::Call(linker.import(Import::LegacyZoneOp)),
            W::LocalSet(local + 1),
            W::LocalSet(local + 2),
            W::LocalGet(local + 1),
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(local + 2),
            W::LocalGet(local),
            W::StructNew(linker.builtin_instance(Simple.builtin())),
            W::Else,
            W::LocalGet(local + 2),
            W::LocalGet(local),
            W::StructNew(linker.builtin_instance(Info.builtin())),
            W::End,
        ]);
        return Ok(vec![EXTERN, ValType::I32, PAYLOAD]);
    }
    code.extend([
        W::LocalGet(local),
        W::StructNew(linker.builtin_instance(Info.builtin())),
    ]);
    Ok(vec![EXTERN])
}

fn same_rules<R: Read + Seek>(
    known: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    if known {
        state(1, linker, code);
        code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
        handle(0, linker, code);
        handle(1, linker, code);
        code.extend([
            W::I32Const(0),
            W::Call(linker.import(Import::LegacyZoneCompare)),
            W::Return,
            W::End,
        ]);
    }
    let raw = virtual_call(Zone.builtin(), "getRawOffset", "()I", linker)?;
    let dst = virtual_call(Zone.builtin(), "useDaylightTime", "()Z", linker)?;
    code.extend([
        W::LocalGet(0),
        W::Call(raw),
        W::LocalGet(1),
        W::Call(raw),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(0),
        W::Call(dst),
        W::LocalGet(1),
        W::Call(dst),
        W::I32Eq,
        W::Else,
        W::I32Const(0),
        W::End,
    ]);
    Ok(())
}
