//! Observer snapshots and submission-order independent completion queues.
use super::{Class, Class::*, executor_bulk, future_task};
use crate::java::classfile::{ABSTRACT, MethodRef, PROTECTED, PUBLIC, SYNCHRONIZED};
use crate::wasm::bytecode::{
    collections::{self, Class as C},
    documents::{cast, field, nonnull, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    sam,
};
use W::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

const LIST: Builtin = Builtin::Collections(C::ArrayList);
const BLOCK: Builtin = Builtin::Concurrent(BlockingQueue);
const GET: &str = "()Ljava/util/concurrent/Future;";
const POLL: &str = "(JLjava/util/concurrent/TimeUnit;)Ljava/util/concurrent/Future;";
const SUBMIT: &str = "(Ljava/util/concurrent/Callable;)Ljava/util/concurrent/Future;";
const RUN: &str = "(Ljava/lang/Runnable;Ljava/lang/Object;)Ljava/util/concurrent/Future;";
const E: BlockType = BlockType::Empty;
use crate::wasm::bytecode::Code;

#[derive(Clone, Copy)]
pub(super) enum Method {
    Abstract,
    ListInit,
    Add,
    Remove,
    Clear,
    Count,
    Notify(bool),
    Changed(Option<bool>),
    QueueInit(bool),
    Submit(bool),
    Receive(bool, bool),
}
impl Method {
    runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Self;
    (Observer,"update","(Ljava/util/Observable;Ljava/lang/Object;)V")=>Self::Abstract,
    (Observable,"<init>","()V")=>Self::ListInit,
    (Observable,"addObserver","(Ljava/util/Observer;)V")=>Self::Add,
    (Observable,"deleteObserver","(Ljava/util/Observer;)V")=>Self::Remove,
    (Observable,"deleteObservers","()V")=>Self::Clear,
    (Observable,"countObservers","()I")=>Self::Count,
    (Observable,"setChanged"|"clearChanged","()V")=>Self::Changed(Some(name=="setChanged")),
    (Observable,"hasChanged","()Z")=>Self::Changed(None),
    (Observable,"notifyObservers","()V"|"(Ljava/lang/Object;)V")=>Self::Notify(descriptor=="()V"),
    (TransferQueue,"transfer","(Ljava/lang/Object;)V")=>Self::Abstract,
    (TransferQueue,"tryTransfer","(Ljava/lang/Object;)Z"|"(Ljava/lang/Object;JLjava/util/concurrent/TimeUnit;)Z")=>Self::Abstract,
    (TransferQueue,"hasWaitingConsumer","()Z")=>Self::Abstract,
    (TransferQueue,"getWaitingConsumerCount","()I")=>Self::Abstract,
    (CompletionService,"submit",SUBMIT|RUN)=>Self::Abstract,
    (CompletionService,"take",GET)=>Self::Abstract,
    (CompletionService,"poll",GET|POLL)=>Self::Abstract,
    (ExecutorCompletionService,"<init>","(Ljava/util/concurrent/Executor;)V"|"(Ljava/util/concurrent/Executor;Ljava/util/concurrent/BlockingQueue;)V")=>Self::QueueInit(descriptor=="(Ljava/util/concurrent/Executor;)V"),
    (ExecutorCompletionService,"submit",SUBMIT|RUN)=>Self::Submit(descriptor==RUN),
    (ExecutorCompletionService,"take",GET)=>Self::Receive(true,false),
    (ExecutorCompletionService,"poll",GET|POLL)=>Self::Receive(false,descriptor==POLL),
    }
    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Changed(Some(_)) => PROTECTED | SYNCHRONIZED,
            Self::Add | Self::Remove | Self::Clear | Self::Count | Self::Changed(None) => {
                PUBLIC | SYNCHRONIZED
            }
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        let store = |slot, v| {
            [
                LocalGet(0),
                cast(id),
                v,
                StructSet {
                    struct_type_index: id,
                    field_index: slot,
                },
            ]
        };
        match self {
            Self::Abstract => c.push(Unreachable),
            Self::ListInit => {
                let (ty, init) = collections::constructor(id, LIST, "()V", l)?;
                c.extend([StructNewDefault(ty), LocalTee(1), Call(init)]);
                c.extend(store(0, LocalGet(1)));
                return Ok(vec![PAYLOAD]);
            }
            Self::Add | Self::Remove => {
                if matches!(self, Self::Add) {
                    nonnull(1, l, c);
                    field(id, 0, 0, c);
                    c.extend([
                        LocalGet(1),
                        Call(virtual_call(LIST, "contains", "(Ljava/lang/Object;)Z", l)?),
                        If(E),
                        Return,
                        End,
                    ]);
                }
                field(id, 0, 0, c);
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(
                        LIST,
                        if matches!(self, Self::Add) {
                            "add"
                        } else {
                            "remove"
                        },
                        "(Ljava/lang/Object;)Z",
                        l,
                    )?),
                    Drop,
                ]);
            }
            Self::Clear | Self::Count => {
                let (name, desc) = if matches!(self, Self::Clear) {
                    ("clear", "()V")
                } else {
                    ("size", "()I")
                };
                field(id, 0, 0, c);
                c.push(Call(virtual_call(LIST, name, desc, l)?));
            }
            Self::Changed(Some(value)) => c.extend(store(1, I32Const(value as i32))),
            Self::Changed(None) => field(id, 1, 0, c),
            Self::Notify(true) => c.extend([
                LocalGet(0),
                RefNull(NULL_REF),
                Call(virtual_call(
                    Builtin::Concurrent(Observable),
                    "notifyObservers",
                    "(Ljava/lang/Object;)V",
                    l,
                )?),
            ]),
            Self::Notify(false) => {
                field(id, 1, 0, c);
                c.extend([I32Eqz, If(E), Return, End]);
                field(id, 0, 0, c);
                let array = l.classes.load("[Ljava/lang/Object;")?;
                c.extend([
                    Call(virtual_call(LIST, "toArray", "()[Ljava/lang/Object;", l)?),
                    LocalTee(2),
                    cast(array),
                    ArrayLen,
                    LocalSet(3),
                ]);
                c.extend(store(1, I32Const(0)));
                // Callbacks can mutate the original list or trigger another change.
                c.extend([
                    Block(E),
                    Loop(E),
                    LocalGet(3),
                    I32Eqz,
                    BrIf(1),
                    LocalGet(2),
                    cast(array),
                    LocalGet(3),
                    I32Const(1),
                    I32Sub,
                    LocalTee(3),
                    ArrayGet(array),
                    LocalGet(0),
                    LocalGet(1),
                    Call(virtual_call(
                        Builtin::Concurrent(Observer),
                        "update",
                        "(Ljava/util/Observable;Ljava/lang/Object;)V",
                        l,
                    )?),
                    Br(0),
                    End,
                    End,
                ]);
                return Ok(vec![PAYLOAD, ValType::I32]);
            }
            Self::QueueInit(default) => {
                nonnull(1, l, c);
                if default {
                    let (q, init) = collections::constructor(
                        id,
                        Builtin::Concurrent(LinkedBlockingQueue),
                        "()V",
                        l,
                    )?;
                    c.extend([StructNewDefault(q), LocalTee(2), Call(init)]);
                } else {
                    nonnull(2, l, c);
                }
                c.extend(store(0, LocalGet(1)));
                c.extend(store(1, LocalGet(2)));
                if default {
                    return Ok(vec![PAYLOAD]);
                }
            }
            Self::Receive(take, timed) => {
                field(id, 1, 0, c);
                if timed {
                    c.extend([LocalGet(1), LocalGet(2)]);
                }
                let (owner, name, desc) = if take {
                    (BLOCK, "take", "()Ljava/lang/Object;")
                } else if timed {
                    (
                        BLOCK,
                        "poll",
                        "(JLjava/util/concurrent/TimeUnit;)Ljava/lang/Object;",
                    )
                } else {
                    (
                        Builtin::Collections(C::Queue),
                        "poll",
                        "()Ljava/lang/Object;",
                    )
                };
                c.push(Call(virtual_call(owner, name, desc, l)?));
            }
            Self::Submit(run) => return submit(id, run, l, c),
        }
        Ok(vec![])
    }
}

