//! Restore Vector and its Stack subclass from their shared class slot.

use super::*;
use crate::wasm::bytecode::{arrays::Helper as ArrayHelper, collections::vector};

pub(in crate::wasm::bytecode::resource::object_input::graph) fn read<R: Read + Seek>(
    stream: u32,
    wire: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.builtin_instance(Builtin::Collections(Collection::Vector));
    linker
        .classes
        .load_builtin(Builtin::Collections(Collection::Stack));
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let storage = linker
        .classes
        .reference_array()
        .expect("Object array storage");
    let (slot, count, data) = (3, 4, 5);
    let get_field = Builtin::Serialization(serialization::Class::GetField);
    let get_integer = virtual_call(get_field, "get", "(Ljava/lang/String;I)I", linker)?;
    let get_object = virtual_call(
        get_field,
        "get",
        "(Ljava/lang/String;Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;
    let clone = linker.array_helper(ArrayHelper::Clone);
    let mut code = vec![
        W::LocalGet(0),
        W::LocalGet(1),
        null(),
        null(),
        W::Call(linker.object_graph(Helper::ReadSlot)),
        W::LocalTee(slot),
        W::Call(concat::word("elementCount", linker)),
        W::I32Const(0),
        W::Call(get_integer),
        W::LocalSet(count),
        W::LocalGet(slot),
        W::Call(concat::word("elementData", linker)),
        null(),
        W::Call(get_object),
    ];
    linker.checked_cast(array, data, &mut code);
    code.extend([
        W::LocalTee(data),
        W::RefIsNull,
        W::LocalGet(count),
        W::I32Const(0),
        W::I32LtS,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    fail(
        CORRUPTED,
        "Inconsistent vector internals",
        linker,
        &mut code,
    );
    code.extend([
        W::End,
        W::LocalGet(count),
        W::LocalGet(data),
        cast(storage),
        W::ArrayLen,
        W::I32GtS,
        W::If(BlockType::Empty),
    ]);
    fail(
        CORRUPTED,
        "Inconsistent vector internals",
        linker,
        &mut code,
    );
    code.push(W::End);

    // Vector writes capacityIncrement for compatibility but does not restore it.
    put(
        class,
        vector::ELEMENT_COUNT,
        2,
        [W::LocalGet(count)],
        &mut code,
    );
    put(
        class,
        vector::ELEMENT_DATA,
        2,
        [W::LocalGet(data), W::Call(clone)],
        &mut code,
    );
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
        Body::new([PAYLOAD, ValType::I32, PAYLOAD], code),
    ))
}
