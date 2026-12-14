//! Rebuild a deque from the encoded size and first-to-last elements.

use super::*;
use crate::wasm::bytecode::collections::deque::wire as deque;

pub(in crate::wasm::bytecode::resource::object_input::graph) fn read<R: Read + Seek>(
    stream: u32,
    wire: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.builtin_instance(Builtin::Collections(Collection::ArrayDeque));
    let block = linker.classes.load_builtin(BLOCK);
    let release = linker.classes.target_release();
    let (input, size, index) = (3, 4, 5);
    let read_object = virtual_call(STREAM, "readObject", "()Ljava/lang/Object;", linker)?;
    let mut code = vec![
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        null(),
        W::Call(linker.object_graph(Helper::ReadSlot)),
        W::Drop,
    ];
    begin_custom(stream, block, input, linker, &mut code)?;
    code.extend([W::LocalTee(size), W::I32Const(0), W::I32LtS]);
    if release > 8 {
        code.extend([W::LocalGet(size), W::I32Const(i32::MAX), W::I32Eq, W::I32Or]);
    }
    code.push(W::If(BlockType::Empty));
    if (9..21).contains(&release) {
        raise(Builtin::NegativeArraySizeException, linker, &mut code);
    } else {
        fail(CORRUPTED, "Array length is negative", linker, &mut code);
    }
    code.push(W::End);

    code.extend(check_array(OBJECT_ARRAY, [W::LocalGet(size), W::I32Const(1), W::I32Add], linker)?);
    deque::restore(
        2,
        size,
        index,
        [W::LocalGet(0), W::Call(read_object)],
        linker,
        &mut code,
    )?;
    code.extend([
        W::LocalGet(0),
        W::Call(linker.object_graph(Helper::SkipCustom)),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(stream), Value::Ref(wire), Value::Ref(class)],
            result: None,
        },
        Body::new([PAYLOAD, ValType::I32, ValType::I32], code),
    ))
}
