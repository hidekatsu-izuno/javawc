//! Collections algorithms that invoke public iterator and enumeration methods.

mod edit;
mod rotate;
mod search;
mod shuffle;
use shuffle::{GENERATOR, RANDOM};

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::{MethodRef, PUBLIC, STATIC};

use super::{
    super::{
        Body,
        exceptions::{Builtin, PAYLOAD},
        link::{Linker, NULL_REF},
        sam,
    },
    Class, HAS_NEXT, ITERATOR, NEXT, constructor, interface_call,
    list::get,
    singleton::nullable_equals,
};

const OBJECT_TEST: &str = "(Ljava/lang/Object;)Z";
const SORT: &str = "(Ljava/util/Comparator;)V";
const SWAP: &str = "(Ljava/util/List;II)V";
const LIST_ITERATOR: &str = "()Ljava/util/ListIterator;";
const INDEXED_ITERATOR: &str = "(I)Ljava/util/ListIterator;";
const LIST_SET: &str = "(ILjava/lang/Object;)Ljava/lang/Object;";
const ITERATOR_SET: &str = "(Ljava/lang/Object;)V";
const FILL: &str = "(Ljava/util/List;Ljava/lang/Object;)V";
const COPY: &str = "(Ljava/util/List;Ljava/util/List;)V";
const REPLACE_ALL: &str = "(Ljava/util/List;Ljava/lang/Object;Ljava/lang/Object;)Z";
const REVERSE: &str = "(Ljava/util/List;)V";
const EXTREMUM: &str = "(Ljava/util/Collection;)Ljava/lang/Object;";
const COMPARED_EXTREMUM: &str = "(Ljava/util/Collection;Ljava/util/Comparator;)Ljava/lang/Object;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Frequency,
    Enumeration,
    List,
    HasMore,
    NextElement,
    Sort { comparator: bool },
    BinarySearch(bool),
    SubListSearch { last: bool },
    Extremum { maximum: bool, comparator: bool },
    Edit(edit::Edit),
    Shuffle,
    ShuffleRandom,
    ShuffleGenerator,
    Swap,
    Reverse,
    Rotate,
    ReverseOrder(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Collections, "frequency", "(Ljava/util/Collection;Ljava/lang/Object;)I") => Self::Frequency,
        (Class::Collections, "enumeration", "(Ljava/util/Collection;)Ljava/util/Enumeration;") => Self::Enumeration,
        (Class::Collections, "list", "(Ljava/util/Enumeration;)Ljava/util/ArrayList;") => Self::List,
        (Class::Collections, "sort", "(Ljava/util/List;)V" | "(Ljava/util/List;Ljava/util/Comparator;)V") =>
            Self::Sort { comparator: descriptor != "(Ljava/util/List;)V" },
        (Class::Collections, "binarySearch", "(Ljava/util/List;Ljava/lang/Object;)I") => Self::BinarySearch(false),
        (Class::Collections, "binarySearch", "(Ljava/util/List;Ljava/lang/Object;Ljava/util/Comparator;)I") => Self::BinarySearch(true),
        (Class::Collections, "indexOfSubList" | "lastIndexOfSubList", "(Ljava/util/List;Ljava/util/List;)I") =>
            Self::SubListSearch { last: name == "lastIndexOfSubList" },
        (Class::Collections, "min" | "max", EXTREMUM | COMPARED_EXTREMUM) =>
            Self::Extremum { maximum: name == "max", comparator: descriptor == COMPARED_EXTREMUM },
        (Class::Collections, "fill", FILL) => Self::Edit(edit::Edit::Fill),
        (Class::Collections, "copy", COPY) => Self::Edit(edit::Edit::Copy),
        (Class::Collections, "replaceAll", REPLACE_ALL) => Self::Edit(edit::Edit::ReplaceAll),
        (Class::Collections, "shuffle", REVERSE) => Self::Shuffle,
        (Class::Collections, "shuffle", RANDOM) => Self::ShuffleRandom,
        (Class::Collections, "shuffle", GENERATOR) => Self::ShuffleGenerator,
        (Class::Collections, "swap", SWAP) => Self::Swap,
        (Class::Collections, "reverse", REVERSE) => Self::Reverse,
        (Class::Collections, "rotate", "(Ljava/util/List;I)V") => Self::Rotate,
        (Class::Collections, "reverseOrder", "()Ljava/util/Comparator;") => Self::ReverseOrder(false),
        (Class::Collections, "reverseOrder", "(Ljava/util/Comparator;)Ljava/util/Comparator;") => Self::ReverseOrder(true),
        (Class::IteratorEnumeration, "hasMoreElements", HAS_NEXT) => Self::HasMore,
        (Class::IteratorEnumeration, "nextElement", NEXT) => Self::NextElement,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Frequency
            | Self::Enumeration
            | Self::List
            | Self::Sort { .. }
            | Self::BinarySearch(_)
            | Self::SubListSearch { .. }
            | Self::Extremum { .. }
            | Self::Edit(_)
            | Self::Shuffle
            | Self::ShuffleRandom
            | Self::ShuffleGenerator
            | Self::Swap
            | Self::Reverse
            | Self::Rotate
            | Self::ReverseOrder(_) => PUBLIC | STATIC,
            Self::HasMore | Self::NextElement => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        match self {
            Self::Frequency => return frequency(class, linker, code),
            Self::SubListSearch { last } => return search::sublist(class, last, linker, code),
            Self::BinarySearch(comparator) => {
                return search::binary(class, comparator, linker, code);
            }
            Self::Extremum {
                maximum,
                comparator,
            } => {
                return extremum(class, maximum, comparator, linker, code);
            }
            Self::Edit(operation) => return operation.emit(class, linker, code),
            Self::Sort { comparator } => {
                let sort = interface_call(class, Class::List.name(), "sort", SORT, linker)?;
                code.extend([
                    W::LocalGet(0),
                    if comparator {
                        W::LocalGet(1)
                    } else {
                        W::RefNull(NULL_REF)
                    },
                    W::Call(sort),
                ]);
            }
            Self::Shuffle | Self::ShuffleRandom | Self::ShuffleGenerator => {
                return shuffle::emit(self, class, linker, code);
            }
            Self::Swap => swap(class, linker, &mut code)?,
            Self::Reverse => return reverse(class, linker, code),
            Self::Rotate => return rotate::emit(class, linker, code),
            Self::ReverseOrder(comparator) => {
                super::super::language::comparator::order::reverse(
                    comparator.then_some(0),
                    linker,
                    &mut code,
                );
            }
            Self::Enumeration => {
                let iterator = interface_call(
                    class,
                    Class::Collection.name(),
                    "iterator",
                    ITERATOR,
                    linker,
                )?;
                let enumeration =
                    linker.builtin_instance(Builtin::Collections(Class::IteratorEnumeration));
                code.extend([
                    W::LocalGet(0),
                    W::Call(iterator),
                    W::LocalGet(0),
                    W::StructNew(enumeration),
                ]);
            }
            Self::List => return enumeration_list(class, linker, code),
            Self::HasMore | Self::NextElement => {
                let (method, descriptor) = if matches!(self, Self::HasMore) {
                    ("hasNext", HAS_NEXT)
                } else {
                    ("next", NEXT)
                };
                code.extend(get(class, 0, 0));
                code.push(W::Call(interface_call(
                    class,
                    Class::Iterator.name(),
                    method,
                    descriptor,
                    linker,
                )?));
            }
        }
        code.push(W::End);
        Ok(Body::new([], code))
    }
}

