//! Reentrant monitors for the archive runtime's guest threads.

use std::io::{Read, Seek};

use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use super::{
    Body, Signature, Value,
    classes::OBJECT,
    documents::nonnull,
    exceptions::{self, Builtin, PAYLOAD, TAG},
    link::Linker,
};

const OBJECT_FIELD: u32 = 0;
const DEPTH: u32 = 1;
const NEXT: u32 = 2;
const OWNER: u32 = 3;
pub(super) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD];

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(super) enum Operation {
    Enter,
    Exit,
    Release,
    Holds,
    Free,
}

impl Operation {
    pub fn emit<R: Read + Seek>(self, linker: &mut Linker<R>) -> (Signature, Body) {
        const RECEIVER: u32 = 0;
        const ENTRY: u32 = 1;
        const PREVIOUS: u32 = 2;
        const DEPTH_AFTER: u32 = 3;
        let class = linker.builtin_instance(Builtin::MonitorEntry);
        let table = linker.monitor_table();
        let mut code = Vec::new();
        nonnull(RECEIVER, linker, &mut code);
        code.extend([
            W::GlobalGet(table),
            W::LocalSet(ENTRY),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(ENTRY),
            W::RefIsNull,
            W::BrIf(1),
            W::LocalGet(RECEIVER),
        ]);
        get(class, ENTRY, OBJECT_FIELD, &mut code);
        code.extend([W::RefEq, W::If(BlockType::Empty)]);
        match self {
            Self::Enter => {
                get(class, ENTRY, OWNER, &mut code);
                code.extend([
                    W::Call(linker.current_thread()),
                    W::RefEq,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(RECEIVER),
                    W::Call(linker.monitor_contention()),
                    W::GlobalGet(table),
                    W::LocalSet(ENTRY),
                    W::Br(2),
                    W::End,
                ]);
                code.extend([W::LocalGet(ENTRY), cast(class)]);
                get(class, ENTRY, DEPTH, &mut code);
                code.extend([W::I32Const(1), W::I32Add, set(class, DEPTH)]);
            }
            Self::Exit | Self::Release => {
                get(class, ENTRY, OWNER, &mut code);
                code.extend([
                    W::Call(linker.current_thread()),
                    W::RefEq,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::IllegalMonitorStateException),
                ));
                code.push(W::End);
                get(class, ENTRY, DEPTH, &mut code);
                if matches!(self, Self::Release) {
                    code.extend([W::LocalSet(DEPTH_AFTER), W::I32Const(1)]);
                } else {
                    code.extend([
                        W::I32Const(1),
                        W::I32Sub,
                        W::LocalTee(DEPTH_AFTER),
                        W::I32Eqz,
                    ]);
                }
                code.extend([
                    W::If(BlockType::Empty),
                    W::LocalGet(PREVIOUS),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                get(class, ENTRY, NEXT, &mut code);
                code.extend([
                    W::GlobalSet(table),
                    W::Else,
                    W::LocalGet(PREVIOUS),
                    cast(class),
                ]);
                get(class, ENTRY, NEXT, &mut code);
                code.extend([
                    set(class, NEXT),
                    W::End,
                    W::Else,
                    W::LocalGet(ENTRY),
                    cast(class),
                    W::LocalGet(DEPTH_AFTER),
                    set(class, DEPTH),
                    W::End,
                ]);
                if matches!(self, Self::Release) {
                    code.push(W::LocalGet(DEPTH_AFTER));
                }
            }
            Self::Holds => {
                get(class, ENTRY, OWNER, &mut code);
                code.extend([W::Call(linker.current_thread()), W::RefEq]);
            }
            Self::Free => code.push(W::I32Const(0)),
        }
        code.extend([W::Return, W::End]);
        if matches!(self, Self::Exit | Self::Release) {
            code.extend([W::LocalGet(ENTRY), W::LocalSet(PREVIOUS)]);
        }
        get(class, ENTRY, NEXT, &mut code);
        code.extend([W::LocalSet(ENTRY), W::Br(0), W::End, W::End]);

        match self {
            Self::Enter => code.extend([
                W::LocalGet(RECEIVER),
                W::I32Const(1),
                W::GlobalGet(table),
                W::Call(linker.current_thread()),
                W::StructNew(class),
                W::GlobalSet(table),
            ]),
            Self::Exit | Self::Release => code.extend(exceptions::throw_new(
                linker.exception(Builtin::IllegalMonitorStateException),
            )),
            Self::Holds => code.push(W::I32Const(0)),
            Self::Free => code.push(W::I32Const(1)),
        }
        code.push(W::End);
        let signature = Signature {
            params: vec![Value::Ref(OBJECT)],
            result: matches!(self, Self::Holds | Self::Free | Self::Release).then_some(Value::Int),
        };
        let locals = if matches!(self, Self::Exit | Self::Release) {
            vec![PAYLOAD, PAYLOAD, ValType::I32]
        } else {
            vec![PAYLOAD]
        };
        (signature, Body::new(locals, code))
    }
}

pub(super) fn wrap<R: Read + Seek>(
    signature: &Signature,
    target: u32,
    lock: Vec<W<'static>>,
    linker: &mut Linker<R>,
) -> Body {
    let monitor = signature.params.len() as u32;
    let caught = monitor + 1;
    let result = caught + 1;
    let exit = linker.monitor(Operation::Exit);
    let mut code = lock;
    code.extend([
        W::LocalTee(monitor),
        W::Call(linker.monitor(Operation::Enter)),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(&mut code);
    code.extend((0..monitor).map(W::LocalGet));
    code.push(W::Call(target));
    if signature.result.is_some() {
        code.push(W::LocalSet(result));
    }
    code.push(W::Br(2));
    exceptions::close_catch(&mut code);
    code.extend([
        W::LocalSet(caught),
        W::LocalGet(monitor),
        W::Call(exit),
        W::LocalGet(caught),
        W::Throw(TAG),
        W::End,
        W::LocalGet(monitor),
        W::Call(exit),
    ]);
    if signature.result.is_some() {
        code.push(W::LocalGet(result));
    }
    code.push(W::End);
    let locals = [PAYLOAD, PAYLOAD]
        .into_iter()
        .chain(signature.result.map(Value::wasm));
    Body::new(locals, code)
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn get(class: u32, local: u32, field_index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]);
}

fn set(class: u32, field_index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index,
    }
}
