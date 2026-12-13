//! PrimitiveIterator defaults and unboxed stream cursors.
use super::*;

use crate::java::classfile::{BRIDGE, SYNTHETIC};
use crate::wasm::bytecode::documents::virtual_call;

const BOXED_EACH: &str = "(Ljava/util/function/Consumer;)V";
const ERASED_EACH: &str = "(Ljava/lang/Object;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    StreamIterator,
    HasNext,
    Take,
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
        (IntIterator, "nextInt", "()I") => Self::Abstract,
        (IntIterator, "next", "()Ljava/lang/Integer;") => Self::Next,
        (IntIterator, "forEachRemaining", "(Ljava/util/function/IntConsumer;)V") => Self::Each,
        (IntStream, "iterator", "()Ljava/util/PrimitiveIterator$OfInt;") => Self::Abstract,
        (IntPipeline, "iterator", "()Ljava/util/PrimitiveIterator$OfInt;" | ITERATOR) => Self::StreamIterator,
        (IntCursor, "nextInt", "()I") => Self::Take,
        (LongIterator, "nextLong", "()J") => Self::Abstract,
        (LongIterator, "next", "()Ljava/lang/Long;") => Self::Next,
        (LongIterator, "forEachRemaining", "(Ljava/util/function/LongConsumer;)V") => Self::Each,
        (DoubleIterator, "nextDouble", "()D") => Self::Abstract,
        (DoubleIterator, "next", "()Ljava/lang/Double;") => Self::Next,
        (DoubleIterator, "forEachRemaining", "(Ljava/util/function/DoubleConsumer;)V") => Self::Each,
        (DoubleStream, "iterator", "()Ljava/util/PrimitiveIterator$OfDouble;") => Self::Abstract,
        (DoublePipeline, "iterator", "()Ljava/util/PrimitiveIterator$OfDouble;" | ITERATOR) => Self::StreamIterator,
        (DoubleCursor, "nextDouble", "()D") => Self::Take,
        (IntCursor | DoubleCursor, "hasNext", "()Z") => Self::HasNext,
        (IntIterator | LongIterator | DoubleIterator, "next", OBJECT) => Self::BridgeNext,
        (IntIterator | LongIterator | DoubleIterator, "forEachRemaining", BOXED_EACH) => Self::EachBoxed,
        (IntIterator | LongIterator | DoubleIterator, "forEachRemaining", ERASED_EACH) => Self::BridgeEach,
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
        owner: Class,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        use super::super::sam;
        let (kind, interface, callback, next_name, next_sig, boxed_sig, each_sig) = match owner {
            IntIterator | IntCursor | IntPipeline => (
                Primitive::Int,
                IntIterator,
                sam::INT_CONSUMER,
                "nextInt",
                "()I",
                "()Ljava/lang/Integer;",
                "(Ljava/util/function/IntConsumer;)V",
            ),
            DoubleIterator | DoubleCursor | DoublePipeline => (
                Primitive::Double,
                DoubleIterator,
                sam::DOUBLE_CONSUMER,
                "nextDouble",
                "()D",
                "()Ljava/lang/Double;",
                "(Ljava/util/function/DoubleConsumer;)V",
            ),
            LongIterator => (
                Primitive::Long,
                LongIterator,
                sam::LONG_CONSUMER,
                "nextLong",
                "()J",
                "()Ljava/lang/Long;",
                "(Ljava/util/function/LongConsumer;)V",
            ),
            _ => unreachable!("abstract primitive iterator method"),
        };
        let iterator = Builtin::Streams(interface);
        let consumer = Builtin::Sam(callback);
        let mut locals = Vec::new();
        match self {
            Self::Abstract => unreachable!("abstract primitive iterator method"),
            Self::StreamIterator => {
                let output = if owner == IntPipeline {
                    IntStream
                } else {
                    DoubleStream
                };
                code.extend(field(instance(owner, linker), 0, 0));
                code.push(W::LocalSet(0));
                locals = long::multi::cursor::create(output, linker, &mut code)?;
            }
            Self::HasNext => {
                code.extend(field(instance(owner, linker), 0, 0));
                code.push(W::Call(linker.stream_helper(Helper::HasNext)));
            }
            Self::Take => {
                let cursor = instance(owner, linker);
                code.extend(field(cursor, 0, 0));
                code.extend([
                    W::Call(linker.stream_helper(Helper::Take)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::NoSuchElementException),
                ));
                code.push(W::End);
                code.extend(field(cursor, 0, 0));
                let pipeline = instance(Pipeline, linker);
                code.extend([
                    cast(pipeline),
                    W::StructGet {
                        struct_type_index: pipeline,
                        field_index: pipeline::LONG_VALUE,
                    },
                    if kind == Primitive::Int {
                        W::I32WrapI64
                    } else {
                        W::F64ReinterpretI64
                    },
                ]);
            }
            Self::Next => {
                let next = virtual_call(iterator, next_name, next_sig, linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(next),
                    W::Call(linker.wrapper_factory(kind)),
                ]);
            }
            Self::BridgeNext => {
                let next = virtual_call(iterator, "next", boxed_sig, linker)?;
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
                let next = virtual_call(iterator, next_name, next_sig, linker)?;
                let accept = virtual_call(consumer, "accept", callback.descriptor, linker)?;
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
                let each = virtual_call(iterator, "forEachRemaining", each_sig, linker)?;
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
                        W::StructNew(linker.builtin_instance(match kind {
                            Primitive::Int => {
                                Builtin::Collections(collections::Class::IntBoxedConsumer)
                            }
                            Primitive::Double => {
                                Builtin::Collections(collections::Class::DoubleBoxedConsumer)
                            }
                            _ => Builtin::Streams(LongBoxedConsumer),
                        })),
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
