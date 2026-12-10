//! Reference handles maintained by the collector.

mod cleaner;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::java::classfile::{ABSTRACT, FINAL, INTERFACE, PROTECTED, PUBLIC, STATIC};
use crate::wasm::archive_runtime::Import;

use super::{
    Body, Signature, Value, concat,
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    threads::scheduler,
};

const HANDLE: u32 = 0;
const OWNER_QUEUE: u32 = 1;
const NEXT: u32 = 2;
const STATE: u32 = 3;
const REGISTRATIONS: u32 = 0;
const HEAD: u32 = 1;
const ENQUEUED: i32 = 1;
const DEQUEUED: i32 = 2;
const HOST: ValType = ValType::Ref(RefType::EXTERNREF);
pub(super) const REFERENCE_FIELDS: &[ValType] = &[HOST, PAYLOAD, PAYLOAD, ValType::I32];

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    Reference,
    Weak,
    Soft,
    Phantom,
    Queue,
    Cleaner,
    CleanerFactory,
    Cleanable,
    CleanerState,
    CleanerPhantom,
    CleanerAction,
    CleanerSentinel,
}

use Class::*;

impl Class {
    pub const ALL: [Self; 12] = [
        Reference,
        Weak,
        Soft,
        Phantom,
        Queue,
        Cleaner,
        CleanerFactory,
        Cleanable,
        CleanerState,
        CleanerPhantom,
        CleanerAction,
        CleanerSentinel,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Reference => "java/lang/ref/Reference",
            Weak => "java/lang/ref/WeakReference",
            Soft => "java/lang/ref/SoftReference",
            Phantom => "java/lang/ref/PhantomReference",
            Queue => "java/lang/ref/ReferenceQueue",
            Cleaner => "java/lang/ref/Cleaner",
            CleanerFactory => "jdk/internal/ref/CleanerFactory",
            Cleanable => "java/lang/ref/Cleaner$Cleanable",
            CleanerState => "jdk/internal/ref/CleanerImpl",
            CleanerPhantom => "jdk/internal/ref/PhantomCleanable",
            CleanerAction => "jdk/internal/ref/CleanerImpl$PhantomCleanableRef",
            CleanerSentinel => "jdk/internal/ref/CleanerImpl$CleanerCleanable",
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            Weak | Soft | Phantom => Builtin::Reference(Reference),
            CleanerPhantom => Builtin::Reference(Phantom),
            CleanerAction | CleanerSentinel => Builtin::Reference(CleanerPhantom),
            _ => Builtin::Object,
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Reference => REFERENCE_FIELDS,
            Weak | Soft | Phantom => &[],
            Queue => &[HOST, PAYLOAD],
            _ => cleaner::fields(self),
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Reference | CleanerPhantom => PUBLIC | ABSTRACT,
            Cleaner | CleanerFactory | CleanerState | CleanerAction => PUBLIC | FINAL,
            CleanerSentinel => FINAL,
            Cleanable => PUBLIC | ABSTRACT | INTERFACE,
            _ => PUBLIC,
        }
    }

    pub fn since(self) -> u16 {
        match self {
            Reference | Weak | Soft | Phantom | Queue => 8,
            _ => 9,
        }
    }

    pub fn interfaces(self) -> &'static [Builtin] {
        match self {
            CleanerState => &[Builtin::Sam(super::sam::RUNNABLE)],
            CleanerPhantom => &[Builtin::Reference(Cleanable)],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    ReferenceConstructor {
        queue: bool,
        public: bool,
        import: Import,
    },
    QueueConstructor,
    Get,
    PhantomGet,
    RefersTo,
    Clear,
    Enqueue,
    IsEnqueued,
    Poll,
    Remove(bool),
    Fence,
    Clone,
    Cleaning(Class, cleaner::Method),
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (Reference | Weak | Soft, "<init>", "(Ljava/lang/Object;)V" | "(Ljava/lang/Object;Ljava/lang/ref/ReferenceQueue;)V") => Self::ReferenceConstructor { queue: descriptor != "(Ljava/lang/Object;)V", public: class != Reference, import: if class == Soft { Import::SoftReference } else { Import::WeakReference } },
        (Phantom, "<init>", "(Ljava/lang/Object;Ljava/lang/ref/ReferenceQueue;)V") => Self::ReferenceConstructor { queue: true, public: true, import: Import::PhantomReference },
        (Queue, "<init>", "()V") => Self::QueueConstructor,
        (Reference | Soft, "get", "()Ljava/lang/Object;") => Self::Get,
        (Phantom, "get", "()Ljava/lang/Object;") => Self::PhantomGet,
        (Reference, "refersTo", "(Ljava/lang/Object;)Z") => Self::RefersTo,
        (Reference, "clear", "()V") => Self::Clear,
        (Reference, "enqueue", "()Z") => Self::Enqueue,
        (Reference, "isEnqueued", "()Z") => Self::IsEnqueued,
        (Reference, "clone", "()Ljava/lang/Object;") => Self::Clone,
        (Reference, "reachabilityFence", "(Ljava/lang/Object;)V") => Self::Fence,
        (Queue, "poll", "()Ljava/lang/ref/Reference;") => Self::Poll,
        (Queue, "remove", "()Ljava/lang/ref/Reference;" | "(J)Ljava/lang/ref/Reference;") => Self::Remove(descriptor.starts_with("(J")),
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor).or_else(|| {
            cleaner::Method::operation(class, name, descriptor)
                .map(|method| Self::Cleaning(class, method))
        })
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class).chain(cleaner::Method::operation_signatures(class))
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::RefersTo => 16,
            Self::Fence => 9,
            Self::Cleaning(..) => 9,
            _ => 8,
        }
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::ReferenceConstructor { public: false, .. } => 0,
            Self::RefersTo => PUBLIC | FINAL,
            Self::Fence => PUBLIC | STATIC,
            Self::Clone => PROTECTED,
            Self::Cleaning(class, method) => method.access(class),
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        if let Self::Cleaning(_, method) = self {
            return method.emit(class, linker, code);
        }
        let reference = linker.classes.load_builtin(Builtin::Reference(Reference));
        let queue_type = linker.classes.load_builtin(Builtin::Reference(Queue));
        let locals = match self {
            Self::ReferenceConstructor { queue, import, .. } => {
                register_reference(queue.then_some(2), import, linker, &mut code);
                Vec::new()
            }
            Self::QueueConstructor => {
                put(
                    queue_type,
                    0,
                    REGISTRATIONS,
                    W::Call(linker.import(Import::WeakQueue)),
                    &mut code,
                );
                Vec::new()
            }
            Self::Get | Self::RefersTo => {
                referent(reference, 0, linker, &mut code);
                if matches!(self, Self::RefersTo) {
                    code.extend([W::LocalGet(1), W::RefEq]);
                }
                Vec::new()
            }
            Self::PhantomGet => {
                code.push(W::RefNull(NULL_REF));
                Vec::new()
            }
            Self::Clear | Self::Enqueue => {
                code.extend(get(reference, 0, HANDLE));
                code.push(W::Call(linker.import(Import::WeakClear)));
                if matches!(self, Self::Enqueue) {
                    code.extend([W::LocalGet(0), W::Call(linker.reference(Helper::Enqueue))]);
                }
                Vec::new()
            }
            Self::IsEnqueued => {
                code.extend(get(reference, 0, OWNER_QUEUE));
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Call(linker.reference(Helper::Drain)),
                    W::End,
                ]);
                code.extend(get(reference, 0, STATE));
                code.extend([W::I32Const(ENQUEUED), W::I32Eq]);
                vec![PAYLOAD]
            }
            Self::Fence => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(linker.import(Import::ReachabilityFence)),
                ]);
                Vec::new()
            }
            Self::Clone => {
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::CloneNotSupportedException),
                ));
                Vec::new()
            }
            Self::Poll => {
                code.extend([W::LocalGet(0), W::Call(linker.reference(Helper::Poll))]);
                Vec::new()
            }
            Self::Remove(timed) => remove(timed, linker, &mut code),
            Self::Cleaning(..) => unreachable!("cleaning operations use their declaring class"),
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn register_reference<R: Read + Seek>(
    queue: Option<u32>,
    import: Import,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let reference = linker.classes.load_builtin(Builtin::Reference(Reference));
    if let Some(queue) = queue {
        put(reference, 0, OWNER_QUEUE, W::LocalGet(queue), code);
    }
    code.extend([
        W::LocalGet(0),
        cast(reference),
        W::LocalGet(1),
        W::LocalGet(0),
    ]);
    if let Some(queue) = queue {
        let queue_type = linker.classes.load_builtin(Builtin::Reference(Queue));
        code.extend([
            W::LocalGet(queue),
            W::RefIsNull,
            W::If(BlockType::Result(HOST)),
            W::RefNull(HeapType::EXTERN),
            W::Else,
        ]);
        code.extend(get(queue_type, queue, REGISTRATIONS));
        code.push(W::End);
    } else {
        code.push(W::RefNull(HeapType::EXTERN));
    }
    code.extend([W::Call(linker.import(import)), set(reference, HANDLE)]);
}

