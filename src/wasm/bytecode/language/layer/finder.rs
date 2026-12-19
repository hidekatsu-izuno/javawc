//! Ordered composition of application and system module finders.
use super::*;
use crate::wasm::bytecode::{collections::Class as C, documents::virtual_call};

const LIST: Builtin = Builtin::Collections(C::List);
const MAP: Builtin = Builtin::Collections(C::Map);
const ITER: Builtin = Builtin::Collections(C::Iterator);
const COLLECTION: Builtin = Builtin::Collections(C::Collection);
const OPTIONAL: Builtin = Builtin::Http(http::Class::Optional);
const FINDER: Builtin = Builtin::Language(Class::ModuleFinder);
const FINDERS: u32 = 0;
const BY_NAME: u32 = 1;
const ALL: u32 = 2;
const EMPTY: BlockType = BlockType::Empty;
const OBJ: &str = "()Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
use crate::wasm::bytecode::Code;

pub(super) fn compose<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let (map, init) = collections::constructor(class, Builtin::Collections(C::HashMap), "()V", l)?;
    // List.of takes a snapshot and rejects null elements before any finder runs.
    c.extend([
        W::LocalGet(0),
        W::Call(factory(
            LIST,
            "of",
            "([Ljava/lang/Object;)Ljava/util/List;",
            l,
        )?),
        W::StructNewDefault(map),
        W::LocalTee(1),
        W::Call(init),
        W::LocalGet(1),
        W::RefNull(NULL_REF),
        W::StructNew(l.builtin_instance(Builtin::Language(Class::ComposedModuleFinder))),
    ]);
    Ok(vec![PAYLOAD])
}

// Consume a collection and leave each element on the stack for the caller.
pub(super) fn begin<R: Read + Seek>(slot: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        W::Call(virtual_call(
            COLLECTION,
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        W::LocalSet(slot),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(slot),
        W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(slot),
        W::Call(virtual_call(ITER, "next", OBJ, l)?),
    ]);
    Ok(())
}
pub(super) fn end(c: &mut Code) {
    c.extend([W::Br(0), W::End, W::End]);
}

pub(super) fn find<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    field(class, BY_NAME, 0, c);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            MAP,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::LocalTee(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(2),
        W::Call(factory(
            OPTIONAL,
            "of",
            "(Ljava/lang/Object;)Ljava/util/Optional;",
            l,
        )?),
        W::Return,
        W::End,
    ]);
    field(class, FINDERS, 0, c);
    begin(3, l, c)?;
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            FINDER,
            "find",
            "(Ljava/lang/String;)Ljava/util/Optional;",
            l,
        )?),
        W::LocalTee(2),
        W::Call(virtual_call(OPTIONAL, "isPresent", "()Z", l)?),
        W::If(EMPTY),
    ]);
    field(class, BY_NAME, 0, c);
    c.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(virtual_call(OPTIONAL, "get", OBJ, l)?),
        W::Call(virtual_call(MAP, "put", PUT, l)?),
        W::Drop,
        W::LocalGet(2),
        W::Return,
        W::End,
    ]);
    end(c);
    c.push(W::Call(factory(
        OPTIONAL,
        "empty",
        "()Ljava/util/Optional;",
        l,
    )?));
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn all<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let mut locals = cached(class, ALL, c, |c| {
        field(class, FINDERS, 0, c);
        begin(2, l, c)?;
        c.push(W::Call(virtual_call(
            FINDER,
            "findAll",
            "()Ljava/util/Set;",
            l,
        )?));
        begin(3, l, c)?;
        c.push(W::LocalSet(4));
        field(class, BY_NAME, 0, c);
        c.extend([
            W::LocalGet(4),
            W::Call(virtual_call(
                Builtin::Language(Class::ModuleReference),
                "descriptor",
                "()Ljava/lang/module/ModuleDescriptor;",
                l,
            )?),
            W::Call(virtual_call(
                Builtin::Language(Class::ModuleDescriptor),
                "name",
                "()Ljava/lang/String;",
                l,
            )?),
            W::LocalGet(4),
            W::Call(virtual_call(MAP, "putIfAbsent", PUT, l)?),
            W::Drop,
        ]);
        end(c);
        end(c);
        field(class, BY_NAME, 0, c);
        c.extend([
            W::Call(virtual_call(MAP, "values", "()Ljava/util/Collection;", l)?),
            W::Call(factory(
                Builtin::Collections(C::Set),
                "copyOf",
                "(Ljava/util/Collection;)Ljava/util/Set;",
                l,
            )?),
        ]);
        Ok(())
    })?;
    locals.extend([PAYLOAD; 3]);
    Ok(locals)
}
