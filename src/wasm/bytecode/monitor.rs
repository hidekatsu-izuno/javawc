//! Reentrant monitors for the archive runtime's guest threads.

mod trace;

use std::io::{Read, Seek};

use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use super::{
    Body, Signature, Value,
    classes::OBJECT,
    documents::nonnull,
    exceptions::{self, Builtin, PAYLOAD, TAG},
    link::Linker,
    threads::contention::Event,
};

pub(super) use trace::{Action as TraceAction, FIELDS as ACQUISITION_FIELDS};

const OBJECT_FIELD: u32 = 0;
const DEPTH: u32 = 1;
const NEXT: u32 = 2;
const OWNER: u32 = 3;
const ACQUISITIONS: u32 = 4;
pub(super) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD];

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(super) enum Operation {
    Enter,
    Exit,
    ExitTracked,
    Release,
    Holds,
    Free,
    Owner,
    Tracking(TraceAction),
}

impl Operation {
    pub fn emit<R: Read + Seek>(self, linker: &mut Linker<R>) -> (Signature, Body) {
        if let Self::Tracking(action) = self {
            return action.emit(linker);
        }
        const RECEIVER: u32 = 0;
        const ENTRY: u32 = 1;
        const PREVIOUS: u32 = 2;
        const DEPTH_AFTER: u32 = 3;
        const CONTENDER: u32 = 2;
        const WAS_BLOCKED: u32 = 3;
        let exiting = matches!(self, Self::Exit | Self::ExitTracked | Self::Release);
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
                    W::LocalTee(CONTENDER),
                    W::RefEq,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    // Private i31 class initialization keys are not Java monitors.
                    W::LocalGet(RECEIVER),
                    W::RefTestNonNull(HeapType::I31),
                    W::LocalGet(WAS_BLOCKED),
                    W::I32Or,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                Event::Blocked.start(CONTENDER, linker, &mut code);
                code.extend([
                    W::I32Const(1),
                    W::LocalSet(WAS_BLOCKED),
                    W::End,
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
                finish_enter(CONTENDER, WAS_BLOCKED, linker, &mut code);
            }
            Self::Exit | Self::ExitTracked | Self::Release => {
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
                ]);
                if self == Self::ExitTracked {
                    let acquisition = linker.classes.load_builtin(Builtin::MonitorAcquisition);
                    get(class, ENTRY, ACQUISITIONS, &mut code);
                    code.extend([
                        W::LocalTee(PREVIOUS),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::LocalGet(ENTRY),
                        cast(class),
                    ]);
                    get(acquisition, PREVIOUS, trace::OLDER, &mut code);
                    code.extend([set(class, ACQUISITIONS), W::End]);
                }
                code.push(W::End);
                if matches!(self, Self::Release) {
                    code.push(W::LocalGet(DEPTH_AFTER));
                }
            }
            Self::Holds => {
                get(class, ENTRY, OWNER, &mut code);
                code.extend([W::Call(linker.current_thread()), W::RefEq]);
            }
            Self::Free => code.push(W::I32Const(0)),
            Self::Owner => get(class, ENTRY, OWNER, &mut code),
            Self::Tracking(_) => unreachable!("monitor tracing dispatches separately"),
        }
        code.extend([W::Return, W::End]);
        if exiting {
            code.extend([W::LocalGet(ENTRY), W::LocalSet(PREVIOUS)]);
        }
        get(class, ENTRY, NEXT, &mut code);
        code.extend([W::LocalSet(ENTRY), W::Br(0), W::End, W::End]);

        match self {
            Self::Enter => {
                code.extend([
                    W::LocalGet(RECEIVER),
                    W::I32Const(1),
                    W::GlobalGet(table),
                    W::Call(linker.current_thread()),
                    W::RefNull(super::link::NULL_REF),
                    W::StructNew(class),
                    W::GlobalSet(table),
                ]);
                finish_enter(CONTENDER, WAS_BLOCKED, linker, &mut code);
            }
            Self::Exit | Self::ExitTracked | Self::Release => code.extend(exceptions::throw_new(
                linker.exception(Builtin::IllegalMonitorStateException),
            )),
            Self::Holds => code.push(W::I32Const(0)),
            Self::Free => code.push(W::I32Const(1)),
            Self::Owner => code.push(W::RefNull(super::link::NULL_REF)),
            Self::Tracking(_) => unreachable!("monitor tracing dispatches separately"),
        }
        code.push(W::End);
        let signature = Signature {
            params: vec![Value::Ref(OBJECT)],
            result: match self {
                Self::Holds | Self::Free | Self::Release => Some(Value::Int),
                Self::Owner => Some(Value::Ref(OBJECT)),
                _ => None,
            },
        };
        let locals = if exiting || matches!(self, Self::Enter) {
            vec![PAYLOAD, PAYLOAD, ValType::I32]
        } else {
            vec![PAYLOAD]
        };
        (signature, Body::new(locals, code))
    }
}

fn finish_enter<R: Read + Seek>(
    contender: u32,
    blocked: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(blocked), W::If(BlockType::Empty)]);
    Event::Blocked.finish(contender, linker, code);
    code.push(W::End);
}

pub(super) fn first<R: Read + Seek>(
    cursor: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::GlobalGet(linker.monitor_table()), W::LocalSet(cursor)]);
}

pub(super) fn held<R: Read + Seek>(
    cursor: u32,
    [owner, object, acquisitions]: [u32; 3],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = linker.classes.load_builtin(Builtin::MonitorEntry);
    for (field, local) in [
        (OWNER, owner),
        (OBJECT_FIELD, object),
        (ACQUISITIONS, acquisitions),
        (NEXT, cursor),
    ] {
        get(class, cursor, field, code);
        code.push(W::LocalSet(local));
    }
}

pub(super) fn site<R: Read + Seek>(
    cursor: u32,
    height: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = linker.classes.load_builtin(Builtin::MonitorAcquisition);
    get(class, cursor, trace::HEIGHT, code);
    code.push(W::LocalSet(height));
    get(class, cursor, trace::OLDER, code);
    code.push(W::LocalSet(cursor));
}

pub(super) fn wrap<R: Read + Seek>(
    signature: &Signature,
    target: u32,
    lock: Vec<W<'static>>,
    tracked: bool,
    linker: &mut Linker<R>,
) -> Body {
    let monitor = signature.params.len() as u32;
    let caught = monitor + 1;
    let result = caught + 1;
    let enter = if tracked {
        Operation::Tracking(TraceAction::Enter(true))
    } else {
        Operation::Enter
    };
    let exit = linker.monitor(if tracked {
        Operation::ExitTracked
    } else {
        Operation::Exit
    });
    let mut code = lock;
    code.extend([
        W::LocalTee(monitor),
        W::Call(linker.monitor(enter)),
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
