//! Java zone-offset transitions and lookups around a wall time or instant.

use super::*;
mod custom;
mod history;
use crate::wasm::bytecode::{boxing::Primitive, documents::nonnull, http};
pub(super) use custom::custom_offset;

const TRANSITION: Builtin = Builtin::ZonedDateTime(ZoneOffsetTransition);
const OFFSET_CLASS: Builtin = Builtin::ZonedDateTime(ZoneOffset);
const LOCAL: Builtin = Builtin::LocalDateTime;
const EPOCH: u32 = 0;
const DATE_TIME: u32 = 1;
const BEFORE: u32 = 2;
const AFTER: u32 = 3;
const LOCAL_RESULT: &str = "()Ljava/time/LocalDateTime;";

pub(super) const FIELDS: &[ValType] = &[ValType::I64, PAYLOAD, PAYLOAD, PAYLOAD];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Lookup(i32),
    History(bool),
    Of,
    Read(u32),
    Instant,
    LocalAfter,
    Span,
    Gap(bool),
    ValidOffset,
    Compare(bool),
    Equals,
    Hash,
    Text,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (ZoneRules, "getTransitions" | "getTransitionRules", "()Ljava/util/List;") => Self::History(name=="getTransitionRules"),
        (ZoneRules, "getTransition", "(Ljava/time/LocalDateTime;)Ljava/time/zone/ZoneOffsetTransition;") => Self::Lookup(abi::TRANSITION_LOCAL),
        (ZoneRules, "nextTransition" | "previousTransition", "(Ljava/time/Instant;)Ljava/time/zone/ZoneOffsetTransition;") =>
            Self::Lookup(if name == "nextTransition" { abi::TRANSITION_NEXT } else { abi::TRANSITION_PREVIOUS }),
        (ZoneOffsetTransition, "of", "(Ljava/time/LocalDateTime;Ljava/time/ZoneOffset;Ljava/time/ZoneOffset;)Ljava/time/zone/ZoneOffsetTransition;") => Self::Of,
        (ZoneOffsetTransition, "toEpochSecond", TO_EPOCH) => Self::Read(EPOCH),
        (ZoneOffsetTransition, "getInstant", TO_INSTANT) => Self::Instant,
        (ZoneOffsetTransition, "getDateTimeBefore", LOCAL_RESULT) => Self::Read(DATE_TIME),
        (ZoneOffsetTransition, "getDateTimeAfter", LOCAL_RESULT) => Self::LocalAfter,
        (ZoneOffsetTransition, "getOffsetBefore" | "getOffsetAfter", GET_OFFSET) =>
            Self::Read(if name == "getOffsetBefore" { BEFORE } else { AFTER }),
        (ZoneOffsetTransition, "getDuration", "()Ljava/time/Duration;") => Self::Span,
        (ZoneOffsetTransition, "isGap" | "isOverlap", "()Z") => Self::Gap(name == "isGap"),
        (ZoneOffsetTransition, "isValidOffset", "(Ljava/time/ZoneOffset;)Z") => Self::ValidOffset,
        (ZoneOffsetTransition, "compareTo", "(Ljava/time/zone/ZoneOffsetTransition;)I" | "(Ljava/lang/Object;)I") =>
            Self::Compare(descriptor == "(Ljava/lang/Object;)I"),
        (ZoneOffsetTransition, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (ZoneOffsetTransition, "hashCode", "()I") => Self::Hash,
        (ZoneOffsetTransition, "toString", GET_ID) => Self::Text,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Of => STATIC,
                Self::Compare(true) => BRIDGE | SYNTHETIC,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let offset = linker.classes.load_builtin(OFFSET_CLASS);
        match self {
            Self::History(last) => return history::emit(class, last, linker, code),
            Self::Lookup(mode) => return lookup(class, mode, linker, code),
            Self::Of => return of(offset, linker, code),
            Self::Read(slot) => field(class, slot, 0, code),
            Self::Instant => {
                field(class, EPOCH, 0, code);
                code.push(W::Call(instant::static_call(
                    class,
                    Builtin::Instant,
                    "ofEpochSecond",
                    "(J)Ljava/time/Instant;",
                    linker,
                )?));
            }
            Self::LocalAfter => {
                field(class, DATE_TIME, 0, code);
                emit_span(class, offset, code);
                code.push(W::Call(virtual_call(
                    LOCAL,
                    "plusSeconds",
                    "(J)Ljava/time/LocalDateTime;",
                    linker,
                )?));
            }
            Self::Span => {
                emit_span(class, offset, code);
                code.push(W::Call(instant::static_call(
                    class,
                    Builtin::Http(http::Class::Duration),
                    "ofSeconds",
                    "(J)Ljava/time/Duration;",
                    linker,
                )?));
            }
            Self::Gap(gap) => {
                emit_span(class, offset, code);
                code.extend([W::I64Const(0), if gap { W::I64GtS } else { W::I64LtS }]);
            }
            Self::ValidOffset => {
                emit_span(class, offset, code);
                code.extend([
                    W::I64Const(0),
                    // Equal offsets are possible through a recurring rule.
                    W::I64LeS,
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::I32And,
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                offset_seconds(class, offset, BEFORE, 0, code);
                field(offset, TOTAL_SECONDS, 1, code);
                code.push(W::I32Eq);
                offset_seconds(class, offset, AFTER, 0, code);
                field(offset, TOTAL_SECONDS, 1, code);
                code.extend([W::I32Eq, W::I32Or, W::Else, W::I32Const(0), W::End]);
            }
            Self::Compare(bridge) => {
                if bridge {
                    code.push(W::LocalGet(1));
                    linker.checked_cast(class, 1, code);
                    code.push(W::Drop);
                }
                nonnull(1, linker, code);
                field(class, EPOCH, 0, code);
                field(class, EPOCH, 1, code);
                code.push(W::Call(instant::static_call(
                    class,
                    Builtin::Wrapper(Primitive::Long),
                    "compare",
                    "(JJ)I",
                    linker,
                )?));
            }
            Self::Equals => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                field(class, EPOCH, 0, code);
                field(class, EPOCH, 1, code);
                code.push(W::I64Eq);
                for slot in [BEFORE, AFTER] {
                    offset_seconds(class, offset, slot, 0, code);
                    offset_seconds(class, offset, slot, 1, code);
                    code.extend([W::I32Eq, W::I32And]);
                }
                code.extend([W::Else, W::I32Const(0), W::End]);
            }
            Self::Hash => {
                field(class, DATE_TIME, 0, code);
                code.push(W::Call(virtual_call(LOCAL, "hashCode", "()I", linker)?));
                offset_seconds(class, offset, BEFORE, 0, code);
                code.push(W::I32Xor);
                offset_seconds(class, offset, AFTER, 0, code);
                code.extend([W::I32Const(16), W::I32Rotl, W::I32Xor]);
            }
            Self::Text => text(class, offset, linker, code)?,
        }
        Ok(Vec::new())
    }
}

