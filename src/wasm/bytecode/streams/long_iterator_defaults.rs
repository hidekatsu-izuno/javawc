//! Default methods shared by application and runtime PrimitiveIterator.OfLong implementations.

use super::*;

use crate::java::classfile::{BRIDGE, SYNTHETIC};
use crate::wasm::bytecode::documents::virtual_call;

const NEXT_LONG: &str = "()J";
const NEXT_BOXED: &str = "()Ljava/lang/Long;";
const LONG_EACH: &str = "(Ljava/util/function/LongConsumer;)V";
const BOXED_EACH: &str = "(Ljava/util/function/Consumer;)V";
const ERASED_EACH: &str = "(Ljava/lang/Object;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Next,
    BridgeNext,
    Each,
    EachBoxed,
    BridgeEach,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (PrimitiveIterator, "forEachRemaining", ERASED_EACH) => Self::Abstract,
        (LongIterator, "nextLong", NEXT_LONG) => Self::Abstract,
        (LongIterator, "next", NEXT_BOXED) => Self::Next,
        (LongIterator, "next", OBJECT) => Self::BridgeNext,
        (LongIterator, "forEachRemaining", LONG_EACH) => Self::Each,
        (LongIterator, "forEachRemaining", BOXED_EACH) => Self::EachBoxed,
        (LongIterator, "forEachRemaining", ERASED_EACH) => Self::BridgeEach,
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Abstract => ABSTRACT,
            Self::BridgeNext | Self::BridgeEach => BRIDGE | SYNTHETIC,
            _ => 0,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let iterator = Builtin::Streams(LongIterator);
        let consumer = Builtin::Sam(super::super::sam::LONG_CONSUMER);
        let mut locals = Vec::new();
        match self {
            Self::Abstract => unreachable!("abstract primitive iterator method"),
            Self::Next => {
                let next = virtual_call(iterator, "nextLong", NEXT_LONG, linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(next),
                    W::Call(linker.wrapper_factory(Primitive::Long)),
                ]);
            }
            Self::BridgeNext => {
                let next = virtual_call(iterator, "next", NEXT_BOXED, linker)?;
                code.extend([W::LocalGet(0), W::Call(next)]);
            }
            Self::Each => {
                nonnull(1, linker, &mut code);
                let has_next = virtual_call(
                    Builtin::Collections(super::super::collections::Class::Iterator),
                    "hasNext",
                    "()Z",
                    linker,
                )?;
                let next = virtual_call(iterator, "nextLong", NEXT_LONG, linker)?;
                let accept = virtual_call(consumer, "accept", "(J)V", linker)?;
                code.extend([
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(0),
                    W::Call(has_next),
                    W::I32Eqz,
                    W::BrIf(1),
                    W::LocalGet(1),
                    W::LocalGet(0),
                    W::Call(next),
                    W::Call(accept),
                    W::Br(0),
                    W::End,
                    W::End,
                ]);
            }
            Self::EachBoxed | Self::BridgeEach => {
                let each = virtual_call(iterator, "forEachRemaining", LONG_EACH, linker)?;
                let consumer_type = linker.classes.load_builtin(consumer);
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                if matches!(self, Self::BridgeEach) {
                    linker.checked_cast(consumer_type, 2, &mut code);
                    locals.push(PAYLOAD);
                } else {
                    nonnull(1, linker, &mut code);
                    linker.type_test(consumer_type, &mut code);
                    code.extend([
                        W::If(BlockType::Result(PAYLOAD)),
                        W::LocalGet(1),
                        W::Else,
                        W::LocalGet(1),
                        W::StructNew(instance(LongBoxedConsumer, linker)),
                        W::End,
                    ]);
                }
                code.push(W::Call(each));
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
