//! ClassValue associations keyed by the actual Class mirror, including loader identity.
use super::*;
use crate::java::classfile::PROTECTED;
use crate::wasm::bytecode::{
    collections,
    documents::{cast, field, nonnull, virtual_call},
    threads,
};

const MAP: Builtin = Builtin::Collections(collections::Class::WeakHashMap);
const OWNER: Builtin = Builtin::Language(Class::ClassValue);
const MAP_LOCAL: u32 = 2;
const START: u32 = 3;
const CURRENT: u32 = 4;
const RESULT: u32 = 5;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Compute,
    Get,
    Remove,
}

impl Method {
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Init => PROTECTED,
            Self::Compute => PROTECTED | ABSTRACT,
            Self::Get | Self::Remove => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Compute => {
                code.push(W::Unreachable);
                return Ok(vec![]);
            }
            Self::Init => {
                let map = linker.builtin_instance(MAP);
                let init = linker
                    .construct(
                        class,
                        &MethodRef {
                            class: MAP.name().into(),
                            name: "<init>".into(),
                            descriptor: "()V".into(),
                        },
                        map,
                        map,
                    )?
                    .context("WeakHashMap constructor")?;
                code.extend([
                    W::StructNewDefault(map),
                    W::LocalTee(1),
                    W::Call(init),
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: 0,
                    },
                ]);
                return Ok(vec![PAYLOAD]);
            }
            _ => {}
        }

        nonnull(1, linker, code);
        field(class, 0, 0, code);
        code.push(W::LocalSet(MAP_LOCAL));
        let get = virtual_call(MAP, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", linker)?;
        let put = virtual_call(
            MAP,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            linker,
        )?;
        // An Object[1] is an installed result (including null). A long[1] is a
        // unique removal token that records the removing thread without retaining it.
        let entry = linker.classes.load("[Ljava/lang/Object;")?;
        let token = linker.classes.load("[J")?;
        let modern = linker.classes.target_release() >= 25;
        let read = [W::LocalGet(MAP_LOCAL), W::LocalGet(1), W::Call(get)];
        if matches!(self, Self::Remove) {
            if !modern {
                // Older JDKs ignore removal while the first computation is pending.
                code.extend(read);
                code.extend([
                    W::RefTestNonNull(HeapType::Concrete(entry)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
            }
            code.extend([W::LocalGet(MAP_LOCAL), W::LocalGet(1)]);
            if modern {
                thread_id(linker, code);
            } else {
                code.push(W::I64Const(0));
            }
            code.extend([
                W::ArrayNewFixed {
                    array_type_index: token,
                    array_size: 1,
                },
                W::Call(put),
                W::Drop,
            ]);
            return Ok(vec![PAYLOAD]);
        }

        let compute = linker
            .virtual_call(
                class,
                &MethodRef {
                    class: OWNER.name().into(),
                    name: "computeValue".into(),
                    descriptor: "(Ljava/lang/Class;)Ljava/lang/Object;".into(),
                },
                false,
            )?
            .0;
        code.push(W::Loop(BlockType::Empty));
        code.extend(read.clone());
        return_installed(START, entry, code);
        // The override can recurse, call remove, or yield to another thread.
        // Re-read the association before publishing any result.
        if modern {
            exceptions::open_catch(code);
        }
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(compute),
            W::LocalSet(RESULT),
        ]);
        code.extend(read.clone());
        return_installed(CURRENT, entry, code);
        code.extend([
            W::LocalGet(START),
            W::LocalGet(CURRENT),
            W::RefEq,
            W::I32Eqz,
        ]);
        if modern {
            code.extend([
                W::If(BlockType::Empty),
                W::LocalGet(CURRENT),
                cast(token),
                W::I32Const(0),
                W::ArrayGet(token),
            ]);
            thread_id(linker, code);
            // Retry only if a different thread removed the association.
            code.extend([W::I64Ne, W::BrIf(3), W::End]);
        } else {
            code.push(W::BrIf(0));
        }
        code.extend([
            W::LocalGet(MAP_LOCAL),
            W::LocalGet(1),
            W::LocalGet(RESULT),
            W::ArrayNewFixed {
                array_type_index: entry,
                array_size: 1,
            },
            W::Call(put),
            W::Drop,
            W::LocalGet(RESULT),
            W::Return,
        ]);
        if modern {
            exceptions::close_catch(code);
            code.push(W::LocalSet(RESULT));
            code.extend(read);
            return_installed(CURRENT, entry, code);
            for kind in [Builtin::Error, Builtin::RuntimeException] {
                let ty = linker.classes.load_builtin(kind);
                code.extend([
                    W::LocalGet(RESULT),
                    W::RefTestNonNull(HeapType::Concrete(ty)),
                    W::If(BlockType::Empty),
                    W::LocalGet(RESULT),
                    W::Throw(exceptions::TAG),
                    W::End,
                ]);
            }
            let error = linker.exception(Builtin::Error);
            exceptions::wrap_cause(error, RESULT, linker, code)?;
            code.push(W::Throw(exceptions::TAG));
        }
        code.extend([W::End, W::Unreachable]);
        Ok(vec![PAYLOAD; 4])
    }
}

fn return_installed(local: u32, entry: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalTee(local),
        W::RefTestNonNull(HeapType::Concrete(entry)),
        W::If(BlockType::Empty),
        W::LocalGet(local),
        cast(entry),
        W::I32Const(0),
        W::ArrayGet(entry),
        W::Return,
        W::End,
    ]);
}

fn thread_id<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let thread = linker.classes.load_builtin(Builtin::Thread);
    code.extend([
        W::Call(linker.current_thread()),
        cast(thread),
        W::StructGet {
            struct_type_index: thread,
            field_index: threads::ID,
        },
    ]);
}
