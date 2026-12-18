//! JMX open-data representation of management snapshots. Each reachable shape
//! shares one encoder and one immutable CompositeType across overloads.
use super::*;
use crate::wasm::bytecode::{Body, boxing::Primitive};
use jmx::openmbean::Class::{ArrayType, CompositeDataSupport, CompositeType};

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Shape {
    Thread,
    Usage,
    Frame,
    Lock,
    Monitor,
}
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Mapping {
    Schema(Shape),
    Value(Shape),
    Array(Shape),
}
#[derive(Clone, Copy)]
enum Kind {
    Text,
    State,
    Int,
    Long,
    Bool,
    Nested(Shape),
    Sequence(Shape),
}
use Kind::*;
use Shape::*;

type Attribute = (&'static str, Kind);
const SCHEMA_CLASS: Builtin = jmx::builtin(jmx::Class::Open(CompositeType));
const DATA: Builtin = jmx::builtin(jmx::Class::Open(CompositeDataSupport));
const ARRAY: Builtin = jmx::builtin(jmx::Class::Open(ArrayType));

impl Shape {
    fn target(self) -> Builtin {
        match self {
            Frame => Builtin::StackTraceElement,
            Usage => Builtin::Language(LanguageClass::Management(MemoryUsage)),
            Thread => Builtin::Language(LanguageClass::Management(ThreadInfo)),
            Lock => Builtin::Language(LanguageClass::Management(LockInfo)),
            Monitor => Builtin::Language(LanguageClass::Management(MonitorInfo)),
        }
    }
    fn attributes(self, release: u16) -> &'static [Attribute] {
        const USAGE: &[Attribute] = &[
            ("init", Long),
            ("used", Long),
            ("committed", Long),
            ("max", Long),
        ];
        const TRACE: &[Attribute] = &[
            ("className", Text),
            ("methodName", Text),
            ("fileName", Text),
            ("lineNumber", Int),
            ("nativeMethod", Bool),
            ("classLoaderName", Text),
            ("moduleName", Text),
            ("moduleVersion", Text),
        ];
        const HELD: &[Attribute] = &[
            ("className", Text),
            ("identityHashCode", Int),
            ("lockedStackDepth", Int),
            ("lockedStackFrame", Nested(Frame)),
        ];
        const INFO: &[Attribute] = &[
            ("threadId", Long),
            ("threadName", Text),
            ("threadState", State),
            ("blockedTime", Long),
            ("blockedCount", Long),
            ("waitedTime", Long),
            ("waitedCount", Long),
            ("lockName", Text),
            ("lockOwnerId", Long),
            ("lockOwnerName", Text),
            ("stackTrace", Sequence(Frame)),
            ("suspended", Bool),
            ("inNative", Bool),
            ("lockInfo", Nested(Lock)),
            ("lockedMonitors", Sequence(Monitor)),
            ("lockedSynchronizers", Sequence(Lock)),
            ("daemon", Bool),
            ("priority", Int),
        ];
        match self {
            Usage => USAGE,
            Frame if release == 8 => &TRACE[..5],
            Frame => TRACE,
            Lock => &HELD[..2],
            Monitor => HELD,
            Thread if release == 8 => &INFO[..16],
            Thread => INFO,
        }
    }
}

