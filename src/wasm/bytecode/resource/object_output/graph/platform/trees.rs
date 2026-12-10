//! Stock TreeMap and TreeSet serialization callbacks.

use super::*;
use crate::{java::classfile::MethodRef, wasm::bytecode::collections::trees_wire};

const ITERATOR: &str = "()Ljava/util/Iterator;";
const OBJECT: &str = "()Ljava/lang/Object;";

pub(super) fn write<R: Read + Seek>(
    stream: u32,
    class: u32,
    map: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (size, iterator, entry) = (2, 3, 4);
    let mut comparator = Vec::new();
    if map {
        trees_wire::map_field(class, 1, true, linker, &mut comparator);
    } else {
        comparator.extend([
            W::LocalGet(1),
            W::Call(set_method(
                class,
                "comparator",
                "()Ljava/util/Comparator;",
                linker,
            )?),
        ]);
    }
    write_member(comparator, linker, code);

    if map {
        trees_wire::map_field(class, 1, false, linker, code);
    } else {
        code.extend([
            W::LocalGet(1),
            W::Call(set_method(class, "size", "()I", linker)?),
        ]);
    }
    code.push(W::LocalSet(size));
    lists::block_size(stream, size, linker, code)?;

    code.push(W::LocalGet(1));
    if map {
        let entries = virtual_call(
            Builtin::Collections(Collection::TreeMap),
            "entrySet",
            "()Ljava/util/Set;",
            linker,
        )?;
        let iterator = virtual_call(
            Builtin::Collections(Collection::Set),
            "iterator",
            ITERATOR,
            linker,
        )?;
        code.extend([W::Call(entries), W::Call(iterator)]);
    } else {
        code.push(W::Call(set_method(class, "iterator", ITERATOR, linker)?));
    }

    let iterator_type = Builtin::Collections(Collection::Iterator);
    let has_next = virtual_call(iterator_type, "hasNext", "()Z", linker)?;
    let next = virtual_call(iterator_type, "next", OBJECT, linker)?;
    code.extend([
        W::LocalSet(iterator),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(iterator),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    if map {
        code.extend([W::LocalGet(iterator), W::Call(next), W::LocalSet(entry)]);
        let entry_type = Builtin::Collections(Collection::MapEntry);
        for accessor in ["getKey", "getValue"] {
            let get = virtual_call(entry_type, accessor, OBJECT, linker)?;
            write_member([W::LocalGet(entry), W::Call(get)], linker, code);
        }
    } else {
        write_member([W::LocalGet(iterator), W::Call(next)], linker, code);
    }
    code.extend([W::Br(0), W::End, W::End]);
    tag(stream, TC_ENDBLOCKDATA, linker, code)?;
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD])
}

fn set_method<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    // The Java callback iterates the backing map. Calling the base TreeSet
    // methods preserves its view bounds and order without calling overrides.
    Ok(linker
        .special_call(
            class,
            &MethodRef {
                class: Collection::TreeSet.name().into(),
                name: name.into(),
                descriptor: descriptor.into(),
            },
            false,
        )?
        .0)
}
