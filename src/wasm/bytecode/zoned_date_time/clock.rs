//! Clock implementations for system time, fixed instants, and instant sources.

use super::*;
use crate::{
    java::classfile::PROTECTED,
    wasm::bytecode::{Value, documents::nonnull},
};

const CLOCK: Builtin = Clock.builtin();
const SOURCE: Builtin = InstantSource.builtin();
const SYSTEM: Builtin = SystemClock.builtin();
const FIXED: Builtin = FixedClock.builtin();
const SYSTEM_SOURCE: Builtin = SystemInstantSource.builtin();
const SOURCE_CLOCK: Builtin = SourceClock.builtin();

const GET_CLOCK: &str = "()Ljava/time/Clock;";
const WITH_ZONE: &str = "(Ljava/time/ZoneId;)Ljava/time/Clock;";
const FIXED_CLOCK: &str = "(Ljava/time/Instant;Ljava/time/ZoneId;)Ljava/time/Clock;";
const EQUALS: &str = "(Ljava/lang/Object;)Z";
const HASH: &str = "()I";
const ZONE: u32 = 0;
const BASE: u32 = 1;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Abstract,
    SystemUtc,
    SystemDefault,
    System,
    Fixed,
    SystemSource,
    FixedSource,
    SourceZone,
    GetZone,
    WithZone,
    Instant,
    Millis,
    Equals,
    Hash,
    Text,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] kind, name, descriptor => Self;
        (Clock, "<init>", "()V") => Self::Init,
        (Clock, "systemUTC", GET_CLOCK) => Self::SystemUtc,
        (Clock, "systemDefaultZone", GET_CLOCK) => Self::SystemDefault,
        (Clock, "system", WITH_ZONE) => Self::System,
        (Clock, "fixed", FIXED_CLOCK) => Self::Fixed,
        (Clock, "getZone", GET_ZONE) => Self::Abstract,
        (Clock, "withZone", WITH_ZONE) => Self::Abstract,
        (Clock | InstantSource, "instant", TO_INSTANT) => Self::Abstract,
        (Clock | InstantSource | SystemClock | FixedClock | SourceClock | SystemInstantSource, "millis", "()J") => Self::Millis,
        (SystemClock | FixedClock | SourceClock, "getZone", GET_ZONE) => Self::GetZone,
        (SystemClock | FixedClock | SourceClock | SystemInstantSource, "withZone", WITH_ZONE) => Self::WithZone,
        (SystemClock | FixedClock | SourceClock | SystemInstantSource, "instant", TO_INSTANT) => Self::Instant,
        (SystemClock | FixedClock | SourceClock, "equals", EQUALS) => Self::Equals,
        (SystemClock | FixedClock | SourceClock, "hashCode", HASH) => Self::Hash,
        (SystemClock | FixedClock | SourceClock | SystemInstantSource, "toString", GET_ID) => Self::Text,
        (InstantSource, "system", "()Ljava/time/InstantSource;") => Self::SystemSource,
        (InstantSource, "fixed", "(Ljava/time/Instant;)Ljava/time/InstantSource;") => Self::FixedSource,
        (InstantSource, "withZone", WITH_ZONE) => Self::SourceZone,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Init => PROTECTED,
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::SystemUtc
            | Self::SystemDefault
            | Self::System
            | Self::Fixed
            | Self::SystemSource
            | Self::FixedSource => PUBLIC | STATIC,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        kind: Class,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => {}
            Self::Abstract => code.push(W::Unreachable),
            Self::SystemUtc => {
                let class = linker.builtin_instance(SYSTEM);
                let cache = linker.global(Value::Ref(class));
                start_singleton(cache, code);
                utc(linker, code)?;
                code.push(W::StructNew(class));
                end_singleton(cache, code);
            }
            Self::SystemDefault => {
                let zone =
                    instant::static_call(0, ZoneId.builtin(), "systemDefault", GET_ZONE, linker)?;
                code.extend([W::Call(zone), W::StructNew(linker.builtin_instance(SYSTEM))]);
            }
            Self::System => {
                require_nonnull(0, "zone", linker, code);
                code.push(W::LocalGet(0));
                utc(linker, code)?;
                let utc_clock = instant::static_call(0, CLOCK, "systemUTC", GET_CLOCK, linker)?;
                code.extend([
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::Call(utc_clock),
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                    W::StructNew(linker.builtin_instance(SYSTEM)),
                ]);
            }
            Self::Fixed => {
                require_nonnull(0, "fixedInstant", linker, code);
                require_nonnull(1, "zone", linker, code);
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(0),
                    W::StructNew(linker.builtin_instance(FIXED)),
                ]);
            }
            Self::SystemSource => {
                let class = linker.builtin_instance(SYSTEM_SOURCE);
                let cache = linker.global(Value::Ref(class));
                start_singleton(cache, code);
                code.push(W::StructNewDefault(class));
                end_singleton(cache, code);
            }
            Self::FixedSource => {
                code.push(W::LocalGet(0));
                utc(linker, code)?;
                let fixed = instant::static_call(0, CLOCK, "fixed", FIXED_CLOCK, linker)?;
                code.push(W::Call(fixed));
            }
            Self::SourceZone => {
                require_nonnull(1, "zone", linker, code);
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(0),
                    W::StructNew(linker.builtin_instance(SOURCE_CLOCK)),
                ]);
            }
            Self::GetZone => field(class, ZONE, 0, code),
            Self::WithZone if kind == SystemInstantSource => {
                let system = instant::static_call(0, CLOCK, "system", WITH_ZONE, linker)?;
                code.extend([W::LocalGet(1), W::Call(system)]);
            }
            Self::WithZone => {
                // Validate the new zone and keep the same clock when its zone matches.
                nonnull(1, linker, code);
                code.push(W::LocalGet(1));
                field(class, ZONE, 0, code);
                let equals = virtual_call(ZoneId.builtin(), "equals", EQUALS, linker)?;
                code.extend([
                    W::Call(equals),
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                ]);
                if kind != SystemClock {
                    field(class, BASE, 0, code);
                }
                code.push(W::StructNew(class));
            }
            Self::Instant => match kind {
                FixedClock => field(class, BASE, 0, code),
                SourceClock => {
                    field(class, BASE, 0, code);
                    code.push(W::Call(virtual_call(
                        SOURCE, "instant", TO_INSTANT, linker,
                    )?));
                }
                _ => {
                    let now = instant::static_call(0, Builtin::Instant, "now", TO_INSTANT, linker)?;
                    code.push(W::Call(now));
                }
            },
            Self::Millis => match kind {
                SystemClock | SystemInstantSource => {
                    let current = instant::static_call(
                        0,
                        Builtin::System,
                        "currentTimeMillis",
                        "()J",
                        linker,
                    )?;
                    code.push(W::Call(current));
                }
                SourceClock => {
                    field(class, BASE, 0, code);
                    code.push(W::Call(virtual_call(SOURCE, "millis", "()J", linker)?));
                }
                _ => {
                    if kind == FixedClock {
                        field(class, BASE, 0, code);
                    } else {
                        code.extend([
                            W::LocalGet(0),
                            W::Call(virtual_call(kind.builtin(), "instant", TO_INSTANT, linker)?),
                        ]);
                    }
                    code.push(W::Call(virtual_call(
                        Builtin::Instant,
                        "toEpochMilli",
                        "()J",
                        linker,
                    )?));
                }
            },
            Self::Equals => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                if kind != SystemClock {
                    field(class, BASE, 0, code);
                    field(class, BASE, 1, code);
                    let equals = virtual_call(Builtin::Object, "equals", EQUALS, linker)?;
                    code.extend([
                        W::Call(equals),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                }
                field(class, ZONE, 0, code);
                field(class, ZONE, 1, code);
                code.push(W::Call(virtual_call(
                    ZoneId.builtin(),
                    "equals",
                    EQUALS,
                    linker,
                )?));
            }
            Self::Hash => {
                field(class, ZONE, 0, code);
                code.push(W::Call(virtual_call(
                    ZoneId.builtin(),
                    "hashCode",
                    HASH,
                    linker,
                )?));
                if kind == SystemClock {
                    code.extend([W::I32Const(1), W::I32Add]);
                } else {
                    field(class, BASE, 0, code);
                    code.extend([
                        W::Call(virtual_call(Builtin::Object, "hashCode", HASH, linker)?),
                        W::I32Xor,
                    ]);
                }
            }
            Self::Text => text(kind, class, linker, code)?,
        }
        Ok(Vec::new())
    }
}

