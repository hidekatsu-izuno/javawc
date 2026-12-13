//! Typed array storage for stream builders and batches emitted by mapMulti.

use super::*;

pub(super) const ARRAY_SLOT: u32 = 0;
pub(super) const COUNT: u32 = 1;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    New(Class),
    Add(Class),
    Accept(Class),
    Build(Class),
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::New(owner) => code.push(W::StructNewDefault(instance(owner, linker))),
            Self::Add(owner) => code.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(call(
                    owner.name(),
                    "accept",
                    match owner {
                        ReferenceBuilder => "(Ljava/lang/Object;)V",
                        IntBuilder => "(I)V",
                        LongBuilder => "(J)V",
                        DoubleBuilder => "(D)V",
                        _ => unreachable!(),
                    },
                    linker,
                )?),
                W::LocalGet(0),
            ]),
            Self::Accept(owner) => return append(owner, linker, code),
            Self::Build(owner) => return build(owner, linker, code),
        }
        Ok(Vec::new())
    }
}

fn open<R: Read + Seek>(count: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(count),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalStateException),
    ));
    code.push(W::End);
}

fn append<R: Read + Seek>(
    owner: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const INDEX: u32 = 2;
    const ARRAY: u32 = 3;
    let storage = instance(owner, linker);
    const NEW_ARRAY: u32 = 4;
    let array = linker.classes.load(array_type(owner))?;
    code.extend(field(storage, 0, COUNT));
    code.push(W::LocalSet(INDEX));
    if owner != LongOutputBuffer {
        open(INDEX, linker, code);
    }
    code.extend(field(storage, 0, ARRAY_SLOT));
    code.extend([
        W::LocalTee(ARRAY),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(8),
        W::ArrayNewDefault(array),
        W::LocalSet(ARRAY),
    ]);
    code.extend(write(storage, 0, ARRAY_SLOT, W::LocalGet(ARRAY)));
    code.extend([
        W::Else,
        W::LocalGet(ARRAY),
        cast(array),
        W::ArrayLen,
        W::LocalGet(INDEX),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(INDEX),
        W::I32Const(i32::MAX / 2),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::OutOfMemoryError),
    ));
    code.extend([
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Shl,
        W::ArrayNewDefault(array),
        W::LocalTee(NEW_ARRAY),
        cast(array),
        W::I32Const(0),
        W::LocalGet(ARRAY),
        cast(array),
        W::I32Const(0),
        W::LocalGet(INDEX),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::LocalGet(NEW_ARRAY),
        W::LocalSet(ARRAY),
    ]);
    code.extend(write(storage, 0, ARRAY_SLOT, W::LocalGet(ARRAY)));
    code.extend([
        W::End,
        W::End,
        W::LocalGet(ARRAY),
        cast(array),
        W::LocalGet(INDEX),
        W::LocalGet(1),
        W::ArraySet(array),
        W::LocalGet(0),
        cast(storage),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::StructSet {
            struct_type_index: storage,
            field_index: COUNT,
        },
    ]);
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD])
}

fn build<R: Read + Seek>(
    owner: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SIZE: u32 = 1;
    const ARRAY: u32 = 2;
    const FLAGS: u32 = 3;
    let builder = instance(owner, linker);
    code.extend(field(builder, 0, COUNT));
    code.push(W::LocalSet(SIZE));
    open(SIZE, linker, code);
    code.extend(field(builder, 0, ARRAY_SLOT));
    code.push(W::LocalSet(ARRAY));
    code.extend(write(builder, 0, COUNT, W::I32Const(-1)));
    code.extend(write(builder, 0, ARRAY_SLOT, W::RefNull(NULL_REF)));
    code.extend([
        W::I64Const(i64::from(super::super::long_split::ARRAY_FLAGS)),
        W::I64Const(i64::from(super::super::long_split::ORDERED_SIZED)),
        W::LocalGet(SIZE),
        W::I32Const(1),
        W::I32LeU,
        W::Select,
        W::LocalSet(FLAGS),
    ]);
    // A reference spliterator can expose the backing array even when empty.
    if owner == ReferenceBuilderImpl {
        let array = linker.classes.load(array_type(owner))?;
        code.extend([
            W::LocalGet(ARRAY),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: 0,
            },
            W::LocalSet(ARRAY),
            W::End,
        ]);
    }
    let stage = match owner {
        ReferenceBuilderImpl => Stage::Array,
        IntBuilderImpl => Stage::IntArray,
        LongBuilderImpl => Stage::LongArray,
        DoubleBuilderImpl => Stage::DoubleArray,
        _ => unreachable!(),
    };
    pipeline::source_with_longs(
        stage,
        W::LocalGet(ARRAY),
        (W::I32Const(0), W::LocalGet(SIZE)),
        (W::I64Const(0), W::LocalGet(FLAGS)),
        linker,
        code,
    );
    match owner {
        ReferenceBuilderImpl => {}
        IntBuilderImpl => int::wrap(linker, code),
        LongBuilderImpl => wrap(linker, code),
        DoubleBuilderImpl => double::wrap(linker, code),
        _ => unreachable!(),
    }
    Ok(vec![ValType::I32, PAYLOAD, ValType::I64])
}

// The terminal owns the builder exclusively, so a full array needs no copy.
pub(super) fn finish_array<R: Read + Seek>(
    owner: Class,
    builder: u32,
    data: u32,
    count: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let storage = instance(owner, linker);
    let array = linker.classes.load(array_type(owner))?;
    code.extend(field(storage, builder, COUNT));
    code.extend([
        W::LocalTee(count),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 0,
        },
        W::Return,
        W::End,
    ]);
    code.extend(field(storage, builder, ARRAY_SLOT));
    code.extend([
        W::LocalTee(data),
        cast(array),
        W::ArrayLen,
        W::LocalGet(count),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(data),
        W::Return,
        W::End,
        W::LocalGet(count),
        W::ArrayNewDefault(array),
        W::LocalSet(builder),
    ]);
    super::terminal::copy(array, data, builder, count, code);
    code.push(W::LocalGet(builder));
    Ok(())
}

pub(super) fn array_type(owner: Class) -> &'static str {
    match owner {
        ReferenceBuilderImpl => "[Ljava/lang/Object;",
        IntBuilderImpl => "[I",
        LongBuilderImpl | LongOutputBuffer => LONG_ARRAY,
        DoubleBuilderImpl => "[D",
        _ => unreachable!(),
    }
}
