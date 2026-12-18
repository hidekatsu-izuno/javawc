//! Key, value, and entry projections of the reversed map and its ranges.

use super::*;

const OWNER: u32 = 0;
const ENTRY_KEY: u32 = 0;
const ENTRY_MAP: u32 = 2;

pub(in crate::wasm::bytecode::collections) const VIEW_FIELDS: &[ValType] = &[PAYLOAD];
pub(in crate::wasm::bytecode::collections) const ENTRY_FIELDS: &[ValType] = &[PAYLOAD; 3];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Iterator(Projection, bool),
    Size(bool),
    Delegate(Projection, &'static str, &'static str, u32),
    OwnerCall(&'static str, &'static str, u32),
    SetValue,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (ReverseSortedMapKeys | ReverseSortedMapValues | ReverseSortedMapEntries, "iterator", ITERATOR) => Self::Iterator(kind(class), false),
        (AbstractMapKeys | AbstractMapValues | ReverseSortedMapRangeEntries, "iterator", ITERATOR) => Self::Iterator(kind(class), true),
        (ReverseSortedMapKeys | ReverseSortedMapValues | ReverseSortedMapEntries, "size", "()I") => Self::Size(false),
        (AbstractMapKeys | AbstractMapValues | ReverseSortedMapRangeEntries, "size", "()I") => Self::Size(true),
        (ReverseSortedMapKeys | ReverseSortedMapValues | ReverseSortedMapEntries, "clear", "()V") => Self::Delegate(kind(class), "clear", "()V", 0),
        (ReverseSortedMapKeys | ReverseSortedMapValues | ReverseSortedMapEntries, "contains", HAS) => Self::Delegate(kind(class), "contains", HAS, 1),
        (ReverseSortedMapKeys | ReverseSortedMapValues | ReverseSortedMapEntries, "remove", HAS) => Self::Delegate(kind(class), "remove", HAS, 1),
        (AbstractMapKeys | AbstractMapValues, "clear", "()V") => Self::OwnerCall("clear", "()V", 0),
        (AbstractMapKeys, "contains", HAS) => Self::OwnerCall("containsKey", HAS, 1),
        (AbstractMapValues, "contains", HAS) => Self::OwnerCall("containsValue", HAS, 1),
        (ReverseSortedMapEntry, "setValue", GET) => Self::SetValue,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Iterator(projection, bounded) => {
                read(class, OWNER, 0, &mut code);
                code.push(W::LocalSet(1));
                if bounded && !matches!(projection, Projection::Entry) {
                    let cursor = if matches!(projection, Projection::Key) {
                        AbstractMapKeyIterator
                    } else {
                        AbstractMapValueIterator
                    };
                    code.extend([
                        W::LocalGet(1),
                        W::Call(virtual_method(class, Map, "entrySet", SET_VIEW, linker)?),
                        W::Call(virtual_method(class, Set, "iterator", ITERATOR, linker)?),
                        W::StructNew(instance(cursor, linker)),
                    ]);
                } else if bounded {
                    let owner = instance(ReverseSortedMapRange, linker);
                    cursor::range(owner, 1, linker, &mut code);
                } else {
                    let owner = instance(ReverseSortedMap, linker);
                    cursor::project(projection, owner, 1, linker, &mut code);
                }
                vec![PAYLOAD]
            }
            Self::Size(bounded) => {
                if bounded {
                    read(class, OWNER, 0, &mut code);
                } else {
                    root_map(class, linker, &mut code);
                }
                code.push(W::Call(virtual_method(class, Map, "size", "()I", linker)?));
                vec![]
            }
            Self::Delegate(projection, name, descriptor, args) => {
                root_map(class, linker, &mut code);
                let (view, signature) = match projection {
                    Projection::Key => ("keySet", SET_VIEW),
                    Projection::Value => ("values", COLLECTION_VIEW),
                    Projection::Entry => ("entrySet", SET_VIEW),
                };
                code.push(W::Call(virtual_method(
                    class, Map, view, signature, linker,
                )?));
                code.extend((1..=args).map(W::LocalGet));
                code.push(W::Call(virtual_method(
                    class, Collection, name, descriptor, linker,
                )?));
                vec![]
            }
            Self::OwnerCall(name, descriptor, args) => {
                read(class, OWNER, 0, &mut code);
                code.extend((1..=args).map(W::LocalGet));
                code.push(W::Call(virtual_method(
                    class, Map, name, descriptor, linker,
                )?));
                vec![]
            }
            Self::SetValue => {
                read(class, ENTRY_MAP, 0, &mut code);
                read(class, ENTRY_KEY, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_method(class, Map, "put", PAIR, linker)?),
                ]);
                vec![]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn projection<R: Read + Seek>(
    class: u32,
    projection: Projection,
    bounded: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let (view, cached) = match (projection, bounded) {
        (Projection::Key, false) => (ReverseSortedMapKeys, None),
        (Projection::Value, false) => (ReverseSortedMapValues, None),
        (Projection::Entry, false) => (ReverseSortedMapEntries, None),
        (Projection::Key, true) => (AbstractMapKeys, Some(range::KEYS)),
        (Projection::Value, true) => (AbstractMapValues, Some(range::VALUES)),
        (Projection::Entry, true) => (ReverseSortedMapRangeEntries, None),
    };
    let view = instance(view, linker);
    if let Some(field) = cached {
        read(class, field, 0, code);
        code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
        receiver(class, 0, code);
        code.extend([
            W::LocalGet(0),
            W::StructNew(view),
            W::LocalTee(1),
            set(class, field),
            W::End,
            W::LocalGet(1),
        ]);
        vec![PAYLOAD]
    } else {
        code.extend([W::LocalGet(0), W::StructNew(view)]);
        vec![]
    }
}

fn kind(class: Class) -> Projection {
    match class {
        ReverseSortedMapKeys | AbstractMapKeys => Projection::Key,
        ReverseSortedMapValues | AbstractMapValues => Projection::Value,
        _ => Projection::Entry,
    }
}

fn root_map<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let owner = instance(ReverseSortedMap, linker);
    read(class, OWNER, 0, code);
    code.extend([
        cast(owner),
        W::StructGet {
            struct_type_index: owner,
            field_index: BASE,
        },
    ]);
}
