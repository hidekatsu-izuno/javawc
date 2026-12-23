//! Monitor configuration, observed-object lists and notification contracts.
mod sampling;
use super::Class as Jmx;
use crate::{
    java::classfile::{ABSTRACT, INTERFACE, MethodRef, PROTECTED, PUBLIC},
    wasm::bytecode::{
        boxing::Primitive,
        collections::{self, Class as Coll},
        concat::word,
        documents::{cast, field, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        link::{Linker, NULL_REF},
    },
};
use anyhow::{Context, Result};
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

const fn builtin(k: Class) -> Builtin {
    super::builtin(Jmx::Monitor(k))
}
const LIST: Builtin = Builtin::Collections(Coll::ArrayList);
const SUPPORT: Builtin = super::builtin(Jmx::NotificationSupport);
const BASE: Builtin = builtin(Monitor);
const INT: ValType = ValType::I32;

macro_rules! classes {
 ($($name:ident),*)=>{
 #[derive(Clone,Copy,Eq,PartialEq)]
 pub(in crate::wasm::bytecode) enum Class {$($name),*}
 impl Class{
 pub(in crate::wasm::bytecode) const ALL:&'static [Self]=&[$(Self::$name),*];
 pub(in crate::wasm::bytecode) fn name(self)->&'static str{
 if self==Self::PollTask {return "javawc/internal/MonitorPollTask";} if self==Self::Reading{return "javawc/internal/MonitorReading";}
 match self {$(Self::$name=>concat!("javax/management/monitor/",stringify!($name))),*}
 }
 }
 }
}
classes!(
    Monitor,
    MonitorMBean,
    CounterMonitor,
    CounterMonitorMBean,
    GaugeMonitor,
    GaugeMonitorMBean,
    StringMonitor,
    StringMonitorMBean,
    MonitorSettingException,
    MonitorNotification,
    PollTask,
    Reading
);
use Class::*;
impl Class {
    pub(in crate::wasm::bytecode) fn parent(self) -> Builtin {
        match self {
            PollTask => Builtin::Concurrent(crate::wasm::bytecode::concurrent::Class::TimerTask),
            Monitor => SUPPORT,
            CounterMonitor | GaugeMonitor | StringMonitor => BASE,
            MonitorSettingException => super::builtin(Jmx::RuntimeBase),
            MonitorNotification => super::builtin(Jmx::Notification),
            _ => Builtin::Object,
        }
    }
    pub(in crate::wasm::bytecode) fn flags(self) -> u16 {
        match self {
            PollTask | Reading => crate::java::classfile::FINAL,
            Monitor => PUBLIC | ABSTRACT,
            MonitorMBean | CounterMonitorMBean | GaugeMonitorMBean | StringMonitorMBean => {
                PUBLIC | ABSTRACT | INTERFACE
            }
            _ => PUBLIC,
        }
    }
    pub(in crate::wasm::bytecode) fn interfaces(self) -> &'static [Builtin] {
        match self {
            Monitor => const { &[builtin(MonitorMBean), super::builtin(Jmx::Registration)] },
            CounterMonitorMBean | GaugeMonitorMBean | StringMonitorMBean => {
                const { &[builtin(MonitorMBean)] }
            }
            CounterMonitor => const { &[builtin(CounterMonitorMBean)] },
            GaugeMonitor => const { &[builtin(GaugeMonitorMBean)] },
            StringMonitor => const { &[builtin(StringMonitorMBean)] },
            _ => &[],
        }
    }
    pub(in crate::wasm::bytecode) fn fields(self) -> &'static [ValType] {
        match self {
            Monitor => &[
                PAYLOAD,
                PAYLOAD,
                ValType::I64,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I64,
                PAYLOAD,
                INT,
                INT,
                PAYLOAD,
                PAYLOAD,
            ],
            PollTask => &[PAYLOAD, PAYLOAD],
            Reading => &[
                PAYLOAD,
                ValType::I64,
                PAYLOAD,
                INT,
                PAYLOAD,
                PAYLOAD,
                INT,
                INT,
            ],
            CounterMonitor => &[PAYLOAD, PAYLOAD, PAYLOAD, INT, INT],
            GaugeMonitor => &[PAYLOAD, PAYLOAD, INT, INT, INT],
            StringMonitor => &[PAYLOAD, INT, INT],
            MonitorNotification => &[PAYLOAD; 4],
            _ => &[],
        }
    }
}
const OBJECTS: u32 = 3;
const ATTRIBUTE: u32 = 4;
const PERIOD: u32 = 5;
const SERVER: u32 = 6;
const CLOCK: u32 = 7;
const READINGS: u32 = 8;
const SEQUENCE: u32 = 9;
const ROOT: u32 = 10;
const COUNT: u32 = 11;
const NOTIFIED: u32 = 12;
const FLAGS: u32 = 13;
const TAG: u32 = 14;
pub(super) const INSTANCE_FIELDS: &[(u32, u16, &str, &str)] = &[
    (COUNT, PROTECTED, "elementCount", "I"),
    (NOTIFIED, PROTECTED, "alreadyNotified", "I"),
    (FLAGS, PROTECTED, "alreadyNotifieds", "[I"),
    (
        SERVER,
        PROTECTED,
        "server",
        "Ljavax/management/MBeanServer;",
    ),
    (TAG, PROTECTED, "dbgTag", "Ljava/lang/String;"),
];
const FIRST: u32 = TAG + 1;
const SECOND: u32 = FIRST + 1;
const THIRD: u32 = FIRST + 2;
const FOURTH: u32 = FIRST + 3;
const DIFFERENCE: u32 = FIRST + 4;
const NUMBER: &str = "()Ljava/lang/Number;";
const SET_NUMBER: &str = "(Ljava/lang/Number;)V";
const OBJECT: &str = "()Ljavax/management/ObjectName;";
const ARG: &str = "(Ljavax/management/ObjectName;)V";
const NUMBER_FOR: &str = "(Ljavax/management/ObjectName;)Ljava/lang/Number;";
const STR: &str = "()Ljava/lang/String;";
const TEXT: &str = "(Ljava/lang/String;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(Class, bool),
    Abstract,
    Start,
    Stop,
    Active,
    Poll,
    Read(bool, bool),
    Pre,
    Post,
    Get(u32),
    Set(u32),
    Period,
    CheckNumber(u32),
    Limits,
    Info(Class),
    First,
    All,
    Add(bool),
    Remove,
    Contains,
    Threshold(bool),
    Text(u32),
}
impl Method {
    runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Self;
    (Monitor|CounterMonitor|GaugeMonitor|StringMonitor|MonitorSettingException,"<init>","()V")=>Self::Init(class,false),
    (MonitorSettingException,"<init>",TEXT)=>Self::Init(class,true),
    (Monitor,"preRegister","(Ljavax/management/MBeanServer;Ljavax/management/ObjectName;)Ljavax/management/ObjectName;")=>Self::Pre,
    (Monitor,"postRegister","(Ljava/lang/Boolean;)V")=>Self::Post,
    (Monitor,"postDeregister","()V")=>Self::Post,
    (Monitor|MonitorMBean,"start"|"stop","()V")=>Self::Abstract,
    (Monitor|MonitorMBean,"isActive","()Z")=>Self::Active,
    (CounterMonitor|GaugeMonitor|StringMonitor,"start","()V")=>Self::Start,
    (CounterMonitor|GaugeMonitor|StringMonitor,"stop","()V")=>Self::Stop,
    (Monitor,"preDeregister","()V")=>Self::Stop,
    (PollTask,"run","()V")=>Self::Poll,
    (CounterMonitor|GaugeMonitor,"getDerivedGauge",NUMBER|NUMBER_FOR)=>Self::Read(descriptor==NUMBER_FOR,false),
    (StringMonitor,"getDerivedGauge",STR|"(Ljavax/management/ObjectName;)Ljava/lang/String;")=>Self::Read(descriptor!=STR,false),
    (CounterMonitor|GaugeMonitor|StringMonitor,"getDerivedGaugeTimeStamp","()J"|"(Ljavax/management/ObjectName;)J")=>Self::Read(descriptor!="()J",true),
    (Monitor|MonitorMBean,"getObservedObject",OBJECT)=>Self::First,
    (Monitor|MonitorMBean,"getObservedObjects","()[Ljavax/management/ObjectName;")=>Self::All,
    (Monitor|MonitorMBean,"setObservedObject"|"addObservedObject",ARG)=>Self::Add(name=="setObservedObject"),
    (Monitor|MonitorMBean,"removeObservedObject",ARG)=>Self::Remove,
    (Monitor|MonitorMBean,"containsObservedObject","(Ljavax/management/ObjectName;)Z")=>Self::Contains,
    (Monitor|MonitorMBean,"getObservedAttribute",STR)=>Self::Get(ATTRIBUTE),
    (Monitor|MonitorMBean,"setObservedAttribute",TEXT)=>Self::Text(ATTRIBUTE),
    (Monitor|MonitorMBean,"getGranularityPeriod","()J")=>Self::Get(PERIOD),
    (Monitor|MonitorMBean,"setGranularityPeriod","(J)V")=>Self::Period,
    (CounterMonitor|GaugeMonitor|StringMonitor,"getNotificationInfo","()[Ljavax/management/MBeanNotificationInfo;")=>Self::Info(class),
    (CounterMonitor|CounterMonitorMBean,"getThreshold",NUMBER|NUMBER_FOR)=>Self::Threshold(descriptor==NUMBER_FOR),
    (CounterMonitor|CounterMonitorMBean,"getInitThreshold",NUMBER)=>Self::Get(FIRST),
    (CounterMonitor|CounterMonitorMBean,"setThreshold"|"setInitThreshold",SET_NUMBER)=>Self::CheckNumber(FIRST),
    (CounterMonitor|CounterMonitorMBean,"getOffset",NUMBER)=>Self::Get(SECOND),
    (CounterMonitor|CounterMonitorMBean,"setOffset",SET_NUMBER)=>Self::CheckNumber(SECOND),
    (CounterMonitor|CounterMonitorMBean,"getModulus",NUMBER)=>Self::Get(THIRD),
    (CounterMonitor|CounterMonitorMBean,"setModulus",SET_NUMBER)=>Self::CheckNumber(THIRD),
    (CounterMonitor|CounterMonitorMBean,"getNotify","()Z")=>Self::Get(FOURTH),
    (CounterMonitor|CounterMonitorMBean,"setNotify","(Z)V")=>Self::Set(FOURTH),
    (CounterMonitor|CounterMonitorMBean|GaugeMonitor|GaugeMonitorMBean,"getDifferenceMode","()Z")=>Self::Get(DIFFERENCE),
    (CounterMonitor|CounterMonitorMBean|GaugeMonitor|GaugeMonitorMBean,"setDifferenceMode","(Z)V")=>Self::Set(DIFFERENCE),
    (GaugeMonitor|GaugeMonitorMBean,"getHighThreshold",NUMBER)=>Self::Get(FIRST),
    (GaugeMonitor|GaugeMonitorMBean,"getLowThreshold",NUMBER)=>Self::Get(SECOND),
    (GaugeMonitor|GaugeMonitorMBean,"setThresholds","(Ljava/lang/Number;Ljava/lang/Number;)V")=>Self::Limits,
    (GaugeMonitor|GaugeMonitorMBean,"getNotifyHigh","()Z")=>Self::Get(THIRD),
    (GaugeMonitor|GaugeMonitorMBean,"setNotifyHigh","(Z)V")=>Self::Set(THIRD),
    (GaugeMonitor|GaugeMonitorMBean,"getNotifyLow","()Z")=>Self::Get(FOURTH),
    (GaugeMonitor|GaugeMonitorMBean,"setNotifyLow","(Z)V")=>Self::Set(FOURTH),
    (StringMonitor|StringMonitorMBean,"getStringToCompare",STR)=>Self::Get(FIRST),
    (StringMonitor|StringMonitorMBean,"setStringToCompare",TEXT)=>Self::Text(FIRST),
    (StringMonitor|StringMonitorMBean,"getNotifyMatch","()Z")=>Self::Get(SECOND),
    (StringMonitor|StringMonitorMBean,"setNotifyMatch","(Z)V")=>Self::Set(SECOND),
    (StringMonitor|StringMonitorMBean,"getNotifyDiffer","()Z")=>Self::Get(THIRD),
    (StringMonitor|StringMonitorMBean,"setNotifyDiffer","(Z)V")=>Self::Set(THIRD),
    (CounterMonitorMBean|GaugeMonitorMBean,"getDerivedGauge",NUMBER|NUMBER_FOR)=>Self::Abstract,
    (StringMonitorMBean,"getDerivedGauge",STR|"(Ljavax/management/ObjectName;)Ljava/lang/String;")=>Self::Abstract,
    (CounterMonitorMBean|GaugeMonitorMBean|StringMonitorMBean,"getDerivedGaugeTimeStamp","()J"|"(Ljavax/management/ObjectName;)J")=>Self::Abstract,
    (MonitorNotification,"getObservedObject",OBJECT)=>Self::Get(7),
    (MonitorNotification,"getObservedAttribute",STR)=>Self::Get(8),
    (MonitorNotification,"getDerivedGauge","()Ljava/lang/Object;")=>Self::Get(9),
    (MonitorNotification,"getTrigger","()Ljava/lang/Object;")=>Self::Get(10),
    }
    pub(in crate::wasm::bytecode) fn find(
        class: Class,
        name: &str,
        descriptor: &str,
    ) -> Option<Self> {
        Self::operation(class, name, descriptor).map(|m| {
            if class.flags() & INTERFACE != 0 {
                Self::Abstract
            } else {
                m
            }
        })
    }
    pub(in crate::wasm::bytecode) fn signatures(
        class: Class,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
    }
    pub(in crate::wasm::bytecode) fn flags(self) -> u16 {
        if matches!(self, Self::Abstract) {
            PUBLIC | ABSTRACT
        } else {
            PUBLIC
        }
    }
    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let store = |index, value, c: &mut Vec<_>| {
            c.extend([
                W::LocalGet(0),
                cast(class),
                value,
                W::StructSet {
                    struct_type_index: class,
                    field_index: index,
                },
            ]);
        };
        let list = |c: &mut Vec<_>| field(class, OBJECTS, 0, c);
        let invoke = |n: &str, d: &str, l: &mut Linker<R>| virtual_call(LIST, n, d, l).map(W::Call);
        let contains = |l: &mut Linker<R>, c: &mut Vec<_>| -> Result<()> {
            list(c);
            c.extend([
                W::LocalGet(1),
                invoke("contains", "(Ljava/lang/Object;)Z", l)?,
            ]);
            Ok(())
        };
        match self {
            Self::Abstract => c.push(W::Unreachable),
            Self::Start => return sampling::start(class, l, c),
            Self::Stop => sampling::stop(class, l, c)?,
            Self::Active => {
                field(class, CLOCK, 0, c);
                c.extend([W::RefIsNull, W::I32Eqz]);
            }
            Self::Read(named, time) => return sampling::read(class, named, time, l, c),
            Self::Poll => return sampling::poll(class, l, c),
            Self::Init(owner, msg) => {
                let parent = owner.parent();
                let base = l.builtin_instance(parent);
                let target = MethodRef {
                    class: parent.name().into(),
                    name: "<init>".into(),
                    descriptor: if msg { TEXT } else { "()V" }.into(),
                };
                let init = l
                    .construct(class, &target, base, class)?
                    .context("monitor parent constructor")?;
                c.push(W::LocalGet(0));
                if msg {
                    c.push(W::LocalGet(1));
                }
                c.push(W::Call(init));
                match owner {
                    Monitor => {
                        let (ty, ctor) = collections::constructor(class, LIST, "()V", l)?;
                        store(OBJECTS, W::StructNewDefault(ty), c);
                        list(c);
                        c.push(W::Call(ctor));
                        store(PERIOD, W::I64Const(10000), c);
                        store(TAG, W::Call(word("javax.management.monitor.Monitor", l)), c);
                        c.extend([
                            W::LocalGet(0),
                            cast(class),
                            W::I32Const(16),
                            W::ArrayNewDefault(l.classes.load("[I")?),
                            W::StructSet {
                                struct_type_index: class,
                                field_index: FLAGS,
                            },
                        ]);
                        let (ty, ctor) = collections::constructor(class, sampling::MAP, "()V", l)?;
                        store(READINGS, W::StructNewDefault(ty), c);
                        field(class, READINGS, 0, c);
                        c.push(W::Call(ctor));
                    }
                    CounterMonitor | GaugeMonitor => {
                        for index in FIRST..=if owner == CounterMonitor {
                            THIRD
                        } else {
                            SECOND
                        } {
                            c.extend([
                                W::LocalGet(0),
                                cast(class),
                                W::I32Const(0),
                                W::Call(l.wrapper_factory(Primitive::Int)),
                                W::StructSet {
                                    struct_type_index: class,
                                    field_index: index,
                                },
                            ]);
                        }
                    }
                    StringMonitor => store(FIRST, W::Call(word("", l)), c),
                    _ => {}
                }
            }
            Self::Pre => {
                store(SERVER, W::LocalGet(1), c);
                c.push(W::LocalGet(2));
            }
            Self::Post => {}
            Self::Get(index) => field(class, index, 0, c),
            Self::Set(DIFFERENCE) => {
                field(class, DIFFERENCE, 0, c);
                c.extend([
                    W::LocalGet(1),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
                store(DIFFERENCE, W::LocalGet(1), c);
                return sampling::reset(class, sampling::Reset::Series, l, c);
            }
            Self::Set(index) => store(index, W::LocalGet(1), c),
            Self::Text(index) => {
                check_null(
                    1,
                    if index == ATTRIBUTE {
                        "Null observed attribute"
                    } else {
                        "Null string to compare"
                    },
                    l,
                    c,
                );
                field(class, index, 0, c);
                c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                sampling::unchanged(class, index, 1, l, c)?;
                c.extend([W::If(BlockType::Empty), W::Return, W::End, W::End]);
                store(index, W::LocalGet(1), c);
                if index == ATTRIBUTE {
                    store(ROOT, W::RefNull(NULL_REF), c);
                }
                return sampling::reset(
                    class,
                    if index == ATTRIBUTE {
                        sampling::Reset::Attribute
                    } else {
                        sampling::Reset::Compare
                    },
                    l,
                    c,
                );
            }
            Self::Period => {
                c.extend([W::LocalGet(1), W::I64Const(0), W::I64LeS]);
                reject("Nonpositive granularity period", l, c);
                field(class, PERIOD, 0, c);
                c.extend([
                    W::LocalGet(1),
                    W::I64Eq,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
                store(PERIOD, W::LocalGet(1), c);
                field(class, CLOCK, 0, c);
                c.extend([W::RefIsNull, W::If(BlockType::Empty), W::Return, W::End]);
                sampling::stop(class, l, c)?;
                sampling::schedule(class, 2, l, c)?;
                return Ok(vec![PAYLOAD]);
            }
            Self::First => {
                list(c);
                c.extend([
                    invoke("isEmpty", "()Z", l)?,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                ]);
                list(c);
                c.extend([
                    W::I32Const(0),
                    invoke("get", "(I)Ljava/lang/Object;", l)?,
                    W::End,
                ]);
            }
            Self::All => {
                list(c);
                c.extend([
                    W::ArrayNewFixed {
                        array_type_index: l.classes.load("[Ljavax/management/ObjectName;")?,
                        array_size: 0,
                    },
                    invoke("toArray", "([Ljava/lang/Object;)[Ljava/lang/Object;", l)?,
                ]);
            }
            Self::Add(replace) => {
                check_null(1, "Null observed object", l, c);
                if replace {
                    list(c);
                    c.extend([
                        invoke("size", "()I", l)?,
                        W::I32Const(1),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                    ]);
                    contains(l, c)?;
                    c.extend([W::If(BlockType::Empty), W::Return, W::End, W::End]);
                    list(c);
                    c.push(invoke("clear", "()V", l)?);
                    field(class, READINGS, 0, c);
                    c.push(W::Call(virtual_call(sampling::MAP, "clear", "()V", l)?));
                } else {
                    contains(l, c)?;
                    c.extend([W::If(BlockType::Empty), W::Return, W::End]);
                }
                list(c);
                c.extend([
                    W::LocalGet(1),
                    invoke("add", "(Ljava/lang/Object;)Z", l)?,
                    W::Drop,
                ]);
                sampling::add(class, l, c)?;
                return sampling::reset(class, sampling::Reset::Objects, l, c);
            }
            Self::Remove => {
                field(class, READINGS, 0, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        sampling::MAP,
                        "remove",
                        "(Ljava/lang/Object;)Ljava/lang/Object;",
                        l,
                    )?),
                    W::Drop,
                ]);
                list(c);
                c.extend([
                    W::LocalGet(1),
                    invoke("remove", "(Ljava/lang/Object;)Z", l)?,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
                return sampling::reset(class, sampling::Reset::Objects, l, c);
            }
            Self::Contains => contains(l, c)?,
            Self::Threshold(named) => return sampling::threshold(class, named, l, c),
            Self::CheckNumber(index) => {
                let (null, negative) = match index {
                    FIRST => ("Null threshold", "Negative threshold"),
                    SECOND => ("Null offset", "Negative offset"),
                    _ => ("Null modulus", "Negative modulus"),
                };
                check_null(1, null, l, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(Builtin::Number, "longValue", "()J", l)?),
                    W::I64Const(0),
                    W::I64LtS,
                ]);
                reject(negative, l, c);
                sampling::unchanged(class, index, 1, l, c)?;
                c.extend([W::If(BlockType::Empty), W::Return, W::End]);
                store(index, W::LocalGet(1), c);
                return sampling::reset(
                    class,
                    match index {
                        FIRST => sampling::Reset::Threshold,
                        SECOND => sampling::Reset::Offset,
                        _ => sampling::Reset::Modulus,
                    },
                    l,
                    c,
                );
            }
            Self::Limits => {
                for i in 1..=2 {
                    check_null(i, "Null threshold value", l, c);
                }
                let get = virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", l)?;
                c.extend([
                    W::LocalGet(1),
                    W::Call(get),
                    W::LocalGet(2),
                    W::Call(get),
                    W::RefEq,
                    W::I32Eqz,
                ]);
                reject("Different type threshold values", l, c);
                for p in [Primitive::Float, Primitive::Double] {
                    c.push(W::LocalGet(1));
                    let id = l.classes.load_builtin(Builtin::Wrapper(p));
                    l.type_test(id, c);
                }
                c.extend([W::I32Or, W::If(BlockType::Result(INT))]);
                for (name, d, lt) in [
                    ("doubleValue", "()D", W::F64Lt),
                    ("longValue", "()J", W::I64LtS),
                ] {
                    let convert = virtual_call(Builtin::Number, name, d, l)?;
                    c.extend([
                        W::LocalGet(1),
                        W::Call(convert),
                        W::LocalGet(2),
                        W::Call(convert),
                        lt,
                    ]);
                    c.push(if name == "doubleValue" {
                        W::Else
                    } else {
                        W::End
                    });
                }
                reject("High threshold less than low threshold", l, c);
                sampling::unchanged(class, FIRST, 1, l, c)?;
                sampling::unchanged(class, SECOND, 2, l, c)?;
                c.extend([W::I32And, W::If(BlockType::Empty), W::Return, W::End]);
                store(FIRST, W::LocalGet(1), c);
                store(SECOND, W::LocalGet(2), c);
                return sampling::reset(class, sampling::Reset::Limits, l, c);
            }
            Self::Info(owner) => {
                let (types, description): (&[&str], &str) = match owner {
                    CounterMonitor => (
                        &["threshold", "counter.threshold"],
                        "Notifications sent by the CounterMonitor MBean",
                    ),
                    GaugeMonitor => (
                        &["threshold", "gauge.high", "gauge.low"],
                        "Notifications sent by the GaugeMonitor MBean",
                    ),
                    _ => (
                        &["string.matches", "string.differs"],
                        "Notifications sent by the StringMonitor MBean",
                    ),
                };
                let (ty, init) = collections::constructor(
                    class,
                    super::builtin(Jmx::NotificationInfo),
                    "([Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
                    l,
                )?;
                c.extend([W::StructNewDefault(ty), W::LocalTee(1)]);
                for suffix in [
                    "error.runtime",
                    "error.mbean",
                    "error.attribute",
                    "error.type",
                ]
                .into_iter()
                .chain(types.iter().copied())
                {
                    let suffix = if suffix == "threshold" {
                        "error.threshold"
                    } else {
                        suffix
                    };
                    c.push(W::Call(word(&format!("jmx.monitor.{suffix}"), l)));
                }
                c.extend([
                    W::ArrayNewFixed {
                        array_type_index: l.classes.load("[Ljava/lang/String;")?,
                        array_size: (types.len() + 4) as u32,
                    },
                    W::Call(word("javax.management.monitor.MonitorNotification", l)),
                    W::Call(word(description, l)),
                    W::Call(init),
                    W::LocalGet(1),
                    W::ArrayNewFixed {
                        array_type_index: l
                            .classes
                            .load("[Ljavax/management/MBeanNotificationInfo;")?,
                        array_size: 1,
                    },
                ]);
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(vec![])
    }
}
fn check_null<R: Read + Seek>(local: u32, msg: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(local), W::RefIsNull]);
    reject(msg, l, c)
}
fn reject<R: Read + Seek>(msg: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        W::Call(word(msg, l)),
        c,
    );
    c.push(W::End);
}
