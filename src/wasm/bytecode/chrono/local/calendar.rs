//! Chronology-aware changes keep the application's date object and delegate
//! calendar arithmetic to it. Only the wall-clock component uses ISO units.
use super::*;
use crate::wasm::bytecode::{
    concat,
    local_time::{DAY, NANO, floor_div, floor_mod},
    temporal,
};

const DATE_PART: u32 = 3;
const TIME_PART: u32 = 4;
const TEMP: u32 = 5;
const DAYS: u32 = 6;
const NANOS: u32 = 7;
const DIVISOR: u32 = 8;
const SCALE: u32 = 9;
const ORIGINAL: u32 = 10;

pub(super) fn emit<R: Read + Seek>(
    owner: Builtin,
    method: Method,
    linker: &mut Linker<R>,
) -> Result<Body> {
    let mut code = Vec::new();
    let mut locals = vec![];
    let field_change = matches!(method, Method::With(_));
    let name = match method {
        Method::With(_) => "with",
        Method::Plus(true, _) => "minus",
        _ => "plus",
    };
    let descriptor = match (owner, field_change) {
        (CHRONO_DATE, true) => CHRONO_DATE_WITH,
        (CHRONO_DATE, false) => CHRONO_DATE_ADD,
        (STAMP, true) => STAMP_WITH,
        (STAMP, false) => STAMP_ADD,
        (_, true) => CHRONO_DATE_TIME_WITH,
        (_, false) => CHRONO_DATE_TIME_ADD,
    };
    if matches!(method, Method::Plus(_, true) | Method::With(true)) {
        // The bridge can call the package-private implementation from its own class.
        let caller = linker.classes.load_builtin(owner);
        let method = crate::java::classfile::MethodRef {
            class: owner.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        };
        let target = linker
            .virtual_call(caller, &method, owner.is_interface())?
            .0;
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(target),
        ]);
    } else {
        locals.extend([PAYLOAD; 3]);
        let api = if owner == STAMP {
            ChronoLocalDateTime
        } else {
            owner
        };
        let implementation = if api == CHRONO_DATE {
            CHRONO_DATE
        } else {
            STAMP
        };
        let chronology = virtual_call(
            api,
            "getChronology",
            "()Ljava/time/chrono/Chronology;",
            linker,
        )?;
        if matches!(method, Method::Plus(true, _)) {
            code.extend([W::LocalGet(0), W::Call(chronology)]);
            let plus = virtual_call(api, "plus", descriptor, linker)?;
            temporal::subtract_unit(plus, &mut code);
        } else {
            let selector = method.selector();
            let ty = linker.classes.load_builtin(if field_change {
                Builtin::ChronoField
            } else {
                Builtin::ChronoUnit
            });
            code.extend([
                W::LocalGet(selector),
                W::RefTestNonNull(HeapType::Concrete(ty)),
                W::If(BlockType::Empty),
            ]);
            if owner == STAMP {
                let class = linker.classes.load_builtin(STAMP);
                field(class, 0, 0, &mut code);
                code.push(W::LocalSet(DATE_PART));
                field(class, 1, 0, &mut code);
                code.push(W::LocalSet(TIME_PART));
                if field_change {
                    change_field(linker, &mut code)?;
                } else {
                    locals.extend([ValType::I64; 5]);
                    add(ty, linker, &mut code)?;
                }
                finish(class, linker, &mut code)?;
            } else {
                // ChronoLocalDate defaults only accept application fields and units.
                let label = if field_change {
                    "Unsupported field: "
                } else {
                    "Unsupported unit: "
                };
                code.push(W::Call(concat::word(label, linker)));
                concat::object_string(selector, linker, &mut code)?;
                code.extend([W::Call(linker.concatenate_strings(2)), W::LocalSet(TEMP)]);
                throw_new_with_message(
                    linker.exception(zoned_date_time::Class::UnsupportedField.builtin()),
                    W::LocalGet(TEMP),
                    &mut code,
                );
            }
            code.extend([W::End, W::LocalGet(0), W::Call(chronology)]);
            nonnull(selector, linker, &mut code);
            custom(method, selector, linker, &mut code)?;
        }
        zoned_date_time::validate_chronology(api, implementation, TEMP, linker, &mut code)?;
    }
    code.push(W::End);
    Ok(Body::new(locals, code))
}

