//! Reverse-order views built on the public SortedMap contract.

mod cursor;
mod range;
mod views;

use super::*;
use crate::java::classfile::{BRIDGE, SYNTHETIC};
use crate::wasm::bytecode::collections::sorted_set::COMPARATOR;

const SORTED: &str = "()Ljava/util/SortedMap;";
const ONE_BOUND: &str = "(Ljava/lang/Object;)Ljava/util/SortedMap;";
const TWO_BOUNDS: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/SortedMap;";
const REVERSE_COMPARATOR: &str = "(Ljava/util/Comparator;)Ljava/util/Comparator;";
const BASE: u32 = 0;
const ORDER: u32 = 1;

pub(in crate::wasm::bytecode::collections) const FIELDS: &[ValType] = &[PAYLOAD; 2];
pub(in crate::wasm::bytecode::collections) use cursor::{
    FILTER_FIELDS, KEY_FIELDS, PROJECTED_FIELDS,
};
pub(in crate::wasm::bytecode::collections) use range::FIELDS as RANGE_FIELDS;
pub(in crate::wasm::bytecode::collections) use views::{ENTRY_FIELDS, VIEW_FIELDS};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Reverse,
    Base,
    Bridge,
    Comparator,
    Delegate(Class, &'static str, &'static str, u32),
    Projection(Projection, bool),
    Range(range::Method),
    View(views::Method),
    Cursor(cursor::Method),
}

impl Method {
    runtime_methods! {
        [fn] class, name, descriptor => Self;
        (SortedMap, "reversed", SORTED) => Self::Reverse,
        (SortedMap | ReverseSortedMap, "reversed", SEQ_MAP) => Self::Bridge,
        (ReverseSortedMap, "reversed", SORTED) => Self::Base,
        (ReverseSortedMap | ReverseSortedMapRange, "comparator", COMPARATOR) => Self::Comparator,
        (ReverseSortedMap, "clear", "()V") => Self::Delegate(Map, "clear", "()V", 0),
        (ReverseSortedMap, "containsKey", HAS) => Self::Delegate(Map, "containsKey", HAS, 1),
        (ReverseSortedMap, "containsValue", HAS) => Self::Delegate(Map, "containsValue", HAS, 1),
        (ReverseSortedMap, "get", GET) => Self::Delegate(Map, "get", GET, 1),
        (ReverseSortedMap, "isEmpty", "()Z") => Self::Delegate(Map, "isEmpty", "()Z", 0),
        (ReverseSortedMap, "size", "()I") => Self::Delegate(Map, "size", "()I", 0),
        (ReverseSortedMap, "put", PAIR) => Self::Delegate(Map, "put", PAIR, 2),
        (ReverseSortedMap, "putAll", MAP) => Self::Delegate(Map, "putAll", MAP, 1),
        (ReverseSortedMap, "remove", GET) => Self::Delegate(Map, "remove", GET, 1),
        (ReverseSortedMap, "firstKey", NEXT) => Self::Delegate(SortedMap, "lastKey", NEXT, 0),
        (ReverseSortedMap, "lastKey", NEXT) => Self::Delegate(SortedMap, "firstKey", NEXT, 0),
        (ReverseSortedMap, "firstEntry", ENTRY) => Self::Delegate(SequencedMap, "lastEntry", ENTRY, 0),
        (ReverseSortedMap, "lastEntry", ENTRY) => Self::Delegate(SequencedMap, "firstEntry", ENTRY, 0),
        (ReverseSortedMap, "pollFirstEntry", ENTRY) => Self::Delegate(SequencedMap, "pollLastEntry", ENTRY, 0),
        (ReverseSortedMap, "pollLastEntry", ENTRY) => Self::Delegate(SequencedMap, "pollFirstEntry", ENTRY, 0),
        (ReverseSortedMap, "putFirst", PAIR) => Self::Delegate(SequencedMap, "putLast", PAIR, 2),
        (ReverseSortedMap, "putLast", PAIR) => Self::Delegate(SequencedMap, "putFirst", PAIR, 2),
        (ReverseSortedMap | ReverseSortedMapRange, "keySet", SET_VIEW) => Self::Projection(Projection::Key, class == ReverseSortedMapRange),
        (ReverseSortedMap | ReverseSortedMapRange, "values", COLLECTION_VIEW) => Self::Projection(Projection::Value, class == ReverseSortedMapRange),
        (ReverseSortedMap | ReverseSortedMapRange, "entrySet", SET_VIEW) => Self::Projection(Projection::Entry, class == ReverseSortedMapRange),
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| range::Method::operation(class, name, descriptor).map(Self::Range))
            .or_else(|| views::Method::operation(class, name, descriptor).map(Self::View))
            .or_else(|| cursor::Method::operation(class, name, descriptor).map(Self::Cursor))
    }

    pub(super) fn signatures(
        class: Class,
    ) -> impl std::iter::Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(range::Method::operation_signatures(class))
            .chain(views::Method::operation_signatures(class))
            .chain(cursor::Method::operation_signatures(class))
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::View(
                views::Method::OwnerCall(..)
                | views::Method::Size(true)
                | views::Method::Iterator(_, true),
            )
            | Self::Cursor(
                cursor::Method::RangeProjection(_) | cursor::Method::Delegate(_, _, 0),
            ) => 8,
            _ => 21,
        }
    }

    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Bridge) {
            PUBLIC | BRIDGE | SYNTHETIC
        } else {
            PUBLIC
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Range(method) => return method.emit(class, linker, code),
            Self::View(method) => return method.emit(class, linker, code),
            Self::Cursor(method) => return method.emit(class, linker, code),
            Self::Reverse => {
                let view = instance(ReverseSortedMap, linker);
                code.extend([
                    W::LocalGet(0),
                    W::RefTestNonNull(HeapType::Concrete(view)),
                    W::If(BlockType::Empty),
                ]);
                read(view, BASE, 0, &mut code);
                let reverse_order = linker.call(
                    class,
                    &MethodRef {
                        class: Collections.name().into(),
                        name: "reverseOrder".into(),
                        descriptor: REVERSE_COMPARATOR.into(),
                    },
                    false,
                )?;
                code.extend([
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                    W::LocalGet(0),
                    W::Call(virtual_method(
                        class,
                        SortedMap,
                        "comparator",
                        COMPARATOR,
                        linker,
                    )?),
                    W::Call(reverse_order),
                    W::StructNew(view),
                ]);
                vec![]
            }
            Self::Base => {
                read(class, BASE, 0, &mut code);
                vec![]
            }
            Self::Bridge => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_method(
                        class, SortedMap, "reversed", SORTED, linker,
                    )?),
                ]);
                vec![]
            }
            Self::Comparator => {
                read(class, ORDER, 0, &mut code);
                vec![]
            }
            Self::Delegate(owner, name, descriptor, count) => {
                read(class, BASE, 0, &mut code);
                code.extend((1..=count).map(W::LocalGet));
                code.push(W::Call(virtual_method(
                    class, owner, name, descriptor, linker,
                )?));
                vec![]
            }
            Self::Projection(projection, bounded) => {
                views::projection(class, projection, bounded, linker, &mut code)
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn instance<R: Read + Seek>(class: Class, linker: &mut Linker<R>) -> u32 {
    linker.builtin_instance(Builtin::Collections(class))
}
