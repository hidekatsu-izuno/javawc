//! Common TemporalQueries singleton instances and their extraction rules.

use super::*;
use crate::wasm::bytecode::Value;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Kind {
    ZoneId,
    Zone,
    Offset,
    LocalDate,
    LocalTime,
}

pub(super) fn factory<R: Read + Seek>(
    kind: Kind,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = linker.builtin_instance(QueryValue.builtin());
    let value = linker.global(Value::Ref(class));
    code.extend([
        W::GlobalGet(value),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(kind as i32),
        W::StructNew(class),
        W::GlobalSet(value),
        W::End,
        W::GlobalGet(value),
    ]);
}

pub(super) fn from<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    require_nonnull(1, "temporal", linker, code);
    for kind in [
        Kind::ZoneId,
        Kind::Zone,
        Kind::Offset,
        Kind::LocalDate,
        Kind::LocalTime,
    ] {
        field(class, 0, 0, code);
        code.extend([W::I32Const(kind as i32), W::I32Eq, W::If(BlockType::Empty)]);
        match kind {
            Kind::ZoneId => known_zone(false, linker, code)?,
            Kind::Zone => {
                known_zone(true, linker, code)?;
                offset(linker, code)?;
            }
            Kind::Offset => offset(linker, code)?,
            Kind::LocalDate | Kind::LocalTime => {
                local(matches!(kind, Kind::LocalDate), linker, code)?;
            }
        }
        code.push(W::End);
    }
    code.push(W::RefNull(NULL_REF));
    Ok(Vec::new())
}

pub(super) fn offset_time<R: Read + Seek>(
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
    let query_from = virtual_call(TEMPORAL_QUERY, "queryFrom", QUERY_FROM, linker)?;
    for (query, local) in [("localTime", 1), ("offset", 2)] {
        let factory = instant::static_call(class, Queries.builtin(), query, FACTORY, linker)?;
        code.extend([
            W::Call(factory),
            W::LocalGet(0),
            W::Call(query_from),
            W::LocalTee(local),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        let message = concat::word("Unable to obtain OffsetTime from TemporalAccessor", linker);
        throw_message(Builtin::DateTimeException, message, linker, code);
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::StructNew(linker.builtin_instance(OffsetTime.builtin())),
    ]);
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn offset_date_time<R: Read + Seek>(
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
    let query_from = virtual_call(TEMPORAL_QUERY, "queryFrom", QUERY_FROM, linker)?;
    for (query, local) in [("offset", 1), ("localDate", 2), ("localTime", 3)] {
        let factory = instant::static_call(class, Queries.builtin(), query, FACTORY, linker)?;
        code.extend([
            W::Call(factory),
            W::LocalGet(0),
            W::Call(query_from),
            W::LocalSet(local),
        ]);
        if local == 1 {
            code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
            let message = concat::word("Unable to obtain ZoneOffset from TemporalAccessor", linker);
            throw_message(Builtin::DateTimeException, message, linker, code);
            code.push(W::End);
        }
    }
    let factory = instant::static_call(
        class,
        OffsetDateTime.builtin(),
        "of",
        "(Ljava/time/LocalDate;Ljava/time/LocalTime;Ljava/time/ZoneOffset;)Ljava/time/OffsetDateTime;",
        linker,
    )?;
    let at_instant = instant::static_call(
        class,
        OffsetDateTime.builtin(),
        "ofInstant",
        "(Ljava/time/Instant;Ljava/time/ZoneId;)Ljava/time/OffsetDateTime;",
        linker,
    )?;
    let instant = instant::static_call(
        class,
        Builtin::Instant,
        "from",
        "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/Instant;",
        linker,
    )?;
    code.extend([
        W::LocalGet(2),
        W::RefIsNull,
        W::LocalGet(3),
        W::RefIsNull,
        W::I32Or,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(instant),
        W::LocalGet(1),
        W::Call(at_instant),
        W::Return,
        W::End,
        W::LocalGet(2),
        W::LocalGet(3),
        W::LocalGet(1),
        W::Call(factory),
    ]);
    Ok(vec![PAYLOAD; 3])
}

fn known_zone<R: Read + Seek>(
    fallback: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let parsed = linker.classes.load_builtin(Parsed.builtin());
    let zoned = linker.classes.load_builtin(Zoned.builtin());
    guard(parsed, code);
    if fallback {
        field(parsed, ZONE_ID, 1, code);
        code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    }
    field(parsed, ZONE_ID, 1, code);
    code.push(W::Return);
    if fallback {
        code.push(W::End);
    }
    code.push(W::End);
    guard(zoned, code);
    let zone = virtual_call(Zoned.builtin(), "getZone", GET_ZONE, linker)?;
    code.extend([W::LocalGet(1), W::Call(zone), W::Return, W::End]);
    Ok(())
}

fn offset<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let offset = linker.classes.load_builtin(ZoneOffset.builtin());
    guard(offset, code);
    code.extend([W::LocalGet(1), W::Return, W::End]);
    for builtin in [
        Zoned.builtin(),
        OffsetDateTime.builtin(),
        OffsetTime.builtin(),
    ] {
        let class = linker.classes.load_builtin(builtin);
        let getter = virtual_call(builtin, "getOffset", GET_OFFSET, linker)?;
        guard(class, code);
        code.extend([W::LocalGet(1), W::Call(getter), W::Return, W::End]);
    }
    by_field(Field::OffsetSeconds, linker, code)?;
    let factory = instant::static_call(
        0,
        ZoneOffset.builtin(),
        "ofTotalSeconds",
        "(I)Ljava/time/ZoneOffset;",
        linker,
    )?;
    code.extend([W::I32WrapI64, W::Call(factory), W::Return, W::End]);
    Ok(())
}

fn local<R: Read + Seek>(
    date: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (name, descriptor, field) = if date {
        ("toLocalDate", "()Ljava/time/LocalDate;", Field::EpochDay)
    } else {
        ("toLocalTime", "()Ljava/time/LocalTime;", Field::NanoOfDay)
    };
    let mut sources = vec![
        Builtin::LocalDateTime,
        Zoned.builtin(),
        OffsetDateTime.builtin(),
    ];
    if !date {
        sources.push(OffsetTime.builtin());
    }
    for builtin in sources {
        let class = linker.classes.load_builtin(builtin);
        let getter = virtual_call(builtin, name, descriptor, linker)?;
        guard(class, code);
        code.extend([W::LocalGet(1), W::Call(getter), W::Return, W::End]);
    }
    by_field(field, linker, code)?;
    let class = if date {
        linker.builtin_instance(Builtin::LocalDate(local_date::Class::Date))
    } else {
        linker.builtin_instance(Builtin::LocalTime)
    };
    code.extend([W::StructNew(class), W::Return, W::End]);
    Ok(())
}

fn by_field<R: Read + Seek>(
    field: Field,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let supports = virtual_call(ACCESSOR, "isSupported", SUPPORTS, linker)?;
    let get = virtual_call(ACCESSOR, "getLong", LONG, linker)?;
    code.push(W::LocalGet(1));
    chrono_field(field, linker, code);
    code.extend([W::Call(supports), W::If(BlockType::Empty), W::LocalGet(1)]);
    chrono_field(field, linker, code);
    code.push(W::Call(get));
    Ok(())
}

fn guard(class: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::If(BlockType::Empty),
    ]);
}
