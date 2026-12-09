use super::*;

pub(super) fn from_collection<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let object_array = linker.classes.load("[Ljava/lang/Object;")?;
    let Layout { class, array } = layout;
    code.extend([
        W::LocalGet(1),
        W::Call(call(linker, Collection, "toArray", TO_ARRAY)?),
        W::LocalTee(1),
        cast(array),
        W::ArrayLen,
        W::LocalSet(2),
    ]);
    copy_array(array, object_array, 1, 2, 3, code);
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(3),
        set(class, ELEMENTS),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(2),
        set(class, SIZE),
    ]);
    Ok(vec![ValType::I32, PAYLOAD])
}

pub(super) fn copy<R: Read + Seek>(
    method: Method,
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let Layout { class, array } = layout;
    match method {
        Method::ToArray => {
            let target = linker.classes.load("[Ljava/lang/Object;")?;
            code.extend(get(class, ELEMENTS, 0));
            code.push(W::LocalSet(1));
            code.extend(get(class, SIZE, 0));
            code.push(W::LocalSet(2));
            copy_array(array, target, 1, 2, 3, code);
            code.push(W::LocalGet(3));
            Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
        }
        Method::CopyInto => {
            code.extend(get(class, ELEMENTS, 0));
            code.extend([W::I32Const(0), W::LocalGet(1), W::I32Const(0)]);
            code.extend(get(class, SIZE, 0));
            code.push(W::Call(arraycopy(linker)?));
            Ok(Vec::new())
        }
        Method::TypedArray => typed_array(class, array, linker, code),
        _ => unreachable!("not an array copy"),
    }
}

pub(super) fn add_all<R: Read + Seek>(
    layout: Layout,
    indexed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const STORAGE: u32 = 3;
    const COUNT: u32 = 4;
    const BEFORE: u32 = 5;
    const TOTAL: u32 = 6;
    let (index, collection) = if indexed { (1, 2) } else { (2, 1) };
    let Layout { class, array } = layout;
    if indexed {
        code.push(W::LocalGet(index));
        code.extend(get(class, SIZE, 0));
        code.extend([W::I32GtU, W::If(BlockType::Empty)]);
        code.push(W::Call(concat::word("Array index out of range: ", linker)));
        decimal(index, linker, code)?;
        code.push(W::Call(linker.concatenate_strings(2)));
        throw_message(
            Builtin::ArrayIndexOutOfBoundsException,
            STORAGE,
            linker,
            code,
        );
        code.push(W::End);
    }
    let early_modification = linker.classes.target_release() == 8;
    if early_modification {
        increment(class, MOD_COUNT, 0, code);
    }
    code.extend([
        W::LocalGet(collection),
        W::Call(call(linker, Collection, "toArray", TO_ARRAY)?),
        W::LocalSet(collection),
    ]);
    if !early_modification {
        increment(class, MOD_COUNT, 0, code);
    }
    code.extend([
        W::LocalGet(collection),
        cast(array),
        W::ArrayLen,
        W::LocalTee(COUNT),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    code.extend(get(class, SIZE, 0));
    code.push(W::LocalSet(BEFORE));
    if !indexed {
        code.extend([W::LocalGet(BEFORE), W::LocalSet(index)]);
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(BEFORE),
        W::LocalGet(COUNT),
        W::I32Add,
        W::LocalTee(TOTAL),
        W::Call(linker.list_helper(Helper::GrowVector)),
        W::LocalSet(STORAGE),
    ]);
    let copy = arraycopy(linker)?;
    if indexed {
        code.extend([
            W::LocalGet(index),
            W::LocalGet(BEFORE),
            W::I32LtS,
            W::If(BlockType::Empty),
            W::LocalGet(STORAGE),
            W::LocalGet(index),
            W::LocalGet(STORAGE),
            W::LocalGet(index),
            W::LocalGet(COUNT),
            W::I32Add,
            W::LocalGet(BEFORE),
            W::LocalGet(index),
            W::I32Sub,
            W::Call(copy),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(collection),
        W::I32Const(0),
        W::LocalGet(STORAGE),
        W::LocalGet(index),
        W::LocalGet(COUNT),
        W::Call(copy),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(TOTAL),
        set(class, SIZE),
        W::I32Const(1),
    ]);
    let mut locals = vec![PAYLOAD, ValType::I32, ValType::I32, ValType::I32];
    if !indexed {
        locals.insert(0, ValType::I32);
    }
    Ok(locals)
}