pub(super) fn referent<R: Read + Seek>(
    class: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(get(class, local, HANDLE));
    code.push(W::Call(linker.import(Import::WeakGet)));
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(super) enum Helper {
    Enqueue,
    Drain,
    Poll,
    Ready,
}

impl Helper {
    pub fn emit<R: Read + Seek>(self, linker: &mut Linker<R>) -> (Signature, Body) {
        let reference = linker.classes.load_builtin(Builtin::Reference(Reference));
        let queue_type = linker.classes.load_builtin(Builtin::Reference(Queue));
        let mut code = Vec::new();
        let (param, result) = match self {
            Self::Enqueue => {
                code.extend(get(reference, 0, OWNER_QUEUE));
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                put(reference, 0, OWNER_QUEUE, W::RefNull(NULL_REF), &mut code);
                put(reference, 0, STATE, W::I32Const(ENQUEUED), &mut code);
                code.extend([W::LocalGet(0), cast(reference)]);
                code.extend(get(queue_type, 1, HEAD));
                code.push(set(reference, NEXT));
                put(queue_type, 1, HEAD, W::LocalGet(0), &mut code);
                code.push(W::I32Const(1));
                (Value::Ref(reference), Some(Value::Int))
            }
            Self::Drain => {
                code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
                code.extend(get(queue_type, 0, REGISTRATIONS));
                code.extend([
                    W::RefAsNonNull,
                    W::Call(linker.import(Import::WeakTake)),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::BrIf(1),
                    W::LocalGet(1),
                    W::Call(linker.reference(Self::Enqueue)),
                    W::Drop,
                    W::Br(0),
                    W::End,
                    W::End,
                ]);
                (Value::Ref(queue_type), None)
            }
            Self::Poll => {
                ready(queue_type, linker, &mut code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                    cast(queue_type),
                ]);
                code.extend(get(reference, 1, NEXT));
                code.push(set(queue_type, HEAD));
                put(reference, 1, NEXT, W::RefNull(NULL_REF), &mut code);
                put(reference, 1, STATE, W::I32Const(DEQUEUED), &mut code);
                code.push(W::LocalGet(1));
                (Value::Ref(queue_type), Some(Value::Ref(reference)))
            }
            Self::Ready => {
                ready(queue_type, linker, &mut code);
                code.extend([W::RefIsNull, W::I32Eqz]);
                (Value::Ref(queue_type), Some(Value::Int))
            }
        };
        code.push(W::End);
        (
            Signature {
                params: vec![param],
                result,
            },
            Body::new([PAYLOAD], code),
        )
    }
}