fn change_field<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::ChronoField,
            "isTimeBased",
            "()Z",
            linker,
        )?),
        W::If(BlockType::Empty),
    ]);
    for (slot, owner, desc) in [
        (TIME_PART, LocalTime, TIME_WITH),
        (DATE_PART, CHRONO_DATE, CHRONO_DATE_WITH),
    ] {
        let set = virtual_call(owner, "with", desc, linker)?;
        code.extend([
            W::LocalGet(slot),
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(set),
            W::LocalSet(slot),
        ]);
        code.push(if slot == TIME_PART { W::Else } else { W::End });
    }
    Ok(())
}

fn add<R: Read + Seek>(
    unit_ty: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use abi::Unit;
    let add = virtual_call(CHRONO_DATE, "plus", CHRONO_DATE_ADD, linker)?;
    let day = linker.object_constant(Builtin::ChronoUnit, "DAYS");
    field(unit_ty, 1, 2, code);
    code.extend([
        W::I32Const(Unit::Days as i32),
        W::I32GeU,
        W::If(BlockType::Empty),
        W::LocalGet(DATE_PART),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(add),
        W::LocalSet(DATE_PART),
        W::Else,
    ]);
    // Split before scaling so even Long.MIN_VALUE can be converted safely.
    // The JDK divides half-days into blocks of 256 before adding the remainder.
    for unit in [
        Unit::Nanos,
        Unit::Micros,
        Unit::Millis,
        Unit::Seconds,
        Unit::Minutes,
        Unit::Hours,
        Unit::HalfDays,
    ] {
        let (seconds, nanos) = unit.duration();
        let scale = seconds * NANO + i64::from(nanos);
        let divisor = if unit == Unit::HalfDays {
            256
        } else {
            DAY / scale
        };
        field(unit_ty, 1, 2, code);
        code.extend([
            W::I32Const(unit as i32),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::I64Const(divisor),
            W::LocalSet(DIVISOR),
            W::I64Const(scale),
            W::LocalSet(SCALE),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(1),
        W::LocalGet(DIVISOR),
        W::I64DivS,
        W::LocalSet(DAYS),
        W::LocalGet(1),
        W::LocalGet(DIVISOR),
        W::I64RemS,
        W::LocalGet(SCALE),
        W::I64Mul,
        W::LocalSet(NANOS),
    ]);
    // The split units call date.plus first, even for a zero whole-day part.
    for unit in [Unit::Micros, Unit::Millis, Unit::HalfDays] {
        field(unit_ty, 1, 2, code);
        code.extend([W::I32Const(unit as i32), W::I32Eq]);
        if unit != Unit::Micros {
            code.push(W::I32Or);
        }
    }
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(DATE_PART),
        W::LocalGet(DAYS),
        W::Call(linker.initialize(day.owner)),
        W::GlobalGet(day.index),
        W::Call(add),
        W::LocalSet(DATE_PART),
        W::I64Const(0),
        W::LocalSet(DAYS),
        W::End,
    ]);
    code.extend([
        W::LocalGet(DAYS),
        W::LocalGet(NANOS),
        W::I64Or,
        W::I64Eqz,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TIME_PART),
        W::Call(virtual_call(LocalTime, "toNanoOfDay", "()J", linker)?),
        W::LocalTee(ORIGINAL),
        W::LocalGet(NANOS),
        W::I64Add,
        W::LocalSet(NANOS),
        W::LocalGet(DATE_PART),
        W::LocalGet(DAYS),
    ]);
    floor_div(NANOS, DAY, code);
    code.extend([
        W::I64Add,
        W::Call(linker.initialize(day.owner)),
        W::GlobalGet(day.index),
        W::Call(add),
        W::LocalSet(DATE_PART),
    ]);
    floor_mod(NANOS, DAY, code);
    code.extend([
        W::LocalTee(NANOS),
        W::LocalGet(ORIGINAL),
        W::I64Ne,
        W::If(BlockType::Empty),
        W::LocalGet(NANOS),
        W::Call(static_call(
            0,
            LocalTime,
            "ofNanoOfDay",
            "(J)Ljava/time/LocalTime;",
            linker,
        )?),
        W::LocalSet(TIME_PART),
        W::End,
        W::End,
        W::End,
    ]);
    Ok(())
}

