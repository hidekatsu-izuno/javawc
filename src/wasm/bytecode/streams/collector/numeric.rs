//! Numeric collectors use the same primitive arrays as OpenJDK. Each partial
//! reduction owns its state, including when used as a downstream collector.
use super::*;
mod floating;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Kind {
    Count,
    SumInt,
    SumLong,
    AverageInt,
    AverageLong,
    SumDouble,
    AverageDouble,
}

impl Kind {
    pub(super) fn factory<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let classes = if matches!(self, Self::SumDouble | Self::AverageDouble) {
            [
                FloatingSupplier,
                FloatingAccumulator,
                FloatingCombiner,
                FloatingFinisher,
            ]
        } else {
            [
                NumericSupplier,
                NumericAccumulator,
                NumericCombiner,
                NumericFinisher,
            ]
        };
        for class in classes {
            code.push(W::I32Const(self as i32));
            if matches!(class, NumericAccumulator | FloatingAccumulator) {
                code.push(if matches!(self, Self::Count) {
                    W::RefNull(NULL_REF)
                } else {
                    W::LocalGet(0)
                });
            }
            code.push(W::StructNew(instance(class, linker)));
        }
        code.extend([
            W::Call(empty_set(linker)?),
            W::StructNew(instance(CollectorImpl, linker)),
        ]);
        Ok(())
    }
}

fn is(class: u32, kind: Kind, code: &mut Vec<W<'static>>) {
    code.extend(field(class, 0, 0));
    code.extend([W::I32Const(kind as i32), W::I32Eq]);
}

fn average(class: u32, code: &mut Vec<W<'static>>) {
    is(class, Kind::AverageInt, code);
    is(class, Kind::AverageLong, code);
    code.push(W::I32Or);
}

fn get(array: u32, local: u32, slot: i32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        cast(array),
        W::I32Const(slot),
        W::ArrayGet(array),
    ]);
}

fn update(array: u32, slot: i32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(1), cast(array), W::I32Const(slot)]);
    get(array, 1, slot, code);
}

fn boxed<R: Read + Seek>(primitive: Primitive, linker: &mut Linker<R>) -> Result<u32> {
    let descriptor = match primitive {
        Primitive::Int => "(I)Ljava/lang/Integer;",
        Primitive::Long => "(J)Ljava/lang/Long;",
        Primitive::Double => "(D)Ljava/lang/Double;",
        _ => unreachable!(),
    };
    linker.call(
        0,
        &MethodRef {
            class: Builtin::Wrapper(primitive).name().into(),
            name: "valueOf".into(),
            descriptor: descriptor.into(),
        },
        false,
    )
}

pub(super) fn callback<R: Read + Seek>(
    callback: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if matches!(
        callback,
        FloatingSupplier | FloatingAccumulator | FloatingCombiner | FloatingFinisher
    ) {
        return floating::callback(callback, linker, code);
    }
    let class = instance(callback, linker);
    let int = linker.classes.load("[I")?;
    let long = linker.classes.load("[J")?;
    is(class, Kind::SumInt, code);
    if callback == NumericSupplier {
        code.extend([
            W::If(BlockType::Result(PAYLOAD)),
            W::I32Const(1),
            W::ArrayNewDefault(int),
            W::Else,
        ]);
        average(class, code);
        code.extend([W::I32Const(1), W::I32Add, W::ArrayNewDefault(long), W::End]);
        return Ok(vec![]);
    }

    let finishing = callback == NumericFinisher;
    let scratch = if finishing { 2 } else { 3 };
    code.push(W::If(if finishing {
        BlockType::Result(PAYLOAD)
    } else {
        BlockType::Empty
    }));
    for array in [int, long] {
        let narrow = array == int;
        if !narrow {
            code.push(W::Else);
        }
        let add = if narrow { W::I32Add } else { W::I64Add };
        for local in 1..=if callback == NumericCombiner { 2 } else { 1 } {
            nonnull(local, linker, code);
            code.push(W::LocalGet(local));
            linker.checked_cast(array, scratch, code);
            code.push(W::Drop);
        }
        match callback {
            NumericAccumulator => {
                update(array, 0, code);
                if !narrow {
                    is(class, Kind::Count, code);
                    code.extend([
                        W::If(BlockType::Result(ValType::I64)),
                        W::I64Const(1),
                        W::Else,
                    ]);
                }
                code.extend(field(class, 0, 1));
                code.push(W::LocalSet(scratch));
                nonnull(scratch, linker, code);
                if !narrow {
                    is(class, Kind::AverageInt, code);
                    code.push(W::If(BlockType::Result(ValType::I64)));
                }
                code.extend([
                    W::LocalGet(scratch),
                    W::LocalGet(2),
                    W::Call(call(
                        "java/util/function/ToIntFunction",
                        "applyAsInt",
                        "(Ljava/lang/Object;)I",
                        linker,
                    )?),
                ]);
                if !narrow {
                    code.extend([
                        W::I64ExtendI32S,
                        W::Else,
                        W::LocalGet(scratch),
                        W::LocalGet(2),
                        W::Call(call(
                            "java/util/function/ToLongFunction",
                            "applyAsLong",
                            "(Ljava/lang/Object;)J",
                            linker,
                        )?),
                        W::End,
                        W::End,
                    ]);
                }
                code.extend([add, W::ArraySet(array)]);
            }
            NumericCombiner => {
                update(array, 0, code);
                get(array, 2, 0, code);
                code.extend([add, W::ArraySet(array)]);
            }
            NumericFinisher if narrow => {
                get(array, 1, 0, code);
                code.push(W::Call(boxed(Primitive::Int, linker)?));
            }
            NumericFinisher => {
                average(class, code);
                code.push(W::If(BlockType::Result(PAYLOAD)));
                get(array, 1, 1, code);
                code.extend([
                    W::I64Eqz,
                    W::If(BlockType::Result(ValType::F64)),
                    W::F64Const(0.0.into()),
                    W::Else,
                ]);
                get(array, 1, 0, code);
                code.push(W::F64ConvertI64S);
                get(array, 1, 1, code);
                code.extend([
                    W::F64ConvertI64S,
                    W::F64Div,
                    W::End,
                    W::Call(boxed(Primitive::Double, linker)?),
                    W::Else,
                ]);
                get(array, 1, 0, code);
                code.extend([W::Call(boxed(Primitive::Long, linker)?), W::End]);
            }
            _ => unreachable!(),
        }
    }
    // Only averaging collectors have a second slot for the count.
    if !finishing {
        average(class, code);
        code.push(W::If(BlockType::Empty));
        update(long, 1, code);
        if callback == NumericCombiner {
            get(long, 2, 1, code);
        } else {
            code.push(W::I64Const(1));
        }
        code.extend([W::I64Add, W::ArraySet(long), W::End]);
    }
    code.push(W::End);
    if callback == NumericCombiner {
        code.push(W::LocalGet(1));
    }
    Ok(vec![PAYLOAD])
}