fn extremum<R: Read + Seek>(
    class: u32,
    maximum: bool,
    comparator: bool,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let cursor = if comparator { 2 } else { 1 };
    let candidate = cursor + 1;
    let element = cursor + 2;
    let iterator = interface_call(
        class,
        Class::Collection.name(),
        "iterator",
        ITERATOR,
        linker,
    )?;
    let has_next = interface_call(class, Class::Iterator.name(), "hasNext", HAS_NEXT, linker)?;
    let next = interface_call(class, Class::Iterator.name(), "next", NEXT, linker)?;
    let comparable = if comparator {
        let natural = linker.call(
            class,
            &MethodRef {
                class: Class::Collections.name().into(),
                name: if maximum { "max" } else { "min" }.into(),
                descriptor: EXTREMUM.into(),
            },
            false,
        )?;
        code.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(natural),
            W::Return,
            W::End,
        ]);
        None
    } else {
        Some(linker.classes.load_builtin(Builtin::Sam(sam::COMPARABLE)))
    };
    code.extend([
        W::LocalGet(0),
        W::Call(iterator),
        W::LocalTee(cursor),
        W::Call(next),
        W::LocalSet(candidate),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    if comparator {
        code.push(W::LocalGet(1));
    }
    code.extend([W::LocalGet(cursor), W::Call(next)]);
    if let Some(comparable) = comparable {
        linker.checked_cast(comparable, element, &mut code);
    }
    let (order, method, descriptor) = if comparator {
        (
            sam::COMPARATOR,
            "compare",
            "(Ljava/lang/Object;Ljava/lang/Object;)I",
        )
    } else {
        (sam::COMPARABLE, "compareTo", "(Ljava/lang/Object;)I")
    };
    let compare = interface_call(
        class,
        Builtin::Sam(order).name(),
        method,
        descriptor,
        linker,
    )?;
    code.extend([
        W::LocalTee(element),
        W::LocalGet(candidate),
        W::Call(compare),
        W::I32Const(0),
        if maximum { W::I32GtS } else { W::I32LtS },
        W::If(BlockType::Empty),
        W::LocalGet(element),
        W::LocalSet(candidate),
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(candidate),
        W::End,
    ]);
    Ok(Body::new([PAYLOAD; 3], code))
}

fn swap<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let list = Class::List.name();
    let get = interface_call(class, list, "get", "(I)Ljava/lang/Object;", linker)?;
    let set = interface_call(class, list, "set", LIST_SET, linker)?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(0),
        W::LocalGet(2),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(get),
        W::Call(set),
        W::Call(set),
        W::Drop,
    ]);
    Ok(())
}

