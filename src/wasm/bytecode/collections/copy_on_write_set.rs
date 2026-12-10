//! The set uses the list's atomic uniqueness checks and immutable snapshots.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{
    Body,
    documents::nonnull,
    exceptions::{Builtin, PAYLOAD},
    link::Linker,
};

use super::{
    Class,
    Class::*,
    HAS_NEXT, ITERATOR, NEXT,
    copy_on_write::SNAPSHOT,
    empty::{REMOVE_IF, TYPED_ARRAY},
    list::{self, cast, get},
    map, spliterators,
    tree_set::write,
};

const LIST: u32 = 0;
const QUERY: &str = "(Ljava/lang/Object;)Z";
const BULK: &str = "(Ljava/util/Collection;)Z";
const INIT: &str = "(Ljava/util/Collection;)V";
const ADD_ABSENT: &str = "(Ljava/util/Collection;)I";
const EACH: &str = "(Ljava/util/function/Consumer;)V";
const ARRAY: &str = "()[Ljava/lang/Object;";
const SPLIT: &str = "()Ljava/util/Spliterator;";
const SPLIT_ARRAY: &str = "([Ljava/lang/Object;I)Ljava/util/Spliterator;";

pub(super) const FIELDS: &[ValType] = &[PAYLOAD];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Initialize(bool),
    List(&'static str, &'static str, bool),
    AddAll,
    Compare(bool),
    Spliterator,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (CopyOnWriteArraySet, "<init>", "()V" | INIT) => Self::Initialize(descriptor == INIT),
        (CopyOnWriteArraySet, "size", "()I") => Self::List("size", "()I", false),
        (CopyOnWriteArraySet, "isEmpty", HAS_NEXT) => Self::List("isEmpty", HAS_NEXT, false),
        (CopyOnWriteArraySet, "contains", QUERY) => Self::List("contains", QUERY, true),
        (CopyOnWriteArraySet, "add", QUERY) => Self::List("addIfAbsent", QUERY, true),
        (CopyOnWriteArraySet, "remove", QUERY) => Self::List("remove", QUERY, true),
        (CopyOnWriteArraySet, "clear", "()V") => Self::List("clear", "()V", false),
        (CopyOnWriteArraySet, "toArray", ARRAY) => Self::List("toArray", ARRAY, false),
        (CopyOnWriteArraySet, "toArray", TYPED_ARRAY) => Self::List("toArray", TYPED_ARRAY, true),
        (CopyOnWriteArraySet, "containsAll", BULK) => Self::Compare(false),
        (CopyOnWriteArraySet, "addAll", BULK) => Self::AddAll,
        (CopyOnWriteArraySet, "removeAll", BULK) => Self::List("removeAll", BULK, true),
        (CopyOnWriteArraySet, "retainAll", BULK) => Self::List("retainAll", BULK, true),
        (CopyOnWriteArraySet, "removeIf", REMOVE_IF) => Self::List("removeIf", REMOVE_IF, true),
        (CopyOnWriteArraySet, "iterator", ITERATOR) => Self::List("iterator", ITERATOR, false),
        (CopyOnWriteArraySet, "forEach", EACH) => Self::List("forEach", EACH, true),
        (CopyOnWriteArraySet, "equals", QUERY) => Self::Compare(true),
        (CopyOnWriteArraySet, "spliterator", SPLIT) => Self::Spliterator,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Initialize(copy) => initialize(class, copy, linker, &mut code)?,
            Self::List(name, descriptor, argument) => {
                invoke(class, name, descriptor, argument, linker, &mut code)?;
                Vec::new()
            }
            Self::AddAll => {
                invoke(class, "addAllAbsent", ADD_ABSENT, true, linker, &mut code)?;
                code.extend([W::I32Eqz, W::I32Eqz]);
                Vec::new()
            }
            Self::Compare(equal) => compare(class, equal, linker, &mut code)?,
            Self::Spliterator => {
                let method = linker.call(
                    class,
                    &MethodRef {
                        class: Spliterators.name().into(),
                        name: "spliterator".into(),
                        descriptor: SPLIT_ARRAY.into(),
                    },
                    false,
                )?;
                snapshot(class, linker, &mut code);
                // CopyOnWriteArraySet reports DISTINCT and IMMUTABLE, with SIZED
                // and SUBSIZED supplied by the array spliterator.
                code.extend([W::I32Const(spliterators::DISTINCT | 0x400), W::Call(method)]);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn invoke<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    argument: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let method = map::virtual_method(class, CopyOnWriteArrayList, name, descriptor, linker)?;
    code.extend(get(class, LIST, 0));
    if argument {
        code.push(W::LocalGet(1));
    }
    code.push(W::Call(method));
    Ok(())
}

