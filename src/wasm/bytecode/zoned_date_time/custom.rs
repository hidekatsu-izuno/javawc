//! Zone resolution for application-defined ChronoLocalDateTime values.
use super::*;
use crate::wasm::bytecode::documents::nonnull;

pub(super) const ADD: &str =
    "(JLjava/time/temporal/TemporalUnit;)Ljava/time/chrono/ChronoZonedDateTime;";
pub(super) const WITH: &str =
    "(Ljava/time/temporal/TemporalField;J)Ljava/time/chrono/ChronoZonedDateTime;";
pub(super) const UNTIL: &str = "(Ljava/time/temporal/Temporal;Ljava/time/temporal/TemporalUnit;)J";
const UNIT: Builtin = Builtin::Temporal(temporal::Class::Unit);
const FIELD: Builtin = Builtin::Temporal(temporal::Class::Field);

const STAMP: u32 = 0;
const SELECTED: u32 = 1;
const REGION: u32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Add,
    With,
    Until,
    Instant,
    Local,
    Overlap(bool),
    Supports,
    Text,
    Hash,
    Equals,
}

pub(in crate::wasm::bytecode) fn bind<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.builtin_instance(ChronoImpl.builtin());
    resolve(None, class, linker, code)
}

// The incoming local pair is retained unless the wall time falls in a gap.
// Rebinding to another region prefers the previous offset during an overlap.
fn resolve<R: Read + Seek>(
    op: Option<Op>,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // with(field, value) leaves the adjusted pair on the stack and reuses
    // the field parameter for the zone. Its long argument occupies local 2.
    let adjusted = matches!(op, Some(Op::With));
    let stamp = if adjusted { 3 } else { 2 };
    let (before, after, kind) = (stamp + 1, stamp + 2, stamp + 3);
    let overlap = matches!(op, Some(Op::Overlap(_)));
    if overlap || adjusted {
        field(class, REGION, 0, code);
        code.push(W::LocalSet(1));
    } else {
        require_nonnull(1, "zone", linker, code);
    }
    if !adjusted {
        if op.is_some() {
            field(class, STAMP, 0, code);
        } else {
            code.push(W::LocalGet(0));
        }
    }
    let offset = linker.classes.load_builtin(ZoneOffset.builtin());
    code.extend([
        W::LocalSet(stamp),
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(offset)),
        W::If(BlockType::Empty),
    ]);
    if overlap {
        code.push(W::LocalGet(0));
    } else {
        code.extend([
            W::LocalGet(stamp),
            W::LocalGet(1),
            W::LocalGet(1),
            W::StructNew(class),
        ]);
    }
    code.extend([W::Return, W::End, W::LocalGet(1)]);
    rules::zone_text(linker, code)?;
    let utc = linker.object_constant(ZoneOffset.builtin(), "UTC");
    code.extend([
        W::LocalGet(stamp),
        W::Call(linker.initialize(utc.owner)),
        W::GlobalGet(utc.index),
        W::Call(virtual_call(
            Builtin::ChronoLocalDateTime,
            "toEpochSecond",
            "(Ljava/time/ZoneOffset;)J",
            linker,
        )?),
        W::Call(linker.import(Import::ZonedLocalOffsets)),
        W::LocalSet(after),
        W::LocalSet(before),
        W::LocalSet(kind),
    ]);
    if let Some(Op::Overlap(later)) = op {
        let chosen = if later { after } else { before };
        code.extend([W::LocalGet(kind), W::I32Const(abi::LOCAL_FOLD), W::I32Ne]);
        field(class, SELECTED, 0, code);
        code.extend([
            W::Call(virtual_call(
                ZoneOffset.builtin(),
                "getTotalSeconds",
                "()I",
                linker,
            )?),
            W::LocalGet(chosen),
            W::I32Eq,
            W::I32Or,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Return,
            W::End,
        ]);
        if later {
            code.extend([W::LocalGet(after), W::LocalSet(before)]);
        }
    } else {
        let seconds = linker.object_constant(Builtin::ChronoUnit, "SECONDS");
        code.extend([
            W::LocalGet(kind),
            W::I32Const(abi::LOCAL_GAP),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(stamp),
            W::LocalGet(after),
            W::LocalGet(before),
            W::I32Sub,
            W::I64ExtendI32S,
            W::Call(linker.initialize(seconds.owner)),
            W::GlobalGet(seconds.index),
            W::Call(virtual_call(
                Builtin::ChronoLocalDateTime,
                "plus",
                "(JLjava/time/temporal/TemporalUnit;)Ljava/time/chrono/ChronoLocalDateTime;",
                linker,
            )?),
            W::LocalSet(stamp),
            W::LocalGet(after),
            W::LocalSet(before),
            W::End,
        ]);
        if matches!(op, Some(Op::Local | Op::With)) {
            code.extend([
                W::LocalGet(kind),
                W::I32Const(abi::LOCAL_FOLD),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            field(class, SELECTED, 0, code);
            code.extend([
                W::Call(virtual_call(
                    ZoneOffset.builtin(),
                    "getTotalSeconds",
                    "()I",
                    linker,
                )?),
                W::LocalGet(after),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(after),
                W::LocalSet(before),
                W::End,
                W::End,
            ]);
        }
    }
    code.push(W::LocalGet(stamp));
    new_offset(before, linker, code)?;
    code.extend([W::LocalGet(1), W::StructNew(class)]);
    let mut locals = vec![PAYLOAD; if overlap { 2 } else { 1 }];
    locals.extend([ValType::I32; 3]);
    Ok(locals)
}

pub(super) fn emit<R: Read + Seek>(
    op: Op,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match op {
        Op::Local | Op::Overlap(_) => return resolve(Some(op), class, linker, code),
        Op::Add | Op::With => return change(op, class, linker, code),
        Op::Until => until(class, linker, code)?,
        Op::Instant => {
            require_nonnull(1, "zone", linker, code);
            field(class, REGION, 0, code);
            code.extend([
                W::LocalGet(1),
                W::Call(virtual_call(
                    Builtin::Object,
                    "equals",
                    "(Ljava/lang/Object;)Z",
                    linker,
                )?),
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::Return,
                W::End,
                W::LocalGet(0),
                W::Call(virtual_call(
                    Chrono.builtin(),
                    "getChronology",
                    "()Ljava/time/chrono/Chronology;",
                    linker,
                )?),
                W::LocalGet(0),
                W::Call(virtual_call(
                    Chrono.builtin(),
                    "toInstant",
                    TO_INSTANT,
                    linker,
                )?),
            ]);
            from_instant(1, 2, linker, code)?;
            return Ok(vec![PAYLOAD]);
        }
        Op::Supports => {
            let field = linker.classes.load_builtin(Builtin::ChronoField);
            code.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(field)),
                W::If(BlockType::Result(ValType::I32)),
                W::I32Const(1),
                W::Else,
                W::LocalGet(1),
                W::LocalGet(0),
                W::Call(virtual_call(
                    Builtin::Temporal(temporal::Class::Field),
                    "isSupportedBy",
                    "(Ljava/time/temporal/TemporalAccessor;)Z",
                    linker,
                )?),
                W::End,
            ]);
        }
        Op::Equals => {
            let ty = linker.classes.load_builtin(Chrono.builtin());
            code.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::RefEq,
                W::If(BlockType::Empty),
                W::I32Const(1),
                W::Return,
                W::End,
                W::LocalGet(1),
            ]);
            linker.type_test(ty, code);
            code.extend([
                W::If(BlockType::Result(ValType::I32)),
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(virtual_call(
                    Chrono.builtin(),
                    "compareTo",
                    "(Ljava/time/chrono/ChronoZonedDateTime;)I",
                    linker,
                )?),
                W::I32Eqz,
                W::Else,
                W::I32Const(0),
                W::End,
            ]);
        }
        Op::Hash => {
            let hash = virtual_call(Builtin::Object, "hashCode", "()I", linker)?;
            for slot in [STAMP, SELECTED, REGION] {
                field(class, slot, 0, code);
                code.push(W::Call(hash));
            }
            code.extend([W::I32Const(3), W::I32Rotl, W::I32Xor, W::I32Xor]);
        }
        Op::Text => {
            let text = virtual_call(Builtin::Object, "toString", GET_ID, linker)?;
            for slot in [STAMP, SELECTED] {
                field(class, slot, 0, code);
                code.push(W::Call(text));
            }
            code.push(W::Call(linker.concatenate_strings(2)));
            field(class, SELECTED, 0, code);
            field(class, REGION, 0, code);
            code.extend([W::RefEq, W::BrIf(0), W::Call(concat::word("[", linker))]);
            field(class, REGION, 0, code);
            code.extend([
                W::Call(text),
                W::Call(concat::word("]", linker)),
                W::Call(linker.concatenate_strings(4)),
            ]);
        }
    }
    Ok(vec![])
}

