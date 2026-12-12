//! Nonblocking Future inspection (Java 19+).
use super::*;
use crate::wasm::bytecode::{concat, documents::virtual_call};

pub(in crate::wasm::bytecode) const NAMES: [&str; 4] =
    ["RUNNING", "SUCCESS", "FAILED", "CANCELLED"];
const ENUM: Builtin = Builtin::Concurrent(FutureState);
const STATUS: u32 = 1;
const VALUE: u32 = 2;
const INTERRUPTED: u32 = 3;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Query {
    State,
    Result,
    Exception,
}

impl Query {
    pub(super) fn emit<R: Read + Seek>(
        self,
        owner: Class,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let mut locals = vec![ValType::I32, PAYLOAD];
        if owner == Future {
            locals.push(ValType::I32);
            self.inspect_default(linker, code)?;
        } else {
            // Both built-in representations use the same four state codes.
            let (state, outcome) = if owner == Completable {
                poll(W::I64Const(0), linker, code);
                (STATE, OUTCOME)
            } else {
                (future_task::STATE, future_task::OUTCOME)
            };
            code.extend(get(class, state, 0));
            code.push(W::LocalSet(STATUS));
            if self != Self::State {
                code.extend(get(class, outcome, 0));
                code.push(W::LocalSet(VALUE));
            }
        }
        if self == Self::State {
            let enum_class = linker.classes.load_builtin(ENUM);
            code.push(W::Call(linker.initialize(enum_class)));
            for (ordinal, name) in NAMES.iter().enumerate() {
                code.extend([
                    W::LocalGet(STATUS),
                    W::I32Const(ordinal as i32),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::GlobalGet(linker.object_constant(ENUM, name).index),
                    W::Return,
                    W::End,
                ]);
            }
            code.push(W::Unreachable);
            return Ok(locals);
        }
        let wanted = if self == Self::Result {
            SUCCESS
        } else {
            FAILURE
        };
        code.extend([
            W::LocalGet(STATUS),
            W::I32Const(wanted),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        if owner == Completable && self == Self::Exception {
            let wrapper = linker.exception(Builtin::CompletionException);
            code.extend([
                W::LocalGet(VALUE),
                W::RefTestNonNull(HeapType::Concrete(wrapper)),
                W::If(BlockType::Empty),
                W::LocalGet(VALUE),
                W::Call(virtual_call(
                    Builtin::Throwable,
                    "getCause",
                    "()Ljava/lang/Throwable;",
                    linker,
                )?),
                W::LocalTee(0),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::Return,
                W::End,
                W::End,
            ]);
        }
        code.extend([W::LocalGet(VALUE), W::Return, W::End]);
        let error = linker.exception(Builtin::IllegalStateException);
        if owner == Completable {
            code.extend(exceptions::throw_new(error));
        } else {
            let wrong = if self == Self::Result {
                "Task completed with exception"
            } else {
                "Task completed with a result"
            };
            for (state, message) in [
                (PENDING, "Task has not completed"),
                (CANCELLED, "Task was cancelled"),
            ] {
                code.extend([
                    W::LocalGet(STATUS),
                    W::I32Const(state),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                exceptions::throw_new_with_message(
                    error,
                    W::Call(concat::word(message, linker)),
                    code,
                );
                code.push(W::End);
            }
            exceptions::throw_new_with_message(error, W::Call(concat::word(wrong, linker)), code);
        }
        Ok(locals)
    }

    // The interface defaults also work for user classes without native fields.
    // Consult get() only once isDone() is true and retry after interruption.
    fn inspect_default<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let future = Builtin::Concurrent(Future);
        code.extend([
            W::Block(BlockType::Empty),
            W::LocalGet(0),
            W::Call(virtual_call(future, "isDone", "()Z", linker)?),
            W::I32Eqz,
            W::BrIf(0),
        ]);
        if self != Self::Result {
            code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(future, "isCancelled", "()Z", linker)?),
                W::If(BlockType::Empty),
                W::I32Const(CANCELLED),
                W::LocalSet(STATUS),
                W::Br(1),
                W::End,
            ]);
        }
        code.push(W::Loop(BlockType::Empty));
        exceptions::open_catch(code);
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(future, "get", OBJECT, linker)?),
            W::LocalSet(VALUE),
            W::I32Const(SUCCESS),
            W::LocalSet(STATUS),
            W::Br(3),
        ]);
        exceptions::close_catch(code);
        code.extend([
            W::LocalTee(VALUE),
            W::RefTestNonNull(HeapType::Concrete(
                linker.exception(Builtin::InterruptedException),
            )),
            W::If(BlockType::Empty),
            W::I32Const(1),
            W::LocalSet(INTERRUPTED),
            W::Br(1),
            W::End,
            W::End,
            W::End,
            W::LocalGet(INTERRUPTED),
            W::If(BlockType::Empty),
            W::Call(linker.current_thread()),
            W::Call(virtual_call(Builtin::Thread, "interrupt", "()V", linker)?),
            W::End,
            W::LocalGet(STATUS),
            W::I32Eqz,
            W::LocalGet(VALUE),
            W::RefIsNull,
            W::I32Eqz,
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(VALUE),
            W::RefTestNonNull(HeapType::Concrete(
                linker.exception(Builtin::ExecutionException),
            )),
            W::If(BlockType::Empty),
            W::I32Const(FAILURE),
            W::LocalSet(STATUS),
        ]);
        if self == Self::Exception {
            code.extend([
                W::LocalGet(VALUE),
                W::Call(virtual_call(
                    Builtin::Throwable,
                    "getCause",
                    "()Ljava/lang/Throwable;",
                    linker,
                )?),
                W::LocalSet(VALUE),
            ]);
        }
        code.push(W::Else);
        if self == Self::Result {
            code.extend([
                W::LocalGet(VALUE),
                W::RefTestNonNull(HeapType::Concrete(
                    linker.exception(Builtin::CancellationException),
                )),
                W::If(BlockType::Empty),
                W::I32Const(CANCELLED),
                W::LocalSet(STATUS),
                W::Else,
            ]);
        }
        code.extend([W::LocalGet(VALUE), W::Throw(TAG)]);
        if self == Self::Result {
            code.push(W::End);
        }
        code.extend([W::End, W::End]);
        Ok(())
    }
}