fn of<R: Read + Seek>(
    offset: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    for (slot, name) in ["transition", "offsetBefore", "offsetAfter"]
        .into_iter()
        .enumerate()
    {
        require_nonnull(slot as u32, name, linker, code);
    }
    field(offset, TOTAL_SECONDS, 1, code);
    field(offset, TOTAL_SECONDS, 2, code);
    code.push(W::I32Eq);
    invalid_if("Offsets must not be equal", linker, code);
    let nano = virtual_call(LOCAL, "getNano", "()I", linker)?;
    code.extend([W::LocalGet(0), W::Call(nano)]);
    invalid_if("Nano-of-second must be zero", linker, code);
    let epoch = virtual_call(LOCAL, "toEpochSecond", "(Ljava/time/ZoneOffset;)J", linker)?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(epoch),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::StructNew(linker.builtin_instance(TRANSITION)),
    ]);
    Ok(Vec::new())
}

fn invalid_if<R: Read + Seek>(message: &str, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let text = concat::word(message, linker);
    code.push(W::If(BlockType::Empty));
    throw_message(Builtin::IllegalArgumentException, text, linker, code);
    code.push(W::End);
}

fn lookup<R: Read + Seek>(
    class: u32,
    mode: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ARGUMENT: u32 = 1;
    const INSTANT: u32 = 2;
    const BEFORE_SECONDS: u32 = 3;
    const AFTER_SECONDS: u32 = 4;
    const BEFORE_OFFSET: u32 = 5;

    field(class, 3, 0, code);
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    let extra = custom::lookup(class, mode, false, linker, code)?;
    code.push(W::End);
    code.extend([W::LocalGet(ARGUMENT), W::RefIsNull, W::If(BlockType::Empty)]);
    field(class, rules::RULE_ZONE, 0, code);
    rules::zone_text(linker, code)?;
    code.extend([
        W::Call(linker.import(Import::ZonedRulesFixed)),
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    nonnull(ARGUMENT, linker, code);
    code.push(W::End);

    field(class, rules::RULE_ZONE, 0, code);
    rules::zone_text(linker, code)?;
    if mode == abi::TRANSITION_LOCAL {
        rules::local_epoch(ARGUMENT, linker, code)?;
        code.push(W::I32Const(0));
    } else {
        let instant = linker.classes.load_builtin(Builtin::Instant);
        field(instant, instant::SECONDS, ARGUMENT, code);
        field(instant, instant::NANOS, ARGUMENT, code);
    }
    code.extend([
        W::I32Const(mode),
        W::Call(linker.import(Import::ZonedTransition)),
        W::LocalSet(AFTER_SECONDS),
        W::LocalSet(BEFORE_SECONDS),
        W::LocalSet(INSTANT),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);

    let local = instant::static_call(
        class,
        LOCAL,
        "ofEpochSecond",
        "(JILjava/time/ZoneOffset;)Ljava/time/LocalDateTime;",
        linker,
    )?;
    new_offset(BEFORE_SECONDS, linker, code)?;
    code.push(W::LocalSet(BEFORE_OFFSET));
    code.extend([
        W::LocalGet(INSTANT),
        W::LocalGet(INSTANT),
        W::I32Const(0),
        W::LocalGet(BEFORE_OFFSET),
        W::Call(local),
        W::LocalGet(BEFORE_OFFSET),
    ]);
    new_offset(AFTER_SECONDS, linker, code)?;
    code.push(W::StructNew(linker.builtin_instance(TRANSITION)));
    let mut locals = vec![ValType::I64, ValType::I32, ValType::I32, PAYLOAD];
    locals.extend(extra);
    Ok(locals)
}

fn emit_span(class: u32, offset: u32, code: &mut Vec<W<'static>>) {
    offset_seconds(class, offset, AFTER, 0, code);
    offset_seconds(class, offset, BEFORE, 0, code);
    code.extend([W::I32Sub, W::I64ExtendI32S]);
}

fn offset_seconds(class: u32, offset: u32, slot: u32, local: u32, code: &mut Vec<W<'static>>) {
    field(class, slot, local, code);
    code.extend([
        cast(offset),
        W::StructGet {
            struct_type_index: offset,
            field_index: TOTAL_SECONDS,
        },
    ]);
}

fn text<R: Read + Seek>(
    class: u32,
    offset: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    emit_span(class, offset, code);
    code.extend([
        W::I64Const(0),
        W::I64GtS,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("Transition[Gap at ", linker)),
        W::Else,
        W::Call(concat::word("Transition[Overlap at ", linker)),
        W::End,
    ]);
    field(class, DATE_TIME, 0, code);
    code.push(W::Call(virtual_call(LOCAL, "toString", GET_ID, linker)?));
    let zone = virtual_call(OFFSET_CLASS, "toString", GET_ID, linker)?;
    field(class, BEFORE, 0, code);
    code.extend([W::Call(zone), W::Call(concat::word(" to ", linker))]);
    field(class, AFTER, 0, code);
    code.extend([
        W::Call(zone),
        W::Call(concat::word("]", linker)),
        W::Call(linker.concatenate_strings(6)),
    ]);
    Ok(())
}
