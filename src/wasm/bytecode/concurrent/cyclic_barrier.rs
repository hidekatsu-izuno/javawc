//! Reusable barrier with a distinct completion state for each generation.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use super::{Builtin, Class, Linker, PAYLOAD, cast, future_task::clock, get, nonnull, set};
use crate::wasm::bytecode::{
    documents::{throw, virtual_call},
    exceptions::{self, TAG},
    instant::static_call,
    sam::RUNNABLE,
};

const PARTIES: u32 = 0;
const COUNT: u32 = 1;
const ACTION: u32 = 2;
const LOCK: u32 = 3;
const GENERATION: u32 = 4;
const BROKEN: u32 = 0;
pub(super) const FIELDS: &[ValType] = &[ValType::I32, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD];

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init(bool),
    Parties,
    Waiting,
    Broken,
    Reset,
    Await(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::CyclicBarrier, "<init>", "(I)V" | "(ILjava/lang/Runnable;)V") => Self::Init(descriptor != "(I)V"),
        (Class::CyclicBarrier, "getParties", "()I") => Self::Parties,
        (Class::CyclicBarrier, "getNumberWaiting", "()I") => Self::Waiting,
        (Class::CyclicBarrier, "isBroken", "()Z") => Self::Broken,
        (Class::CyclicBarrier, "reset", "()V") => Self::Reset,
        (Class::CyclicBarrier, "await", "()I" | "(JLjava/util/concurrent/TimeUnit;)I") => Self::Await(descriptor != "()I"),
    }

    pub(super) fn lock(self) -> Option<u32> {
        (!matches!(self, Self::Init(_) | Self::Parties)).then_some(LOCK)
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let generation = linker.builtin_instance(Builtin::Concurrent(Class::BarrierGeneration));
        let write = |index, value| [W::LocalGet(0), cast(class), value, set(class, index)];
        match self {
            Self::Init(action) => {
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::I32LeS,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::IllegalArgumentException, linker, code);
                code.push(W::End);
                code.extend(write(PARTIES, W::LocalGet(1)));
                code.extend(write(COUNT, W::LocalGet(1)));
                if action {
                    code.extend(write(ACTION, W::LocalGet(2)));
                }
                code.extend(write(
                    LOCK,
                    W::StructNewDefault(linker.builtin_instance(Builtin::Object)),
                ));
                code.extend(write(GENERATION, W::StructNewDefault(generation)));
            }
            Self::Parties => code.extend(get(class, PARTIES, 0)),
            Self::Waiting => {
                code.extend(get(class, PARTIES, 0));
                code.extend(get(class, COUNT, 0));
                code.push(W::I32Sub);
            }
            Self::Broken => {
                code.extend(get(class, GENERATION, 0));
                code.extend([
                    cast(generation),
                    W::StructGet {
                        struct_type_index: generation,
                        field_index: BROKEN,
                    },
                ]);
            }
            Self::Reset | Self::Await(_) => {
                let notify = virtual_call(Builtin::Object, "notifyAll", "()V", linker)?;
                let barrier = Barrier {
                    class,
                    generation,
                    notify,
                };
                if let Self::Await(timed) = self {
                    return barrier.wait(timed, linker, code);
                }
                barrier.finish(true, code);
                code.extend(write(GENERATION, W::StructNewDefault(generation)));
            }
        }
        Ok(vec![])
    }
}

struct Barrier {
    class: u32,
    generation: u32,
    notify: u32,
}

impl Barrier {
    fn finish(&self, broken: bool, code: &mut Vec<W<'static>>) {
        let class = self.class;
        if broken {
            code.extend(get(class, GENERATION, 0));
            code.extend([
                cast(self.generation),
                W::I32Const(1),
                set(self.generation, BROKEN),
            ]);
        } else {
            code.extend([
                W::LocalGet(0),
                cast(class),
                W::StructNewDefault(self.generation),
                set(class, GENERATION),
            ]);
        }
        code.extend([W::LocalGet(0), cast(class)]);
        code.extend(get(class, PARTIES, 0));
        code.push(set(class, COUNT));
        code.extend(get(class, LOCK, 0));
        code.push(W::Call(self.notify));
    }

