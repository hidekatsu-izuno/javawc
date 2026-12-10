//! Immutable descriptors for Java locks and acquired monitors.

use super::*;
use crate::wasm::bytecode::{concurrent, documents::cast, exceptions};

const CLASS_NAME: u32 = 0;
const IDENTITY: u32 = 1;
const DEPTH: u32 = 2;
const FRAME: u32 = 3;

pub(super) const LOCK_FIELDS: &[ValType] = &[PAYLOAD, ValType::I32];
pub(super) const MONITOR_FIELDS: &[ValType] = &[ValType::I32, PAYLOAD];

pub(super) fn describe<R: Read + Seek>(
    lock: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    describe_class(lock, linker, code)?;
    describe_identity(lock, linker, code)
}

pub(super) fn describe_synchronizer<R: Read + Seek>(
    lock: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    for (kind, fair, nonfair) in [
        (
            concurrent::Class::ReentrantLock,
            "java.util.concurrent.locks.ReentrantLock$FairSync",
            "java.util.concurrent.locks.ReentrantLock$NonfairSync",
        ),
        (
            concurrent::Class::ReentrantReadWriteLock,
            "java.util.concurrent.locks.ReentrantReadWriteLock$FairSync",
            "java.util.concurrent.locks.ReentrantReadWriteLock$NonfairSync",
        ),
    ] {
        let ty = linker.classes.load_builtin(Builtin::Concurrent(kind));
        code.extend([
            W::LocalGet(lock),
            W::RefTestNonNull(HeapType::Concrete(ty)),
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        field(ty, concurrent::locks::FAIR, lock, code);
        code.extend([
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(word(fair, linker)),
            W::Else,
            W::Call(word(nonfair, linker)),
            W::End,
            W::Else,
        ]);
    }
    describe_class(lock, linker, code)?;
    code.extend([W::End, W::End]);
    describe_identity(lock, linker, code)
}

fn describe_class<R: Read + Seek>(
    lock: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class_of = virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", linker)?;
    let class_name = virtual_call(Builtin::Class, "getName", STRING, linker)?;
    code.extend([W::LocalGet(lock), W::Call(class_of), W::Call(class_name)]);
    Ok(())
}

fn describe_identity<R: Read + Seek>(
    lock: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let identity = linker.call(
        OBJECT,
        &reference(Builtin::System, "identityHashCode", "(Ljava/lang/Object;)I"),
        false,
    )?;
    code.extend([W::LocalGet(lock), W::Call(identity)]);
    Ok(())
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Field(u32),
    Text,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (LockInfo, "<init>", "(Ljava/lang/String;I)V") => Self::Init(false),
        (LockInfo, "getClassName", STRING) => Self::Field(CLASS_NAME),
        (LockInfo, "getIdentityHashCode", "()I") => Self::Field(IDENTITY),
        (LockInfo, "toString", STRING) => Self::Text,
        (MonitorInfo, "<init>", "(Ljava/lang/String;IILjava/lang/StackTraceElement;)V") => Self::Init(true),
        (MonitorInfo, "getLockedStackDepth", "()I") => Self::Field(DEPTH),
        (MonitorInfo, "getLockedStackFrame", "()Ljava/lang/StackTraceElement;") => Self::Field(FRAME),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init(monitor) => init(class, monitor, linker, code),
            Self::Field(slot) => {
                field(class, slot, 0, code);
                Ok(Vec::new())
            }
            Self::Text => {
                let hexadecimal = linker.call(
                    class,
                    &MethodRef {
                        class: "java/lang/Integer".into(),
                        name: "toHexString".into(),
                        descriptor: "(I)Ljava/lang/String;".into(),
                    },
                    false,
                )?;
                field(class, CLASS_NAME, 0, code);
                code.push(W::Call(word("@", linker)));
                field(class, IDENTITY, 0, code);
                code.extend([W::Call(hexadecimal), W::Call(linker.concatenate_strings(3))]);
                Ok(Vec::new())
            }
        }
    }
}

fn init<R: Read + Seek>(
    class: u32,
    monitor: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(word("Parameter className cannot be null", linker)),
        code,
    );
    code.push(W::End);
    store(class, CLASS_NAME, 1, code);
    store(class, IDENTITY, 2, code);
    if !monitor {
        return Ok(Vec::new());
    }

    let decimal = linker.call(
        class,
        &MethodRef {
            class: "java/lang/String".into(),
            name: "valueOf".into(),
            descriptor: "(I)Ljava/lang/String;".into(),
        },
        false,
    )?;
    code.extend([
        W::LocalGet(3),
        W::I32Const(0),
        W::I32GeS,
        W::LocalGet(4),
        W::RefIsNull,
        W::I32Eq,
        W::If(BlockType::Empty),
        W::Call(word("Parameter stackDepth is ", linker)),
        W::LocalGet(3),
        W::Call(decimal),
        W::LocalGet(4),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word(" but stackFrame is null", linker)),
        W::Else,
        W::Call(word(" but stackFrame is not null", linker)),
        W::End,
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(5),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(5),
        code,
    );
    code.push(W::End);
    store(class, DEPTH, 3, code);
    store(class, FRAME, 4, code);
    Ok(vec![PAYLOAD])
}

fn store(class: u32, slot: u32, value: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(value),
        W::StructSet {
            struct_type_index: class,
            field_index: slot,
        },
    ]);
}
