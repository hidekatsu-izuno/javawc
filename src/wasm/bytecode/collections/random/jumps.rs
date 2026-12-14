//! Default methods shared by the jumpable generator interfaces.
use super::*;
use crate::wasm::bytecode::streams;

use Class::{
    ArbitrarilyJumpableGenerator as Arbitrary, JumpableGenerator as Jumpable,
    LeapableGenerator as Leapable,
};

const STREAM: Builtin = Builtin::Streams(streams::Class::Stream);
const UNSIZED: &str = "()Ljava/util/stream/Stream;";
const SIZED: &str = "(J)Ljava/util/stream/Stream;";
const DISTANCE: &str = "(D)Ljava/util/stream/Stream;";

// JumpSupplier captures the receiver, which operation to invoke and the optional distance.
const RECEIVER: u32 = 0;
const KIND: u32 = 1;
const STEP: u32 = 2;
const JUMP: i32 = 0;
const LEAP: i32 = 1;
const EXPLICIT: i32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Copy(Class),
    Bridge(Class),
    Stream(Class, bool),
    Rngs(bool),
    Advance(bool),
    Get,
}

impl Operation {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Copy(kind) | Self::Bridge(kind) => {
                let owner = Builtin::Collections(kind);
                let descriptor = format!("()L{};", owner.name());
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(owner, "copy", &descriptor, linker)?),
                ]);
                if matches!(self, Self::Copy(_)) {
                    // Keep the copy on the stack while advancing the original.
                    code.push(W::LocalGet(0));
                    let (name, descriptor) = match kind {
                        Jumpable => ("jump", "()V"),
                        Leapable => ("leap", "()V"),
                        Arbitrary => {
                            code.push(W::LocalGet(1));
                            ("jump", "(D)V")
                        }
                        _ => unreachable!(),
                    };
                    code.push(W::Call(virtual_call(owner, name, descriptor, linker)?));
                }
            }
            Self::Advance(leap) => {
                let (owner, name) = if leap {
                    (Leapable, "leapDistance")
                } else {
                    (Jumpable, "jumpDistance")
                };
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        Builtin::Collections(owner),
                        name,
                        "()D",
                        linker,
                    )?),
                    W::Call(virtual_call(
                        Builtin::Collections(Arbitrary),
                        "jump",
                        "(D)V",
                        linker,
                    )?),
                ]);
            }
            Self::Rngs(sized) => {
                code.push(W::LocalGet(0));
                if sized {
                    code.push(W::LocalGet(1));
                }
                code.push(W::Call(virtual_call(
                    Builtin::Collections(Jumpable),
                    "jumps",
                    if sized { SIZED } else { UNSIZED },
                    linker,
                )?));
            }
            Self::Stream(kind, true) => {
                // Dispatch to the unsized overload first, including for negative limits.
                // Application implementations may override it independently.
                code.push(W::LocalGet(0));
                let (name, descriptor) = match kind {
                    Jumpable => ("jumps", UNSIZED),
                    Leapable => ("leaps", UNSIZED),
                    Arbitrary => {
                        code.push(W::LocalGet(2));
                        ("jumps", DISTANCE)
                    }
                    _ => unreachable!(),
                };
                code.extend([
                    W::Call(virtual_call(
                        Builtin::Collections(kind),
                        name,
                        descriptor,
                        linker,
                    )?),
                    W::LocalGet(1),
                    W::Call(virtual_call(STREAM, "limit", SIZED, linker)?),
                ]);
            }
            Self::Stream(kind, false) => {
                let tag = match kind {
                    Jumpable => JUMP,
                    Leapable => LEAP,
                    Arbitrary => EXPLICIT,
                    _ => unreachable!(),
                };
                let supplier = linker.builtin_instance(Builtin::Collections(Class::JumpSupplier));
                let generate = static_call(
                    class,
                    STREAM,
                    "generate",
                    "(Ljava/util/function/Supplier;)Ljava/util/stream/Stream;",
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::I32Const(tag),
                    if kind == Arbitrary {
                        W::LocalGet(1)
                    } else {
                        W::F64Const(0.0.into())
                    },
                    W::StructNew(supplier),
                    W::Call(generate),
                ]);
            }
            Self::Get => {
                // Call the public copy-and-advance method lazily so overrides are visible.
                for (tag, owner, name, descriptor) in [
                    (
                        JUMP,
                        Jumpable,
                        "copyAndJump",
                        "()Ljava/util/random/RandomGenerator;",
                    ),
                    (
                        LEAP,
                        Leapable,
                        "copyAndLeap",
                        "()Ljava/util/random/RandomGenerator$JumpableGenerator;",
                    ),
                ] {
                    field(class, KIND, 0, code);
                    code.extend([W::I32Const(tag), W::I32Eq, W::If(BlockType::Empty)]);
                    field(class, RECEIVER, 0, code);
                    code.extend([
                        W::Call(virtual_call(
                            Builtin::Collections(owner),
                            name,
                            descriptor,
                            linker,
                        )?),
                        W::Return,
                        W::End,
                    ]);
                }
                field(class, RECEIVER, 0, code);
                field(class, STEP, 0, code);
                code.push(W::Call(virtual_call(
                    Builtin::Collections(Arbitrary),
                    "copyAndJump",
                    "(D)Ljava/util/random/RandomGenerator$ArbitrarilyJumpableGenerator;",
                    linker,
                )?));
            }
        }
        Ok(vec![])
    }
}
