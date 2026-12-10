//! Comparator-bounded ranges in the reversed order of an arbitrary SortedMap.

use super::*;
use crate::wasm::bytecode::{documents::virtual_call, sam::COMPARATOR as COMPARATOR_CLASS};

pub(super) const FROM: u32 = 2;
pub(super) const TO: u32 = 3;
pub(super) const KEYS: u32 = 4;
pub(super) const VALUES: u32 = 5;

pub(in crate::wasm::bytecode::collections) const FIELDS: &[ValType] = &[PAYLOAD; 6];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Bounds {
    Head,
    Tail,
    Both,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Scan {
    Size,
    First,
    Last,
    Get,
    ContainsKey,
    ContainsValue,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    View(Bounds, bool),
    Scan(Scan),
    Change(bool),
    Clear,
    PutAll,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (ReverseSortedMap | ReverseSortedMapRange, "headMap", ONE_BOUND) => Self::View(Bounds::Head, class == ReverseSortedMapRange),
        (ReverseSortedMap | ReverseSortedMapRange, "tailMap", ONE_BOUND) => Self::View(Bounds::Tail, class == ReverseSortedMapRange),
        (ReverseSortedMap | ReverseSortedMapRange, "subMap", TWO_BOUNDS) => Self::View(Bounds::Both, class == ReverseSortedMapRange),
        (ReverseSortedMapRange, "size", "()I") => Self::Scan(Scan::Size),
        (ReverseSortedMapRange, "firstKey", NEXT) => Self::Scan(Scan::First),
        (ReverseSortedMapRange, "lastKey", NEXT) => Self::Scan(Scan::Last),
        (ReverseSortedMapRange, "get", GET) => Self::Scan(Scan::Get),
        (ReverseSortedMapRange, "containsKey", HAS) => Self::Scan(Scan::ContainsKey),
        (ReverseSortedMapRange, "containsValue", HAS) => Self::Scan(Scan::ContainsValue),
        (ReverseSortedMapRange, "put", PAIR) => Self::Change(true),
        (ReverseSortedMapRange, "remove", GET) => Self::Change(false),
        (ReverseSortedMapRange, "clear", "()V") => Self::Clear,
        (ReverseSortedMapRange, "putAll", MAP) => Self::PutAll,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::View(bounds, bounded) => {
                new_range(class, bounds, bounded, linker, &mut code)?;
                vec![]
            }
            Self::Scan(kind) => scan(class, kind, linker, &mut code)?,
            Self::Change(put) => {
                require_in_range(class, 1, put, linker, &mut code)?;
                read(class, BASE, 0, &mut code);
                code.push(W::LocalGet(1));
                if put {
                    code.extend([
                        W::LocalGet(2),
                        W::Call(virtual_method(class, Map, "put", PAIR, linker)?),
                    ]);
                } else {
                    code.push(W::Call(virtual_method(class, Map, "remove", GET, linker)?));
                }
                vec![]
            }
            Self::Clear => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_method(class, Map, "entrySet", SET_VIEW, linker)?),
                    W::Call(virtual_method(class, Collection, "clear", "()V", linker)?),
                ]);
                vec![]
            }
            Self::PutAll => {
                let put = virtual_method(class, Map, "put", PAIR, linker)?;
                put_mappings(class, put, linker, &mut code)?
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn new_range<R: Read + Seek>(
    class: u32,
    bounds: Bounds,
    bounded: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if bounded {
        require_in_range(class, 1, true, linker, code)?;
        if matches!(bounds, Bounds::Both) {
            require_in_range(class, 2, true, linker, code)?;
        }
    }
    if matches!(bounds, Bounds::Both) {
        read(class, ORDER, 0, code);
        code.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(compare(linker)?),
            W::I32Const(0),
            W::I32GtS,
        ]);
        fail_if_outside(true, linker, code);
    }
    read(class, BASE, 0, code);
    read(class, ORDER, 0, code);
    match bounds {
        Bounds::Both => code.extend([W::LocalGet(1), W::LocalGet(2)]),
        Bounds::Head => {
            inherited_bound(class, bounded, FROM, code);
            code.push(W::LocalGet(1));
        }
        Bounds::Tail => {
            code.push(W::LocalGet(1));
            inherited_bound(class, bounded, TO, code);
        }
    }
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::StructNew(instance(ReverseSortedMapRange, linker)),
    ]);
    Ok(())
}

