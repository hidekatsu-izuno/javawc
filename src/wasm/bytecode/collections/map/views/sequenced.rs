use super::*;

pub(in crate::wasm::bytecode::collections::map) fn default_view<R: Read + Seek>(
    projection: Projection,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let view = linker.builtin_instance(Builtin::Collections(projection.sequenced_class()));
    code.extend([W::LocalGet(0), W::StructNew(view)]);
    Vec::new()
}

pub(in crate::wasm::bytecode::collections::map) fn default_operation<R: Read + Seek>(
    class: u32,
    projection: Projection,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    read(class, MAP_REF, 0, code);
    ordinary_view(class, projection, linker, code)?;
    if descriptor == HAS {
        code.push(W::LocalGet(1));
    }
    code.push(W::Call(virtual_method(
        class, Collection, name, descriptor, linker,
    )?));
    Ok(Vec::new())
}

pub(in crate::wasm::bytecode::collections::map) fn default_reverse<R: Read + Seek>(
    class: u32,
    projection: Projection,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (name, signature) = projection.sequenced_view();
    read(class, MAP_REF, 0, code);
    code.extend([
        W::Call(virtual_method(
            class,
            SequencedMap,
            "reversed",
            SEQ_MAP,
            linker,
        )?),
        W::Call(virtual_method(
            class,
            SequencedMap,
            name,
            signature,
            linker,
        )?),
    ]);
    Ok(Vec::new())
}

pub(in crate::wasm::bytecode::collections::map) fn default_edge<R: Read + Seek>(
    class: u32,
    projection: Projection,
    last: bool,
    remove: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    read(class, MAP_REF, 0, code);
    if linker.classes.target_release() == 21 {
        if last {
            code.push(W::Call(virtual_method(
                class,
                SequencedMap,
                "reversed",
                SEQ_MAP,
                linker,
            )?));
        }
        ordinary_view(class, projection, linker, code)?;
        code.extend([
            W::Call(virtual_method(
                class, Collection, "iterator", ITERATOR, linker,
            )?),
            W::LocalTee(1),
            W::Call(virtual_method(class, Iterator, "next", NEXT, linker)?),
        ]);
        if remove {
            code.extend([
                W::LocalGet(1),
                W::Call(virtual_method(class, Iterator, "remove", "()V", linker)?),
            ]);
        }
        return Ok(vec![PAYLOAD]);
    }
    let name = match (last, remove) {
        (false, false) => "firstEntry",
        (true, false) => "lastEntry",
        (false, true) => "pollFirstEntry",
        (true, true) => "pollLastEntry",
    };
    code.extend([
        W::Call(virtual_method(class, SequencedMap, name, ENTRY, linker)?),
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NoSuchElementException),
    ));
    code.extend([W::End, W::LocalGet(1)]);
    if projection != Projection::Entry {
        let name = if projection == Projection::Key {
            "getKey"
        } else {
            "getValue"
        };
        code.push(W::Call(virtual_method(
            class, MapEntry, name, NEXT, linker,
        )?));
    }
    Ok(vec![PAYLOAD])
}

fn ordinary_view<R: Read + Seek>(
    class: u32,
    projection: Projection,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (name, signature) = projection.ordinary_view();
    code.push(W::Call(virtual_method(
        class, Map, name, signature, linker,
    )?));
    Ok(())
}
