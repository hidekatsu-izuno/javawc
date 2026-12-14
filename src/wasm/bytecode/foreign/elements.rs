//! Lazy, fixed-width MemorySegment traversal. Partition size is stable
//! throughout traversal, even when a consumer exits exceptionally.
use super::*;
use crate::wasm::bytecode::{concat::word, exceptions, sam, streams};
const SOURCE: u32 = 0;
const WIDTH: u32 = 1;
const COUNT: u32 = 2;
const INDEX: u32 = 3;
pub(super) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I64, ValType::I64, ValType::I64];
const FLAGS: i32 = 0x10 | 0x40 | 0x100 | 0x400 | 0x4000;
const SPLIT: &str = "(Ljava/lang/foreign/MemoryLayout;)Ljava/util/Spliterator;";
const STREAM: &str = "(Ljava/lang/foreign/MemoryLayout;)Ljava/util/stream/Stream;";
const SEGMENT: Builtin = Builtin::Foreign(Segment);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Abstract,
    Create,
    Stream,
    Split,
    Advance(bool),
    Estimate,
    Characteristics,
}
impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Segment, "spliterator", SPLIT) => Self::Abstract,
        (Segment, "elements", STREAM) => Self::Abstract,
        (Heap, "spliterator", SPLIT) => Self::Create,
        (Heap, "elements", STREAM) => Self::Stream,
        (SegmentSplit, "trySplit", "()Ljava/util/Spliterator;") => Self::Split,
        (SegmentSplit, "estimateSize", "()J") => Self::Estimate,
        (SegmentSplit, "characteristics", "()I") => Self::Characteristics,
        (SegmentSplit, "tryAdvance", "(Ljava/util/function/Consumer;)Z") => Self::Advance(false),
        (SegmentSplit, "forEachRemaining", "(Ljava/util/function/Consumer;)V") => Self::Advance(true),
    }
    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Abstract) {
            PUBLIC | ABSTRACT
        } else {
            PUBLIC
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => c.push(W::Unreachable),
            Self::Estimate => field(class, COUNT, 0, c),
            Self::Characteristics => c.push(W::I32Const(FLAGS)),
            Self::Create => return create(class, l, c),
            Self::Stream => {
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(SEGMENT, "spliterator", SPLIT, l)?),
                    W::I32Const(0),
                    W::Call(static_call(
                        class,
                        Builtin::Streams(streams::Class::StreamSupport),
                        "stream",
                        "(Ljava/util/Spliterator;Z)Ljava/util/stream/Stream;",
                        l,
                    )?),
                ]);
            }
            Self::Split | Self::Advance(_) => {
                let slice = virtual_call(
                    SEGMENT,
                    "asSlice",
                    "(JJ)Ljava/lang/foreign/MemorySegment;",
                    l,
                )?;
                if let Self::Advance(all) = self {
                    return advance(class, slice, all, l, c);
                }
                return Ok(split(class, slice, c));
            }
        }
        Ok(vec![])
    }
}

fn invalid<R: Read + Seek>(msg: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        W::Call(word(msg, l)),
        c,
    );
    c.push(W::End);
}

fn create<R: Read + Seek>(
    heap: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let layout = Builtin::Foreign(Layout);
    nonnull(1, l, c);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(layout, "byteSize", "()J", l)?),
        W::LocalTee(2),
        W::I64Eqz,
    ]);
    invalid("Element layout size cannot be zero", l, c);
    c.extend([
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(virtual_call(layout, "byteAlignment", "()J", l)?),
        W::LocalTee(3),
        W::I64RemU,
        W::I64Eqz,
        W::I32Eqz,
    ]);
    invalid("Element layout size is not multiple of alignment", l, c);
    address(heap, 0, c);
    storage::limit_alignment(0, l, c)?;
    c.extend([
        W::LocalGet(3),
        W::I64Const(1),
        W::I64Sub,
        W::I64And,
        W::I64Eqz,
        W::I32Eqz,
    ]);
    invalid("Incompatible alignment constraints", l, c);
    field(heap, SIZE, 0, c);
    c.extend([
        W::I64ExtendI32U,
        W::LocalTee(4),
        W::LocalGet(2),
        W::I64RemU,
        W::I64Eqz,
        W::I32Eqz,
    ]);
    invalid("Segment size is not a multiple of layout size", l, c);
    c.extend([
        W::LocalGet(0),
        W::LocalGet(2),
        W::LocalGet(4),
        W::LocalGet(2),
        W::I64DivU,
        W::I64Const(0),
        W::StructNew(l.builtin_instance(Builtin::Foreign(SegmentSplit))),
    ]);
    Ok(vec![ValType::I64; 3])
}

