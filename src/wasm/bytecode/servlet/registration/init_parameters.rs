//! Parameter storage shared by a deployment registration and its component config.

use super::*;
use crate::wasm::bytecode::{
    collections::Class as Collection,
    documents::virtual_call,
    exceptions::{self, PAYLOAD},
};
use wasm_encoder::BlockType;

use super::super::context_settings;

const MAP: Builtin = Builtin::Collections(Collection::Map);
const MAP_IMPL: Builtin = Builtin::Collections(Collection::LinkedHashMap);
const SET: Builtin = Builtin::Collections(Collection::Set);
const ENTRY: Builtin = Builtin::Collections(Collection::MapEntry);
const ITERATOR: Builtin = Builtin::Collections(Collection::Iterator);
const OBJECT_ARG: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const OBJECT_PAIR: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";

pub(super) struct Map {
    class: u32,
    init: u32,
    pub(super) put: u32,
}

impl Map {
    pub(super) fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        let (class, init) = constructor(MAP_IMPL, "()V", linker)?;
        let put = virtual_call(MAP_IMPL, "put", OBJECT_PAIR, linker)?;
        Ok(Self { class, init, put })
    }

    pub(super) fn allocate(&self, local: u32, code: &mut Vec<W<'static>>) {
        code.extend([
            W::StructNewDefault(self.class),
            W::LocalTee(local),
            W::Call(self.init),
        ]);
    }
}

pub(super) fn parameter<R: Read + Seek>(
    receiver: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let lookup = virtual_call(MAP_IMPL, "get", OBJECT_ARG, linker)?;
    code.extend(get(receiver, PARAMETERS, 0));
    code.extend([W::LocalGet(1), W::Call(lookup)]);
    Ok(Vec::new())
}

pub(super) fn names<R: Read + Seek>(
    receiver: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let keys = virtual_call(MAP_IMPL, "keySet", "()Ljava/util/Set;", linker)?;
    let enumeration = collections_call(
        "enumeration",
        "(Ljava/util/Collection;)Ljava/util/Enumeration;",
        linker,
    )?;
    code.extend(get(receiver, PARAMETERS, 0));
    code.extend([W::Call(keys), W::Call(enumeration)]);
    Ok(Vec::new())
}

pub(super) fn snapshot<R: Read + Seek>(
    receiver: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (map, copy) = constructor(MAP_IMPL, "(Ljava/util/Map;)V", linker)?;
    let freeze = collections_call(
        "unmodifiableMap",
        "(Ljava/util/Map;)Ljava/util/Map;",
        linker,
    )?;
    code.extend([W::StructNewDefault(map), W::LocalTee(1)]);
    code.extend(get(receiver, PARAMETERS, 0));
    code.extend([W::Call(copy), W::LocalGet(1), W::Call(freeze)]);
    Ok(vec![PAYLOAD])
}

pub(super) fn set_one<R: Read + Seek>(
    receiver: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let lookup = virtual_call(MAP_IMPL, "get", OBJECT_ARG, linker)?;
    let put = virtual_call(MAP_IMPL, "put", OBJECT_PAIR, linker)?;
    validate_pair(1, 2, linker, code);
    context_settings::check_starting(linker, code);
    code.extend(get(receiver, PARAMETERS, 0));
    code.extend([
        W::LocalTee(3),
        W::LocalGet(1),
        W::Call(lookup),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(3),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(put),
        W::Drop,
        W::I32Const(1),
    ]);
    Ok(vec![PAYLOAD])
}

