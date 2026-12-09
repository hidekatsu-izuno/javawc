//! Views and iterators over immutable map entries.

use super::*;

const OWNER: u32 = 0;
const TABLE: u32 = 0;
const PROJECTION: u32 = 1;
const CURSOR: u32 = 2;
const REMAINING: u32 = 3;
const BULK: &str = "(Ljava/util/Collection;)Z";
const REMOVE_IF: &str = "(Ljava/util/function/Predicate;)Z";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Size,
    Contains(Projection),
    ContainsSingleEntry,
    Iterator(Projection),
    HasNext,
    Next,
    ClearEntries,
    Reject,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (ImmutableMapKeys | ImmutableMapValues | ImmutableMapEntries | ImmutableMapSingleEntry, "size", "()I") => Self::Size,
        (ImmutableMapKeys, "contains", HAS) => Self::Contains(Projection::Key),
        (ImmutableMapValues, "contains", HAS) => Self::Contains(Projection::Value),
        (ImmutableMapSingleEntry, "contains", HAS) => Self::ContainsSingleEntry,
        (ImmutableMapKeys, "iterator", ITERATOR) => Self::Iterator(Projection::Key),
        (ImmutableMapValues, "iterator", ITERATOR) => Self::Iterator(Projection::Value),
        (ImmutableMapEntries | ImmutableMapSingleEntry, "iterator", ITERATOR) => Self::Iterator(Projection::Entry),
        (ImmutableMapIterator, "hasNext", HAS_NEXT) => Self::HasNext,
        (ImmutableMapIterator, "next", NEXT) => Self::Next,
        (ImmutableMapEntries, "clear", "()V") => Self::ClearEntries,
        (ImmutableMapKeys | ImmutableMapValues | ImmutableMapSingleEntry, "clear", "()V") => Self::Reject,
        (ImmutableMapSingleEntry, "add" | "remove", HAS) => Self::Reject,
        (ImmutableMapSingleEntry, "addAll" | "removeAll" | "retainAll", BULK) => Self::Reject,
        (ImmutableMapSingleEntry, "removeIf", REMOVE_IF) => Self::Reject,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Size | Self::ClearEntries => {
                read(class, OWNER, 0, &mut code);
                code.push(W::Call(virtual_method(class, Map, "size", "()I", linker)?));
                if matches!(self, Self::ClearEntries) {
                    when_reject(linker, &mut code);
                }
                vec![]
            }
            Self::Contains(projection) => {
                let name = if projection == Projection::Key {
                    "containsKey"
                } else {
                    "containsValue"
                };
                read(class, OWNER, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_method(class, Map, name, HAS, linker)?),
                ]);
                vec![]
            }
            Self::ContainsSingleEntry => {
                nonnull(1, linker, &mut code);
                let map = linker
                    .classes
                    .load_builtin(Builtin::Collections(ImmutableMap1));
                read(class, OWNER, 0, &mut code);
                code.push(W::LocalSet(2));
                code.push(W::LocalGet(1));
                single_item(map, 2, Projection::Entry, false, linker, &mut code);
                let equals = virtual_call(Builtin::Object, "equals", HAS, linker)?;
                code.push(W::Call(equals));
                vec![PAYLOAD]
            }
            Self::Iterator(projection) => iterator(class, projection, linker, &mut code),
            Self::HasNext => {
                read(class, REMAINING, 0, &mut code);
                code.extend([W::I32Const(0), W::I32GtS]);
                vec![]
            }
            Self::Next => next(class, linker, &mut code)?,
            Self::Reject => {
                reject(linker, &mut code);
                vec![]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn create<R: Read + Seek>(
    class: u32,
    kind: Class,
    projection: Projection,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let modern = kind != SingletonMap;
    let view = if modern {
        match projection {
            Projection::Key => ImmutableMapKeys,
            Projection::Value => ImmutableMapValues,
            Projection::Entry if kind == ImmutableMap1 => ImmutableMapSingleEntry,
            Projection::Entry => ImmutableMapEntries,
        }
    } else {
        SingletonSet
    };
    let view = linker.builtin_instance(Builtin::Collections(view));
    let cache = match projection {
        Projection::Key => KEY_VIEW,
        Projection::Value => VALUE_VIEW,
        Projection::Entry if !modern => ENTRY_VIEW,
        Projection::Entry => {
            code.extend([W::LocalGet(0), W::StructNew(view)]);
            return Ok(vec![]);
        }
    };
    read(class, cache, 0, code);
    code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
    receiver(class, 0, code);
    if modern {
        code.push(W::LocalGet(0));
    } else {
        single_item(class, 0, projection, true, linker, code);
    }
    code.extend([
        W::StructNew(view),
        W::LocalTee(1),
        set(class, cache),
        W::End,
        W::LocalGet(1),
    ]);
    Ok(vec![PAYLOAD])
}

pub(super) fn map_iterator<R: Read + Seek>(
    caller: u32,
    map: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let entries = virtual_method(caller, Map, "entrySet", SET_VIEW, linker)?;
    let iterator = virtual_method(caller, Set, "iterator", ITERATOR, linker)?;
    code.extend([W::LocalGet(map), W::Call(entries), W::Call(iterator)]);
    Ok(())
}

fn single_item<R: Read + Seek>(
    class: u32,
    map: u32,
    projection: Projection,
    legacy: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    match projection {
        Projection::Key => read(class, KEY, map, code),
        Projection::Value => read(class, VALUE, map, code),
        Projection::Entry => {
            read(class, KEY, map, code);
            read(class, VALUE, map, code);
            let kind = if legacy {
                SimpleImmutableEntry
            } else {
                KeyValueHolder
            };
            code.push(W::StructNew(
                linker.builtin_instance(Builtin::Collections(kind)),
            ));
        }
    }
}

fn iterator<R: Read + Seek>(
    class: u32,
    projection: Projection,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let single = linker
        .classes
        .load_builtin(Builtin::Collections(ImmutableMap1));
    let multi = linker
        .classes
        .load_builtin(Builtin::Collections(ImmutableMapN));
    let single_iter = linker.builtin_instance(Builtin::Collections(SingletonSetIterator));
    let multi_iter = linker.builtin_instance(Builtin::Collections(ImmutableMapIterator));
    read(class, OWNER, 0, code);
    code.extend([
        W::LocalTee(1),
        W::RefTestNonNull(HeapType::Concrete(single)),
        W::If(BlockType::Empty),
    ]);
    single_item(single, 1, projection, false, linker, code);
    code.extend([W::I32Const(1), W::StructNew(single_iter), W::Return, W::End]);
    read(multi, BUCKETS, 1, code);
    code.extend([W::I32Const(projection as i32), W::I32Const(0)]);
    read(multi, COUNT, 1, code);
    code.push(W::StructNew(multi_iter));
    vec![PAYLOAD]
}

fn next<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const BUCKETS: u32 = 1;
    const INDEX: u32 = 2;
    const KEY: u32 = 3;
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let holder = linker.builtin_instance(Builtin::Collections(KeyValueHolder));
    read(class, REMAINING, 0, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NoSuchElementException),
    ));
    code.push(W::End);
    read(class, TABLE, 0, code);
    code.push(W::LocalSet(BUCKETS));
    read(class, CURSOR, 0, code);
    code.extend([
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    array_item(BUCKETS, INDEX, 0, array, code);
    code.extend([
        W::LocalTee(KEY),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(INDEX),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    receiver(class, 0, code);
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(2),
        W::I32Add,
        set(class, CURSOR),
    ]);
    receiver(class, 0, code);
    read(class, REMAINING, 0, code);
    code.extend([W::I32Const(1), W::I32Sub, set(class, REMAINING)]);
    read(class, PROJECTION, 0, code);
    code.extend([
        W::I32Const(Projection::Key as i32),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(KEY),
        W::Return,
        W::End,
    ]);
    read(class, PROJECTION, 0, code);
    code.extend([
        W::I32Const(Projection::Value as i32),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    array_item(BUCKETS, INDEX, 1, array, code);
    code.extend([W::Return, W::End, W::LocalGet(KEY)]);
    array_item(BUCKETS, INDEX, 1, array, code);
    code.push(W::StructNew(holder));
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
}
