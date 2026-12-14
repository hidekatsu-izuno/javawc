//! Atomic reference and mark/stamp operations on the cooperative execution lane.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::bytecode::{concat, documents::virtual_call, exceptions};

use super::{
    Builtin, Class,
    Class::{AtomicMarkableReference, AtomicStampedReference},
    Linker,
    atomic_array::check_nonnull,
    cast, get, set,
};

const REFERENCE: u32 = 0;
const TAG: u32 = 1;
const MARK_CAS: &str = "(Ljava/lang/Object;Ljava/lang/Object;ZZ)Z";
const STAMP_CAS: &str = "(Ljava/lang/Object;Ljava/lang/Object;II)Z";

#[derive(Clone, Copy)]
pub(super) enum Method {
    Set,
    Reference,
    Tag,
    Get(Class),
    Compare,
    WeakCompare(Class),
    Attempt,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (AtomicMarkableReference, "<init>" | "set", "(Ljava/lang/Object;Z)V") => Self::Set,
        (AtomicStampedReference, "<init>" | "set", "(Ljava/lang/Object;I)V") => Self::Set,
        (AtomicMarkableReference | AtomicStampedReference, "getReference", "()Ljava/lang/Object;") => Self::Reference,
        (AtomicMarkableReference, "isMarked", "()Z") => Self::Tag,
        (AtomicStampedReference, "getStamp", "()I") => Self::Tag,
        (AtomicMarkableReference, "get", "([Z)Ljava/lang/Object;") => Self::Get(class),
        (AtomicStampedReference, "get", "([I)Ljava/lang/Object;") => Self::Get(class),
        (AtomicMarkableReference, "compareAndSet", MARK_CAS) => Self::Compare,
        (AtomicStampedReference, "compareAndSet", STAMP_CAS) => Self::Compare,
        (AtomicMarkableReference, "weakCompareAndSet", MARK_CAS) => Self::WeakCompare(class),
        (AtomicStampedReference, "weakCompareAndSet", STAMP_CAS) => Self::WeakCompare(class),
        (AtomicMarkableReference, "attemptMark", "(Ljava/lang/Object;Z)Z") => Self::Attempt,
        (AtomicStampedReference, "attemptStamp", "(Ljava/lang/Object;I)Z") => Self::Attempt,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        // No calls or yield points between the identity check and the two writes.
        let write = |field, local| {
            [
                W::LocalGet(0),
                cast(class),
                W::LocalGet(local),
                set(class, field),
            ]
        };
        match self {
            Self::Set => {
                code.extend(write(REFERENCE, 1));
                code.extend(write(TAG, 2));
            }
            Self::Reference => code.extend(get(class, REFERENCE, 0)),
            Self::Tag => code.extend(get(class, TAG, 0)),
            Self::Get(owner) => {
                let (array, kind, param) = if owner == AtomicMarkableReference {
                    ("[Z", "byte/boolean", "markHolder")
                } else {
                    ("[I", "int", "stampHolder")
                };
                let array = linker.classes.load(array)?;
                let release = linker.classes.target_release();
                let param = if release == 17 { "<parameter1>" } else { param };
                let null_message = (release >= 17)
                    .then(|| format!("Cannot store to {kind} array because \"{param}\" is null"));
                check_nonnull(1, null_message.as_deref(), linker, code);
                code.extend([
                    W::LocalGet(1),
                    cast(array),
                    W::ArrayLen,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                let message = if release == 8 {
                    "0"
                } else {
                    "Index 0 out of bounds for length 0"
                };
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::ArrayIndexOutOfBoundsException),
                    W::Call(concat::word(message, linker)),
                    code,
                );
                code.extend([W::End, W::LocalGet(1), cast(array), W::I32Const(0)]);
                code.extend(get(class, TAG, 0));
                code.push(W::ArraySet(array));
                code.extend(get(class, REFERENCE, 0));
            }
            Self::WeakCompare(owner) => {
                let descriptor = if owner == AtomicMarkableReference {
                    MARK_CAS
                } else {
                    STAMP_CAS
                };
                let compare = virtual_call(
                    Builtin::Concurrent(owner),
                    "compareAndSet",
                    descriptor,
                    linker,
                )?;
                code.extend((0..=4).map(W::LocalGet));
                code.push(W::Call(compare));
            }
            Self::Compare | Self::Attempt => {
                let compare = matches!(self, Self::Compare);
                code.extend(get(class, REFERENCE, 0));
                code.extend([W::LocalGet(1), W::RefEq]);
                if compare {
                    code.extend(get(class, TAG, 0));
                    code.extend([W::LocalGet(3), W::I32Eq, W::I32And]);
                }
                code.push(W::If(BlockType::Result(ValType::I32)));
                if compare {
                    code.extend(write(REFERENCE, 2));
                }
                code.extend(write(TAG, if compare { 4 } else { 2 }));
                code.extend([W::I32Const(1), W::Else, W::I32Const(0), W::End]);
            }
        }
        Ok(())
    }
}
