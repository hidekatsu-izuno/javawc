//! Restore the ordered contents of stock TreeMap and TreeSet streams.

use super::*;
use crate::wasm::bytecode::{collections::trees_wire, sam::COMPARATOR};

pub(in crate::wasm::bytecode::resource::object_input::graph) fn read<R: Read + Seek>(
    stream: u32,
    map: bool,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let collection = linker.builtin_instance(Builtin::Collections(if map {
        Collection::TreeMap
    } else {
        Collection::TreeSet
    }));
    let block = linker.classes.load_builtin(BLOCK);
    let comparator_type = linker.classes.load_builtin(Builtin::Sam(COMPARATOR));
    let (comparator, input, size) = (2, 3, 4);
    let mut code = Vec::new();

    if map {
        trees_wire::initialize_map(1, linker, &mut code);
    }
    // The comparator precedes the primitive block in both wire layouts.
    code.extend([
        W::LocalGet(0),
        W::I32Const(0),
        W::Call(linker.object_graph(Helper::Read)),
    ]);
    linker.checked_cast(comparator_type, comparator, &mut code);
    code.push(W::LocalSet(comparator));
    begin_custom(stream, block, input, linker, &mut code)?;
    code.push(W::LocalSet(size));
    trees_wire::restore(map, 1, comparator, size, 0, linker, &mut code);
    code.extend([
        W::LocalGet(0),
        W::Call(linker.object_graph(Helper::SkipCustom)),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(stream), Value::Ref(collection)],
            result: None,
        },
        Body::new([PAYLOAD, PAYLOAD, ValType::I32], code),
    ))
}
