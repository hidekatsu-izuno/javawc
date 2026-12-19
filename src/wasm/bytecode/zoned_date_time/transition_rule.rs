//! Recurring wall-clock changes. The nine factory arguments are retained in
//! order so that rule accessors also preserve the caller's object identities.
use super::*;
use crate::wasm::bytecode::boxing::Primitive;
use W::*;
use instant::static_call;
use crate::wasm::bytecode::Code;
const E: BlockType = BlockType::Empty;
const R: BlockType = BlockType::Result(PAYLOAD);
const I: BlockType = BlockType::Result(ValType::I32);
const LOCAL: Builtin = Builtin::LocalDateTime;
const OFFSET: Builtin = ZoneOffset.builtin();
const CONVERT: &str = "(Ljava/time/LocalDateTime;Ljava/time/ZoneOffset;Ljava/time/ZoneOffset;)Ljava/time/LocalDateTime;";
pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Of,
    Read(u32),
    Convert,
    Create,
    Equals,
    Hash,
    Text,
}
impl Method {
    runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Self;
    (TransitionRule,"of","(Ljava/time/Month;ILjava/time/DayOfWeek;Ljava/time/LocalTime;ZLjava/time/zone/ZoneOffsetTransitionRule$TimeDefinition;Ljava/time/ZoneOffset;Ljava/time/ZoneOffset;Ljava/time/ZoneOffset;)Ljava/time/zone/ZoneOffsetTransitionRule;")=>Self::Of,
    (TransitionRule,"getMonth","()Ljava/time/Month;")=>Self::Read(0),
    (TransitionRule,"getDayOfMonthIndicator","()I")=>Self::Read(1),
    (TransitionRule,"getDayOfWeek","()Ljava/time/DayOfWeek;")=>Self::Read(2),
    (TransitionRule,"getLocalTime","()Ljava/time/LocalTime;")=>Self::Read(3),
    (TransitionRule,"isMidnightEndOfDay","()Z")=>Self::Read(4),
    (TransitionRule,"getTimeDefinition","()Ljava/time/zone/ZoneOffsetTransitionRule$TimeDefinition;")=>Self::Read(5),
    (TransitionRule,"getStandardOffset",GET_OFFSET)=>Self::Read(6),
    (TransitionRule,"getOffsetBefore",GET_OFFSET)=>Self::Read(7),
    (TransitionRule,"getOffsetAfter",GET_OFFSET)=>Self::Read(8),
    (TransitionRule,"createTransition","(I)Ljava/time/zone/ZoneOffsetTransition;")=>Self::Create,
    (TransitionRule,"equals","(Ljava/lang/Object;)Z")=>Self::Equals,
    (TransitionRule,"hashCode","()I")=>Self::Hash,
    (TransitionRule,"toString",GET_ID)=>Self::Text,
    (TimeDefinition,"createDateTime",CONVERT)=>Self::Convert,
    }
    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Of) {
            PUBLIC | STATIC
        } else {
            PUBLIC
        }
    }
    pub(super) fn emit<Rd: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<Rd>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        let get = |slot, c: &mut Code| field(id, slot, 0, c);
        match self {
            Self::Read(slot) => get(slot, c),
            Self::Of => {
                let release = l.classes.target_release();
                for (i, n) in [
                    (0, "month"),
                    (3, "time"),
                    (
                        5,
                        if release <= 11 {
                            "timeDefnition"
                        } else {
                            "timeDefinition"
                        },
                    ),
                    (6, "standardOffset"),
                    (7, "offsetBefore"),
                    (8, "offsetAfter"),
                ] {
                    require_nonnull(i, n, l, c);
                }
                c.extend([
                    LocalGet(1),
                    I32Const(28),
                    I32Add,
                    I32Const(59),
                    I32GtU,
                    LocalGet(1),
                    I32Eqz,
                    I32Or,
                ]);
                invalid(
                    "Day of month indicator must be between -28 and 31 inclusive excluding zero",
                    l,
                    c,
                );
                c.extend([
                    LocalGet(4),
                    LocalGet(3),
                    Call(virtual_call(Builtin::LocalTime, "toNanoOfDay", "()J", l)?),
                    I64Eqz,
                    I32Eqz,
                    I32And,
                ]);
                invalid("Time must be midnight when end of day flag is true", l, c);
                if release >= 11 {
                    c.extend([
                        LocalGet(3),
                        Call(virtual_call(Builtin::LocalTime, "getNano", "()I", l)?),
                    ]);
                    invalid("Time's nano-of-second must be zero", l, c);
                }
                c.extend((0..9).map(LocalGet));
                c.push(StructNew(l.builtin_instance(TransitionRule.builtin())));
            }
            Self::Convert => {
                // WALL is already expressed in the pre-transition offset. UTC ignores
                // the standard offset, including when the caller passes null for it.
                let ord = virtual_call(Builtin::Enum, "ordinal", "()I", l)?;
                let total = virtual_call(OFFSET, "getTotalSeconds", "()I", l)?;
                c.extend([
                    LocalGet(0),
                    Call(ord),
                    I32Const(1),
                    I32Eq,
                    If(E),
                    LocalGet(1),
                    Return,
                    End,
                    LocalGet(1),
                    LocalGet(3),
                    Call(total),
                    LocalGet(0),
                    Call(ord),
                    If(I),
                    LocalGet(2),
                    Call(total),
                    Else,
                    I32Const(0),
                    End,
                    I32Sub,
                    I64ExtendI32S,
                    Call(virtual_call(
                        LOCAL,
                        "plusSeconds",
                        "(J)Ljava/time/LocalDateTime;",
                        l,
                    )?),
                ]);
            }
            Self::Create => return create(id, l, c),
            Self::Equals => {
                c.extend([
                    LocalGet(1),
                    RefTestNonNull(HeapType::Concrete(id)),
                    I32Eqz,
                    If(E),
                    I32Const(0),
                    Return,
                    End,
                ]);
                for slot in 0..9 {
                    get(slot, c);
                    field(id, slot, 1, c);
                    c.push(match slot {
                        1 | 4 => I32Eq,
                        3 => Call(virtual_call(
                            Builtin::LocalTime,
                            "equals",
                            "(Ljava/lang/Object;)Z",
                            l,
                        )?),
                        6..=8 => Call(virtual_call(OFFSET, "equals", "(Ljava/lang/Object;)Z", l)?),
                        _ => RefEq,
                    });
                    if slot != 0 {
                        c.push(I32And);
                    }
                }
            }
            Self::Hash => {
                let ord = virtual_call(Builtin::Enum, "ordinal", "()I", l)?;
                get(3, c);
                c.push(Call(virtual_call(
                    Builtin::LocalTime,
                    "toSecondOfDay",
                    "()I",
                    l,
                )?));
                get(4, c);
                c.extend([I32Add, I32Const(15), I32Shl]);
                get(0, c);
                c.extend([Call(ord), I32Const(11), I32Shl, I32Add]);
                get(1, c);
                c.extend([I32Const(32), I32Add, I32Const(5), I32Shl, I32Add]);
                get(2, c);
                c.extend([RefIsNull, If(I), I32Const(7), Else]);
                get(2, c);
                c.extend([Call(ord), End, I32Const(2), I32Shl, I32Add]);
                get(5, c);
                c.extend([Call(ord), I32Add]);
                for slot in 6..9 {
                    get(slot, c);
                    c.extend([Call(virtual_call(OFFSET, "hashCode", "()I", l)?), I32Xor]);
                }
            }
            Self::Text => text(id, l, c)?,
        }
        Ok(vec![])
    }
}
fn invalid<Rd: Read + Seek>(message: &str, l: &mut Linker<Rd>, c: &mut Code) {
    c.push(If(E));
    throw_message(
        Builtin::IllegalArgumentException,
        concat::word(message, l),
        l,
        c,
    );
    c.push(End);
}

