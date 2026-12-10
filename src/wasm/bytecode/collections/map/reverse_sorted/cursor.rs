//! Iterate backwards using the last key of successive backing head maps.

use super::*;

const ROOT: u32 = 0;
const REST: u32 = 1;
const PREVIOUS: u32 = 2;
const PROJECTED_ROOT: u32 = 0;
const PROJECTED_KEYS: u32 = 1;
const FILTER_RANGE: u32 = 0;
const FILTER_SOURCE: u32 = 1;
const FILTER_CACHE: u32 = 2;
const FILTER_PREVIOUS: u32 = 3;
const FILTER_FINISHED: u32 = 4;

pub(in crate::wasm::bytecode::collections) const KEY_FIELDS: &[ValType] = &[PAYLOAD; 3];
pub(in crate::wasm::bytecode::collections) const PROJECTED_FIELDS: &[ValType] = &[PAYLOAD; 2];
pub(in crate::wasm::bytecode::collections) const FILTER_FIELDS: &[ValType] =
    &[PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    MoreKeys,
    NextKey,
    RemoveKey,
    Delegate(&'static str, &'static str, u32),
    ProjectNext(bool),
    RangeProjection(&'static str),
    FilterMore,
    FilterNext,
    FilterRemove,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (ReverseSortedMapKeyIterator, "hasNext", HAS_NEXT) => Self::MoreKeys,
        (ReverseSortedMapKeyIterator, "next", NEXT) => Self::NextKey,
        (ReverseSortedMapKeyIterator, "remove", "()V") => Self::RemoveKey,
        (ReverseSortedMapValueIterator | ReverseSortedMapEntryIterator, "hasNext", HAS_NEXT) => Self::Delegate("hasNext", HAS_NEXT, PROJECTED_KEYS),
        (ReverseSortedMapValueIterator | ReverseSortedMapEntryIterator, "remove", "()V") => Self::Delegate("remove", "()V", PROJECTED_KEYS),
        (ReverseSortedMapValueIterator | ReverseSortedMapEntryIterator, "next", NEXT) => Self::ProjectNext(class == ReverseSortedMapEntryIterator),
        (ReverseSortedMapRangeKeyIterator | ReverseSortedMapRangeValueIterator, "hasNext", HAS_NEXT) => Self::Delegate("hasNext", HAS_NEXT, 0),
        (ReverseSortedMapRangeKeyIterator | ReverseSortedMapRangeValueIterator, "remove", "()V") => Self::Delegate("remove", "()V", 0),
        (ReverseSortedMapRangeKeyIterator, "next", NEXT) => Self::RangeProjection("getKey"),
        (ReverseSortedMapRangeValueIterator, "next", NEXT) => Self::RangeProjection("getValue"),
        (ReverseSortedMapRangeIterator, "hasNext", HAS_NEXT) => Self::FilterMore,
        (ReverseSortedMapRangeIterator, "next", NEXT) => Self::FilterNext,
        (ReverseSortedMapRangeIterator, "remove", "()V") => Self::FilterRemove,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::MoreKeys => {
                read(class, REST, 0, &mut code);
                code.extend([
                    W::Call(virtual_method(class, Map, "isEmpty", HAS_NEXT, linker)?),
                    W::I32Eqz,
                ]);
                vec![]
            }
            Self::NextKey => next_key(class, linker, &mut code)?,
            Self::RemoveKey => {
                read(class, ROOT, 0, &mut code);
                remove(class, PREVIOUS, true, linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::Delegate(name, descriptor, field) => {
                read(class, field, 0, &mut code);
                code.push(W::Call(virtual_method(
                    class, Iterator, name, descriptor, linker,
                )?));
                vec![]
            }
            Self::ProjectNext(entry) => {
                read(class, PROJECTED_KEYS, 0, &mut code);
                code.extend([
                    W::Call(virtual_method(class, Iterator, "next", NEXT, linker)?),
                    W::LocalSet(1),
                ]);
                if entry {
                    code.push(W::LocalGet(1));
                }
                read(class, PROJECTED_ROOT, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_method(class, Map, "get", GET, linker)?),
                ]);
                if entry {
                    read(class, PROJECTED_ROOT, 0, &mut code);
                    code.push(W::StructNew(instance(ReverseSortedMapEntry, linker)));
                }
                vec![PAYLOAD]
            }
            Self::RangeProjection(name) => {
                read(class, 0, 0, &mut code);
                code.extend([
                    W::Call(virtual_method(class, Iterator, "next", NEXT, linker)?),
                    W::Call(virtual_method(class, MapEntry, name, NEXT, linker)?),
                ]);
                vec![]
            }
            Self::FilterMore => filter_more(class, linker, &mut code)?,
            Self::FilterNext => filter_next(class, linker, &mut code)?,
            Self::FilterRemove => {
                let range = instance(ReverseSortedMapRange, linker);
                read(class, FILTER_RANGE, 0, &mut code);
                code.push(cast(range));
                code.push(W::StructGet {
                    struct_type_index: range,
                    field_index: BASE,
                });
                // The range cursor retains its last key after removal, matching the JDK.
                remove(class, FILTER_PREVIOUS, false, linker, &mut code)?;
                vec![PAYLOAD]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn project<R: Read + Seek>(
    projection: Projection,
    owner: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if projection != Projection::Key {
        read(owner, BASE, local, code);
    }
    read(owner, BASE, local, code);
    read(owner, BASE, local, code);
    code.extend([
        W::RefNull(NULL_REF),
        W::StructNew(instance(ReverseSortedMapKeyIterator, linker)),
    ]);
    let class = match projection {
        Projection::Key => return,
        Projection::Value => ReverseSortedMapValueIterator,
        Projection::Entry => ReverseSortedMapEntryIterator,
    };
    code.push(W::StructNew(instance(class, linker)));
}

pub(super) fn range<R: Read + Seek>(
    projection: Projection,
    owner: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalGet(local));
    project(Projection::Entry, owner, local, linker, code);
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::StructNew(instance(ReverseSortedMapRangeIterator, linker)),
    ]);
    let class = match projection {
        Projection::Entry => return,
        Projection::Key => ReverseSortedMapRangeKeyIterator,
        Projection::Value => ReverseSortedMapRangeValueIterator,
    };
    code.push(W::StructNew(instance(class, linker)));
}

