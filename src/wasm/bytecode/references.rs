//! Weak and soft referents are handles maintained by the collector.

use std::io::{Read, Seek};

use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::java::classfile::{ABSTRACT, FINAL, PROTECTED, PUBLIC, STATIC};
use crate::wasm::archive_runtime::Import;

use super::{
    Body, Signature, Value,
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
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
    Queue,
}

use Class::*;

impl Class {
    pub const ALL: [Self; 4] = [Reference, Weak, Soft, Queue];

    pub fn name(self) -> &'static str {
        match self {
            Reference => "java/lang/ref/Reference",
            Weak => "java/lang/ref/WeakReference",
            Soft => "java/lang/ref/SoftReference",
            Queue => "java/lang/ref/ReferenceQueue",
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            Weak | Soft => Builtin::Reference(Reference),
            _ => Builtin::Object,
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Reference => REFERENCE_FIELDS,
            Weak | Soft => &[],
            Queue => &[HOST, PAYLOAD],
        }
    }

    pub fn access(self) -> u16 {
        PUBLIC | if self == Reference { ABSTRACT } else { 0 }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    ReferenceConstructor {
        queue: bool,
        public: bool,
        soft: bool,
    },
    QueueConstructor,
    Get,
    RefersTo,
    Clear,
    Enqueue,
    IsEnqueued,
    Poll,
    Fence,
    Clone,
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (Reference | Weak | Soft, "<init>", "(Ljava/lang/Object;)V" | "(Ljava/lang/Object;Ljava/lang/ref/ReferenceQueue;)V") => Self::ReferenceConstructor { queue: descriptor != "(Ljava/lang/Object;)V", public: class != Reference, soft: class == Soft },
        (Queue, "<init>", "()V") => Self::QueueConstructor,
        (Reference | Soft, "get", "()Ljava/lang/Object;") => Self::Get,
        (Reference, "refersTo", "(Ljava/lang/Object;)Z") => Self::RefersTo,
        (Reference, "clear", "()V") => Self::Clear,
        (Reference, "enqueue", "()Z") => Self::Enqueue,
        (Reference, "isEnqueued", "()Z") => Self::IsEnqueued,
        (Reference, "clone", "()Ljava/lang/Object;") => Self::Clone,
        (Reference, "reachabilityFence", "(Ljava/lang/Object;)V") => Self::Fence,
        (Queue, "poll", "()Ljava/lang/ref/Reference;") => Self::Poll,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::RefersTo => 16,
            Self::Fence => 9,
            _ => 8,
        }
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::ReferenceConstructor { public: false, .. } => 0,
            Self::RefersTo => PUBLIC | FINAL,
            Self::Fence => PUBLIC | STATIC,
            Self::Clone => PROTECTED,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Body {
        let reference = linker.classes.load_builtin(Builtin::Reference(Reference));
        let queue_type = linker.classes.load_builtin(Builtin::Reference(Queue));
        let locals = match self {
            Self::ReferenceConstructor { queue, soft, .. } => {
                if queue {
                    put(reference, 0, OWNER_QUEUE, W::LocalGet(2), &mut code);
                }
                code.extend([
                    W::LocalGet(0),
                    cast(reference),
                    W::LocalGet(1),
                    W::LocalGet(0),
                ]);
                if queue {
                    code.extend([
                        W::LocalGet(2),
                        W::RefIsNull,
                        W::If(BlockType::Result(HOST)),
                        W::RefNull(HeapType::EXTERN),
                        W::Else,
                    ]);
                    code.extend(get(queue_type, 2, REGISTRATIONS));
                    code.push(W::End);
                } else {
                    code.push(W::RefNull(HeapType::EXTERN));
                }
                code.extend([
                    W::Call(linker.import(if soft {
                        Import::SoftReference
                    } else {
                        Import::WeakReference
                    })),
                    set(reference, HANDLE),
                ]);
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
                code.extend([W::LocalGet(0), W::Call(linker.reference(Helper::Drain))]);
                code.extend(get(queue_type, 0, HEAD));
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::Return,
                    W::End,
                ]);
                code.extend([W::LocalGet(0), cast(queue_type)]);
                code.extend(get(reference, 1, NEXT));
                code.push(set(queue_type, HEAD));
                put(reference, 1, NEXT, W::RefNull(NULL_REF), &mut code);
                put(reference, 1, STATE, W::I32Const(DEQUEUED), &mut code);
                code.push(W::LocalGet(1));
                vec![PAYLOAD]
            }
        };
        code.push(W::End);
        Body::new(locals, code)
    }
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