fn reverse<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    const SIZE: u32 = 1;
    const LEFT: u32 = 2;
    const RIGHT: u32 = 3;
    const SEQUENTIAL: u32 = 4;
    const MIDPOINT: u32 = 5;
    const FORWARD: u32 = 6;
    const BACKWARD: u32 = 7;
    const ELEMENT: u32 = 8;
    const REVERSE_THRESHOLD: i32 = 18;

    let list = Class::List.name();
    let iterator = Class::ListIterator.name();
    let size = interface_call(class, list, "size", "()I", linker)?;
    let start = interface_call(class, list, "listIterator", LIST_ITERATOR, linker)?;
    let end = interface_call(class, list, "listIterator", INDEXED_ITERATOR, linker)?;
    let next = interface_call(class, Class::Iterator.name(), "next", NEXT, linker)?;
    let previous = interface_call(class, iterator, "previous", NEXT, linker)?;
    let set = interface_call(class, iterator, "set", ITERATOR_SET, linker)?;
    let swap = linker.call(
        class,
        &MethodRef {
            class: Class::Collections.name().into(),
            name: "swap".into(),
            descriptor: SWAP.into(),
        },
        false,
    )?;
    let random_access = linker.classes.load(Class::RandomAccess.name())?;
    code.extend([
        W::LocalGet(0),
        W::Call(size),
        W::LocalTee(SIZE),
        W::I32Const(REVERSE_THRESHOLD),
        W::I32GeS,
        W::LocalGet(0),
    ]);
    linker.type_test(random_access, &mut code);
    code.extend([
        W::I32Eqz,
        W::I32And,
        W::LocalTee(SEQUENTIAL),
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(0),
        W::Call(start),
        W::LocalSet(FORWARD),
        W::LocalGet(0),
        W::LocalGet(SIZE),
        W::Call(end),
        W::LocalSet(BACKWARD),
        W::LocalGet(0),
        W::Call(size),
        W::Else,
        W::LocalGet(SIZE),
        W::End,
        W::I32Const(1),
        W::I32ShrS,
        W::LocalSet(MIDPOINT),
        W::LocalGet(SIZE),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(RIGHT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(LEFT),
        W::LocalGet(MIDPOINT),
        W::I32GeS,
        W::BrIf(1),
        W::LocalGet(SEQUENTIAL),
        W::If(BlockType::Empty),
        W::LocalGet(FORWARD),
        W::Call(next),
        W::LocalSet(ELEMENT),
        W::LocalGet(FORWARD),
        W::LocalGet(BACKWARD),
        W::Call(previous),
        W::Call(set),
        W::LocalGet(BACKWARD),
        W::LocalGet(ELEMENT),
        W::Call(set),
        W::Else,
        W::LocalGet(0),
        W::LocalGet(LEFT),
        W::LocalGet(RIGHT),
        W::Call(swap),
        W::End,
        W::LocalGet(LEFT),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(LEFT),
        W::LocalGet(RIGHT),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(RIGHT),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    Ok(Body::new(
        [ValType::I32; 5].into_iter().chain([PAYLOAD; 3]),
        code,
    ))
}

fn frequency<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    const COLLECTION: u32 = 0;
    const NEEDLE: u32 = 1;
    const CURSOR: u32 = 2;
    const COUNT: u32 = 3;
    const ELEMENT: u32 = 4;
    let iterator = interface_call(
        class,
        Class::Collection.name(),
        "iterator",
        ITERATOR,
        linker,
    )?;
    let has_next = interface_call(class, Class::Iterator.name(), "hasNext", HAS_NEXT, linker)?;
    let next = interface_call(class, Class::Iterator.name(), "next", NEXT, linker)?;
    let equals = linker
        .virtual_call(
            class,
            &MethodRef {
                class: "java/lang/Object".into(),
                name: "equals".into(),
                descriptor: OBJECT_TEST.into(),
            },
            false,
        )?
        .0;
    code.extend([
        W::LocalGet(COLLECTION),
        W::Call(iterator),
        W::LocalSet(CURSOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(CURSOR),
        W::Call(next),
        W::LocalSet(ELEMENT),
        W::LocalGet(COUNT),
    ]);
    nullable_equals(NEEDLE, ELEMENT, equals, &mut code);
    code.extend([
        W::I32Add,
        W::LocalSet(COUNT),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(COUNT),
        W::End,
    ]);
    Ok(Body::new([PAYLOAD, ValType::I32, PAYLOAD], code))
}

fn enumeration_list<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    const ENUM: u32 = 0;
    const LIST: u32 = 1;
    let (list, init) = constructor(class, Builtin::Collections(Class::ArrayList), "()V", linker)?;
    let add = linker
        .virtual_call(
            class,
            &MethodRef {
                class: Class::ArrayList.name().into(),
                name: "add".into(),
                descriptor: OBJECT_TEST.into(),
            },
            false,
        )?
        .0;
    let enumeration = Class::Enumeration.name();
    let has_more = interface_call(class, enumeration, "hasMoreElements", HAS_NEXT, linker)?;
    let next = interface_call(class, enumeration, "nextElement", NEXT, linker)?;
    code.extend([
        W::StructNewDefault(list),
        W::LocalTee(LIST),
        W::Call(init),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ENUM),
        W::Call(has_more),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(LIST),
        W::LocalGet(ENUM),
        W::Call(next),
        W::Call(add),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(LIST),
        W::End,
    ]);
    Ok(Body::new([PAYLOAD], code))
}
