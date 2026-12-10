use crate::wasm::bytecode::{arrays::Helper as ArrayHelper, documents::nonnull};

use super::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Plain,
    Typed,
    Generated,
}

impl Operation {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        code.extend(get(class, BASE, 0));
        let descriptor = match self {
            Self::Plain => TO_ARRAY,
            Self::Generated => {
                code.push(W::LocalGet(1));
                GENERATED
            }
            Self::Typed => {
                nonnull(1, linker, code);
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::Call(linker.array_helper(ArrayHelper::NewLike)),
                ]);
                TYPED_ARRAY
            }
        };
        code.extend([
            W::Call(call(linker, List, "toArray", descriptor)?),
            W::Call(linker.list_helper(Helper::ReverseArray)),
        ]);
        if matches!(self, Self::Typed) {
            finish_typed_array(true, linker, code)
        } else {
            Ok(Vec::new())
        }
    }
}

pub(super) fn add_all<R: Read + Seek>(
    class: u32,
    indexed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let collection = if indexed { 2 } else { 1 };
    let elements = collection + 1;
    let length = elements + 1;
    if indexed {
        size(class, linker, code)?;
        code.extend([W::LocalSet(length), W::LocalGet(1), W::LocalGet(length)]);
        code.push(W::Call(linker.list_helper(Helper::Bounds(true))));
    }
    let array = arrays(linker)?;
    code.extend([
        W::LocalGet(collection),
        W::Call(call(linker, Collection, "toArray", TO_ARRAY)?),
        W::LocalSet(elements),
    ]);
    nonnull(elements, linker, code);
    code.extend([
        W::LocalGet(elements),
        cast(array),
        W::ArrayLen,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    code.extend(get(class, BASE, 0));
    if indexed {
        code.extend([W::LocalGet(length), W::LocalGet(1), W::I32Sub]);
    } else {
        code.push(W::I32Const(0));
    }
    code.extend([
        W::I32Const(0), // AbstractList.modCount
        W::LocalGet(elements),
        W::Call(linker.list_helper(Helper::ReverseArray)),
        W::StructNew(linker.builtin_instance(Builtin::Collections(ArraysList))),
        W::Call(call(linker, List, "addAll", ADD_ALL_AT)?),
        W::Drop,
        W::I32Const(1),
    ]);
    let mut locals = vec![PAYLOAD];
    if indexed {
        locals.push(ValType::I32);
    }
    Ok(locals)
}

/// Copy the array on the stack into the caller's prototype, extending it if needed.
/// A source already known to have the prototype's type can serve as the extension.
pub(in crate::wasm::bytecode::collections) fn finish_typed_array<R: Read + Seek>(
    same_type: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TARGET: u32 = 1;
    const SOURCE: u32 = 2;
    const LENGTH: u32 = 3;
    let array = arrays(linker)?;
    code.extend([
        W::LocalTee(SOURCE),
        cast(array),
        W::ArrayLen,
        W::LocalTee(LENGTH),
    ]);
    code.extend([
        W::LocalGet(TARGET),
        cast(array),
        W::ArrayLen,
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    if same_type {
        code.extend([W::LocalGet(SOURCE), W::Return]);
    } else {
        code.extend([
            W::LocalGet(TARGET),
            W::LocalGet(LENGTH),
            W::Call(linker.array_helper(ArrayHelper::NewLike)),
            W::LocalSet(TARGET),
        ]);
    }
    code.extend([
        W::End,
        W::LocalGet(SOURCE),
        W::I32Const(0),
        W::LocalGet(TARGET),
        W::I32Const(0),
        W::LocalGet(LENGTH),
        W::Call(arraycopy(linker)?),
        W::LocalGet(LENGTH),
        W::LocalGet(TARGET),
        cast(array),
        W::ArrayLen,
        W::I32LtU,
        W::If(BlockType::Empty),
        W::LocalGet(TARGET),
        cast(array),
        W::LocalGet(LENGTH),
        W::RefNull(NULL_REF),
        W::ArraySet(array),
        W::End,
        W::LocalGet(TARGET),
    ]);
    Ok(vec![PAYLOAD, ValType::I32])
}

pub(in crate::wasm::bytecode::collections::list) fn reverse<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const STORAGE: u32 = 0;
    const LEFT: u32 = 1;
    const RIGHT: u32 = 2;
    const SAVED: u32 = 3;
    let array = arrays(linker)?;
    let mut code = Vec::new();
    nonnull(STORAGE, linker, &mut code);
    code.extend([
        W::LocalGet(STORAGE),
        cast(array),
        W::ArrayLen,
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(RIGHT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(LEFT),
        W::LocalGet(RIGHT),
        W::I32GeS,
        W::BrIf(1),
        W::LocalGet(STORAGE),
        cast(array),
        W::LocalGet(LEFT),
        W::ArrayGet(array),
        W::LocalSet(SAVED),
        W::LocalGet(STORAGE),
        cast(array),
        W::LocalGet(LEFT),
        W::LocalGet(STORAGE),
        cast(array),
        W::LocalGet(RIGHT),
        W::ArrayGet(array),
        W::ArraySet(array),
        W::LocalGet(STORAGE),
        cast(array),
        W::LocalGet(RIGHT),
        W::LocalGet(SAVED),
        W::ArraySet(array),
        W::LocalGet(LEFT),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(LEFT),
        W::LocalGet(RIGHT),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(RIGHT),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(STORAGE),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(array)],
            result: Some(Value::Ref(array)),
        },
        Body::new([ValType::I32, ValType::I32, PAYLOAD], code),
    ))
}