fn store(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}

fn split(class: u32, slice: u32, c: &mut Vec<W<'static>>) -> Vec<ValType> {
    const PARENT: u32 = 1;
    const LEFT: u32 = 2;
    const BYTES: u32 = 3;
    field(class, INDEX, 0, c);
    c.push(W::I64Eqz);
    field(class, COUNT, 0, c);
    c.extend([
        W::I64Const(1),
        W::I64GtU,
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    field(class, SOURCE, 0, c);
    c.push(W::LocalSet(PARENT));
    field(class, COUNT, 0, c);
    c.extend([W::I64Const(1), W::I64ShrU, W::LocalTee(LEFT)]);
    field(class, WIDTH, 0, c);
    c.extend([W::I64Mul, W::LocalSet(BYTES), W::LocalGet(0), cast(class)]);
    field(class, COUNT, 0, c);
    c.extend([
        W::LocalGet(LEFT),
        W::I64Sub,
        store(class, COUNT),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(PARENT),
        W::LocalGet(BYTES),
    ]);
    field(class, COUNT, 0, c);
    field(class, WIDTH, 0, c);
    c.extend([
        W::I64Mul,
        W::Call(slice),
        store(class, SOURCE),
        W::LocalGet(PARENT),
        W::I64Const(0),
        W::LocalGet(BYTES),
        W::Call(slice),
    ]);
    field(class, WIDTH, 0, c);
    c.extend([W::LocalGet(LEFT), W::I64Const(0), W::StructNew(class)]);
    vec![PAYLOAD, ValType::I64, ValType::I64]
}

fn advance<R: Read + Seek>(
    class: u32,
    slice: u32,
    all: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const POS: u32 = 2;
    const SOURCE_LOCAL: u32 = 3;
    const FAILURE: u32 = 4;
    nonnull(1, l, c);
    field(class, INDEX, 0, c);
    c.push(W::LocalTee(POS));
    field(class, COUNT, 0, c);
    c.extend([W::I64GeU, W::If(BlockType::Empty)]);
    if !all {
        c.push(W::I32Const(0));
    }
    c.extend([W::Return, W::End]);
    field(class, SOURCE, 0, c);
    c.extend([W::LocalSet(SOURCE_LOCAL), W::Block(BlockType::Empty)]);
    exceptions::open_catch(c);
    c.extend([
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(SOURCE_LOCAL),
        W::LocalGet(POS),
    ]);
    field(class, WIDTH, 0, c);
    c.push(W::I64Mul);
    field(class, WIDTH, 0, c);
    c.extend([
        W::Call(slice),
        W::Call(virtual_call(
            Builtin::Sam(sam::CONSUMER),
            "accept",
            "(Ljava/lang/Object;)V",
            l,
        )?),
    ]);
    if all {
        c.extend([
            W::LocalGet(POS),
            W::I64Const(1),
            W::I64Add,
            W::LocalTee(POS),
        ]);
        field(class, COUNT, 0, c);
        c.extend([W::I64LtU, W::BrIf(0)]);
    }
    c.extend([W::End, W::Br(2)]);
    exceptions::close_catch(c);
    c.extend([W::LocalSet(FAILURE), W::End, W::LocalGet(0), cast(class)]);
    // Publish the cursor only after the callback. A failing bulk traversal
    // exhausts its partition, whereas a failing tryAdvance consumes one.
    if all {
        field(class, COUNT, 0, c);
    } else {
        field(class, INDEX, 0, c);
        c.extend([W::I64Const(1), W::I64Add]);
    }
    c.extend([W::LocalTee(POS), store(class, INDEX), W::LocalGet(POS)]);
    field(class, COUNT, 0, c);
    c.extend([
        W::I64Eq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
        W::RefNull(NULL_REF),
        store(class, SOURCE),
        W::End,
        W::LocalGet(FAILURE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    if !all {
        c.push(W::I32Const(1));
    }
    Ok(vec![ValType::I64, PAYLOAD, PAYLOAD])
}
