//! A timer per active monitor. Never commit a stale reading after a callback
//! stopped the monitor or replaced an observed object.
use super::*;
mod alarm;
mod counter;
mod path;
mod state;
use crate::wasm::{archive_runtime::Import, bytecode::concurrent};
pub(super) use state::{Reset, reset, threshold, unchanged};
const TIMER: Builtin = Builtin::Concurrent(concurrent::Class::Timer);
pub(super) const MAP: Builtin = Builtin::Collections(Coll::HashMap);
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const NULL: W<'static> = W::RefNull(NULL_REF);
const NAMES: &str = "[Ljavax/management/ObjectName;";
const GAUGE: u32 = 0;
const STAMP: u32 = 1;
const PRIOR: u32 = 2;
const STATUS: u32 = 3;
const LIMIT: u32 = 4;
const EXCEEDED: u32 = 5;
const ERRORS: u32 = 6;
const POSITION: u32 = 7;
fn store(class: u32, field: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: field,
    }
}
fn now<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([W::I32Const(0), W::Call(l.import(Import::SystemTime))]);
}
pub(super) fn start<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, CLOCK, 0, c);
    c.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    c.extend([W::LocalGet(0), cast(class), NULL, store(class, ROOT)]);
    let mut locals = vec![PAYLOAD];
    locals.extend(reset(class, Reset::Series, l, c)?);
    schedule(class, 3, l, c)?;
    Ok(locals)
}
pub(super) fn schedule<R: Read + Seek>(
    class: u32,
    slot: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (timer, init) = collections::constructor(class, TIMER, "(Z)V", l)?;
    c.extend([
        W::StructNewDefault(timer),
        W::LocalTee(slot),
        W::I32Const(1),
        W::Call(init),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(slot),
        store(class, CLOCK),
        W::LocalGet(slot),
        W::I32Const(0),
        W::I64Const(0),
        W::I64Const(0),
        W::LocalGet(0),
        W::LocalGet(slot),
        W::StructNew(l.builtin_instance(builtin(PollTask))),
    ]);
    field(class, PERIOD, 0, c);
    field(class, PERIOD, 0, c);
    c.push(W::Call(virtual_call(
        TIMER,
        "schedule",
        "(Ljava/util/TimerTask;JJ)V",
        l,
    )?));
    Ok(())
}
pub(super) fn stop<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, CLOCK, 0, c);
    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    field(class, CLOCK, 0, c);
    c.extend([
        W::LocalGet(0),
        cast(class),
        NULL,
        store(class, CLOCK),
        W::Call(virtual_call(TIMER, "cancel", "()V", l)?),
        W::End,
    ]);
    Ok(())
}
pub(super) fn add<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, READINGS, 0, c);
    c.extend([
        W::LocalGet(1),
        W::I32Const(0),
        W::Call(l.wrapper_factory(Primitive::Int)),
    ]);
    now(l, c);
    c.extend([NULL, W::I32Const(0), W::LocalGet(0)]);
    let counter = l.classes.load_builtin(builtin(CounterMonitor));
    l.type_test(counter, c);
    c.push(W::If(BlockType::Result(PAYLOAD)));
    field(counter, FIRST, 0, c);
    c.extend([
        W::Else,
        NULL,
        W::End,
        NULL,
        W::I32Const(0),
        W::I32Const(0),
        W::StructNew(l.builtin_instance(builtin(Reading))),
        W::Call(virtual_call(
            MAP,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::Drop,
    ]);
    Ok(())
}
pub(super) fn read<R: Read + Seek>(
    class: u32,
    named: bool,
    time: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, READINGS, 0, c);
    if named {
        c.push(W::LocalGet(1))
    } else {
        c.extend([
            W::LocalGet(0),
            W::Call(virtual_call(BASE, "getObservedObject", OBJECT, l)?),
        ]);
    }
    let row = if named { 2 } else { 1 };
    c.extend([
        W::Call(virtual_call(MAP, "get", GET, l)?),
        W::LocalTee(row),
        W::RefIsNull,
        W::If(BlockType::Empty),
        if time { W::I64Const(0) } else { NULL },
        W::Return,
        W::End,
    ]);
    let reading = l.classes.load_builtin(builtin(Reading));
    if !time && class == l.classes.load_builtin(builtin(StringMonitor)) {
        field(reading, GAUGE, row, c);
        c.push(W::RefTestNonNull(wasm_encoder::HeapType::Concrete(
            l.classes.load_builtin(Builtin::Wrapper(Primitive::Int)),
        )));
        c.extend([W::If(BlockType::Empty)]);
        c.extend(exceptions::throw_new(
            l.exception(Builtin::ClassCastException),
        ));
        c.push(W::End);
    }
    field(reading, if time { STAMP } else { GAUGE }, row, c);
    Ok(vec![PAYLOAD])
}
const OWNER: u32 = 1;
const SNAPSHOT: u32 = 2;
const NAME: u32 = 3;
const ROW: u32 = 4;
const VALUE: u32 = 5;
const INDEX: u32 = 6;
const OLD: u32 = 7;
const DELTA: u32 = 8;
const ATTR: u32 = 9;
const EVENT: u32 = 10;
const TRIGGER: u32 = 11;
const MESSAGE: u32 = 12;
const ERROR: u32 = 13;
const TEMP: u32 = 14;
const NEXT: u32 = 15;
const STEP: u32 = 16;
const AUX: u32 = 17;
const POS: u32 = 18;
const END: u32 = 19;
const PART: u32 = 20;
// Keep the protected legacy view in sync with the authoritative reading.
fn mirror_flags<R: Read + Seek>(
    base: u32,
    owner: u32,
    row: u32,
    index: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let ints = l.classes.load("[I")?;
    let reading = l.classes.load_builtin(builtin(Reading));
    field(base, FLAGS, owner, c);
    c.extend([cast(ints), W::LocalGet(index)]);
    field(reading, ERRORS, row, c);
    c.extend([
        W::ArraySet(ints),
        W::LocalGet(index),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(owner),
        cast(base),
    ]);
    field(reading, ERRORS, row, c);
    c.extend([store(base, NOTIFIED), W::End]);
    Ok(())
}
fn set_row(row: u32, key: u32, value: W<'static>, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(ROW), cast(row), value, store(row, key)]);
}
fn active(task: u32, base: u32, c: &mut Vec<W<'static>>) {
    field(base, CLOCK, OWNER, c);
    field(task, 4, 0, c);
    c.extend([
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
}
fn lookup<R: Read + Seek>(base: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    field(base, READINGS, OWNER, c);
    c.extend([
        W::LocalGet(NAME),
        W::Call(virtual_call(MAP, "get", GET, l)?),
    ]);
    Ok(())
}
pub(super) fn poll<R: Read + Seek>(
    task: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let base = l.classes.load_builtin(BASE);
    let reading = l.classes.load_builtin(builtin(Reading));
    let names = l.classes.load(NAMES)?;
    field(task, 3, 0, c);
    c.push(W::LocalSet(OWNER));
    c.extend([
        W::LocalGet(OWNER),
        W::Call(virtual_call(
            BASE,
            "getObservedObjects",
            "()[Ljavax/management/ObjectName;",
            l,
        )?),
        W::LocalSet(SNAPSHOT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(SNAPSHOT),
        cast(names),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(SNAPSHOT),
        cast(names),
        W::LocalGet(INDEX),
        W::ArrayGet(names),
        W::LocalSet(NAME),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
    ]);
    active(task, base, c);
    lookup(base, l, c)?;
    c.extend([W::LocalTee(ROW), W::RefIsNull, W::BrIf(0)]);
    field(base, ATTRIBUTE, OWNER, c);
    c.extend([
        W::LocalTee(ATTR),
        W::RefIsNull,
        W::BrIf(0),
        NULL,
        W::LocalSet(EVENT),
        NULL,
        W::LocalSet(TRIGGER),
        NULL,
        W::LocalSet(VALUE),
        W::Call(word("", l)),
        W::LocalSet(MESSAGE),
        W::I32Const(0),
        W::LocalSet(ERROR),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(c);
    path::read(task, base, l, c)?;
    c.push(W::Br(2));
    exceptions::close_catch(c);
    alarm::caught(l, c)?;
    c.push(W::End);
    active(task, base, c);
    lookup(base, l, c)?;
    c.extend([W::LocalGet(ROW), W::RefEq, W::I32Eqz, W::BrIf(0)]);
    field(base, ATTRIBUTE, OWNER, c);
    c.extend([
        W::LocalGet(ATTR),
        W::Call(l.string_equals()),
        W::I32Eqz,
        W::BrIf(0),
    ]);
    alarm::validate(reading, l, c)?;
    // Cached positions track additions and removals made by callback code.
    field(reading, POSITION, ROW, c);
    c.push(W::LocalSet(POS));
    c.extend([W::LocalGet(ERROR), W::If(BlockType::Empty)]);
    alarm::failure(reading, c);
    mirror_flags(base, OWNER, ROW, POS, l, c)?;
    c.push(W::Else);
    set_row(reading, ERRORS, W::I32Const(0), c);
    mirror_flags(base, OWNER, ROW, POS, l, c)?;
    c.extend([W::LocalGet(ROW), cast(reading)]);
    now(l, c);
    c.push(store(reading, STAMP));
    for kind in [CounterMonitor, GaugeMonitor, StringMonitor] {
        let ty = l.classes.load_builtin(builtin(kind));
        c.push(W::LocalGet(OWNER));
        l.type_test(ty, c);
        c.push(W::If(BlockType::Empty));
        if kind == CounterMonitor {
            counter::wrap(ty, reading, l, c)?;
        }
        if kind != StringMonitor {
            field(ty, DIFFERENCE, OWNER, c);
            c.push(W::If(BlockType::Empty));
            field(reading, PRIOR, ROW, c);
            c.push(W::LocalSet(OLD));
            set_row(reading, PRIOR, W::LocalGet(VALUE), c);
            c.extend([W::LocalGet(OLD), W::RefIsNull, W::BrIf(3)]);
            difference(kind, ty, reading, l, c)?;
            c.push(W::End);
        }
        set_row(reading, GAUGE, W::LocalGet(VALUE), c);
        if kind == CounterMonitor {
            counter::advance(ty, reading, l, c)?;
        } else {
            alarm::transition(kind, ty, reading, l, c)?;
        }
        c.push(W::End);
    }
    c.push(W::End);
    alarm::send(base, l, c)?;
    c.extend([W::Br(0), W::End, W::End]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        INT,
        PAYLOAD,
        ValType::I64,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        INT,
        PAYLOAD,
        ValType::I64,
        ValType::I64,
        PAYLOAD,
        INT,
        INT,
        PAYLOAD,
        INT,
    ])
}
fn difference<R: Read + Seek>(
    kind: Class,
    ty: u32,
    reading: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let long = virtual_call(Builtin::Number, "longValue", "()J", l)?;
    c.push(W::Block(BlockType::Empty));
    for p in [
        Primitive::Byte,
        Primitive::Short,
        Primitive::Int,
        Primitive::Long,
        Primitive::Float,
        Primitive::Double,
    ] {
        if kind == CounterMonitor && matches!(p, Primitive::Float | Primitive::Double) {
            continue;
        }
        let wrapper = l.classes.load_builtin(Builtin::Wrapper(p));
        c.push(W::LocalGet(VALUE));
        l.type_test(wrapper, c);
        c.push(W::If(BlockType::Empty));
        let (convert, sub) = match p {
            Primitive::Float => (
                virtual_call(Builtin::Number, "floatValue", "()F", l)?,
                W::F32Sub,
            ),
            Primitive::Double => (
                virtual_call(Builtin::Number, "doubleValue", "()D", l)?,
                W::F64Sub,
            ),
            _ => (long, W::I64Sub),
        };
        c.extend([
            W::LocalGet(VALUE),
            W::Call(convert),
            W::LocalGet(OLD),
            W::Call(convert),
            sub,
        ]);
        if kind == CounterMonitor {
            // The sign test is performed after narrowing to the sampled type.
            c.push(W::LocalTee(DELTA));
            match p {
                Primitive::Byte => c.push(W::I64Extend8S),
                Primitive::Short => c.push(W::I64Extend16S),
                Primitive::Int => c.push(W::I64Extend32S),
                _ => {}
            }
            c.extend([
                W::I64Const(0),
                W::I64LtS,
                W::If(BlockType::Result(ValType::I64)),
            ]);
            counter::restart(ty, reading, c);
            c.push(W::LocalGet(DELTA));
            field(ty, THIRD, OWNER, c);
            c.extend([
                W::Call(long),
                W::I64Add,
                W::Else,
                W::LocalGet(DELTA),
                W::End,
            ]);
        }
        if matches!(p, Primitive::Byte | Primitive::Short | Primitive::Int) {
            c.push(W::I32WrapI64);
        }
        match p {
            Primitive::Byte => c.push(W::I32Extend8S),
            Primitive::Short => c.push(W::I32Extend16S),
            _ => {}
        }
        c.extend([
            W::Call(l.wrapper_factory(p)),
            W::LocalSet(VALUE),
            W::Br(1),
            W::End,
        ]);
    }
    c.push(W::End);
    Ok(())
}