fn inherited_bound(class: u32, bounded: bool, field: u32, code: &mut Vec<W<'static>>) {
    if bounded {
        read(class, field, 0, code);
    } else {
        code.push(W::RefNull(NULL_REF));
    }
}

fn compare<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    virtual_call(
        Builtin::Sam(COMPARATOR_CLASS),
        "compare",
        "(Ljava/lang/Object;Ljava/lang/Object;)I",
        linker,
    )
}

pub(super) fn admits_bound<R: Read + Seek>(
    class: u32,
    owner: u32,
    key: u32,
    bound: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    read(class, bound, owner, code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
    ]);
    read(class, ORDER, owner, code);
    code.push(W::LocalGet(key));
    read(class, bound, owner, code);
    code.extend([
        W::Call(compare(linker)?),
        W::I32Const(0),
        if bound == FROM { W::I32GeS } else { W::I32LtS },
        W::End,
    ]);
    Ok(())
}

fn require_in_range<R: Read + Seek>(
    class: u32,
    key: u32,
    required: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    admits_bound(class, 0, key, FROM, linker, code)?;
    code.push(W::If(BlockType::Result(ValType::I32)));
    admits_bound(class, 0, key, TO, linker, code)?;
    code.extend([W::Else, W::I32Const(0), W::End, W::I32Eqz]);
    fail_if_outside(required, linker, code);
    Ok(())
}

fn fail_if_outside<R: Read + Seek>(
    required: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    if required {
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IllegalArgumentException),
        ));
    } else {
        code.extend([W::RefNull(NULL_REF), W::Return]);
    }
    code.push(W::End);
}

fn scan<R: Read + Seek>(
    class: u32,
    kind: Scan,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let more = virtual_method(class, Iterator, "hasNext", HAS_NEXT, linker)?;
    let next = virtual_method(class, Iterator, "next", NEXT, linker)?;
    let key = virtual_method(class, MapEntry, "getKey", NEXT, linker)?;
    let value = virtual_method(class, MapEntry, "getValue", NEXT, linker)?;
    cursor::range(Projection::Entry, class, 0, linker, code);
    if matches!(kind, Scan::First) {
        code.extend([W::Call(next), W::Call(key)]);
        return Ok(vec![]);
    }

    let query = matches!(kind, Scan::Get | Scan::ContainsKey | Scan::ContainsValue);
    let cursor = if query { 2 } else { 1 };
    let result = cursor + 1;
    code.push(W::LocalSet(cursor));
    if matches!(kind, Scan::Last) {
        code.extend([W::LocalGet(cursor), W::Call(next), W::LocalSet(result)]);
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::Call(more),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(cursor),
        W::Call(next),
    ]);
    match kind {
        Scan::Size => code.extend([
            W::Drop,
            W::LocalGet(result),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(result),
        ]),
        Scan::Last => code.push(W::LocalSet(result)),
        Scan::Get | Scan::ContainsKey | Scan::ContainsValue => {
            code.extend([
                W::LocalSet(result),
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Result(ValType::I32)),
            ]);
            let extract = if matches!(kind, Scan::ContainsValue) {
                value
            } else {
                key
            };
            code.extend([W::LocalGet(result), W::Call(extract), W::RefIsNull, W::Else]);
            code.extend([
                W::LocalGet(1),
                W::LocalGet(result),
                W::Call(extract),
                W::Call(virtual_call(Builtin::Object, "equals", HAS, linker)?),
                W::End,
                W::If(BlockType::Empty),
            ]);
            if matches!(kind, Scan::Get) {
                code.extend([W::LocalGet(result), W::Call(value)]);
            } else {
                code.push(W::I32Const(1));
            }
            code.extend([W::Return, W::End]);
        }
        Scan::First => unreachable!("first key requires no loop"),
    }
    code.extend([W::Br(0), W::End, W::End]);
    match kind {
        Scan::Size => code.push(W::LocalGet(result)),
        Scan::Last => code.extend([W::LocalGet(result), W::Call(key)]),
        Scan::Get => code.push(W::RefNull(NULL_REF)),
        _ => code.push(W::I32Const(0)),
    }
    Ok(vec![
        PAYLOAD,
        if matches!(kind, Scan::Size) {
            ValType::I32
        } else {
            PAYLOAD
        },
    ])
}