fn ready<R: Read + Seek>(queue: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), W::Call(linker.reference(Helper::Drain))]);
    code.extend(get(queue, 0, HEAD));
}

pub(super) fn remove<R: Read + Seek>(
    timed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let end = 1 + u32::from(timed);
    let value = end + 1;
    if timed {
        code.extend([
            W::LocalGet(1),
            W::I64Const(0),
            W::I64LtS,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::Call(concat::word("Negative timeout value", linker)),
            code,
        );
        code.push(W::End);
    }
    code.extend([
        if timed {
            W::LocalGet(1)
        } else {
            W::I64Const(0)
        },
        W::I32Const(0),
        W::Call(linker.thread_op(scheduler::Operation::Deadline)),
        W::LocalSet(end),
        W::Loop(BlockType::Empty),
        W::LocalGet(0),
        W::Call(linker.reference(Helper::Poll)),
        W::LocalTee(value),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(value),
        W::Return,
        W::End,
        W::LocalGet(end),
        W::I64Eqz,
        W::I32Eqz,
        W::LocalGet(end),
        W::I32Const(1),
        W::Call(linker.import(Import::SystemTime)),
        W::I64LeS,
        W::I32And,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::LocalGet(end),
        W::Call(linker.thread_op(scheduler::Operation::ParkReference)),
        W::Br(0),
        W::End,
        W::Unreachable,
    ]);
    vec![ValType::I64, PAYLOAD]
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn get(class: u32, local: u32, field_index: u32) -> [W<'static>; 3] {
    [
        W::LocalGet(local),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]
}

fn set(class: u32, field_index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index,
    }
}

fn put(class: u32, local: u32, field: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(local), cast(class), value, set(class, field)]);
}