impl Mapping {
    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(self, l: &mut Linker<R>) -> Result<Body> {
        let mut code = Vec::new();
        let c = &mut code;
        let shape = match self {
            Self::Schema(s) | Self::Value(s) | Self::Array(s) => s,
        };
        let target = shape.target();
        let caller = l.classes.load_builtin(target);
        if !matches!(self, Self::Schema(_)) {
            c.extend([
                W::LocalGet(0),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::RefNull(NULL_REF),
                W::Return,
                W::End,
            ]);
        }
        if matches!(self, Self::Array(_)) {
            let objects = l.classes.load("[Ljava/lang/Object;")?;
            let storage = l.classes.reference_array().unwrap_or(objects);
            let output = l
                .classes
                .load("[Ljavax/management/openmbean/CompositeData;")?;
            c.extend([
                W::LocalGet(0),
                W::RefCastNonNull(HeapType::Concrete(storage)),
                W::ArrayLen,
                W::LocalTee(2),
                W::ArrayNewDefault(output),
                W::LocalSet(1),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(3),
                W::LocalGet(2),
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(1),
                W::RefCastNonNull(HeapType::Concrete(output)),
                W::LocalGet(3),
                W::LocalGet(0),
                W::RefCastNonNull(HeapType::Concrete(storage)),
                W::LocalGet(3),
                W::ArrayGet(storage),
                W::Call(l.management_data(Self::Value(shape))),
                W::ArraySet(output),
                W::LocalGet(3),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(3),
                W::Br(0),
                W::End,
                W::End,
                W::LocalGet(1),
                W::End,
            ]);
            return Ok(Body::new(vec![PAYLOAD, ValType::I32, ValType::I32], code));
        }
        let attrs = shape.attributes(l.classes.target_release());
        let schema = l
            .object_constant(
                FACTORY,
                &format!("{}OpenType", target.name().rsplit('/').next().unwrap()),
            )
            .index;
        let names = l
            .object_constant(
                FACTORY,
                &format!("{}OpenNames", target.name().rsplit('/').next().unwrap()),
            )
            .index;
        let strings = l.classes.load("[Ljava/lang/String;")?;
        if matches!(self, Self::Schema(_)) {
            c.extend([W::GlobalGet(schema), W::RefIsNull, W::If(BlockType::Empty)]);
            for &(key, _) in attrs {
                c.push(W::Call(word(key, l)));
            }
            c.extend([
                W::ArrayNewFixed {
                    array_type_index: strings,
                    array_size: attrs.len() as u32,
                },
                W::GlobalSet(names),
            ]);
            let (ty, init) = collections::constructor(
                caller,
                SCHEMA_CLASS,
                "(Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;[Ljava/lang/String;[Ljavax/management/openmbean/OpenType;)V",
                l,
            )?;
            let name = word(&target.name().replace('/', "."), l);
            c.extend([
                W::StructNewDefault(ty),
                W::LocalTee(1),
                W::Call(name),
                W::Call(name),
                W::GlobalGet(names),
                W::GlobalGet(names),
            ]);
            for &(_, kind) in attrs {
                let simple = match kind {
                    Nested(child) => {
                        c.extend([
                            W::RefNull(NULL_REF),
                            W::Call(l.management_data(Self::Schema(child))),
                        ]);
                        continue;
                    }
                    Sequence(child) => {
                        let (array, new) = collections::constructor(
                            caller,
                            ARRAY,
                            "(ILjavax/management/openmbean/OpenType;)V",
                            l,
                        )?;
                        c.extend([
                            W::StructNewDefault(array),
                            W::LocalTee(2),
                            W::I32Const(1),
                            W::RefNull(NULL_REF),
                            W::Call(l.management_data(Self::Schema(child))),
                            W::Call(new),
                            W::LocalGet(2),
                        ]);
                        continue;
                    }
                    Text | State => "STRING",
                    Int => "INTEGER",
                    Long => "LONG",
                    Bool => "BOOLEAN",
                };
                let slot = l.object_constant(jmx::SIMPLE_TYPE, simple);
                c.extend([W::Call(l.initialize(slot.owner)), W::GlobalGet(slot.index)]);
            }
            c.extend([
                W::ArrayNewFixed {
                    array_type_index: l.classes.load("[Ljavax/management/openmbean/OpenType;")?,
                    array_size: attrs.len() as u32,
                },
                W::Call(init),
                W::LocalGet(1),
                W::GlobalSet(schema),
                W::End,
                W::GlobalGet(schema),
                W::End,
            ]);
            return Ok(Body::new(vec![PAYLOAD; 2], code));
        }
        let (ty, init) = collections::constructor(
            caller,
            DATA,
            "(Ljavax/management/openmbean/CompositeType;[Ljava/lang/String;[Ljava/lang/Object;)V",
            l,
        )?;
        c.extend([
            W::StructNewDefault(ty),
            W::LocalTee(1),
            W::RefNull(NULL_REF),
            W::Call(l.management_data(Self::Schema(shape))),
            W::GlobalGet(names),
        ]);
        for &(key, kind) in attrs {
            let prefix = if matches!(kind, Bool) { "is" } else { "get" };
            let getter = format!("{prefix}{}{}", key[..1].to_ascii_uppercase(), &key[1..]);
            let descriptor = match kind {
                Nested(s) => format!("()L{};", s.target().name()),
                Sequence(s) => format!("()[L{};", s.target().name()),
                Text => STRING.into(),
                State => "()Ljava/lang/Thread$State;".into(),
                Int => "()I".into(),
                Long => "()J".into(),
                Bool => "()Z".into(),
            };
            let owner = if shape == Monitor && matches!(key, "className" | "identityHashCode") {
                Lock.target()
            } else {
                target
            };
            c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(owner, &getter, &descriptor, l)?),
            ]);
            let convert = match kind {
                Nested(s) => l.management_data(Self::Value(s)),
                Sequence(s) => l.management_data(Self::Array(s)),
                Text => continue,
                State => virtual_call(Builtin::Enum, "name", STRING, l)?,
                Int => l.wrapper_factory(Primitive::Int),
                Long => l.wrapper_factory(Primitive::Long),
                Bool => l.wrapper_factory(Primitive::Boolean),
            };
            c.push(W::Call(convert));
        }
        c.extend([
            W::ArrayNewFixed {
                array_type_index: l.classes.load("[Ljava/lang/Object;")?,
                array_size: attrs.len() as u32,
            },
            W::Call(init),
            W::LocalGet(1),
            W::End,
        ]);
        Ok(Body::new(vec![PAYLOAD], code))
    }
}
