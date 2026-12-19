//! Reconstruct immutable historical lists and recurring rule descriptors
//! from the zone database, without turning infinite recurrences into history.
use super::*;
use crate::wasm::bytecode::{
    collections::{self, Class as C},
    enums,
};
use W::*;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    last: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OUT: u32 = 1;
    const CURSOR: u32 = 2;
    const SECOND: u32 = 3;
    const BEFORE_SEC: u32 = 4;
    const AFTER_SEC: u32 = 5;
    const INFO: u32 = 6;
    const PRE: u32 = 7;
    let slot = if last { 4 } else { 3 };
    field(class, slot, 0, c);
    c.extend([RefIsNull, I32Eqz, If(BlockType::Empty)]);
    field(class, slot, 0, c);
    c.extend([Return, End]);
    let list = Builtin::Collections(C::ArrayList);
    let (ty, init) = collections::constructor(class, list, "()V", l)?;
    c.extend([
        StructNewDefault(ty),
        LocalTee(OUT),
        Call(init),
        I64Const(if last { 0 } else { -62135596800 }),
        LocalSet(CURSOR),
        Block(BlockType::Empty),
        Loop(BlockType::Empty),
    ]);
    let import = l.import(Import::ZonedTransition);
    field(class, rules::RULE_ZONE, 0, c);
    rules::zone_text(l, c)?;
    c.extend([
        LocalGet(CURSOR),
        I32Const(0),
        I32Const(if last {
            abi::TRANSITION_RULE
        } else {
            abi::TRANSITION_HISTORY
        }),
        Call(import),
        LocalSet(AFTER_SEC),
        LocalSet(BEFORE_SEC),
        LocalSet(SECOND),
        LocalTee(INFO),
        I32Eqz,
        BrIf(1),
        LocalGet(OUT),
    ]);
    if last {
        let month = instant::static_call(
            class,
            local_date::Class::Month.builtin(),
            "of",
            "(I)Ljava/time/Month;",
            l,
        )?;
        let day = instant::static_call(
            class,
            local_date::Class::DayOfWeek.builtin(),
            "of",
            "(I)Ljava/time/DayOfWeek;",
            l,
        )?;
        let time = instant::static_call(
            class,
            Builtin::LocalTime,
            "ofSecondOfDay",
            "(J)Ljava/time/LocalTime;",
            l,
        )?;
        let def = TimeDefinition.builtin();
        let defs = l
            .classes
            .load("[Ljava/time/zone/ZoneOffsetTransitionRule$TimeDefinition;")?;
        let extract = |shift, mask| {
            [
                LocalGet(INFO),
                I32Const(shift),
                I32ShrU,
                I32Const(mask),
                I32And,
            ]
        };
        c.extend(extract(0, 15));
        c.push(Call(month));
        c.extend(extract(4, 63));
        c.extend([I32Const(32), I32Sub]);
        c.extend(extract(10, 7));
        c.push(If(BlockType::Result(PAYLOAD)));
        c.extend(extract(10, 7));
        c.extend([Call(day), Else, RefNull(NULL_REF), End]);
        field(class, rules::RULE_ZONE, 0, c);
        rules::zone_text(l, c)?;
        c.extend([
            LocalGet(CURSOR),
            I32Const(0),
            I32Const(abi::TRANSITION_RULE_TIME),
            Call(import),
            Drop,
            Drop,
            Drop,
            I64ExtendI32U,
            Call(time),
        ]);
        c.extend(extract(15, 1));
        enums::values(def, l, c)?;
        c.push(cast(defs));
        c.extend(extract(13, 3));
        c.extend([
            ArrayGet(defs),
            LocalGet(SECOND),
            I32WrapI64,
            Call(instant::static_call(
                class,
                OFFSET_CLASS,
                "ofTotalSeconds",
                OFFSET_TOTAL,
                l,
            )?),
        ]);
        new_offset(BEFORE_SEC, l, c)?;
        new_offset(AFTER_SEC, l, c)?;
        c.extend([
            StructNew(l.builtin_instance(TransitionRule.builtin())),
            LocalGet(CURSOR),
            I64Const(1),
            I64Add,
            LocalSet(CURSOR),
        ]);
    } else {
        new_offset(BEFORE_SEC, l, c)?;
        c.extend([
            LocalSet(PRE),
            LocalGet(SECOND),
            LocalGet(SECOND),
            I32Const(0),
            LocalGet(PRE),
            Call(instant::static_call(
                class,
                LOCAL,
                "ofEpochSecond",
                "(JILjava/time/ZoneOffset;)Ljava/time/LocalDateTime;",
                l,
            )?),
            LocalGet(PRE),
        ]);
        new_offset(AFTER_SEC, l, c)?;
        c.extend([
            StructNew(l.builtin_instance(TRANSITION)),
            LocalGet(SECOND),
            LocalSet(CURSOR),
        ]);
    }
    c.extend([
        Call(virtual_call(list, "add", "(Ljava/lang/Object;)Z", l)?),
        Drop,
        Br(0),
        End,
        End,
        LocalGet(OUT),
        Call(instant::static_call(
            class,
            Builtin::Collections(C::Collections),
            "unmodifiableList",
            "(Ljava/util/List;)Ljava/util/List;",
            l,
        )?),
    ]);
    Ok(vec![
        PAYLOAD,
        ValType::I64,
        ValType::I64,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ])
}
