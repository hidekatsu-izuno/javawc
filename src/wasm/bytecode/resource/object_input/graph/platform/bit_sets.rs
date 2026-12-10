//! Rebuild transient BitSet state from its serial-persistent word array.

use super::*;
use crate::wasm::bytecode::collections::bit_set::wire as bit_set;

pub(in crate::wasm::bytecode::resource::object_input::graph) fn read<R: Read + Seek>(
    stream: u32,
    wire: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.builtin_instance(Builtin::Collections(Collection::BitSet));
    let (words, capacity) = (3, 4);
    let get_bits = virtual_call(
        Builtin::Serialization(serialization::Class::GetField),
        "get",
        "(Ljava/lang/String;Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;
    let mut code = vec![
        W::LocalGet(0),
        W::LocalGet(1),
        null(),
        null(),
        W::Call(linker.object_graph(Helper::ReadSlot)),
        W::Call(concat::word("bits", linker)),
        null(),
        W::Call(get_bits),
        W::LocalSet(words),
    ];
    bit_set::restore(2, words, capacity, linker, &mut code)?;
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
        Body::new([PAYLOAD, ValType::I32], code),
    ))
}
