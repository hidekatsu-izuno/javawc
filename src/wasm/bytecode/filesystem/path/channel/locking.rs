//! Java FileLock values and interruptible acquisition on file channels.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, FINAL, MethodRef, PROTECTED, PUBLIC, SYNCHRONIZED},
    wasm::{
        archive_runtime::{Import, filesystem::channel as abi},
        bytecode::{
            Body, concat,
            documents::{field, throw, virtual_call},
            exceptions::{Builtin, PAYLOAD, io},
            link::{Linker, NULL_REF},
            threads::{INTERRUPTED, scheduler},
        },
    },
};

use super::{
    Class, Kind, builtin, cast, check_mode, check_open, handle, nonnegative, output, status,
};

const LOCK: &str = "()Ljava/nio/channels/FileLock;";
const REGION: &str = "(JJZ)Ljava/nio/channels/FileLock;";
const CHANNEL: &str = "()Ljava/nio/channels/FileChannel;";
pub(super) const OWNER: u32 = 0;
const POSITION: u32 = 1;
const SIZE: u32 = 2;
const SHARED: u32 = 3;
const TOKEN: u32 = 4;
const BACKING: u32 = 5;

pub(super) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I64, ValType::I64, ValType::I32];
pub(super) const NATIVE_FIELDS: &[ValType] = &[ValType::I64, PAYLOAD];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    ExceptionInit,
    Init,
    Whole(bool),
    Acquire(bool),
    Field(u32),
    Channel,
    AcquiredBy,
    Overlaps,
    Close,
    Valid,
    Release,
    Text,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Channel(Kind::File), "lock" | "tryLock", REGION) => Self::Abstract,
        (Class::Channel(Kind::File), "lock" | "tryLock", LOCK) => Self::Whole(name == "lock"),
        (Class::Channel(Kind::WasiFile), "lock" | "tryLock", REGION) => Self::Acquire(name == "lock"),
        (Class::Channel(Kind::FileLock), "<init>", "(Ljava/nio/channels/FileChannel;JJZ)V" | "(Ljava/nio/channels/AsynchronousFileChannel;JJZ)V") => Self::Init,
        (Class::Channel(Kind::FileLock), "channel", CHANNEL) => Self::Channel,
        (Class::Channel(Kind::FileLock), "acquiredBy", "()Ljava/nio/channels/Channel;") => Self::AcquiredBy,
        (Class::Channel(Kind::FileLock), "position", "()J") => Self::Field(POSITION),
        (Class::Channel(Kind::FileLock), "size", "()J") => Self::Field(SIZE),
        (Class::Channel(Kind::FileLock), "isShared", "()Z") => Self::Field(SHARED),
        (Class::Channel(Kind::FileLock), "overlaps", "(JJ)Z") => Self::Overlaps,
        (Class::Channel(Kind::FileLock), "isValid", "()Z") => Self::Abstract,
        (Class::Channel(Kind::FileLock), "release", "()V") => Self::Abstract,
        (Class::Channel(Kind::FileLock), "close", "()V") => Self::Close,
        (Class::Channel(Kind::FileLock), "toString", "()Ljava/lang/String;") => Self::Text,
        (Class::Channel(Kind::NativeLock), "isValid", "()Z") => Self::Valid,
        (Class::Channel(Kind::NativeLock), "release", "()V") => Self::Release,
        (Class::Channel(Kind::OverlappingLock | Kind::LockInterrupted | Kind::AsyncClose | Kind::ClosedByInterrupt), "<init>", "()V") => Self::ExceptionInit,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Init => PROTECTED,
            Self::Whole(_)
            | Self::Field(_)
            | Self::Channel
            | Self::Overlaps
            | Self::Close
            | Self::Text => PUBLIC | FINAL,
            Self::Release => PUBLIC | SYNCHRONIZED,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let lock = linker.classes.load_builtin(builtin(Kind::FileLock));
        let mut locals = Vec::new();
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::ExceptionInit => {}
            Self::Init => {
                if linker.classes.target_release() >= 11 {
                    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
                    output::throw_message(
                        Builtin::NullPointerException,
                        "Null channel",
                        linker,
                        &mut code,
                    );
                    code.push(W::End);
                }
                check_region(2, 3, linker, &mut code);
                for (field, local) in [(OWNER, 1), (POSITION, 2), (SIZE, 3), (SHARED, 4)] {
                    put(lock, field, W::LocalGet(local), &mut code);
                }
            }
            Self::Whole(blocking) => code.extend([
                W::LocalGet(0),
                W::I64Const(0),
                W::I64Const(i64::MAX),
                W::I32Const(0),
                W::Call(virtual_call(
                    builtin(Kind::File),
                    method_name(blocking),
                    REGION,
                    linker,
                )?),
            ]),
            Self::Acquire(blocking) => locals = acquire(blocking, linker, &mut code)?,
            Self::AcquiredBy => field(lock, OWNER, 0, &mut code),
            Self::Channel => {
                let channel = linker.classes.load_builtin(builtin(Kind::File));
                field(lock, OWNER, 0, &mut code);
                code.extend([
                    W::LocalTee(1),
                    W::RefTestNonNull(HeapType::Concrete(channel)),
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(1),
                    W::Else,
                    W::RefNull(NULL_REF),
                    W::End,
                ]);
                locals.push(PAYLOAD);
            }
            Self::Field(index) => field(lock, index, 0, &mut code),
            Self::Overlaps => {
                field(lock, POSITION, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::I64Add,
                    W::I64LtS,
                    W::LocalGet(1),
                ]);
                field(lock, POSITION, 0, &mut code);
                field(lock, SIZE, 0, &mut code);
                code.extend([W::I64Add, W::I64LtS, W::I32And]);
            }
            Self::Close => code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(
                    builtin(Kind::FileLock),
                    "release",
                    "()V",
                    linker,
                )?),
            ]),
            Self::Valid | Self::Release => {
                let owner = builtin(Kind::AbstractInterruptible);
                let open = virtual_call(owner, "isOpen", "()Z", linker)?;
                let native = linker.classes.load_builtin(builtin(Kind::NativeLock));
                field(native, BACKING, 0, &mut code);
                if matches!(self, Self::Release) {
                    code.push(W::LocalTee(1));
                }
                code.push(W::Call(open));
                if matches!(self, Self::Valid) {
                    field(native, TOKEN, 0, &mut code);
                    code.extend([W::I64Eqz, W::I32Eqz, W::I32And]);
                } else {
                    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                    throw(
                        Builtin::IoException(io::Class::ClosedChannel),
                        linker,
                        &mut code,
                    );
                    code.push(W::End);
                    field(native, TOKEN, 0, &mut code);
                    code.extend([
                        W::LocalTee(2),
                        W::I64Eqz,
                        W::If(BlockType::Empty),
                        W::Return,
                        W::End,
                    ]);
                    let channel = linker.classes.load_builtin(builtin(Kind::WasiFile));
                    field(channel, super::HANDLE, 1, &mut code);
                    code.extend([
                        W::RefAsNonNull,
                        W::LocalGet(2),
                        W::I32Const(abi::LOCK_RELEASE),
                        W::Call(linker.import(Import::NioChannelLockState)),
                        W::LocalTee(3),
                        W::If(BlockType::Empty),
                    ]);
                    status(3, linker, &mut code);
                    code.push(W::End);
                    put(native, TOKEN, W::I64Const(0), &mut code);
                    locals.extend([PAYLOAD, ValType::I64, ValType::I32]);
                }
            }
            Self::Text => text(lock, linker, &mut code)?,
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn method_name(blocking: bool) -> &'static str {
    if blocking { "lock" } else { "tryLock" }
}

