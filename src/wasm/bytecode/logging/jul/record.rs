//! Mutable data carried between JUL loggers, filters and handlers.

use super::*;
use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{
    documents::{nonnull, virtual_call},
    exceptions::PAYLOAD,
};
use wasm_encoder::BlockType;

pub(super) const RECORD: Builtin = Builtin::Logging(Class::LogRecord);
pub(super) const CONSTRUCTOR: &str = "(Ljava/util/logging/Level;Ljava/lang/String;)V";
pub(super) const LEVEL_FIELD: u32 = 0;
pub(super) const MESSAGE: u32 = 1;
pub(super) const LOGGER: u32 = 2;
pub(super) const BUNDLE_NAME: u32 = 3;
pub(super) const BUNDLE_FIELD: u32 = 4;
pub(super) const THROWN: u32 = 5;
pub(super) const PARAMETERS: u32 = 6;
pub(super) const SOURCE_CLASS: u32 = 7;
pub(super) const SOURCE_METHOD: u32 = 8;
const SEQUENCE: u32 = 9;
const INSTANT: u32 = 10;
const THREAD: u32 = 11;
const SHORT_THREAD: u32 = 12;
const GET_INSTANT: &str = "()Ljava/time/Instant;";
const PUT_INSTANT: &str = "(Ljava/time/Instant;)V";
pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I64,
    PAYLOAD,
    ValType::I64,
    ValType::I32,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Get(u32),
    Set(u32),
    Millis(bool),
    LongThread(bool),
    SetThread,
}

impl Method {
    const METHODS: &[(&str, &str, Self)] = &[
        ("<init>", CONSTRUCTOR, Self::Init),
        ("getLevel", LEVEL, Self::Get(LEVEL_FIELD)),
        ("setLevel", PUT_LEVEL, Self::Set(LEVEL_FIELD)),
        ("getMessage", STRING, Self::Get(MESSAGE)),
        ("setMessage", "(Ljava/lang/String;)V", Self::Set(MESSAGE)),
        ("getLoggerName", STRING, Self::Get(LOGGER)),
        ("setLoggerName", "(Ljava/lang/String;)V", Self::Set(LOGGER)),
        ("getResourceBundleName", STRING, Self::Get(BUNDLE_NAME)),
        (
            "setResourceBundleName",
            "(Ljava/lang/String;)V",
            Self::Set(BUNDLE_NAME),
        ),
        ("getResourceBundle", BUNDLE, Self::Get(BUNDLE_FIELD)),
        (
            "setResourceBundle",
            "(Ljava/util/ResourceBundle;)V",
            Self::Set(BUNDLE_FIELD),
        ),
        ("getThrown", "()Ljava/lang/Throwable;", Self::Get(THROWN)),
        ("setThrown", "(Ljava/lang/Throwable;)V", Self::Set(THROWN)),
        (
            "getParameters",
            "()[Ljava/lang/Object;",
            Self::Get(PARAMETERS),
        ),
        (
            "setParameters",
            "([Ljava/lang/Object;)V",
            Self::Set(PARAMETERS),
        ),
        ("getSourceClassName", STRING, Self::Get(SOURCE_CLASS)),
        (
            "setSourceClassName",
            "(Ljava/lang/String;)V",
            Self::Set(SOURCE_CLASS),
        ),
        ("getSourceMethodName", STRING, Self::Get(SOURCE_METHOD)),
        (
            "setSourceMethodName",
            "(Ljava/lang/String;)V",
            Self::Set(SOURCE_METHOD),
        ),
        ("getSequenceNumber", "()J", Self::Get(SEQUENCE)),
        ("setSequenceNumber", "(J)V", Self::Set(SEQUENCE)),
        ("getThreadID", "()I", Self::Get(SHORT_THREAD)),
        ("setThreadID", "(I)V", Self::SetThread),
        ("getLongThreadID", "()J", Self::LongThread(false)),
        (
            "setLongThreadID",
            "(J)Ljava/util/logging/LogRecord;",
            Self::LongThread(true),
        ),
        ("getInstant", GET_INSTANT, Self::Get(INSTANT)),
        ("setInstant", PUT_INSTANT, Self::Set(INSTANT)),
        ("getMillis", "()J", Self::Millis(false)),
        ("setMillis", "(J)V", Self::Millis(true)),
    ];

