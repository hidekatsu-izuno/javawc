use super::*;

pub(super) fn sample<R: Read + Seek>(
    normal: bool,
    scaled: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if scaled {
        code.extend([
            W::LocalGet(2),
            W::F64Const(0.0.into()),
            W::F64Lt,
            W::If(BlockType::Empty),
        ]);
        throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::Call(word("standard deviation must be non-negative", linker)),
            code,
        );
        code.push(W::End);
    }
    let state = if scaled { 3 } else { 1 };
    let next = virtual_call(
        Builtin::Collections(Class::RandomGenerator),
        "nextLong",
        "()J",
        linker,
    )?;
    // The host asks for another draw only if the candidate was inconclusive.
    code.extend([
        W::I32Const(if normal { 1 } else { 2 }),
        W::LocalSet(state),
        W::Loop(BlockType::Empty),
        W::LocalGet(state),
        W::LocalGet(state + 1),
        W::LocalGet(state + 2),
        W::LocalGet(state + 3),
        W::LocalGet(0),
        W::Call(next),
        W::Call(linker.import(Import::RandomSample)),
        W::LocalSet(state + 3),
        W::LocalSet(state + 2),
        W::LocalSet(state + 1),
        W::LocalTee(state),
        W::BrIf(0),
        W::End,
    ]);
    if scaled {
        code.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::LocalGet(state + 3),
            W::F64Mul,
            W::F64Add,
        ]);
    } else {
        code.push(W::LocalGet(state + 3));
    }
    Ok(vec![ValType::I32, ValType::I64, ValType::I64, ValType::F64])
}