fn submit<R: Read + Seek>(
    id: u32,
    run: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    let future = if run { 3 } else { 2 };
    let queue = future + 1;
    let wrapper = future + 2;
    let aes = Builtin::Concurrent(AbstractExecutorService);
    let factory = l
        .virtual_call(
            id,
            &MethodRef {
                class: aes.name().into(),
                name: "newTaskFor".into(),
                descriptor: if run {
                    "(Ljava/lang/Runnable;Ljava/lang/Object;)Ljava/util/concurrent/RunnableFuture;"
                } else {
                    super::executor::TASK_FROM_CALLABLE
                }
                .into(),
            },
            false,
        )?
        .0;
    let (ty, init) = collections::constructor(
        id,
        future_task::TASK,
        if run {
            future_task::RUNNABLE_CTOR
        } else {
            future_task::CALLABLE_CTOR
        },
        l,
    )?;
    field(id, 0, 0, c);
    c.extend([
        RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(aes))),
        If(E),
    ]);
    field(id, 0, 0, c);
    c.push(LocalGet(1));
    if run {
        c.push(LocalGet(2));
    }
    c.extend([
        Call(factory),
        LocalSet(future),
        Else,
        StructNewDefault(ty),
        LocalTee(future),
        LocalGet(1),
    ]);
    if run {
        c.push(LocalGet(2));
    }
    c.extend([Call(init), End]);
    field(id, 1, 0, c);
    c.push(LocalSet(queue));
    executor_bulk::wrap(id, future, queue, wrapper, l, c)?;
    field(id, 0, 0, c);
    c.extend([
        LocalGet(wrapper),
        Call(virtual_call(
            Builtin::Sam(sam::EXECUTOR),
            "execute",
            "(Ljava/lang/Runnable;)V",
            l,
        )?),
        LocalGet(future),
    ]);
    Ok(vec![PAYLOAD; 3])
}
