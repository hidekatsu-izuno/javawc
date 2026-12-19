//! Look up transitions in user-supplied ZoneRules, preserving strict instant
//! boundaries and the half-open local-time intervals of gaps and overlaps.
use super::*;
use crate::wasm::bytecode::collections::Class as C;
use W::*;
const LIST: Builtin = Builtin::Collections(C::List);
const EMPTY: BlockType = BlockType::Empty;
use crate::wasm::bytecode::Code;

pub(in crate::wasm::bytecode::zoned_date_time) fn custom_offset<R: Read + Seek>(
    class: u32,
    local: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    lookup(
        class,
        if local {
            abi::TRANSITION_LOCAL
        } else {
            abi::TRANSITION_PREVIOUS
        },
        true,
        l,
        c,
    )
}

pub(super) fn lookup<R: Read + Seek>(
    class: u32,
    mode: i32,
    offset: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let base = if offset { 4 } else { 6 };
    let [
        wall,
        last,
        index,
        limit,
        mid,
        entry,
        previous,
        time,
        cutoff,
        year,
        stop,
        second,
    ] = std::array::from_fn(|i| base + i as u32);
    let local = mode == abi::TRANSITION_LOCAL;
    let next = mode == abi::TRANSITION_NEXT;
    let transition = l.classes.load_builtin(TRANSITION);
    let size = virtual_call(LIST, "size", "()I", l)?;
    let get = virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?;
    let no_change = |c: &mut Code| {
        if offset {
            field(class, rules::RULE_ZONE, 0, c);
        } else {
            c.push(RefNull(NULL_REF));
        }
        c.push(Return);
    };
    field(class, 3, 0, c);
    c.extend([
        LocalTee(wall),
        Call(size),
        LocalTee(limit),
        I32Eqz,
        If(EMPTY),
    ]);
    no_change(c);
    c.push(End);
    nonnull(1, l, c);
    if local {
        rules::local_epoch(1, l, c)?;
    } else {
        let instant = l.classes.load_builtin(Builtin::Instant);
        field(instant, instant::SECONDS, 1, c);
        if !offset && !next {
            field(instant, instant::NANOS, 1, c);
            c.extend([I32Eqz, I64ExtendI32U, I64Sub]);
        }
    }
    c.push(LocalSet(time));
    let zone = l.classes.load_builtin(OFFSET_CLASS);
    // For wall times, crossing both local endpoints means this change
    // has already occurred. Crossing just one selects the transition.
    let passed = |c: &mut Code| {
        field(transition, EPOCH, entry, c);
        c.push(LocalSet(second));
        if local {
            for slot in [BEFORE, AFTER] {
                c.extend([LocalGet(time), LocalGet(second)]);
                offset_seconds(transition, zone, slot, entry, c);
                c.extend([I64ExtendI32S, I64Add, I64GeS]);
            }
            c.extend([I32Add, LocalTee(mid), I32Const(1), I32Eq, If(EMPTY)]);
            if offset {
                field(transition, BEFORE, entry, c);
            } else {
                c.push(LocalGet(entry));
            }
            c.extend([Return, End, LocalGet(mid)]);
        } else {
            c.extend([LocalGet(time), LocalGet(second), I64GeS]);
        }
    };
    // Upper bound search in the chronological wall-transition list.
    c.extend([
        Block(EMPTY),
        Loop(EMPTY),
        LocalGet(index),
        LocalGet(limit),
        I32GeU,
        BrIf(1),
        LocalGet(wall),
        LocalGet(index),
        LocalGet(limit),
        I32Add,
        I32Const(1),
        I32ShrU,
        LocalTee(year),
        Call(get),
        LocalSet(entry),
    ]);
    passed(c);
    c.extend([
        If(EMPTY),
        LocalGet(year),
        I32Const(1),
        I32Add,
        LocalSet(index),
        Else,
        LocalGet(year),
        LocalSet(limit),
        End,
        Br(0),
        End,
        End,
    ]);
    let prior = |c: &mut Code| {
        if offset {
            field(transition, AFTER, previous, c);
        } else if local || next {
            c.push(RefNull(NULL_REF));
        } else {
            c.push(LocalGet(previous));
        }
        c.push(Return);
    };
    c.extend([
        LocalGet(index),
        LocalGet(wall),
        Call(size),
        I32LtU,
        If(EMPTY),
    ]);
    if next {
        c.extend([LocalGet(wall), LocalGet(index), Call(get), Return]);
    } else {
        c.extend([LocalGet(index), I32Eqz, If(EMPTY)]);
        no_change(c);
        c.extend([
            End,
            LocalGet(wall),
            LocalGet(index),
            I32Const(1),
            I32Sub,
            Call(get),
            LocalSet(previous),
        ]);
        prior(c);
    }
    c.extend([
        End,
        LocalGet(wall),
        LocalGet(index),
        I32Const(1),
        I32Sub,
        Call(get),
        LocalSet(previous),
    ]);
    field(class, 4, 0, c);
    c.extend([
        LocalTee(last),
        Call(size),
        LocalTee(limit),
        I32Eqz,
        If(EMPTY),
    ]);
    prior(c);
    c.push(End);
    field(transition, EPOCH, previous, c);
    c.push(LocalSet(cutoff));
    if local {
        c.push(LocalGet(1));
    } else {
        // Instant has a wider supported range than LocalDateTime.
        c.push(LocalGet(time));
        offset_seconds(transition, zone, AFTER, previous, c);
        c.extend([
            I64ExtendI32S,
            I64Add,
            LocalTee(second),
            I64Const(31556889832780799),
            I64GtS,
            If(BlockType::Result(ValType::I64)),
            I64Const(31556889832780799),
            Else,
            LocalGet(second),
            End,
            I32Const(0),
        ]);
        let utc = l.object_constant(OFFSET_CLASS, "UTC");
        c.extend([Call(l.initialize(utc.owner)), GlobalGet(utc.index)]);
        c.push(Call(instant::static_call(
            class,
            LOCAL,
            "ofEpochSecond",
            "(JILjava/time/ZoneOffset;)Ljava/time/LocalDateTime;",
            l,
        )?));
    }
    c.extend([
        Call(virtual_call(LOCAL, "getYear", "()I", l)?),
        LocalTee(year),
        LocalSet(stop),
    ]);
    if !local {
        if next {
            c.extend([
                LocalGet(stop),
                LocalGet(stop),
                I32Const(999999999),
                I32LtS,
                I32Add,
                LocalSet(stop),
            ]);
        } else {
            c.extend([
                LocalGet(year),
                LocalGet(year),
                I32Const(-999999999),
                I32GtS,
                I32Sub,
                LocalSet(year),
            ]);
        }
    }
    c.extend([
        Loop(EMPTY),
        I32Const(0),
        LocalSet(index),
        Block(EMPTY),
        Loop(EMPTY),
        LocalGet(index),
        LocalGet(limit),
        I32GeU,
        BrIf(1),
        LocalGet(last),
        LocalGet(index),
        Call(get),
        LocalGet(year),
        Call(virtual_call(
            TransitionRule.builtin(),
            "createTransition",
            "(I)Ljava/time/zone/ZoneOffsetTransition;",
            l,
        )?),
        LocalSet(entry),
        LocalGet(index),
        I32Const(1),
        I32Add,
        LocalSet(index),
    ]);
    field(transition, EPOCH, entry, c);
    c.extend([LocalGet(cutoff), I64LeS, BrIf(0)]);
    passed(c);
    c.extend([If(EMPTY), LocalGet(entry), LocalSet(previous), Else]);
    if next {
        c.extend([LocalGet(entry), Return]);
    } else {
        prior(c);
    }
    c.extend([
        End,
        Br(0),
        End,
        End,
        LocalGet(year),
        I32Const(1),
        I32Add,
        LocalTee(year),
        LocalGet(stop),
        I32LeS,
        BrIf(0),
        End,
    ]);
    prior(c);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I64,
        ValType::I64,
        ValType::I32,
        ValType::I32,
        ValType::I64,
    ])
}