fn put(class: u32, field: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: field,
        },
    ]);
}

pub(super) fn check_region<R: Read + Seek>(
    position: u32,
    size: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    nonnegative(position, Some("Negative position"), linker, code);
    nonnegative(size, Some("Negative size"), linker, code);
    code.extend([
        W::LocalGet(position),
        W::LocalGet(size),
        W::I64Add,
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
    ]);
    output::throw_message(
        Builtin::IllegalArgumentException,
        "Negative position + size",
        linker,
        code,
    );
    code.push(W::End);
}

fn acquire<R: Read + Seek>(
    blocking: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ID: u32 = 4;
    const RESULT: u32 = 5;
    const CURRENT: u32 = 6;
    check_open(linker, code);
    code.extend([W::LocalGet(3), W::If(BlockType::Empty)]);
    check_mode(true, linker, code);
    code.push(W::Else);
    check_mode(false, linker, code);
    code.push(W::End);
    check_region(1, 2, linker, code);
    normalize_size(1, 2, linker, code);
    handle(linker, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(linker.import(Import::NioChannelLock)),
        W::LocalTee(ID),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
        W::LocalGet(ID),
        W::I32WrapI64,
        W::LocalTee(RESULT),
        W::I32Const(abi::LOCK_OVERLAP),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    throw(builtin(Kind::OverlappingLock), linker, code);
    code.push(W::End);
    status(RESULT, linker, code);
    code.push(W::End);

    if blocking {
        code.extend([
            W::Call(linker.current_thread()),
            W::LocalSet(CURRENT),
            W::Loop(BlockType::Empty),
        ]);
        let thread = linker.classes.load_builtin(Builtin::Thread);
        field(thread, INTERRUPTED, CURRENT, code);
        code.extend([W::If(BlockType::Empty), W::LocalGet(0)]);
        code.push(W::Call(virtual_call(
            builtin(Kind::AbstractInterruptible),
            "close",
            "()V",
            linker,
        )?));
        throw(builtin(Kind::LockInterrupted), linker, code);
        code.push(W::End);
    }

    lock_state(ID, abi::LOCK_POLL, linker, code);
    code.extend([
        W::LocalTee(RESULT),
        W::I32Const(abi::LOCK_WAITING),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    if blocking {
        park_for_lock(linker, code);
        code.push(W::Br(1));
    } else {
        lock_state(ID, abi::LOCK_RELEASE, linker, code);
        code.extend([W::Drop, W::RefNull(NULL_REF), W::Return]);
    }
    code.extend([W::End, W::LocalGet(RESULT), W::If(BlockType::Empty)]);
    if blocking {
        code.extend([
            W::LocalGet(RESULT),
            W::I32Const(abi::CLOSED),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        throw(builtin(Kind::AsyncClose), linker, code);
        code.push(W::End);
    }
    lock_state(ID, abi::LOCK_RELEASE, linker, code);
    code.push(W::Drop);
    status(RESULT, linker, code);
    code.push(W::End);
    if blocking {
        code.push(W::End);
    }
    new_lock(0, 0, ID, linker, code);
    let mut locals = vec![ValType::I64, ValType::I32];
    if blocking {
        locals.push(PAYLOAD);
    }
    Ok(locals)
}

pub(super) fn normalize_size<R: Read + Seek>(
    position: u32,
    size: u32,
    linker: &Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if linker.classes.target_release() >= 21 {
        code.extend([
            W::LocalGet(size),
            W::I64Eqz,
            W::If(BlockType::Empty),
            W::I64Const(i64::MAX),
            W::LocalGet(position),
            W::I64Sub,
            W::LocalSet(size),
            W::End,
        ]);
    }
}

pub(super) fn new_lock<R: Read + Seek>(
    owner: u32,
    backing: u32,
    token: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let lock = linker.builtin_instance(builtin(Kind::NativeLock));
    code.extend([
        W::LocalGet(owner),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::LocalGet(token),
        W::LocalGet(backing),
        W::StructNew(lock),
    ]);
}

fn lock_state<R: Read + Seek>(
    token: u32,
    operation: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    handle(linker, code);
    code.extend([
        W::LocalGet(token),
        W::I32Const(operation),
        W::Call(linker.import(Import::NioChannelLockState)),
    ]);
}

fn park_for_lock<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    const RETRY_MILLIS: i64 = 10;
    code.extend([
        W::GlobalGet(linker.thread_globals().current),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I64Const(RETRY_MILLIS * 1_000_000),
        W::Call(linker.import(Import::ThreadPark)),
        W::Else,
        W::I64Const(RETRY_MILLIS),
        W::I32Const(0),
        W::Call(linker.thread_op(scheduler::Operation::Deadline)),
        W::I32Const(1),
        W::Call(linker.thread_op(scheduler::Operation::ParkLock)),
        W::End,
    ]);
}

fn text<R: Read + Seek>(
    lock: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", linker)?;
    let name = virtual_call(Builtin::Class, "getName", "()Ljava/lang/String;", linker)?;
    let number = linker.call(
        0,
        &MethodRef {
            class: "java/lang/Long".into(),
            name: "toString".into(),
            descriptor: "(J)Ljava/lang/String;".into(),
        },
        false,
    )?;
    code.extend([
        W::LocalGet(0),
        W::Call(class),
        W::Call(name),
        W::Call(concat::word("[", linker)),
    ]);
    field(lock, POSITION, 0, code);
    code.extend([W::Call(number), W::Call(concat::word(":", linker))]);
    field(lock, SIZE, 0, code);
    code.push(W::Call(number));
    field(lock, SHARED, 0, code);
    code.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word(" shared ", linker)),
        W::Else,
        W::Call(concat::word(" exclusive ", linker)),
        W::End,
        W::LocalGet(0),
        W::Call(virtual_call(
            builtin(Kind::FileLock),
            "isValid",
            "()Z",
            linker,
        )?),
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("valid]", linker)),
        W::Else,
        W::Call(concat::word("invalid]", linker)),
        W::End,
        W::Call(linker.concatenate_strings(7)),
    ]);
    Ok(())
}
