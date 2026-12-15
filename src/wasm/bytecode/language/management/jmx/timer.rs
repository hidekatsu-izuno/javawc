//! JMX notifications share java.util.Timer's guest scheduler. An entry
//! survives stop/start, while each scheduled alarm represents one firing.
use super::{Class, Class::*, builtin, notifications};
use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::Import,
        bytecode::{
            boxing::Primitive,
            collections::{self, Class as Coll},
            concat::word,
            concurrent,
            documents::{cast, field, virtual_call},
            exceptions::{self, Builtin, PAYLOAD},
            instant::static_call,
            link::{Linker, NULL_REF},
        },
    },
};
use anyhow::{Context, Result};
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
const INT: ValType = ValType::I32;
const LONG: ValType = ValType::I64;
const NULL: W<'static> = W::RefNull(NULL_REF);
const TIMER: Builtin = builtin(Timer);
const ENTRY: Builtin = builtin(TimerEntry);
const ALARM: Builtin = builtin(TimerAlarm);
const CLOCK: Builtin = Builtin::Concurrent(concurrent::Class::Timer);
const TASK: Builtin = Builtin::Concurrent(concurrent::Class::TimerTask);
const MAP: Builtin = Builtin::Collections(Coll::LinkedHashMap);
const VECTOR: Builtin = Builtin::Collections(Coll::Vector);
const SET: Builtin = Builtin::Collections(Coll::TreeSet);
const NOTE: Builtin = builtin(TimerNotification);
const INIT: &str = "(Ljava/lang/String;Ljava/lang/Object;JJLjava/lang/String;Ljava/lang/Integer;)V";
const ADD: &str =
    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Object;Ljava/util/Date;)Ljava/lang/Integer;";
const PERIODIC: &str =
    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Object;Ljava/util/Date;J)Ljava/lang/Integer;";
const FINITE: &str =
    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Object;Ljava/util/Date;JJ)Ljava/lang/Integer;";