    fn wait<R: Read + Seek>(
        &self,
        timed: bool,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let class = self.class;
        let current = if timed { 3 } else { 1 };
        let index = current + 1;
        let failure = current + 2;
        let (duration, start, left) = (6, 7, 8);
        if timed {
            nonnull(2, linker, code);
            let convert = virtual_call(
                Builtin::Concurrent(Class::TimeUnit),
                "toNanos",
                "(J)J",
                linker,
            )?;
            code.extend([
                W::LocalGet(2),
                W::LocalGet(1),
                W::Call(convert),
                W::LocalSet(duration),
            ]);
            clock(linker, code);
            code.push(W::LocalSet(start));
        }
        let interrupted = static_call(class, Builtin::Thread, "interrupted", "()Z", linker)?;
        code.extend(get(class, GENERATION, 0));
        code.push(W::LocalSet(current));
        code.extend(get(self.generation, BROKEN, current));
        code.push(W::If(BlockType::Empty));
        throw(Builtin::BrokenBarrierException, linker, code);
        code.extend([W::End, W::Call(interrupted), W::If(BlockType::Empty)]);
        self.finish(true, code);
        throw(Builtin::InterruptedException, linker, code);
        code.extend([W::End, W::LocalGet(0), cast(class)]);
        code.extend(get(class, COUNT, 0));
        code.extend([
            W::I32Const(1),
            W::I32Sub,
            W::LocalTee(index),
            set(class, COUNT),
            W::LocalGet(index),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        // Only the last arrival runs the action. An exception reaches that
        // caller unchanged while the other participants see a broken barrier.
        exceptions::open_catch(code);
        code.extend(get(class, ACTION, 0));
        code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
        code.extend(get(class, ACTION, 0));
        code.extend([
            W::Call(virtual_call(Builtin::Sam(RUNNABLE), "run", "()V", linker)?),
            W::End,
        ]);
        self.finish(false, code);
        code.extend([W::I32Const(0), W::Return]);
        exceptions::close_catch(code);
        code.push(W::LocalSet(failure));
        self.finish(true, code);
        code.extend([W::LocalGet(failure), W::Throw(TAG), W::End]);

        code.push(W::Loop(BlockType::Empty));
        if timed {
            code.push(W::LocalGet(duration));
            clock(linker, code);
            code.extend([
                W::LocalGet(start),
                W::I64Sub,
                W::I64Sub,
                W::LocalTee(left),
                W::I64Const(0),
                W::I64LeS,
                W::LocalGet(duration),
                W::I64Const(0),
                W::I64LeS,
                W::I32Or,
                W::If(BlockType::Empty),
            ]);
            self.finish(true, code);
            throw(Builtin::TimeoutException, linker, code);
            code.push(W::End);
        }
        code.push(W::Block(BlockType::Empty));
        exceptions::open_catch(code);
        code.extend(get(class, LOCK, 0));
        if timed {
            code.extend([
                W::LocalGet(left),
                W::I64Const(1_000_000),
                W::I64DivU,
                W::LocalGet(left),
                W::I64Const(1_000_000),
                W::I64RemU,
                W::I32WrapI64,
                W::Call(virtual_call(Builtin::Object, "wait", "(JI)V", linker)?),
            ]);
        } else {
            code.push(W::Call(virtual_call(
                Builtin::Object,
                "wait",
                "()V",
                linker,
            )?));
        }
        code.push(W::Br(2));
        exceptions::close_catch(code);
        code.push(W::LocalSet(failure));
        code.extend(get(class, GENERATION, 0));
        code.extend([W::LocalGet(current), W::RefEq]);
        code.extend(get(self.generation, BROKEN, current));
        code.extend([W::I32Eqz, W::I32And, W::If(BlockType::Empty)]);
        self.finish(true, code);
        code.extend([W::LocalGet(failure), W::Throw(TAG), W::End]);
        // An interrupt after the generation advanced belongs to the next wait.
        code.extend([
            W::Call(linker.current_thread()),
            W::Call(virtual_call(Builtin::Thread, "interrupt", "()V", linker)?),
            W::End,
        ]);
        code.extend(get(self.generation, BROKEN, current));
        code.push(W::If(BlockType::Empty));
        throw(Builtin::BrokenBarrierException, linker, code);
        code.push(W::End);
        code.extend(get(class, GENERATION, 0));
        code.extend([
            W::LocalGet(current),
            W::RefEq,
            W::BrIf(0),
            W::End,
            W::LocalGet(index),
        ]);
        let mut locals = vec![PAYLOAD, ValType::I32, PAYLOAD];
        if timed {
            locals.extend([ValType::I64; 3]);
        }
        Ok(locals)
    }
}