    pub(super) fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::METHODS
            .iter()
            .find_map(|&(method, signature, operation)| {
                ((method, signature) == (name, descriptor)).then_some(operation)
            })
    }

    pub(super) fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::METHODS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::LongThread(_) => 16,
            Self::Get(INSTANT) | Self::Set(INSTANT) => 9,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => return init(class, linker, code),
            Self::Get(index) => field(class, index, 0, code),
            Self::Set(index) => {
                if index == LEVEL_FIELD {
                    nonnull(1, linker, code);
                }
                if index == INSTANT {
                    code.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(
                            Builtin::Instant,
                            "toEpochMilli",
                            "()J",
                            linker,
                        )?),
                        W::Drop,
                    ]);
                }
                put(class, 0, index, [W::LocalGet(1)], code);
            }
            Self::SetThread => {
                put(class, 0, SHORT_THREAD, [W::LocalGet(1)], code);
                put(class, 0, THREAD, [W::LocalGet(1), W::I64ExtendI32S], code);
            }
            Self::LongThread(false) => field(class, THREAD, 0, code),
            Self::LongThread(true) => {
                put(class, 0, THREAD, [W::LocalGet(1)], code);
                short_thread(class, 1, 2, code);
                code.push(W::LocalGet(0));
                return Ok(vec![ValType::I32]);
            }
            Self::Millis(false) => {
                field(class, INSTANT, 0, code);
                code.push(W::Call(virtual_call(
                    Builtin::Instant,
                    "toEpochMilli",
                    "()J",
                    linker,
                )?));
            }
            Self::Millis(true) => {
                let instant = static_call(
                    class,
                    Builtin::Instant,
                    "ofEpochMilli",
                    "(J)Ljava/time/Instant;",
                    linker,
                )?;
                put(class, 0, INSTANT, [W::LocalGet(1), W::Call(instant)], code);
            }
        }
        Ok(vec![])
    }
}

fn init<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    put(class, 0, LEVEL_FIELD, [W::LocalGet(1)], code);
    put(class, 0, MESSAGE, [W::LocalGet(2)], code);
    let sequence = linker.log_record_sequence();
    put(class, 0, SEQUENCE, [W::GlobalGet(sequence)], code);
    code.extend([
        W::GlobalGet(sequence),
        W::I64Const(1),
        W::I64Add,
        W::GlobalSet(sequence),
    ]);
    let now = static_call(class, Builtin::Instant, "now", GET_INSTANT, linker)?;
    put(class, 0, INSTANT, [W::Call(now)], code);
    let current = static_call(
        class,
        Builtin::Thread,
        "currentThread",
        "()Ljava/lang/Thread;",
        linker,
    )?;
    code.extend([
        W::Call(current),
        W::Call(virtual_call(Builtin::Thread, "getId", "()J", linker)?),
        W::LocalSet(3),
    ]);
    put(class, 0, THREAD, [W::LocalGet(3)], code);
    short_thread(class, 3, 4, code);
    Ok(vec![ValType::I64, ValType::I32])
}

fn short_thread(class: u32, thread: u32, hash: u32, code: &mut Vec<W<'static>>) {
    let value = [
        W::LocalGet(thread),
        W::I64Const(i64::from(i32::MAX)),
        W::I64LeU,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(thread),
        W::I32WrapI64,
        W::Else,
        W::LocalGet(thread),
        W::I64Const(32),
        W::I64ShrU,
        W::LocalGet(thread),
        W::I64Xor,
        W::I32WrapI64,
        W::LocalTee(hash),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(hash),
        W::Else,
        W::I32Const(-1),
        W::LocalGet(hash),
        W::I32Sub,
        W::End,
        W::End,
    ];
    put(class, 0, SHORT_THREAD, value, code);
}

pub(super) fn static_call<R: Read + Seek>(
    from: u32,
    class: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        from,
        &MethodRef {
            class: class.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        class.is_interface(),
    )
}
