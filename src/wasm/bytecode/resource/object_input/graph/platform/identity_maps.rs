//! Reconstruct an IdentityHashMap from its custom mapping count and pairs.

use super::*;
use crate::wasm::bytecode::collections::map::identity::wire as identity;

pub(in crate::wasm::bytecode::resource::object_input::graph) fn read<R: Read + Seek>(
    stream: u32,
    wire: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.builtin_instance(Builtin::Collections(Collection::IdentityHashMap));
    let block = linker.classes.load_builtin(BLOCK);
    let (input, size, index, key, value, hash) = (3, 4, 5, 6, 7, 8);
    let read_object = virtual_call(STREAM, "readObject", "()Ljava/lang/Object;", linker)?;
    let mut code = vec![
        W::LocalGet(0),
        W::LocalGet(1),
        null(),
        null(),
        W::Call(linker.object_graph(Helper::ReadSlot)),
        W::Drop,
    ];

    // Only the repeated count in the custom block supplies the logical size.
    begin_custom(stream, block, input, linker, &mut code)?;
    code.extend([
        W::LocalTee(size),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    let display = linker.call(
        0,
        &MethodRef {
            class: Builtin::String.name().into(),
            name: "valueOf".into(),
            descriptor: "(I)Ljava/lang/String;".into(),
        },
        false,
    )?;
    code.extend([
        W::Call(concat::word("Illegal mappings count: ", linker)),
        W::LocalGet(size),
        W::Call(display),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(value),
    ]);
    exceptions::throw_new_with_message(linker.exception(CORRUPTED), W::LocalGet(value), &mut code);
    code.push(W::End);
    let check = check_array(OBJECT_ARRAY, [W::LocalGet(hash), W::I32Const(2), W::I32Mul], linker)?;
    identity::initialize(class, 2, size, hash, check, linker, &mut code);
    fields::loop_over(index, size, &mut code);
    code.extend([
        W::LocalGet(0),
        W::Call(read_object),
        W::LocalSet(key),
        W::LocalGet(0),
        W::Call(read_object),
        W::LocalSet(value),
    ]);
    identity::insert(2, key, value, hash, CORRUPTED, linker, &mut code);
    fields::next(index, &mut code);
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
            [
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
            ],
            code,
        ),
    ))
}
