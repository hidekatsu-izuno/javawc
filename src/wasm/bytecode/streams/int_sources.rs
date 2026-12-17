//! Late-bound primitive sources for BitSet and CharBuffer.
use super::*;
use crate::wasm::bytecode::instant::static_call;

const SOURCE: u32 = 0;
const INDEX: u32 = 1;
const FENCE: u32 = 2;
const ESTIMATE: u32 = 3;
const ROOT: u32 = 4;
pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
];
const BITS: &str = "java/util/BitSet";
const BUFFER: &str = "java/nio/CharBuffer";
const SORTED_DISTINCT: i32 = 0x10 | 0x04 | 0x01; // ORDERED | SORTED | DISTINCT

pub(in crate::wasm::bytecode) fn int_source<R: Read + Seek>(
    kind: Class,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (supplier, flags) = if kind == BufferChars {
        (CharSource, long_split::ORDERED_SIZED)
    } else {
        (BitSource, SORTED_DISTINCT | long_split::SIZED)
    };
    let caller = instance(supplier, l);
    let create = static_call(
        caller,
        Builtin::Streams(StreamSupport),
        "intStream",
        "(Ljava/util/function/Supplier;IZ)Ljava/util/stream/IntStream;",
        l,
    )?;
    c.extend([
        W::LocalGet(0),
        W::StructNew(caller),
        W::I32Const(flags),
        W::I32Const(0),
        W::Call(create),
    ]);
    Ok(())
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Bind,
    Advance,
    Split,
    Estimate,
    Characteristics,
    Comparator,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor => Self;
        (BitSource | CharSource,"get",OBJECT) => Self::Bind,
        (BitIndices | BufferChars,"tryAdvance","(Ljava/util/function/IntConsumer;)Z") => Self::Advance,
        (BitIndices | BufferChars,"trySplit","()Ljava/util/Spliterator$OfInt;") => Self::Split,
        (BitIndices | BufferChars,"estimateSize","()J") => Self::Estimate,
        (BitIndices | BufferChars,"characteristics","()I") => Self::Characteristics,
        (BitIndices,"getComparator","()Ljava/util/Comparator;") => Self::Comparator,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        kind: Class,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let class = instance(kind, l);
        let bits = kind == BitIndices;
        match self {
            Self::Bind => {
                c.extend(field(class, 0, SOURCE));
                if kind == CharSource {
                    // Pin position and limit at binding while sharing the backing storage.
                    c.extend([
                        W::Call(call(BUFFER, "slice", "()Ljava/nio/CharBuffer;", l)?),
                        W::LocalTee(1),
                        W::I32Const(0),
                        W::LocalGet(1),
                        W::Call(call(BUFFER, "length", "()I", l)?),
                        W::I32Const(0),
                        W::I32Const(1),
                        W::StructNew(instance(BufferChars, l)),
                    ]);
                } else {
                    c.extend([
                        W::LocalTee(1),
                        W::LocalGet(1),
                        W::I32Const(0),
                        W::Call(call(BITS, "nextSetBit", "(I)I", l)?),
                        W::LocalGet(1),
                        W::Call(call(BITS, "length", "()I", l)?),
                        W::LocalGet(1),
                        W::Call(call(BITS, "cardinality", "()I", l)?),
                        W::I32Const(1),
                        W::StructNew(instance(BitIndices, l)),
                    ]);
                    if l.classes.target_release() == 8 {
                        // Java 8 batches iterator elements, preserving SUBSIZED on the prefix.
                        let adapters = Builtin::Collections(collections::Class::Spliterators);
                        c.extend([W::Call(static_call(class,adapters,"iterator","(Ljava/util/Spliterator$OfInt;)Ljava/util/PrimitiveIterator$OfInt;",l)?),W::LocalGet(1),W::Call(call(BITS,"cardinality","()I",l)?),W::I64ExtendI32U,W::I32Const(SORTED_DISTINCT),W::Call(static_call(class,adapters,"spliterator","(Ljava/util/PrimitiveIterator$OfInt;JI)Ljava/util/Spliterator$OfInt;",l)?)]);
                    }
                }
                return Ok(vec![PAYLOAD]);
            }
            Self::Comparator => c.push(W::RefNull(NULL_REF)),
            Self::Characteristics if bits => {
                c.extend([
                    W::I32Const(SORTED_DISTINCT | long_split::SIZED),
                    W::I32Const(SORTED_DISTINCT),
                ]);
                c.extend(field(class, 0, ROOT));
                c.push(W::Select);
            }
            Self::Characteristics => c.push(W::I32Const(long_split::ORDERED_SIZED)),
            Self::Estimate => {
                if bits {
                    c.extend(field(class, 0, ESTIMATE));
                } else {
                    c.extend(field(class, 0, FENCE));
                    c.extend(field(class, 0, INDEX));
                    c.push(W::I32Sub);
                }
                c.push(W::I64ExtendI32U);
            }
            Self::Advance => {
                nonnull(1, l, c);
                c.extend(field(class, 0, INDEX));
                c.push(W::LocalTee(2));
                c.extend(field(class, 0, FENCE));
                c.push(W::I32GeU);
                pipeline::return_if_exhausted(c);
                c.extend([W::LocalGet(0), cast(class)]);
                if bits {
                    // Avoid incrementing Integer.MAX_VALUE into a negative scan index.
                    c.extend([
                        W::LocalGet(2),
                        W::I32Const(i32::MAX),
                        W::I32Eq,
                        W::If(BlockType::Result(ValType::I32)),
                        W::I32Const(-1),
                        W::Else,
                    ]);
                    c.extend(field(class, 0, SOURCE));
                    c.extend([
                        W::LocalGet(2),
                        W::I32Const(1),
                        W::I32Add,
                        W::Call(call(BITS, "nextSetBit", "(I)I", l)?),
                        W::End,
                    ]);
                } else {
                    c.extend([W::LocalGet(2), W::I32Const(1), W::I32Add]);
                }
                c.extend([set(class, INDEX), W::LocalGet(1)]);
                if bits {
                    c.push(W::LocalGet(2));
                } else {
                    c.extend(field(class, 0, SOURCE));
                    c.extend([W::LocalGet(2), W::Call(call(BUFFER, "charAt", "(I)C", l)?)]);
                }
                c.extend([
                    W::Call(call("java/util/function/IntConsumer", "accept", "(I)V", l)?),
                    W::I32Const(1),
                ]);
                return Ok(vec![ValType::I32]);
            }
            Self::Split => {
                c.extend(field(class, 0, INDEX));
                c.push(W::LocalSet(1));
                if bits {
                    // Tighten the upper bound to the last set bit in this range.
                    c.extend([W::LocalGet(0), cast(class)]);
                    c.extend(field(class, 0, SOURCE));
                    c.extend(field(class, 0, FENCE));
                    c.extend([
                        W::I32Const(1),
                        W::I32Sub,
                        W::Call(call(BITS, "previousSetBit", "(I)I", l)?),
                        W::I32Const(1),
                        W::I32Add,
                        set(class, FENCE),
                    ]);
                }
                c.extend(field(class, 0, FENCE));
                c.extend([
                    W::LocalGet(1),
                    W::I32Add,
                    W::I32Const(1),
                    W::I32ShrU,
                    W::LocalTee(2),
                    W::LocalGet(1),
                    W::I32LeU,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::Return,
                    W::End,
                ]);
                if bits {
                    c.extend(write(class, 0, ROOT, W::I32Const(0)));
                    c.extend([W::LocalGet(0), cast(class)]);
                    c.extend(field(class, 0, ESTIMATE));
                    c.extend([
                        W::I32Const(1),
                        W::I32ShrU,
                        set(class, ESTIMATE),
                        W::LocalGet(0),
                        cast(class),
                    ]);
                    c.extend(field(class, 0, SOURCE));
                    c.extend([
                        W::LocalGet(2),
                        W::Call(call(BITS, "nextSetBit", "(I)I", l)?),
                        set(class, INDEX),
                    ]);
                } else {
                    c.extend(write(class, 0, INDEX, W::LocalGet(2)));
                }
                c.extend(field(class, 0, SOURCE));
                c.extend([W::LocalGet(1), W::LocalGet(2)]);
                c.extend(field(class, 0, ESTIMATE));
                c.extend([W::I32Const(0), W::StructNew(class)]);
                return Ok(vec![ValType::I32; 2]);
            }
        }
        Ok(vec![])
    }
}
fn set(class: u32, field_index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index,
    }
}
