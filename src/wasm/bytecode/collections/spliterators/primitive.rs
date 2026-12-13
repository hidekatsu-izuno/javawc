//! Interface defaults shared by application and array spliterators.
use super::*;
use crate::java::classfile::{ABSTRACT, BRIDGE, SYNTHETIC};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Each(Class),
    Split(Class),
    Forward {
        owner: Class,
        boxed: bool,
        each: bool,
    },
    Box(Primitive),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (IntSpliterator, "trySplit", "()Ljava/util/Spliterator$OfInt;") => Self::Abstract,
        (DoubleSpliterator, "trySplit", "()Ljava/util/Spliterator$OfDouble;") => Self::Abstract,
        (IntSpliterator, "tryAdvance", "(Ljava/util/function/IntConsumer;)Z") => Self::Abstract,
        (DoubleSpliterator, "tryAdvance", "(Ljava/util/function/DoubleConsumer;)Z") => Self::Abstract,
        (IntSpliterator, "forEachRemaining", "(Ljava/util/function/IntConsumer;)V") => Self::Each(class),
        (DoubleSpliterator, "forEachRemaining", "(Ljava/util/function/DoubleConsumer;)V") => Self::Each(class),
        (IntSpliterator | DoubleSpliterator, "trySplit", SPLIT | "()Ljava/util/Spliterator$OfPrimitive;") => Self::Split(class),
        (IntSpliterator | DoubleSpliterator, "tryAdvance", ADVANCE | "(Ljava/lang/Object;)Z") => Self::Forward { owner:class, boxed:descriptor == ADVANCE, each:false },
        (IntSpliterator | DoubleSpliterator, "forEachRemaining", EACH | "(Ljava/lang/Object;)V") => Self::Forward { owner:class, boxed:descriptor == EACH, each:true },
        (IntBoxedConsumer, "accept", "(I)V") => Self::Box(Primitive::Int),
        (DoubleBoxedConsumer, "accept", "(D)V") => Self::Box(Primitive::Double),
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::Split(_) | Self::Forward { boxed: false, .. } => BRIDGE | SYNTHETIC,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::Box(kind) => {
                field(class, 0, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(linker.wrapper_factory(kind)),
                    W::Call(consumer(linker)?),
                ]);
            }
            Self::Split(owner) => {
                let sig = if owner == IntSpliterator {
                    "()Ljava/util/Spliterator$OfInt;"
                } else {
                    "()Ljava/util/Spliterator$OfDouble;"
                };
                code.extend([
                    W::LocalGet(0),
                    W::Call(method(owner, "trySplit", sig, linker)?),
                ]);
            }
            Self::Each(owner) | Self::Forward { owner, .. } => {
                let (sam, adapter, advance, remaining) = if owner == IntSpliterator {
                    (
                        sam::INT_CONSUMER,
                        IntBoxedConsumer,
                        "(Ljava/util/function/IntConsumer;)Z",
                        "(Ljava/util/function/IntConsumer;)V",
                    )
                } else {
                    (
                        sam::DOUBLE_CONSUMER,
                        DoubleBoxedConsumer,
                        "(Ljava/util/function/DoubleConsumer;)Z",
                        "(Ljava/util/function/DoubleConsumer;)V",
                    )
                };
                if let Self::Forward { boxed, each, .. } = self {
                    let callback = linker.classes.load(sam.name)?;
                    if boxed {
                        nonnull(1, linker, &mut code);
                        code.push(W::LocalGet(1));
                        linker.type_test(callback, &mut code);
                        code.extend([
                            W::I32Eqz,
                            W::If(BlockType::Empty),
                            W::LocalGet(1),
                            W::StructNew(instance(adapter, linker)),
                            W::LocalSet(1),
                            W::End,
                        ]);
                    } else {
                        code.push(W::LocalGet(1));
                        linker.checked_cast(callback, 1, &mut code);
                        code.push(W::LocalSet(1));
                    }
                    let (name, sig) = if each {
                        ("forEachRemaining", remaining)
                    } else {
                        ("tryAdvance", advance)
                    };
                    code.extend([
                        W::LocalGet(0),
                        W::LocalGet(1),
                        W::Call(method(owner, name, sig, linker)?),
                    ]);
                } else {
                    code.extend([
                        W::Loop(BlockType::Empty),
                        W::LocalGet(0),
                        W::LocalGet(1),
                        W::Call(method(owner, "tryAdvance", advance, linker)?),
                        W::BrIf(0),
                        W::End,
                    ]);
                }
            }
        }
        code.push(W::End);
        Ok(Body::new([], code))
    }
}
