//! Spliterator.OfLong to PrimitiveIterator.OfLong adapter.

use super::*;
use crate::java::classfile::{BRIDGE, SYNTHETIC};
use crate::wasm::bytecode::streams;

const ADVANCE_LONG: &str = "(Ljava/util/function/LongConsumer;)Z";
const EACH_LONG: &str = "(Ljava/util/function/LongConsumer;)V";
const ACCEPT_LONG: &str = "(J)V";
const NEXT_LONG: &str = "()J";

pub(in crate::wasm::bytecode::collections) const FIELDS: &[ValType] =
    &[PAYLOAD, ValType::I64, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory,
    Accept,
    HasNext,
    Next,
    Remaining,
    BridgeRemaining,
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode) fn] class, name, descriptor => Self;
        (Spliterators, "iterator", "(Ljava/util/Spliterator$OfLong;)Ljava/util/PrimitiveIterator$OfLong;") => Self::Factory,
        (LongSpliteratorIterator, "accept", ACCEPT_LONG) => Self::Accept,
        (LongSpliteratorIterator, "hasNext", HAS_NEXT) => Self::HasNext,
        (LongSpliteratorIterator, "nextLong", NEXT_LONG) => Self::Next,
        (LongSpliteratorIterator, "forEachRemaining", EACH_LONG) => Self::Remaining,
        (LongSpliteratorIterator, "forEachRemaining", ACCEPT) => Self::BridgeRemaining,
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Factory => STATIC,
                Self::BridgeRemaining => BRIDGE | SYNTHETIC,
                _ => 0,
            }
    }

    pub fn since(self) -> u16 {
        if matches!(self, Self::Remaining | Self::BridgeRemaining) {
            17
        } else {
            8
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let source_type = Builtin::Streams(streams::Class::LongSpliterator);
        let consumer = Builtin::Sam(sam::LONG_CONSUMER);
        let mut locals = Vec::new();
        match self {
            Self::Factory => {
                nonnull(0, linker, &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::I64Const(0),
                    W::I32Const(0),
                    W::StructNew(instance(LongSpliteratorIterator, linker)),
                ]);
            }
            Self::Accept => {
                receiver(class, &mut code);
                code.extend([W::I32Const(1), set(class, ADAPTER_READY)]);
                receiver(class, &mut code);
                code.extend([W::LocalGet(1), set(class, ADAPTER_VALUE)]);
            }
            Self::HasNext | Self::Next => {
                let advance = virtual_call(source_type, "tryAdvance", ADVANCE_LONG, linker)?;
                advance_adapter(class, advance, &mut code);
                if matches!(self, Self::Next) {
                    require_adapter_value(class, false, linker, &mut code);
                }
            }
            Self::Remaining | Self::BridgeRemaining => {
                if matches!(self, Self::BridgeRemaining) {
                    let consumer_type = linker.classes.load_builtin(consumer);
                    code.push(W::LocalGet(1));
                    linker.checked_cast(consumer_type, 2, &mut code);
                    code.push(W::LocalSet(1));
                    locals.push(PAYLOAD);
                }
                nonnull(1, linker, &mut code);
                field(class, ADAPTER_READY, 0, &mut code);
                code.extend([W::If(BlockType::Empty), W::LocalGet(1)]);
                take_adapter_value(class, false, &mut code);
                code.extend([
                    W::Call(virtual_call(consumer, "accept", ACCEPT_LONG, linker)?),
                    W::End,
                ]);
                field(class, ADAPTER_SOURCE, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        source_type,
                        "forEachRemaining",
                        EACH_LONG,
                        linker,
                    )?),
                ]);
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
