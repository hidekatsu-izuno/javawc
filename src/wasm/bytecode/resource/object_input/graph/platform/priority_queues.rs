//! Read PriorityQueue's default fields and rebuild its binary heap.

use super::*;
use crate::wasm::bytecode::collections::priority_queue::wire as queue;

pub(in crate::wasm::bytecode::resource::object_input::graph) fn read<R: Read + Seek>(
    stream: u32,
    wire: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.builtin_instance(Builtin::Collections(Collection::PriorityQueue));
    let block = linker.classes.load_builtin(BLOCK);
    let (slot, input, size, storage, index) = (3, 4, 5, 6, 7);
    let read_object = virtual_call(STREAM, "readObject", "()Ljava/lang/Object;", linker)?;
    let release = linker.classes.target_release();
    let mut code = vec![
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        null(),
        W::Call(linker.object_graph(Helper::ReadSlot)),
        W::LocalSet(slot),
    ];
    if release > 8 {
        callback::commit(slot, 2, linker, &mut code);
    }
    begin_custom(stream, block, input, linker, &mut code)?;
    code.push(W::Drop);
    field(class, queue::WIRE_SIZE, 2, &mut code);
    code.extend([
        W::LocalTee(size),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    if release >= 21 {
        fail(CORRUPTED, "Array length is negative", linker, &mut code);
    } else {
        raise(Builtin::NegativeArraySizeException, linker, &mut code);
    }
    code.push(W::End);
    code.extend(check_array(OBJECT_ARRAY, [W::LocalGet(size)], linker)?);
    queue::restore(
        2,
        size,
        storage,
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
        Body::new(
            [PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD, ValType::I32],
            code,
        ),
    ))
}
