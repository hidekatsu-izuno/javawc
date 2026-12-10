//! Reconstruct EnumMap using its serialized key type and public put callback.

use super::*;
use crate::wasm::bytecode::collections::enum_map::wire;

pub(in crate::wasm::bytecode::resource::object_input::graph) fn read<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let builtin = Builtin::Collections(Collection::EnumMap);
    let map = linker.builtin_instance(builtin);
    let class = linker.classes.load_builtin(Builtin::Class);
    let enumeration = linker.classes.load_builtin(Builtin::Enum);
    let block = linker.classes.load_builtin(BLOCK);
    let (key_type, universe, input, size, index, key) = (2, 3, 4, 5, 6, 7);
    let read_object = virtual_call(STREAM, "readObject", "()Ljava/lang/Object;", linker)?;
    let put = virtual_call(
        builtin,
        "put",
        "(Ljava/lang/Enum;Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;
    let mut code = vec![
        W::LocalGet(0),
        W::I32Const(0),
        W::Call(linker.object_graph(Helper::Read)),
    ];
    linker.checked_cast(class, key_type, &mut code);
    code.push(W::LocalSet(key_type));
    wire::initialize(1, key_type, universe, linker, &mut code)?;

    begin_custom(stream, block, input, linker, &mut code)?;
    code.extend([
        W::LocalTee(size),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
    ]);
    fields::loop_over(index, size, &mut code);
    code.extend([W::LocalGet(1), W::LocalGet(0), W::Call(read_object)]);
    linker.checked_cast(enumeration, key, &mut code);
    code.extend([W::LocalGet(0), W::Call(read_object), W::Call(put), W::Drop]);
    fields::next(index, &mut code);
    code.push(W::End);
    code.extend([
        W::LocalGet(0),
        W::Call(linker.object_graph(Helper::SkipCustom)),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(stream), Value::Ref(map)],
            result: None,
        },
        Body::new(
            [
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
            ],
            code,
        ),
    ))
}