fn next_key<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    require_next(class, linker, code)?;
    receiver(class, 0, code);
    read(class, REST, 0, code);
    code.extend([
        W::Call(virtual_method(class, SortedMap, "lastKey", NEXT, linker)?),
        W::LocalTee(1),
        set(class, PREVIOUS),
    ]);
    receiver(class, 0, code);
    read(class, ROOT, 0, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_method(
            class, SortedMap, "headMap", ONE_BOUND, linker,
        )?),
        set(class, REST),
        W::LocalGet(1),
    ]);
    Ok(vec![PAYLOAD])
}

fn remove<R: Read + Seek>(
    class: u32,
    field: u32,
    reset: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    // The backing map is already on the stack.
    read(class, field, 0, code);
    code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalStateException),
    ));
    code.extend([
        W::End,
        W::LocalGet(1),
        W::Call(virtual_method(class, Map, "remove", GET, linker)?),
        W::Drop,
    ]);
    if reset {
        receiver(class, 0, code);
        code.extend([W::RefNull(NULL_REF), set(class, field)]);
    }
    Ok(())
}

fn require_next<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_method(
            class, Iterator, "hasNext", HAS_NEXT, linker,
        )?),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NoSuchElementException),
    ));
    code.push(W::End);
    Ok(())
}

fn filter_more<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const RANGE: u32 = 1;
    const ENTRY: u32 = 2;
    const KEY: u32 = 3;
    read(class, FILTER_FINISHED, 0, code);
    code.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
    read(class, FILTER_CACHE, 0, code);
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ]);
    read(class, FILTER_RANGE, 0, code);
    code.extend([
        W::LocalSet(RANGE),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    read(class, FILTER_SOURCE, 0, code);
    code.extend([
        W::Call(virtual_method(
            class, Iterator, "hasNext", HAS_NEXT, linker,
        )?),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    read(class, FILTER_SOURCE, 0, code);
    code.extend([
        W::Call(virtual_method(class, Iterator, "next", NEXT, linker)?),
        W::LocalTee(ENTRY),
        W::Call(virtual_method(class, MapEntry, "getKey", NEXT, linker)?),
        W::LocalSet(KEY),
    ]);
    let bounded = instance(ReverseSortedMapRange, linker);
    range::admits_bound(bounded, RANGE, KEY, range::FROM, linker, code)?;
    code.extend([W::I32Eqz, W::BrIf(0)]);
    range::admits_bound(bounded, RANGE, KEY, range::TO, linker, code)?;
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    receiver(class, 0, code);
    code.extend([
        W::I32Const(1),
        set(class, FILTER_FINISHED),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    receiver(class, 0, code);
    code.extend([
        W::LocalGet(ENTRY),
        set(class, FILTER_CACHE),
        W::I32Const(1),
        W::Return,
        W::End,
        W::End,
        W::I32Const(0),
    ]);
    Ok(vec![PAYLOAD; 3])
}

fn filter_next<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    require_next(class, linker, code)?;
    read(class, FILTER_CACHE, 0, code);
    code.push(W::LocalSet(1));
    receiver(class, 0, code);
    code.extend([W::RefNull(NULL_REF), set(class, FILTER_CACHE)]);
    receiver(class, 0, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_method(class, MapEntry, "getKey", NEXT, linker)?),
        set(class, FILTER_PREVIOUS),
        W::LocalGet(1),
    ]);
    Ok(vec![PAYLOAD])
}
