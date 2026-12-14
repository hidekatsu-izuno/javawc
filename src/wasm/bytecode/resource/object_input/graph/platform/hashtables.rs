//! Read the Hashtable class slot and restore native buckets.

use super::*;
use crate::wasm::bytecode::collections::map::{hashtable::wire as table, wire::WIRE_DEFAULT_LOAD};

pub(in crate::wasm::bytecode::resource::object_input::graph) fn read<R: Read + Seek>(
    stream: u32,
    wire: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.builtin_instance(Builtin::Collections(Collection::Hashtable));
    let block = linker.classes.load_builtin(BLOCK);
    let (factor, input, original, size, capacity, index, key, value) = (3, 4, 5, 6, 7, 8, 9, 10);
    let get_factor = virtual_call(
        Builtin::Serialization(serialization::Class::GetField),
        "get",
        "(Ljava/lang/String;F)F",
        linker,
    )?;
    let read_int = virtual_call(STREAM, "readInt", "()I", linker)?;
    let read_object = virtual_call(STREAM, "readObject", "()Ljava/lang/Object;", linker)?;
    let mut code = vec![
        W::LocalGet(0),
        W::LocalGet(1),
        null(),
        null(),
        W::Call(linker.object_graph(Helper::ReadSlot)),
        W::Call(concat::word("loadFactor", linker)),
        W::F32Const(WIRE_DEFAULT_LOAD.into()),
        W::Call(get_factor),
        W::LocalTee(factor),
        W::F32Const(0.0.into()),
        W::F32Gt,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ];
    hash_maps::invalid_number(
        CORRUPTED,
        "Illegal load factor: ",
        "(F)Ljava/lang/String;",
        factor,
        value,
        linker,
        &mut code,
    )?;
    code.extend([
        W::End,
        W::LocalGet(factor),
        W::F32Const(0.25.into()),
        W::F32Max,
        W::F32Const(4.0.into()),
        W::F32Min,
        W::LocalSet(factor),
    ]);

    begin_custom(stream, block, input, linker, &mut code)?;
    code.extend([
        W::LocalSet(original),
        W::LocalGet(0),
        W::Call(read_int),
        W::LocalTee(size),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    hash_maps::invalid_number(
        CORRUPTED,
        "Illegal # of Elements: ",
        "(I)Ljava/lang/String;",
        size,
        value,
        linker,
        &mut code,
    )?;
    code.push(W::End);
    let check = check_array(ENTRY_ARRAY, [W::LocalGet(capacity)], linker)?;
    table::initialize(
        class, 2, original, size, factor, capacity, check, linker, &mut code,
    );
    fields::loop_over(index, size, &mut code);
    code.extend([
        W::LocalGet(0),
        W::Call(read_object),
        W::LocalSet(key),
        W::LocalGet(0),
        W::Call(read_object),
        W::LocalSet(value),
    ]);
    table::insert(class, 2, key, value, 11, linker, &mut code)?;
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
                ValType::F32,
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
            ]
            .into_iter()
            .chain(table::INSERT_LOCALS),
            code,
        ),
    ))
}
