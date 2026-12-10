//! Write the HashSet slot through its backing map's key iterator.

use super::*;
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::collections::{map::wire as map, set::hashed::wire as hashed},
};

const TC_BLOCKDATA: i32 = 0x77;

pub(super) fn write<R: Read + Seek>(
    stream: u32,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (backing, cursor) = (2, 3);
    let map = linker
        .classes
        .load_builtin(Builtin::Collections(Collection::HashMap));
    field(class, hashed::WIRE_MAP, 1, code);
    code.push(W::LocalSet(backing));
    tag(stream, TC_BLOCKDATA, linker, code)?;
    tag(stream, 12, linker, code)?;
    let mut capacity = Vec::new();
    map::capacity(map, backing, linker, &mut capacity)?;
    primitive(stream, b'I', capacity, linker, code)?;
    for (kind, index) in [(b'F', map::WIRE_LOAD_FACTOR), (b'I', map::WIRE_SIZE)] {
        let mut value = Vec::new();
        field(map, index, backing, &mut value);
        primitive(stream, kind, value, linker, code)?;
    }

    let iterator = linker
        .special_call(
            class,
            &MethodRef {
                class: Collection::HashSet.name().into(),
                name: "iterator".into(),
                descriptor: "()Ljava/util/Iterator;".into(),
            },
            false,
        )?
        .0;
    let iterator_type = Builtin::Collections(Collection::Iterator);
    let has_next = virtual_call(iterator_type, "hasNext", "()Z", linker)?;
    let next = virtual_call(iterator_type, "next", "()Ljava/lang/Object;", linker)?;
    code.extend([
        W::LocalGet(1),
        W::Call(iterator),
        W::LocalSet(cursor),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    write_member([W::LocalGet(cursor), W::Call(next)], linker, code);
    code.extend([W::Br(0), W::End, W::End]);
    tag(stream, TC_ENDBLOCKDATA, linker, code)?;
    Ok(vec![PAYLOAD, PAYLOAD])
}