fn finish<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, 0, 0, code);
    code.extend([W::LocalGet(DATE_PART), W::RefEq]);
    field(class, 1, 0, code);
    code.extend([
        W::LocalGet(TIME_PART),
        W::RefEq,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    field(class, 0, 0, code);
    code.extend([
        W::Call(virtual_call(
            CHRONO_DATE,
            "getChronology",
            "()Ljava/time/chrono/Chronology;",
            linker,
        )?),
        W::LocalGet(DATE_PART),
    ]);
    zoned_date_time::validate_chronology(CHRONO_DATE, CHRONO_DATE, TEMP, linker, code)?;
    code.extend([W::LocalGet(TIME_PART), W::StructNew(class), W::Return]);
    Ok(())
}

// ChronoLocalDateTimeImpl converts the endpoint through its own chronology
// before asking a user unit to measure it or choosing the date/time path.
pub(super) fn until<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Body> {
    use crate::wasm::bytecode::{language, local_time};
    let class = linker.classes.load_builtin(STAMP);
    let unit = linker.classes.load_builtin(Builtin::ChronoUnit);
    let mut code = vec![];
    local_time::require(1, "endExclusive", linker, &mut code);
    let chronology = virtual_call(
        ChronoLocalDateTime,
        "getChronology",
        "()Ljava/time/chrono/Chronology;",
        linker,
    )?;
    let convert = virtual_call(
        zoned_date_time::Class::Chronology.builtin(),
        "localDateTime",
        "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/chrono/ChronoLocalDateTime;",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::Call(chronology),
        W::LocalGet(1),
        W::Call(convert),
        W::LocalSet(1),
    ]);
    local_time::require(2, "unit", linker, &mut code);
    code.extend([
        W::LocalGet(2),
        W::RefTestNonNull(HeapType::Concrete(unit)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(virtual_call(UNIT, "between", BETWEEN, linker)?),
        W::Return,
        W::End,
    ]);
    let time = virtual_call(ChronoLocalDateTime, "toLocalTime", local_time::TIME, linker)?;
    let math = Builtin::Language(language::Class::Math);
    let mul = static_call(class, math, "multiplyExact", "(JJ)J", linker)?;
    let add = static_call(class, math, "addExact", "(JJ)J", linker)?;
    let epoch = linker.object_constant(Builtin::ChronoField, "EPOCH_DAY");
    let get = virtual_call(super::super::ACCESSOR, "getLong", GET_LONG, linker)?;
    // The time difference is truncated separately, even across midnight.
    code.extend([
        W::LocalGet(2),
        W::Call(virtual_call(UNIT, "isTimeBased", "()Z", linker)?),
        W::If(BlockType::Empty),
        W::Call(linker.initialize(epoch.owner)),
        W::LocalGet(1),
        W::GlobalGet(epoch.index),
        W::Call(get),
    ]);
    field(class, 0, 0, &mut code);
    code.extend([W::GlobalGet(epoch.index), W::Call(get), W::I64Sub]);
    for kind in [
        abi::Unit::Nanos,
        abi::Unit::Micros,
        abi::Unit::Millis,
        abi::Unit::Seconds,
        abi::Unit::Minutes,
        abi::Unit::Hours,
        abi::Unit::HalfDays,
    ] {
        let (seconds, nanos) = kind.duration();
        field(unit, 1, 2, &mut code);
        code.extend([
            W::I32Const(kind as i32),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::I64Const(DAY / (seconds * NANO + i64::from(nanos))),
            W::LocalSet(3),
            W::End,
        ]);
    }
    code.extend([W::LocalGet(3), W::Call(mul)]);
    field(class, 1, 0, &mut code);
    code.extend([
        W::LocalGet(1),
        W::Call(time),
        W::LocalGet(2),
        W::Call(virtual_call(LocalTime, "until", UNTIL, linker)?),
        W::Call(add),
        W::Return,
        W::End,
    ]);
    // Compare the local times independently of which date comes first.
    let date = virtual_call(
        ChronoLocalDateTime,
        "toLocalDate",
        "()Ljava/time/chrono/ChronoLocalDate;",
        linker,
    )?;
    let days = linker.object_constant(Builtin::ChronoUnit, "DAYS");
    code.extend([
        W::LocalGet(1),
        W::Call(date),
        W::LocalSet(4),
        W::LocalGet(1),
        W::Call(time),
    ]);
    field(class, 1, 0, &mut code);
    code.extend([
        W::Call(virtual_call(
            LocalTime,
            "isBefore",
            "(Ljava/time/LocalTime;)Z",
            linker,
        )?),
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::I64Const(1),
        W::Call(linker.initialize(days.owner)),
        W::GlobalGet(days.index),
        W::Call(virtual_call(CHRONO_DATE, "minus", CHRONO_DATE_ADD, linker)?),
        W::LocalSet(4),
        W::End,
    ]);
    field(class, 0, 0, &mut code);
    code.extend([
        W::LocalGet(4),
        W::LocalGet(2),
        W::Call(virtual_call(CHRONO_DATE, "until", UNTIL, linker)?),
        W::End,
    ]);
    Ok(Body::new([ValType::I64, PAYLOAD], code))
}
