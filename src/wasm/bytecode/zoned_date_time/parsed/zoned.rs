//! TemporalAccessor operations shared by zoned and offset values.
use super::*;

pub(super) fn from<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    require_nonnull(0, "temporal", linker, code);
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    exceptions::open_catch(code);
    let zone = instant::static_call(
        class,
        ZoneId.builtin(),
        "from",
        "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/ZoneId;",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::Call(zone),
        W::LocalSet(1),
        W::LocalGet(0),
    ]);
    // During an overlap the explicit instant determines which offset to use.
    chrono_field(Field::InstantSeconds, linker, code);
    code.extend([
        W::Call(virtual_call(ACCESSOR, "isSupported", SUPPORTS, linker)?),
        W::If(BlockType::Empty),
        W::LocalGet(0),
    ]);
    chrono_field(Field::InstantSeconds, linker, code);
    code.extend([
        W::Call(virtual_call(ACCESSOR, "getLong", LONG, linker)?),
        W::LocalGet(0),
    ]);
    chrono_field(Field::NanoOfSecond, linker, code);
    code.extend([
        W::Call(virtual_call(
            ACCESSOR,
            "get",
            "(Ljava/time/temporal/TemporalField;)I",
            linker,
        )?),
        W::I64ExtendI32S,
        W::Call(instant::static_call(
            class,
            Builtin::Instant,
            "ofEpochSecond",
            "(JJ)Ljava/time/Instant;",
            linker,
        )?),
        W::LocalGet(1),
        W::Call(instant::static_call(
            class,
            Zoned.builtin(),
            "ofInstant",
            AT_INSTANT,
            linker,
        )?),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(instant::static_call(
            class,
            local_date::Class::Date.builtin(),
            "from",
            "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/LocalDate;",
            linker,
        )?),
        W::LocalGet(0),
        W::Call(instant::static_call(
            class,
            Builtin::LocalTime,
            "from",
            "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/LocalTime;",
            linker,
        )?),
        W::LocalGet(1),
        W::Call(instant::static_call(
            class,
            Zoned.builtin(),
            "of",
            rules::DATE_TIME_ZONE,
            linker,
        )?),
        W::Return,
    ]);
    local_time::close_from_catch(Zoned.builtin(), linker, code)?;
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn supports_unit<R: Read + Seek>(
    owner: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let unit = linker.classes.load_builtin(Builtin::ChronoUnit);
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(unit)),
        W::If(BlockType::Empty),
        W::LocalGet(1),
    ]);
    if owner == OffsetTime {
        code.push(W::Call(virtual_call(
            Builtin::ChronoUnit,
            "isTimeBased",
            "()Z",
            linker,
        )?));
    } else {
        let forever = linker.object_constant(Builtin::ChronoUnit, "FOREVER");
        code.extend([
            W::Call(linker.initialize(forever.owner)),
            W::GlobalGet(forever.index),
            W::RefEq,
            W::I32Eqz,
        ]);
    }
    code.extend([
        W::Return,
        W::End,
        W::LocalGet(1),
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Temporal(temporal::Class::Unit),
            "isSupportedBy",
            "(Ljava/time/temporal/Temporal;)Z",
            linker,
        )?),
    ]);
    Ok(vec![])
}

pub(super) fn access<R: Read + Seek>(
    owner: Class,
    access: Access,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let date_time = matches!(owner, Zoned | OffsetDateTime | Chrono);
    if date_time && matches!(access, Access::Supports) {
        code.push(W::I32Const(1));
        return Ok(vec![]);
    }
    for special in [Field::OffsetSeconds, Field::InstantSeconds] {
        let instant = matches!(special, Field::InstantSeconds);
        if instant && !date_time {
            continue;
        }
        code.push(W::LocalGet(1));
        chrono_field(special, linker, code);
        code.extend([W::RefEq, W::If(BlockType::Empty)]);
        match access {
            Access::Supports => code.push(W::I32Const(1)),
            Access::Range => code.extend([
                W::LocalGet(1),
                W::Call(virtual_call(
                    Builtin::ChronoField,
                    "range",
                    "()Ljava/time/temporal/ValueRange;",
                    linker,
                )?),
            ]),
            Access::Long if instant && owner == Chrono => code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(
                    Chrono.builtin(),
                    "toEpochSecond",
                    TO_EPOCH,
                    linker,
                )?),
            ]),
            Access::Long if instant => field(class, SECONDS, 0, code),
            Access::Int if instant => {
                let message = concat::word(
                    "Invalid field 'InstantSeconds' for get() method, use getLong() instead",
                    linker,
                );
                throw_message(UnsupportedField.builtin(), message, linker, code);
            }
            _ => {
                code.push(W::LocalGet(0));
                if owner != ZoneOffset {
                    code.push(W::Call(virtual_call(
                        owner.builtin(),
                        "getOffset",
                        GET_OFFSET,
                        linker,
                    )?));
                }
                code.push(W::Call(virtual_call(
                    ZoneOffset.builtin(),
                    "getTotalSeconds",
                    "()I",
                    linker,
                )?));
                if matches!(access, Access::Long) {
                    code.push(W::I64ExtendI32S);
                }
            }
        }
        code.extend([W::Return, W::End]);
    }
    if owner == ZoneOffset {
        if matches!(access, Access::Supports) {
            code.push(W::I32Const(0));
        } else {
            code.push(W::Call(concat::word("Unsupported field: ", linker)));
            concat::object_string(1, linker, code)?;
            code.extend([W::Call(linker.concatenate_strings(2)), W::LocalSet(1)]);
            exceptions::throw_new_with_message(
                linker.exception(UnsupportedField.builtin()),
                W::LocalGet(1),
                code,
            );
        }
    } else {
        let (target, getter, ty) = if owner == Chrono {
            (
                ACCESSOR,
                "toLocalDateTime",
                "()Ljava/time/chrono/ChronoLocalDateTime;",
            )
        } else if date_time {
            (
                Builtin::LocalDateTime,
                "toLocalDateTime",
                "()Ljava/time/LocalDateTime;",
            )
        } else {
            (Builtin::LocalTime, "toLocalTime", "()Ljava/time/LocalTime;")
        };
        let (method, descriptor) = match access {
            Access::Supports => ("isSupported", SUPPORTS),
            Access::Range => ("range", RANGE),
            Access::Int => ("get", "(Ljava/time/temporal/TemporalField;)I"),
            Access::Long => ("getLong", LONG),
        };
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(owner.builtin(), getter, ty, linker)?),
            W::LocalGet(1),
            W::Call(virtual_call(target, method, descriptor, linker)?),
        ]);
    }
    Ok(if matches!(access, Access::Int) {
        vec![PAYLOAD]
    } else {
        vec![]
    })
}
