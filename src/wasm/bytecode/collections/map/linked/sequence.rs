use super::*;

pub(in crate::wasm::bytecode::collections::map) fn reverse<R: Read + Seek>(
    class: u32,
    from_view: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    if from_view {
        read(class, 0, 0, code);
    } else {
        let view = linker.builtin_instance(Builtin::Collections(ReversedLinkedMap));
        code.extend([W::LocalGet(0), W::StructNew(view)]);
    }
    Vec::new()
}

pub(in crate::wasm::bytecode::collections::map) fn delegate<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    read(class, 0, 0, code);
    let count = linker.signature(descriptor)?.params.len() as u32;
    code.extend((1..=count).map(W::LocalGet));
    code.push(W::Call(virtual_method(
        class,
        LinkedHashMap,
        name,
        descriptor,
        linker,
    )?));
    Ok(Vec::new())
}

pub(in crate::wasm::bytecode::collections::map) fn reverse_view<R: Read + Seek>(
    class: u32,
    projection: Projection,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (name, signature) = projection.sequenced_view();
    let (owner, signature_reverse) = if projection == Projection::Value {
        (SequencedCollection, SEQ_COLLECTION)
    } else {
        (SequencedSet, SEQ_SET)
    };
    read(class, 0, 0, code);
    code.extend([
        W::Call(virtual_method(
            class,
            LinkedHashMap,
            name,
            signature,
            linker,
        )?),
        W::Call(virtual_method(
            class,
            owner,
            "reversed",
            signature_reverse,
            linker,
        )?),
    ]);
    Ok(Vec::new())
}

pub(in crate::wasm::bytecode::collections::map) fn position<R: Read + Seek>(
    class: u32,
    last: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let put = virtual_method(class, LinkedHashMap, "put", PAIR, linker)?;
    let set_mode = |mode, code: &mut Vec<W<'static>>| {
        receiver(class, 0, code);
        code.extend([W::I32Const(mode), set(class, POSITION)]);
    };
    set_mode(if last { 1 } else { -1 }, code);
    exceptions::open_catch(code);
    code.extend([W::LocalGet(0), W::LocalGet(1), W::LocalGet(2), W::Call(put)]);
    set_mode(0, code);
    code.push(W::Return);
    exceptions::close_catch(code);
    // Restore the normal mode before rethrowing.
    set_mode(0, code);
    code.push(W::Throw(exceptions::TAG));
    Ok(Vec::new())
}

pub(in crate::wasm::bytecode::collections::map) fn end_entry<R: Read + Seek>(
    class: u32,
    last: bool,
    remove: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let snapshot = linker.builtin_instance(Builtin::Collections(EntrySnapshot));
    let entry_set = virtual_method(class, Map, "entrySet", SET_VIEW, linker)?;
    let iterator = virtual_method(class, Set, "iterator", ITERATOR, linker)?;
    let more = virtual_method(class, Iterator, "hasNext", HAS_NEXT, linker)?;
    let next = virtual_method(class, Iterator, "next", NEXT, linker)?;
    let get_key = virtual_method(class, MapEntry, "getKey", NEXT, linker)?;
    let get_value = virtual_method(class, MapEntry, "getValue", NEXT, linker)?;
    code.push(W::LocalGet(0));
    if last {
        code.push(W::Call(virtual_method(
            class,
            SequencedMap,
            "reversed",
            SEQ_MAP,
            linker,
        )?));
    }
    code.extend([
        W::Call(entry_set),
        W::Call(iterator),
        W::LocalTee(1),
        W::Call(more),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(next),
        W::LocalTee(2),
        W::Call(get_key),
        W::LocalGet(2),
        W::Call(get_value),
        W::StructNew(snapshot),
    ]);
    if remove {
        code.extend([
            W::LocalGet(1),
            W::Call(virtual_method(class, Iterator, "remove", "()V", linker)?),
        ]);
    }
    Ok(vec![PAYLOAD; 2])
}

pub(in crate::wasm::bytecode::collections::map) fn traverse<R: Read + Seek>(
    class: u32,
    replace: bool,
    reverse: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let map = map_type(linker);
    let entry = entry_type(linker);
    let (sam, method, descriptor) = if replace {
        ("java/util/function/BiFunction", "apply", PAIR)
    } else {
        (
            "java/util/function/BiConsumer",
            "accept",
            "(Ljava/lang/Object;Ljava/lang/Object;)V",
        )
    };
    let call = linker
        .virtual_call(
            class,
            &MethodRef {
                class: sam.into(),
                name: method.into(),
                descriptor: descriptor.into(),
            },
            true,
        )?
        .0;
    let (owner, cursor, generation) = (2, 3, 4);
    crate::wasm::bytecode::documents::nonnull(1, linker, code);
    if reverse {
        read(class, 0, 0, code);
    } else {
        code.push(W::LocalGet(0));
    }
    code.push(W::LocalSet(owner));
    read(map, MOD_COUNT, owner, code);
    code.push(W::LocalSet(generation));
    edge(map, owner, reverse, code);
    code.extend([
        W::LocalSet(cursor),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    if replace {
        receiver(entry, cursor, code);
    }
    code.push(W::LocalGet(1));
    read(entry, NODE_KEY, cursor, code);
    read(entry, NODE_VALUE, cursor, code);
    code.push(W::Call(call));
    if replace {
        code.push(set(entry, NODE_VALUE));
    }
    read(entry, if reverse { BEFORE } else { AFTER }, cursor, code);
    code.extend([W::LocalSet(cursor), W::Br(0), W::End, W::End]);
    read(map, MOD_COUNT, owner, code);
    code.extend([W::LocalGet(generation), W::I32Ne, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ConcurrentModificationException),
    ));
    code.push(W::End);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}