// Input stack is the chronology and instant. Resolve the offset before
// asking the chronology to rebuild the local date in the target zone.
pub(in crate::wasm::bytecode) fn from_instant<R: Read + Seek>(
    zone: u32,
    resolved: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let zoned = Zoned.builtin();
    code.extend([
        W::LocalGet(zone),
        W::Call(instant::static_call(
            0,
            zoned,
            "ofInstant",
            AT_INSTANT,
            linker,
        )?),
        W::LocalTee(resolved),
        W::Call(virtual_call(
            zoned,
            "toLocalDateTime",
            "()Ljava/time/LocalDateTime;",
            linker,
        )?),
        W::Call(virtual_call(
            Chronology.builtin(),
            "localDateTime",
            "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/chrono/ChronoLocalDateTime;",
            linker,
        )?),
    ]);
    let pair = linker
        .classes
        .load_builtin(local_date::Class::ChronoStamp.builtin());
    linker.checked_cast(pair, 0, code);
    code.extend([
        W::LocalGet(resolved),
        W::Call(virtual_call(zoned, "getOffset", GET_OFFSET, linker)?),
        W::LocalGet(zone),
        W::StructNew(linker.builtin_instance(ChronoImpl.builtin())),
    ]);
    Ok(())
}

// Application-defined units and fields receive the whole zoned value.
// Standard units first change the local pair, then apply it as an adjuster.
fn change<R: Read + Seek>(
    op: Op,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let add = matches!(op, Op::Add);
    let (argument, value, standard, owner, method) = if add {
        (2, 1, Builtin::ChronoUnit, UNIT, "addTo")
    } else {
        (1, 2, Builtin::ChronoField, FIELD, "adjustInto")
    };
    let ty = linker.classes.load_builtin(standard);
    code.extend([
        W::LocalGet(argument),
        W::RefTestNonNull(HeapType::Concrete(ty)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    arithmetic::load_chronology(linker, code)?;
    nonnull(argument, linker, code);
    code.extend([
        W::LocalGet(argument),
        W::LocalGet(0),
        W::LocalGet(value),
        W::Call(virtual_call(
            owner,
            method,
            "(Ljava/time/temporal/Temporal;J)Ljava/time/temporal/Temporal;",
            linker,
        )?),
    ]);
    arithmetic::validate_result(3, linker, code)?;
    code.extend([W::Return, W::End]);
    let pair = Builtin::ChronoLocalDateTime;
    if add {
        code.push(W::LocalGet(0));
        field(class, STAMP, 0, code);
        code.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(virtual_call(
                pair,
                "plus",
                "(JLjava/time/temporal/TemporalUnit;)Ljava/time/chrono/ChronoLocalDateTime;",
                linker,
            )?),
            W::Call(virtual_call(
                Chrono.builtin(),
                "with",
                "(Ljava/time/temporal/TemporalAdjuster;)Ljava/time/chrono/ChronoZonedDateTime;",
                linker,
            )?),
        ]);
        return Ok(vec![PAYLOAD]);
    }

    let instant_field = linker.object_constant(Builtin::ChronoField, "INSTANT_SECONDS");
    let offset_field = linker.object_constant(Builtin::ChronoField, "OFFSET_SECONDS");
    let seconds = linker.object_constant(Builtin::ChronoUnit, "SECONDS");
    code.extend([
        W::Call(linker.initialize(instant_field.owner)),
        W::LocalGet(1),
        W::GlobalGet(instant_field.index),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(2),
        W::LocalGet(0),
        W::Call(virtual_call(
            Chrono.builtin(),
            "toEpochSecond",
            TO_EPOCH,
            linker,
        )?),
        W::I64Sub,
        W::Call(linker.initialize(seconds.owner)),
        W::GlobalGet(seconds.index),
        W::Call(virtual_call(Chrono.builtin(), "plus", ADD, linker)?),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::GlobalGet(offset_field.index),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    // An offset replacement interprets the same wall time at the requested
    // offset and converts that instant back through the original calendar.
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::ChronoField,
            "checkValidIntValue",
            "(J)I",
            linker,
        )?),
        W::Call(instant::static_call(
            class,
            ZoneOffset.builtin(),
            "ofTotalSeconds",
            OFFSET_TOTAL,
            linker,
        )?),
        W::LocalSet(3),
    ]);
    arithmetic::load_chronology(linker, code)?;
    field(class, STAMP, 0, code);
    code.extend([
        W::LocalGet(3),
        W::Call(virtual_call(
            pair,
            "toInstant",
            "(Ljava/time/ZoneOffset;)Ljava/time/Instant;",
            linker,
        )?),
    ]);
    field(class, REGION, 0, code);
    code.push(W::LocalSet(1));
    from_instant(1, 3, linker, code)?;
    code.extend([W::Return, W::End]);
    field(class, STAMP, 0, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(virtual_call(
            pair,
            "with",
            "(Ljava/time/temporal/TemporalField;J)Ljava/time/chrono/ChronoLocalDateTime;",
            linker,
        )?),
    ]);
    resolve(Some(Op::With), class, linker, code)
}