fn start_singleton(cache: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::GlobalGet(cache), W::RefIsNull, W::If(BlockType::Empty)]);
}

fn end_singleton(cache: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::GlobalSet(cache), W::End, W::GlobalGet(cache)]);
}

fn utc<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let get = instant::static_call(
        0,
        ZoneOffset.builtin(),
        "ofTotalSeconds",
        "(I)Ljava/time/ZoneOffset;",
        linker,
    )?;
    code.extend([W::I32Const(0), W::Call(get)]);
    Ok(())
}

fn text<R: Read + Seek>(
    kind: Class,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let prefix = match kind {
        SystemClock => "SystemClock[",
        FixedClock => "FixedClock[",
        SourceClock => "SourceClock[",
        SystemInstantSource => {
            code.push(W::Call(concat::word("SystemInstantSource", linker)));
            return Ok(());
        }
        _ => unreachable!("clock text receiver"),
    };
    code.push(W::Call(concat::word(prefix, linker)));
    let count = if kind == SystemClock {
        3
    } else {
        field(class, BASE, 0, code);
        code.extend([
            W::Call(virtual_call(Builtin::Object, "toString", GET_ID, linker)?),
            W::Call(concat::word(",", linker)),
        ]);
        5
    };
    field(class, ZONE, 0, code);
    code.extend([
        W::Call(zone_id_call(linker)?),
        W::Call(concat::word("]", linker)),
        W::Call(linker.concatenate_strings(count)),
    ]);
    Ok(())
}