const FULL: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Object;Ljava/util/Date;JJZ)Ljava/lang/Integer;";
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const ALL: &str = "()Ljava/util/Vector;";
const BY_TYPE: &str = "(Ljava/lang/String;)Ljava/util/Vector;";
// NotificationBroadcasterSupport owns fields 0..3.
pub(super) const FIELDS: &[ValType] = &[PAYLOAD, INT, LONG, INT, PAYLOAD];
const TABLE: u32 = 3;
const COUNTER: u32 = 4;
const SEQUENCE: u32 = 5;
const PAST: u32 = 6;
const SCHEDULER: u32 = 7;
pub(super) const ENTRY_FIELDS: &[ValType] = &[
    PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, LONG, LONG, LONG, INT, PAYLOAD,
];
const ID: u32 = 0;
const TYPE: u32 = 1;
const MESSAGE: u32 = 2;
const DATA: u32 = 3;
const DATE: u32 = 4;
const PERIOD: u32 = 5;
const LEFT: u32 = 6;
const FIXED: u32 = 7;
const JOB: u32 = 8;
const EXTRA: u32 = notifications::SERIAL_SOURCE + 1;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    New,
    NewNote,
    NoteId,
    Pre,
    Deregister,
    Post,
    Start,
    ScheduleRemaining,
    Stop,
    Active,
    Past,
    SetPast,
    Add(u32),
    Read(u32),
    Size(bool),
    Ids(bool),
    Remove,
    RemoveMany(bool),
    Info,
    Fire,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (TimerNotification,"<init>",INIT)=>Self::NewNote,
        (TimerNotification,"getNotificationID","()Ljava/lang/Integer;")=>Self::NoteId,
        (Timer,"<init>","()V")=>Self::New,
        (Timer,"preRegister","(Ljavax/management/MBeanServer;Ljavax/management/ObjectName;)Ljavax/management/ObjectName;")=>Self::Pre,
        (Timer,"postRegister","(Ljava/lang/Boolean;)V")=>Self::Post,
        (Timer,"preDeregister","()V")=>Self::Deregister,
        (Timer,"postDeregister","()V")=>Self::Post,
        (Timer,"getNotificationInfo","()[Ljavax/management/MBeanNotificationInfo;")=>Self::Info,
        (TimerAlarm,"run","()V")=>Self::Fire,
        (Timer | TimerMBean,"start","()V")=>Self::Start,
        (Timer | TimerMBean,"stop","()V")=>Self::Stop,
        (Timer | TimerMBean,"isActive","()Z")=>Self::Active,
        (Timer | TimerMBean,"getSendPastNotifications","()Z")=>Self::Past,
        (Timer | TimerMBean,"setSendPastNotifications","(Z)V")=>Self::SetPast,
        (Timer | TimerMBean,"addNotification",ADD|PERIODIC|FINITE|FULL)=>Self::Add(match descriptor{ADD=>4,PERIODIC=>5,FINITE=>6,_=>7}),
        (Timer | TimerMBean,"getNotificationType","(Ljava/lang/Integer;)Ljava/lang/String;")=>Self::Read(TYPE),
        (Timer | TimerMBean,"getNotificationMessage","(Ljava/lang/Integer;)Ljava/lang/String;")=>Self::Read(MESSAGE),
        (Timer | TimerMBean,"getNotificationUserData","(Ljava/lang/Integer;)Ljava/lang/Object;")=>Self::Read(DATA),
        (Timer | TimerMBean,"getDate","(Ljava/lang/Integer;)Ljava/util/Date;")=>Self::Read(DATE),
        (Timer | TimerMBean,"getPeriod","(Ljava/lang/Integer;)Ljava/lang/Long;")=>Self::Read(PERIOD),
        (Timer | TimerMBean,"getNbOccurences","(Ljava/lang/Integer;)Ljava/lang/Long;")=>Self::Read(LEFT),
        (Timer | TimerMBean,"getFixedRate","(Ljava/lang/Integer;)Ljava/lang/Boolean;")=>Self::Read(FIXED),
        (Timer | TimerMBean,"getNbNotifications","()I")=>Self::Size(false),
        (Timer | TimerMBean,"isEmpty","()Z")=>Self::Size(true),
        (Timer | TimerMBean,"getAllNotificationIDs",ALL)=>Self::Ids(false),
        (Timer | TimerMBean,"getNotificationIDs",BY_TYPE)=>Self::Ids(true),
        (Timer | TimerMBean,"removeNotification","(Ljava/lang/Integer;)V")=>Self::Remove,
        (Timer | TimerMBean,"removeNotifications","(Ljava/lang/String;)V")=>Self::RemoveMany(true),
        (Timer | TimerMBean,"removeAllNotifications","()V")=>Self::RemoveMany(false),
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Start
            | Self::Stop
            | Self::Info
            | Self::Add(_)
            | Self::Read(_)
            | Self::Size(_)
            | Self::Ids(_)
            | Self::Remove
            | Self::RemoveMany(_) => crate::java::classfile::SYNCHRONIZED,
            _ => 0,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::NewNote | Self::New => {
                let (parent, desc, n) = if matches!(self, Self::NewNote) {
                    (
                        builtin(Notification),
                        "(Ljava/lang/String;Ljava/lang/Object;JJLjava/lang/String;)V",
                        5,
                    )
                } else {
                    (builtin(NotificationSupport), "()V", 0)
                };
                let base = l.classes.load_builtin(parent);
                let init = l
                    .construct(
                        class,
                        &MethodRef {
                            class: parent.name().into(),
                            name: "<init>".into(),
                            descriptor: desc.into(),
                        },
                        base,
                        class,
                    )?
                    .context("JMX timer parent constructor")?;
                c.extend((0..=n).map(W::LocalGet));
                c.push(W::Call(init));
                if n != 0 {
                    set(class, EXTRA, 0, W::LocalGet(6), c);
                } else {
                    new(class, MAP, 1, l, c)?;
                    set(class, TABLE, 0, W::LocalGet(1), c);
                    return Ok(vec![PAYLOAD]);
                }
            }
            Self::NoteId => field(class, EXTRA, 0, c),
            Self::Pre => c.push(W::LocalGet(2)),
            Self::Deregister => c.extend([W::LocalGet(0), call(TIMER, "stop", "()V", l)?]),
            Self::Post => (),
            Self::Active => {
                field(class, SCHEDULER, 0, c);
                c.extend([W::RefIsNull, W::I32Eqz]);
            }
            Self::Past => field(class, PAST, 0, c),
            Self::SetPast => set(class, PAST, 0, W::LocalGet(1), c),
            Self::Size(empty) => {
                field(class, TABLE, 0, c);
                c.push(call(MAP, "size", "()I", l)?);
                if empty {
                    c.push(W::I32Eqz);
                }
            }
            Self::Add(n) => return add(class, n, l, c),
            Self::Read(slot) => return read(class, slot, l, c),
            Self::Remove => {
                field(class, TABLE, 0, c);
                c.extend([
                    W::LocalGet(1),
                    call(MAP, "remove", GET, l)?,
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                missing(false, l, c);
                c.push(W::End);
                let entry = l.classes.load_builtin(ENTRY);
                field(entry, JOB, 2, c);
                c.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    call(TASK, "cancel", "()Z", l)?,
                    W::Drop,
                    W::End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Stop => {
                field(class, SCHEDULER, 0, c);
                c.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    call(CLOCK, "cancel", "()V", l)?,
                ]);
                set(class, SCHEDULER, 0, NULL, c);
                c.push(W::End);
                return Ok(vec![PAYLOAD]);
            }
            Self::Fire => return fire(class, l, c),
            _ => return visit(self, class, l, c),
        }
        Ok(vec![])
    }
}
fn call<R: Read + Seek>(
    owner: Builtin,
    name: &str,
    desc: &str,
    l: &mut Linker<R>,
) -> Result<W<'static>> {
    Ok(W::Call(virtual_call(owner, name, desc, l)?))
}
fn set(class: u32, slot: u32, local: u32, value: W<'static>, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(local), cast(class), value, store(class, slot)]);
}
fn store(class: u32, slot: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: slot,
    }
}
fn new<R: Read + Seek>(
    class: u32,
    owner: Builtin,
    local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, init) = collections::constructor(class, owner, "()V", l)?;
    c.extend([W::StructNewDefault(ty), W::LocalTee(local), W::Call(init)]);
    Ok(())
}
fn missing<R: Read + Seek>(many: bool, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let text = if many {
        "Timer notifications to remove not in the list of notifications"
    } else {
        "Timer notification to remove not in the list of notifications"
    };
    exceptions::throw_new_with_message(
        l.exception(builtin(InstanceNotFound)),
        W::Call(word(text, l)),
        c,
    );
}
fn now<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([W::I32Const(0), W::Call(l.import(Import::SystemTime))]);
}