fn create<Rd: Read + Seek>(id: u32, l: &mut Linker<Rd>, c: &mut Code) -> Result<Vec<ValType>> {
    let get = |slot, c: &mut Code| field(id, slot, 0, c);
    let date = local_date::Class::Date.builtin();
    let month = local_date::Class::Month.builtin();
    let plus = virtual_call(date, "plusDays", "(J)Ljava/time/LocalDate;", l)?;
    let ord = virtual_call(Builtin::Enum, "ordinal", "()I", l)?;
    // Negative indicators count backwards from the end of this month.
    c.push(LocalGet(1));
    get(0, c);
    get(1, c);
    c.extend([I32Const(0), I32LtS, If(I)]);
    get(0, c);
    c.extend([
        LocalGet(1),
        I64ExtendI32S,
        Call(static_call(
            id,
            local_date::Class::Year.builtin(),
            "isLeap",
            "(J)Z",
            l,
        )?),
        Call(virtual_call(month, "length", "(Z)I", l)?),
        I32Const(1),
        I32Add,
        Else,
        I32Const(0),
        End,
    ]);
    get(1, c);
    c.extend([
        I32Add,
        Call(static_call(
            id,
            date,
            "of",
            "(ILjava/time/Month;I)Ljava/time/LocalDate;",
            l,
        )?),
        LocalSet(2),
    ]);
    // Move to the requested weekday in the direction of the indicator.
    get(2, c);
    c.extend([RefIsNull, I32Eqz, If(E), LocalGet(2)]);
    get(2, c);
    c.extend([
        Call(ord),
        LocalGet(2),
        Call(virtual_call(
            date,
            "getDayOfWeek",
            "()Ljava/time/DayOfWeek;",
            l,
        )?),
        Call(ord),
        I32Sub,
    ]);
    get(1, c);
    c.extend([
        I32Const(0),
        I32LtS,
        If(I),
        I32Const(-7),
        Else,
        I32Const(7),
        End,
        I32Add,
        I32Const(7),
        I32RemS,
        I64ExtendI32S,
        Call(plus),
        LocalSet(2),
        End,
    ]);
    get(4, c);
    c.extend([
        If(E),
        LocalGet(2),
        I64Const(1),
        Call(plus),
        LocalSet(2),
        End,
    ]);
    get(5, c);
    c.push(LocalGet(2));
    get(3, c);
    c.push(Call(static_call(
        id,
        LOCAL,
        "of",
        "(Ljava/time/LocalDate;Ljava/time/LocalTime;)Ljava/time/LocalDateTime;",
        l,
    )?));
    get(6, c);
    get(7, c);
    c.extend([
        Call(virtual_call(
            TimeDefinition.builtin(),
            "createDateTime",
            CONVERT,
            l,
        )?),
        LocalTee(2),
    ]);
    // ZoneOffsetTransition.of rejects equal offsets, but a rule can produce one.
    get(7, c);
    c.extend([
        Call(virtual_call(
            LOCAL,
            "toEpochSecond",
            "(Ljava/time/ZoneOffset;)J",
            l,
        )?),
        LocalGet(2),
    ]);
    get(7, c);
    get(8, c);
    c.push(StructNew(
        l.builtin_instance(ZoneOffsetTransition.builtin()),
    ));
    Ok(vec![PAYLOAD])
}
fn text<Rd: Read + Seek>(id: u32, l: &mut Linker<Rd>, c: &mut Code) -> Result<()> {
    let get = |slot, c: &mut Code| field(id, slot, 0, c);
    let total = virtual_call(OFFSET, "getTotalSeconds", "()I", l)?;
    let zone = virtual_call(OFFSET, "toString", GET_ID, l)?;
    let enum_name = virtual_call(Builtin::Enum, "name", GET_ID, l)?;
    let integer = static_call(
        id,
        Builtin::Wrapper(Primitive::Int),
        "toString",
        "(I)Ljava/lang/String;",
        l,
    )?;
    let lit = |s: &str, l: &mut Linker<Rd>| Call(concat::word(s, l));
    get(7, c);
    c.push(Call(total));
    get(8, c);
    c.extend([
        Call(total),
        I32LtS,
        If(R),
        lit("TransitionRule[Gap ", l),
        Else,
        lit("TransitionRule[Overlap ", l),
        End,
    ]);
    get(7, c);
    c.extend([Call(zone), lit(" to ", l)]);
    get(8, c);
    c.extend([Call(zone), lit(", ", l)]);
    get(2, c);
    c.extend([RefIsNull, If(R)]);
    let month_day = |c: &mut Code, l: &mut Linker<Rd>| {
        get(0, c);
        c.extend([Call(enum_name), lit(" ", l)]);
        get(1, c);
        c.extend([Call(integer), Call(l.concatenate_strings(3))]);
    };
    month_day(c, l);
    c.push(Else);
    get(2, c);
    c.push(Call(enum_name));
    get(1, c);
    c.extend([I32Const(0), I32LtS, If(R)]);
    get(1, c);
    c.extend([
        I32Const(-1),
        I32Eq,
        If(R),
        lit(" on or before last day of ", l),
        Else,
        lit(" on or before last day minus ", l),
        I32Const(-1),
    ]);
    get(1, c);
    c.extend([
        I32Sub,
        Call(integer),
        lit(" of ", l),
        Call(l.concatenate_strings(3)),
        End,
    ]);
    get(0, c);
    c.extend([
        Call(enum_name),
        Call(l.concatenate_strings(2)),
        Else,
        lit(" on or after ", l),
    ]);
    month_day(c, l);
    c.extend([
        Call(l.concatenate_strings(2)),
        End,
        Call(l.concatenate_strings(2)),
        End,
        lit(" at ", l),
    ]);
    get(4, c);
    c.extend([If(R), lit("24:00", l), Else]);
    get(3, c);
    c.extend([
        Call(virtual_call(Builtin::LocalTime, "toString", GET_ID, l)?),
        End,
        lit(" ", l),
    ]);
    get(5, c);
    c.extend([Call(enum_name), lit(", standard offset ", l)]);
    get(6, c);
    c.extend([Call(zone), lit("]", l), Call(l.concatenate_strings(13))]);
    Ok(())
}