pub(super) fn set_all<R: Read + Seek>(
    receiver: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const STAGED: u32 = 2;
    const CONFLICTS: u32 = 3;
    const ITER: u32 = 4;
    const PAIR: u32 = 5;
    const KEY: u32 = 6;
    const VALUE: u32 = 7;
    let staged = Map::new(linker)?;
    let (conflicts, init_conflicts) =
        constructor(Builtin::Collections(Collection::HashSet), "()V", linker)?;
    let entry_set = virtual_call(MAP, "entrySet", "()Ljava/util/Set;", linker)?;
    let key_set = virtual_call(MAP_IMPL, "keySet", "()Ljava/util/Set;", linker)?;
    let iterate = virtual_call(SET, "iterator", "()Ljava/util/Iterator;", linker)?;
    let has_next = virtual_call(ITERATOR, "hasNext", "()Z", linker)?;
    let next = virtual_call(ITERATOR, "next", "()Ljava/lang/Object;", linker)?;
    let key = virtual_call(ENTRY, "getKey", "()Ljava/lang/Object;", linker)?;
    let value = virtual_call(ENTRY, "getValue", "()Ljava/lang/Object;", linker)?;
    let get_parameter = virtual_call(MAP_IMPL, "get", OBJECT_ARG, linker)?;
    let add_conflict = virtual_call(SET, "add", "(Ljava/lang/Object;)Z", linker)?;
    let is_empty = virtual_call(SET, "isEmpty", "()Z", linker)?;
    let put_all = virtual_call(MAP_IMPL, "putAll", "(Ljava/util/Map;)V", linker)?;
    let entry = linker.classes.load_builtin(ENTRY);
    let string = linker.runtime_string();

    // Copy the supplied entries first. A user Map can execute arbitrary Java
    // during iteration, so publish only after validating the entire copy.
    staged.allocate(STAGED, code);
    code.extend([W::LocalGet(1), W::Call(entry_set), W::Call(iterate)]);
    iterate_values(ITER, has_next, next, code);
    linker.checked_cast(entry, PAIR, code);
    code.extend([
        W::LocalTee(PAIR),
        W::Call(key),
        W::LocalSet(KEY),
        W::LocalGet(PAIR),
        W::Call(value),
        W::LocalSet(VALUE),
    ]);
    validate_pair(KEY, VALUE, linker, code);
    code.extend([W::LocalGet(STAGED), W::LocalGet(KEY)]);
    linker.checked_cast(string, KEY, code);
    code.push(W::LocalGet(VALUE));
    linker.checked_cast(string, VALUE, code);
    code.extend([W::Call(staged.put), W::Drop, W::Br(0), W::End, W::End]);

    context_settings::check_starting(linker, code);
    code.extend([
        W::StructNewDefault(conflicts),
        W::LocalTee(CONFLICTS),
        W::Call(init_conflicts),
        W::LocalGet(STAGED),
        W::Call(key_set),
        W::Call(iterate),
    ]);
    iterate_values(ITER, has_next, next, code);
    code.push(W::LocalSet(KEY));
    code.extend(get(receiver, PARAMETERS, 0));
    code.extend([
        W::LocalGet(KEY),
        W::Call(get_parameter),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CONFLICTS),
        W::LocalGet(KEY),
        W::Call(add_conflict),
        W::Drop,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(CONFLICTS),
        W::Call(is_empty),
        W::If(BlockType::Empty),
    ]);
    code.extend(get(receiver, PARAMETERS, 0));
    code.extend([
        W::LocalGet(STAGED),
        W::Call(put_all),
        W::End,
        W::LocalGet(CONFLICTS),
    ]);
    Ok(vec![PAYLOAD; 6])
}

fn iterate_values(iterator: u32, has_next: u32, next: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalSet(iterator),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(iterator),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(iterator),
        W::Call(next),
    ]);
}

fn validate_pair<R: Read + Seek>(
    key: u32,
    value: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(key),
        W::RefIsNull,
        W::LocalGet(value),
        W::RefIsNull,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalArgumentException),
    ));
    code.push(W::End);
}

fn constructor<R: Read + Seek>(
    owner: Builtin,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<(u32, u32)> {
    let class = linker.classes.load_builtin(owner);
    let initializer = linker
        .construct(
            0,
            &MethodRef {
                class: owner.name().into(),
                name: "<init>".into(),
                descriptor: descriptor.into(),
            },
            class,
            class,
        )?
        .expect("registration collection constructor");
    Ok((linker.builtin_instance(owner), initializer))
}

fn collections_call<R: Read + Seek>(
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        0,
        &MethodRef {
            class: "java/util/Collections".into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )
}
