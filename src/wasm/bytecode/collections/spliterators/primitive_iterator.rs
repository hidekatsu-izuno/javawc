//! Lazy, single-element adapters from primitive spliterators to iterators.
use super::*;
use crate::java::classfile::{BRIDGE, SYNTHETIC};
use crate::wasm::bytecode::streams;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory(Class),
    Accept,
    HasNext,
    Next,
    Remaining,
    BridgeRemaining,
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode) fn] class, name, descriptor => Self;
        (Spliterators, "iterator", "(Ljava/util/Spliterator$OfInt;)Ljava/util/PrimitiveIterator$OfInt;") => Self::Factory(IntSpliteratorIterator),
        (IntSpliteratorIterator, "accept", "(I)V") => Self::Accept,
        (IntSpliteratorIterator, "nextInt", "()I") => Self::Next,
        (IntSpliteratorIterator, "forEachRemaining", "(Ljava/util/function/IntConsumer;)V") => Self::Remaining,
        (Spliterators, "iterator", "(Ljava/util/Spliterator$OfLong;)Ljava/util/PrimitiveIterator$OfLong;") => Self::Factory(LongSpliteratorIterator),
        (LongSpliteratorIterator, "accept", "(J)V") => Self::Accept,
        (LongSpliteratorIterator, "nextLong", "()J") => Self::Next,
        (LongSpliteratorIterator, "forEachRemaining", "(Ljava/util/function/LongConsumer;)V") => Self::Remaining,
        (Spliterators, "iterator", "(Ljava/util/Spliterator$OfDouble;)Ljava/util/PrimitiveIterator$OfDouble;") => Self::Factory(DoubleSpliteratorIterator),
        (DoubleSpliteratorIterator, "accept", "(D)V") => Self::Accept,
        (DoubleSpliteratorIterator, "nextDouble", "()D") => Self::Next,
        (DoubleSpliteratorIterator, "forEachRemaining", "(Ljava/util/function/DoubleConsumer;)V") => Self::Remaining,
        (IntSpliteratorIterator | LongSpliteratorIterator | DoubleSpliteratorIterator, "hasNext", HAS_NEXT) => Self::HasNext,
        (IntSpliteratorIterator | LongSpliteratorIterator | DoubleSpliteratorIterator, "forEachRemaining", ACCEPT) => Self::BridgeRemaining,
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Factory(_) => STATIC,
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
        owner: Class,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let adapter = if let Self::Factory(kind) = self {
            kind
        } else {
            owner
        };
        let (source_type, callback, advance_sig, each_sig, zero) = match adapter {
            IntSpliteratorIterator => (
                Builtin::Collections(IntSpliterator),
                sam::INT_CONSUMER,
                "(Ljava/util/function/IntConsumer;)Z",
                "(Ljava/util/function/IntConsumer;)V",
                W::I32Const(0),
            ),
            LongSpliteratorIterator => (
                Builtin::Streams(streams::Class::LongSpliterator),
                sam::LONG_CONSUMER,
                "(Ljava/util/function/LongConsumer;)Z",
                "(Ljava/util/function/LongConsumer;)V",
                W::I64Const(0),
            ),
            DoubleSpliteratorIterator => (
                Builtin::Collections(DoubleSpliterator),
                sam::DOUBLE_CONSUMER,
                "(Ljava/util/function/DoubleConsumer;)Z",
                "(Ljava/util/function/DoubleConsumer;)V",
                W::F64Const(0.0.into()),
            ),
            _ => unreachable!(),
        };
        let consumer = Builtin::Sam(callback);
        let mut locals = Vec::new();
        match self {
            Self::Factory(_) => {
                nonnull(0, linker, &mut code);
                code.extend([
                    W::LocalGet(0),
                    zero,
                    W::I32Const(0),
                    W::StructNew(instance(adapter, linker)),
                ]);
            }
            Self::Accept => {
                receiver(class, &mut code);
                code.extend([W::I32Const(1), set(class, ADAPTER_READY)]);
                receiver(class, &mut code);
                code.extend([W::LocalGet(1), set(class, ADAPTER_VALUE)]);
            }
            Self::HasNext | Self::Next => {
                let advance = virtual_call(source_type, "tryAdvance", advance_sig, linker)?;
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
                    W::Call(virtual_call(
                        consumer,
                        "accept",
                        callback.descriptor,
                        linker,
                    )?),
                    W::End,
                ]);
                field(class, ADAPTER_SOURCE, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        source_type,
                        "forEachRemaining",
                        each_sig,
                        linker,
                    )?),
                ]);
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
