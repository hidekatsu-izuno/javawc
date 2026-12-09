//! Unboxed storage for LongStream builders and batches emitted by mapMulti.

use super::*;

pub(super) const ARRAY_SLOT: u32 = 0;
pub(super) const COUNT: u32 = 1;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    New,
    Add,
    Accept(Class),
    Build,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::New => code.push(W::StructNewDefault(instance(LongBuilderImpl, linker))),
            Self::Add => code.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(call(LongBuilder.name(), "accept", "(J)V", linker)?),
                W::LocalGet(0),
            ]),
            Self::Accept(owner) => return append(owner, linker, code),
            Self::Build => return build(linker, code),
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
    let array = linker.classes.load(LONG_ARRAY)?;
    let copy = linker.call(
        storage,
        &MethodRef {
            class: Arrays.name().into(),
            name: "copyOf".into(),
            descriptor: "([JI)[J".into(),
        },
        false,
    )?;
    code.extend(field(storage, 0, COUNT));
    code.push(W::LocalSet(INDEX));
    if owner == LongBuilderImpl {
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
        W::LocalGet(ARRAY),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Shl,
        W::Call(copy),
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
    Ok(vec![ValType::I32, PAYLOAD])
}

fn build<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SIZE: u32 = 1;
    const ARRAY: u32 = 2;
    const FLAGS: u32 = 3;
    let builder = instance(LongBuilderImpl, linker);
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
    pipeline::long_array(
        W::LocalGet(ARRAY),
        (W::I32Const(0), W::LocalGet(SIZE)),
        W::LocalGet(FLAGS),
        linker,
        code,
    );
    wrap(linker, code);
    Ok(vec![ValType::I32, PAYLOAD, ValType::I64])
}