fn add<R: Read + Seek>(
    class: u32,
    n: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if n < 7 {
        c.extend((0..=n).map(W::LocalGet));
        for _ in n..6 {
            c.push(W::I64Const(0));
        }
        c.extend([W::I32Const(0), call(TIMER, "addNotification", FULL, l)?]);
        return Ok(vec![]);
    }
    let invalid = l.exception(Builtin::IllegalArgumentException);
    c.extend([W::LocalGet(4), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        invalid,
        W::Call(word("Timer notification date cannot be null.", l)),
        c,
    );
    c.extend([
        W::End,
        W::LocalGet(5),
        W::LocalGet(6),
        W::I64Or,
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        invalid,
        W::Call(word("Negative values for the periodicity", l)),
        c,
    );
    c.push(W::End);
    now(l, c);
    c.extend([
        W::LocalSet(8),
        W::LocalGet(4),
        call(Builtin::Date, "getTime", "()J", l)?,
        W::LocalTee(9),
        W::LocalGet(8),
        W::I64LtS,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::LocalGet(8),
        W::LocalTee(9),
        call(Builtin::Date, "setTime", "(J)V", l)?,
        W::End,
        W::LocalGet(0),
        cast(class),
    ]);
    field(class, COUNTER, 0, c);
    c.extend([W::I32Const(1), W::I32Add, store(class, COUNTER)]);
    field(class, COUNTER, 0, c);
    c.extend([
        W::Call(static_call(
            class,
            Builtin::Wrapper(Primitive::Int),
            "valueOf",
            "(I)Ljava/lang/Integer;",
            l,
        )?),
        W::LocalTee(10),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::LocalGet(9),
        W::LocalGet(5),
        W::LocalGet(6),
        W::LocalGet(7),
        NULL,
        W::StructNew(l.builtin_instance(ENTRY)),
        W::LocalSet(11),
    ]);
    field(class, TABLE, 0, c);
    c.extend([
        W::LocalGet(10),
        W::LocalGet(11),
        call(
            MAP,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?,
        W::Drop,
    ]);
    schedule(0, 11, 12, 8, false, l, c)?;
    c.push(W::LocalGet(10));
    Ok(vec![LONG, LONG, PAYLOAD, PAYLOAD, PAYLOAD])
}

fn read<R: Read + Seek>(
    class: u32,
    slot: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let entry = l.classes.load_builtin(ENTRY);
    field(class, TABLE, 0, c);
    c.extend([
        W::LocalGet(1),
        call(MAP, "get", GET, l)?,
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        NULL,
        W::Return,
        W::End,
    ]);
    if slot == DATE {
        let (ty, init) = collections::constructor(class, Builtin::Date, "(J)V", l)?;
        c.extend([W::StructNewDefault(ty), W::LocalTee(3)]);
        field(entry, DATE, 2, c);
        c.extend([W::Call(init), W::LocalGet(3)]);
        return Ok(vec![PAYLOAD; 2]);
    }
    field(entry, slot, 2, c);
    if matches!(slot, PERIOD | LEFT | FIXED) {
        let (kind, desc) = if slot == FIXED {
            (Primitive::Boolean, "(Z)Ljava/lang/Boolean;")
        } else {
            (Primitive::Long, "(J)Ljava/lang/Long;")
        };
        c.push(W::Call(static_call(
            class,
            Builtin::Wrapper(kind),
            "valueOf",
            desc,
            l,
        )?));
    }
    Ok(vec![PAYLOAD])
}

fn visit<R: Read + Seek>(
    op: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Snapshot the IDs: callbacks may remove entries or stop the timer.
    let filtered = matches!(op, Method::Ids(true) | Method::RemoveMany(true));
    let base = 1 + u32::from(filtered);
    let (ids, index, result, id, row, tmp, time) = (
        base,
        base + 1,
        base + 2,
        base + 3,
        base + 4,
        base + 5,
        base + 6,
    );
    let entry = l.classes.load_builtin(ENTRY);
    if matches!(op, Method::Start) {
        field(class, SCHEDULER, 0, c);
        c.extend([
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
        now(l, c);
        c.push(W::LocalSet(time));
    }
    if matches!(op, Method::RemoveMany(true)) {
        c.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            call(TIMER, "getNotificationIDs", BY_TYPE, l)?,
            W::LocalTee(ids),
            call(VECTOR, "isEmpty", "()Z", l)?,
            W::If(BlockType::Empty),
        ]);
        missing(true, l, c);
        c.push(W::End);
    } else {
        let (vec, init) = collections::constructor(class, VECTOR, "(Ljava/util/Collection;)V", l)?;
        c.extend([W::StructNewDefault(vec), W::LocalTee(ids)]);
        field(class, TABLE, 0, c);
        c.extend([call(MAP, "keySet", "()Ljava/util/Set;", l)?, W::Call(init)]);
    }
    let locals = vec![PAYLOAD, INT, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, LONG, LONG];
    match op {
        Method::Ids(false) => {
            c.push(W::LocalGet(ids));
            return Ok(locals);
        }
        Method::Info => new(class, SET, result, l, c)?,
        Method::Ids(true) => new(class, VECTOR, result, l, c)?,
        _ => (),
    }
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(ids),
        call(VECTOR, "size", "()I", l)?,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(ids),
        W::LocalGet(index),
        call(VECTOR, "get", "(I)Ljava/lang/Object;", l)?,
        W::LocalSet(id),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
    ]);
    if matches!(op, Method::RemoveMany(_)) {
        c.extend([
            W::LocalGet(0),
            W::LocalGet(id),
            call(TIMER, "removeNotification", "(Ljava/lang/Integer;)V", l)?,
        ]);
    } else {
        field(class, TABLE, 0, c);
        c.extend([
            W::LocalGet(id),
            call(MAP, "get", GET, l)?,
            W::LocalTee(row),
            W::RefIsNull,
            W::BrIf(0),
        ]);
        match op {
            Method::Ids(true) => {
                field(entry, TYPE, row, c);
                c.extend([
                    W::LocalTee(tmp),
                    W::RefIsNull,
                    W::If(BlockType::Result(INT)),
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::Else,
                    W::LocalGet(tmp),
                    W::LocalGet(1),
                    call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", l)?,
                    W::End,
                    W::If(BlockType::Empty),
                    W::LocalGet(result),
                    W::LocalGet(id),
                    call(VECTOR, "add", "(Ljava/lang/Object;)Z", l)?,
                    W::Drop,
                    W::End,
                ]);
            }
            Method::Info => {
                c.push(W::LocalGet(result));
                field(entry, TYPE, row, c);
                c.extend([call(SET, "add", "(Ljava/lang/Object;)Z", l)?, W::Drop]);
            }
            Method::Start => {
                c.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
                field(entry, DATE, row, c);
                c.extend([W::LocalGet(time), W::I64GeS, W::BrIf(1)]);
                field(class, PAST, 0, c);
                c.push(W::If(BlockType::Empty));
                notify(class, 0, row, tmp, l, c)?;
                c.push(W::End);
                advance(0, row, 2, l, c)?;
                c.extend([W::Br(0), W::End, W::End]);
            }
            Method::ScheduleRemaining => schedule(0, row, tmp, time + 1, false, l, c)?,
            _ => unreachable!(),
        }
    }
    c.extend([W::Br(0), W::End, W::End]);
    match op {
        Method::Start => {
            // The timer remains inactive while past notifications are
            // delivered. Listeners may have registered more notifications.
            new(class, CLOCK, tmp, l, c)?;
            set(class, SCHEDULER, 0, W::LocalGet(tmp), c);
            c.extend([W::I32Const(0), W::LocalSet(index)]);
            return visit(Method::ScheduleRemaining, class, l, c);
        }
        Method::RemoveMany(false) => set(class, COUNTER, 0, W::I32Const(0), c),
        Method::Ids(true) => c.push(W::LocalGet(result)),
        Method::Info => {
            let (ty, init) = collections::constructor(
                class,
                builtin(NotificationInfo),
                "([Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
                l,
            )?;
            let strings = l.classes.load("[Ljava/lang/String;")?;
            c.extend([
                W::StructNewDefault(ty),
                W::LocalTee(tmp),
                W::LocalGet(result),
                W::I32Const(0),
                W::ArrayNewDefault(strings),
                call(
                    SET,
                    "toArray",
                    "([Ljava/lang/Object;)[Ljava/lang/Object;",
                    l,
                )?,
                W::Call(word("javax.management.timer.TimerNotification", l)),
                W::Call(word("Notification sent by Timer MBean", l)),
                W::Call(init),
                W::LocalGet(tmp),
                W::ArrayNewFixed {
                    array_type_index: l
                        .classes
                        .load("[Ljavax/management/MBeanNotificationInfo;")?,
                    array_size: 1,
                },
            ]);
        }
        _ => (),
    }
    Ok(locals)
}

fn notify<R: Read + Seek>(
    class: u32,
    owner: u32,
    row: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let timer = l.classes.load_builtin(TIMER);
    let entry = l.classes.load_builtin(ENTRY);
    let (ty, init) = collections::constructor(class, NOTE, INIT, l)?;
    c.extend([W::LocalGet(owner), cast(timer)]);
    field(timer, SEQUENCE, owner, c);
    c.extend([
        W::I64Const(1),
        W::I64Add,
        store(timer, SEQUENCE),
        W::StructNewDefault(ty),
        W::LocalTee(tmp),
    ]);
    field(entry, TYPE, row, c);
    c.push(W::LocalGet(owner));
    field(timer, SEQUENCE, owner, c);
    for slot in [DATE, MESSAGE, ID] {
        field(entry, slot, row, c);
    }
    c.extend([W::Call(init), W::LocalGet(tmp)]);
    field(entry, DATA, row, c);
    c.extend([
        call(
            builtin(Notification),
            "setUserData",
            "(Ljava/lang/Object;)V",
            l,
        )?,
        W::LocalGet(owner),
        W::LocalGet(tmp),
        call(
            builtin(NotificationSupport),
            "sendNotification",
            "(Ljavax/management/Notification;)V",
            l,
        )?,
    ]);
    Ok(())
}

// A listener may remove the entry and reuse its ID before returning.
fn advance<R: Read + Seek>(
    owner: u32,
    row: u32,
    exit: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let timer = l.classes.load_builtin(TIMER);
    let entry = l.classes.load_builtin(ENTRY);
    field(timer, TABLE, owner, c);
    field(entry, ID, row, c);
    c.extend([
        call(MAP, "get", GET, l)?,
        W::LocalGet(row),
        W::RefEq,
        W::I32Eqz,
        W::BrIf(exit),
    ]);
    field(entry, PERIOD, row, c);
    c.push(W::I64Eqz);
    field(entry, LEFT, row, c);
    c.extend([W::I64Const(1), W::I64Eq, W::I32Or, W::If(BlockType::Empty)]);
    field(timer, TABLE, owner, c);
    field(entry, ID, row, c);
    c.extend([
        call(MAP, "remove", GET, l)?,
        W::Drop,
        W::Br(exit + 1),
        W::End,
    ]);
    field(entry, LEFT, row, c);
    c.extend([
        W::I64Eqz,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(row),
        cast(entry),
    ]);
    field(entry, LEFT, row, c);
    c.extend([
        W::I64Const(1),
        W::I64Sub,
        store(entry, LEFT),
        W::End,
        W::LocalGet(row),
        cast(entry),
    ]);
    field(entry, DATE, row, c);
    field(entry, PERIOD, row, c);
    c.extend([W::I64Add, store(entry, DATE)]);
    Ok(())
}

fn schedule<R: Read + Seek>(
    owner: u32,
    row: u32,
    tmp: u32,
    delay: u32,
    repeat: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let timer = l.classes.load_builtin(TIMER);
    let entry = l.classes.load_builtin(ENTRY);
    field(timer, SCHEDULER, owner, c);
    c.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::I64Const(0),
        W::I64Const(0),
        W::LocalGet(owner),
        W::LocalGet(row),
        W::StructNew(l.builtin_instance(ALARM)),
        W::LocalSet(tmp),
    ]);
    set(entry, JOB, row, W::LocalGet(tmp), c);
    field(timer, SCHEDULER, owner, c);
    c.push(W::LocalGet(tmp));
    if repeat {
        // After delivery, fixed-delay timers wait a whole period from
        // completion. Fixed-rate timers stay on the original timeline.
        field(entry, FIXED, row, c);
        c.extend([W::I32Eqz, W::If(BlockType::Result(LONG))]);
        field(entry, PERIOD, row, c);
        c.push(W::Else);
    }
    field(entry, DATE, row, c);
    now(l, c);
    c.extend([
        W::I64Sub,
        W::LocalTee(delay),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Result(LONG)),
        W::I64Const(0),
        W::Else,
        W::LocalGet(delay),
        W::End,
    ]);
    if repeat {
        c.push(W::End);
    }
    c.extend([
        call(CLOCK, "schedule", "(Ljava/util/TimerTask;J)V", l)?,
        W::End,
    ]);
    Ok(())
}

fn fire<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let entry = l.classes.load_builtin(ENTRY);
    field(class, 3, 0, c);
    c.push(W::LocalSet(1));
    field(class, 4, 0, c);
    c.extend([W::LocalSet(2), W::Block(BlockType::Empty)]);
    field(entry, JOB, 2, c);
    c.extend([W::LocalGet(0), W::RefEq, W::I32Eqz, W::BrIf(0)]);
    notify(class, 1, 2, 3, l, c)?;
    advance(1, 2, 0, l, c)?;
    schedule(1, 2, 3, 4, true, l, c)?;
    c.push(W::End);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, LONG])
}