fn until<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    require_nonnull(1, "endExclusive", linker, code);
    arithmetic::load_chronology(linker, code)?;
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            Chronology.builtin(),
            "zonedDateTime",
            "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/chrono/ChronoZonedDateTime;",
            linker,
        )?),
        W::LocalSet(1),
    ]);
    require_nonnull(2, "unit", linker, code);
    let standard = linker.classes.load_builtin(Builtin::ChronoUnit);
    code.extend([
        W::LocalGet(2),
        W::RefTestNonNull(HeapType::Concrete(standard)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(virtual_call(
            UNIT,
            "between",
            "(Ljava/time/temporal/Temporal;Ljava/time/temporal/Temporal;)J",
            linker,
        )?),
        W::Return,
        W::End,
    ]);
    // Standard units measure both endpoints at the starting offset.
    field(class, STAMP, 0, code);
    code.push(W::LocalGet(1));
    field(class, SELECTED, 0, code);
    code.extend([
        W::Call(virtual_call(
            Chrono.builtin(),
            "withZoneSameInstant",
            "(Ljava/time/ZoneId;)Ljava/time/chrono/ChronoZonedDateTime;",
            linker,
        )?),
        W::Call(virtual_call(
            Chrono.builtin(),
            "toLocalDateTime",
            "()Ljava/time/chrono/ChronoLocalDateTime;",
            linker,
        )?),
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::ChronoLocalDateTime,
            "until",
            UNTIL,
            linker,
        )?),
    ]);
    Ok(())
}