fn initialize<R: Read + Seek>(
    class: u32,
    copy: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let list = linker.builtin_instance(Builtin::Collections(CopyOnWriteArrayList));
    let constructor = |linker: &mut Linker<R>, descriptor: &str| {
        Ok::<_, anyhow::Error>(
            linker
                .construct(
                    class,
                    &MethodRef {
                        class: CopyOnWriteArrayList.name().into(),
                        name: "<init>".into(),
                        descriptor: descriptor.into(),
                    },
                    list,
                    list,
                )?
                .expect("CopyOnWriteArrayList constructor"),
        )
    };
    let empty = constructor(linker, "()V")?;
    let backing = if copy { 2 } else { 1 };
    if copy {
        nonnull(1, linker, code);
        let get_class = crate::wasm::bytecode::documents::virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            linker,
        )?;
        code.extend([
            W::LocalGet(1),
            W::Call(get_class),
            W::Call(linker.class_mirror(class).1),
            W::RefEq,
            W::If(BlockType::Empty),
            W::StructNewDefault(list),
            W::LocalTee(backing),
        ]);
        code.extend(get(class, LIST, 1));
        code.push(W::Call(constructor(linker, INIT)?));
        write(class, LIST, 0, W::LocalGet(backing), code);
        code.extend([W::Return, W::End]);
    }
    code.extend([
        W::StructNewDefault(list),
        W::LocalTee(backing),
        W::Call(empty),
    ]);
    write(class, LIST, 0, W::LocalGet(backing), code);
    if copy {
        invoke(class, "addAllAbsent", ADD_ABSENT, true, linker, code)?;
        code.push(W::Drop);
    }
    Ok(vec![PAYLOAD])
}

fn snapshot<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let list = linker
        .classes
        .load_builtin(Builtin::Collections(CopyOnWriteArrayList));
    code.extend(get(class, LIST, 0));
    code.extend([
        cast(list),
        W::StructGet {
            struct_type_index: list,
            field_index: SNAPSHOT,
        },
    ]);
}

fn compare<R: Read + Seek>(
    class: u32,
    equal: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ARRAY_LOCAL: u32 = 2;
    const LENGTH: u32 = 3;
    const MARKS: u32 = 4;
    const CURSOR: u32 = 5;
    const ELEMENT: u32 = 6;
    const INDEX: u32 = 7;
    const MATCHED: u32 = 8;
    let java8 = linker.classes.target_release() == 8;
    if !equal && java8 {
        invoke(class, "containsAll", BULK, true, linker, code)?;
        return Ok(Vec::new());
    }
    if equal {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::RefEq,
            W::If(BlockType::Empty),
            W::I32Const(1),
            W::Return,
            W::End,
        ]);
    }
    let set = linker.classes.load_builtin(Builtin::Collections(Set));
    code.push(W::LocalGet(1));
    linker.type_test(set, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    if equal {
        code.push(W::I32Const(0));
    } else {
        invoke(class, "containsAll", BULK, true, linker, code)?;
    }
    code.extend([W::Return, W::End]);

    let array = list::arrays(linker)?;
    let marks = linker.classes.load("[Z")?;
    let iterator = map::virtual_method(class, Set, "iterator", ITERATOR, linker)?;
    let has_next = map::virtual_method(class, Iterator, "hasNext", HAS_NEXT, linker)?;
    let next = map::virtual_method(class, Iterator, "next", NEXT, linker)?;
    let equivalent = map::objects_equal(class, linker)?;
    let open = [W::LocalGet(1), W::Call(iterator), W::LocalSet(CURSOR)];
    if java8 {
        code.extend(open.clone());
    }
    snapshot(class, linker, code);
    code.extend([
        W::LocalTee(ARRAY_LOCAL),
        cast(array),
        W::ArrayLen,
        W::LocalTee(LENGTH),
        W::ArrayNewDefault(marks),
        W::LocalSet(MARKS),
    ]);
    if !java8 {
        code.extend(open);
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(CURSOR),
        W::Call(next),
        W::LocalSet(ELEMENT),
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(MARKS),
        cast(marks),
        W::LocalGet(INDEX),
        W::ArrayGetU(marks),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(ELEMENT),
        W::LocalGet(ARRAY_LOCAL),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::Call(equivalent),
        W::If(BlockType::Empty),
        W::LocalGet(MARKS),
        cast(marks),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::ArraySet(marks),
        W::LocalGet(MATCHED),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(MATCHED),
        W::Br(3),
        W::End,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    if equal {
        code.extend([W::LocalGet(MATCHED), W::LocalGet(LENGTH), W::I32Eq]);
    } else {
        code.push(W::I32Const(1));
    }
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
    ])
}
