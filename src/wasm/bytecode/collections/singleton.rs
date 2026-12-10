//! Fixed-size lists over WasmGC reference arrays.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::MethodRef;

use super::{
    Class,
    Class::*,
    empty::{TYPED_ARRAY, empty_list},
};
use crate::wasm::bytecode::{
    Body,
    arrays::Helper as ArrayHelper,
    classes::OBJECT,
    exceptions::{self, Builtin, PAYLOAD},
    link::Linker,
};

const OBJECT_RESULT: &str = "()Ljava/lang/Object;";
const ELEMENTS: u32 = 1;
const ALLOW_NULLS: u32 = 2;
const ITERATOR_ELEMENTS: u32 = 0;
const CURSOR: u32 = 1;
const LAST: u32 = 2;
const IMMUTABLE: i32 = -2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory { arity: u32, legacy: bool },
    FromArray(bool),
    Size,
    Get,
    Set,
    Index(bool, bool),
    Equals,
    ToArray,
    TypedArray,
    Iterator(bool),
    Unmodifiable,
    Has(bool),
    Next(bool),
    Cursor(bool),
    IteratorSet,
}

pub(in crate::wasm::bytecode) fn array_list<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    super::super::documents::nonnull(0, linker, code);
    code.extend([
        W::I32Const(0),
        W::LocalGet(0),
        W::StructNew(linker.builtin_instance(Builtin::Collections(ArraysList))),
    ]);
}

pub(in crate::wasm::bytecode) fn snapshot_list<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
    elements: impl FnOnce(&mut Linker<R>, &mut Vec<W<'static>>) -> Result<()>,
) -> Result<()> {
    immutable_list(ImmutableList, linker, code, elements)
}

pub(in crate::wasm::bytecode) fn stream_list<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
    elements: u32,
) -> Result<()> {
    let list = linker.builtin_instance(Builtin::Collections(ListN));
    let array = linker
        .classes
        .reference_array()
        .expect("reference array storage");
    code.extend([
        W::LocalGet(elements),
        cast(array),
        W::ArrayLen,
        W::I32Eqz,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    empty_list(true, linker, code);
    code.extend([
        W::Else,
        W::I32Const(0), // AbstractList.modCount
        W::LocalGet(elements),
        W::I32Const(1), // allowNulls
        W::StructNew(list),
        W::End,
    ]);
    Ok(())
}

fn immutable_list<R: Read + Seek>(
    kind: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
    elements: impl FnOnce(&mut Linker<R>, &mut Vec<W<'static>>) -> Result<()>,
) -> Result<()> {
    code.push(W::I32Const(0)); // AbstractList.modCount
    elements(linker, code)?;
    if kind == ListN {
        code.push(W::I32Const(0)); // allowNulls
    }
    code.push(W::StructNew(
        linker.builtin_instance(Builtin::Collections(kind)),
    ));
    Ok(())
}

pub(in crate::wasm::bytecode) fn singleton_list<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
    element: impl FnOnce(&mut Vec<W<'static>>),
) -> Result<()> {
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    code.push(W::I32Const(0)); // AbstractList.modCount
    element(code);
    code.push(W::ArrayNewFixed {
        array_type_index: array,
        array_size: 1,
    });
    code.push(W::StructNew(
        linker.builtin_instance(Builtin::Collections(SingletonList)),
    ));
    Ok(())
}

impl Method {
    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    runtime_methods! {
        class, name, descriptor => Self;
        (Collections, "singletonList", "(Ljava/lang/Object;)Ljava/util/List;") => Self::Factory { arity: 1, legacy: true },
        (List, "of", "()Ljava/util/List;") => Self::Factory { arity: 0, legacy: false },
        (List, "of", "(Ljava/lang/Object;)Ljava/util/List;") => Self::Factory { arity: 1, legacy: false },
        (List, "of", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/List;") => Self::Factory { arity: 2, legacy: false },
        (List, "of", "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/List;") => Self::Factory { arity: 3, legacy: false },
        (List, "of", "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/List;") => Self::Factory { arity: 4, legacy: false },
        (List, "of", "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/List;") => Self::Factory { arity: 5, legacy: false },
        (List, "of", "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/List;") => Self::Factory { arity: 6, legacy: false },
        (List, "of", "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/List;") => Self::Factory { arity: 7, legacy: false },
        (List, "of", "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/List;") => Self::Factory { arity: 8, legacy: false },
        (List, "of", "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/List;") => Self::Factory { arity: 9, legacy: false },
        (List, "of", "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/List;") => Self::Factory { arity: 10, legacy: false },
        (List, "of", "([Ljava/lang/Object;)Ljava/util/List;") => Self::FromArray(false),
        (List, "copyOf", "(Ljava/util/Collection;)Ljava/util/List;") => Self::FromArray(true),
        (SingletonList | ImmutableList | List12 | ListN | ArraysList, "size", "()I") => Self::Size,
        (SingletonList | ImmutableList | List12 | ListN | ArraysList, "get", "(I)Ljava/lang/Object;") => Self::Get,
        (ArraysList, "set", "(ILjava/lang/Object;)Ljava/lang/Object;") => Self::Set,
        (SingletonList | ImmutableList | List12 | ListN | ArraysList, "contains", "(Ljava/lang/Object;)Z") => Self::Index(false, true),
        (SingletonList | ImmutableList | List12 | ListN | ArraysList, "indexOf", "(Ljava/lang/Object;)I") => Self::Index(false, false),
        (SingletonList | ImmutableList | List12 | ListN | ArraysList, "lastIndexOf", "(Ljava/lang/Object;)I") => Self::Index(true, false),
        (SingletonList | ImmutableList | List12 | ListN | ArraysList, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (SingletonList | ImmutableList | List12 | ListN | ArraysList, "toArray", "()[Ljava/lang/Object;") => Self::ToArray,
        (SingletonList | ImmutableList | List12 | ListN | ArraysList, "toArray", TYPED_ARRAY) => Self::TypedArray,
        (SingletonList | ImmutableList | List12 | ListN | ArraysList, "iterator", "()Ljava/util/Iterator;") => Self::Iterator(false),
        (SingletonList | ImmutableList | List12 | ListN | ArraysList, "listIterator", "()Ljava/util/ListIterator;") => Self::Iterator(false),
        (SingletonList | ImmutableList | List12 | ListN | ArraysList, "listIterator", "(I)Ljava/util/ListIterator;") => Self::Iterator(true),
        (SingletonList | ImmutableList | List12 | ListN, "clear", "()V") => Self::Unmodifiable,
        (SingletonList | ImmutableList | List12 | ListN, "addAll", "(Ljava/util/Collection;)Z" | "(ILjava/util/Collection;)Z") => Self::Unmodifiable,
        (SingletonList | ImmutableList | List12 | ListN, "remove", "(Ljava/lang/Object;)Z") => Self::Unmodifiable,
        (SingletonList | ImmutableList | List12 | ListN, "removeAll" | "retainAll", "(Ljava/util/Collection;)Z") => Self::Unmodifiable,
        (SingletonList | ImmutableList | List12 | ListN, "removeIf", "(Ljava/util/function/Predicate;)Z") => Self::Unmodifiable,
        (SingletonList | ImmutableList | List12 | ListN, "replaceAll", "(Ljava/util/function/UnaryOperator;)V") => Self::Unmodifiable,
        (SingletonList | ImmutableList | List12 | ListN, "sort", "(Ljava/util/Comparator;)V") => Self::Unmodifiable,
        (SingletonListIterator, "remove", "()V") => Self::Unmodifiable,
        (SingletonListIterator, "add", "(Ljava/lang/Object;)V") => Self::Unmodifiable,
        (SingletonListIterator, "set", "(Ljava/lang/Object;)V") => Self::IteratorSet,
        (SingletonListIterator, "hasNext", "()Z") => Self::Has(false),
        (SingletonListIterator, "hasPrevious", "()Z") => Self::Has(true),
        (SingletonListIterator, "next", OBJECT_RESULT) => Self::Next(false),
        (SingletonListIterator, "previous", OBJECT_RESULT) => Self::Next(true),
        (SingletonListIterator, "nextIndex", "()I") => Self::Cursor(false),
        (SingletonListIterator, "previousIndex", "()I") => Self::Cursor(true),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let object_array = linker.classes.load("[Ljava/lang/Object;")?;
        let array = linker
            .classes
            .reference_array()
            .expect("reference array storage");
        let array_view = class
            == linker
                .classes
                .load_builtin(Builtin::Collections(ArraysList));
        let mut locals = Vec::new();
        match self {
            Self::Factory { arity, legacy } => {
                if !legacy {
                    for argument in 0..arity {
                        code.extend([W::LocalGet(argument), W::RefIsNull]);
                        throw_if(Builtin::NullPointerException, linker, &mut code);
                    }
                }
                if legacy {
                    singleton_list(linker, &mut code, |code| code.push(W::LocalGet(0)))?;
                } else if arity == 0 {
                    empty_list(false, linker, &mut code);
                } else {
                    let kind = if arity <= 2 { List12 } else { ListN };
                    immutable_list(kind, linker, &mut code, |_, code| {
                        code.extend((0..arity).map(W::LocalGet));
                        code.push(W::ArrayNewFixed {
                            array_type_index: object_array,
                            array_size: arity,
                        });
                        Ok(())
                    })?;
                }
            }
            Self::FromArray(copy) => {
                locals = immutable_array(copy, array, object_array, linker, &mut code)?;
            }
            Self::Size => array_len(class, ELEMENTS, array, &mut code),
            Self::Get | Self::Set => {
                code.push(W::LocalGet(1));
                array_len(class, ELEMENTS, array, &mut code);
                code.push(W::I32GeU);
                let error = if array_view {
                    Builtin::ArrayIndexOutOfBoundsException
                } else {
                    Builtin::IndexOutOfBoundsException
                };
                throw_if(error, linker, &mut code);
                code.extend(get(class, ELEMENTS));
                code.extend([cast(array), W::LocalGet(1), W::ArrayGet(array)]);
                if matches!(self, Self::Set) {
                    store(class, ELEMENTS, 1, 2, array, linker, &mut code);
                }
            }
            Self::Index(reverse, contains) => {
                match linker.classes.builtin(class) {
                    Some(Builtin::Collections(List12)) => {
                        super::super::documents::nonnull(1, linker, &mut code);
                    }
                    Some(Builtin::Collections(ListN)) => {
                        code.extend(get(class, ALLOW_NULLS));
                        code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                        super::super::documents::nonnull(1, linker, &mut code);
                        code.push(W::End);
                    }
                    _ => {}
                }
                let equals = dispatch(
                    linker,
                    Builtin::Object,
                    "equals",
                    "(Ljava/lang/Object;)Z",
                    false,
                )?;
                let missing = if contains { 0 } else { -1 };
                locals.extend([ValType::I32, ValType::I32, PAYLOAD]);
                array_len(class, ELEMENTS, array, &mut code);
                code.push(W::LocalSet(2));
                if reverse {
                    code.extend([W::LocalGet(2), W::I32Const(1), W::I32Sub, W::LocalSet(3)]);
                }
                code.extend([
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(3),
                    W::LocalGet(2),
                    W::I32GeU,
                    W::BrIf(1),
                ]);
                code.extend(get(class, ELEMENTS));
                code.extend([
                    cast(array),
                    W::LocalGet(3),
                    W::ArrayGet(array),
                    W::LocalSet(4),
                ]);
                nullable_equals(1, 4, equals, &mut code);
                code.extend([
                    W::If(BlockType::Empty),
                    if contains {
                        W::I32Const(1)
                    } else {
                        W::LocalGet(3)
                    },
                    W::Return,
                    W::End,
                    W::LocalGet(3),
                    W::I32Const(if reverse { -1 } else { 1 }),
                    W::I32Add,
                    W::LocalSet(3),
                    W::Br(0),
                    W::End,
                    W::End,
                    W::I32Const(missing),
                ]);
            }
            Self::Equals => {
                locals.extend([ValType::I32, ValType::I32, PAYLOAD, PAYLOAD]);
                equals(class, array, linker, &mut code)?;
            }
            Self::ToArray => {
                if array_view && linker.classes.target_release() >= 11 {
                    array_len(class, ELEMENTS, array, &mut code);
                    code.extend([
                        W::LocalTee(1),
                        W::ArrayNewDefault(object_array),
                        W::LocalSet(2),
                        W::LocalGet(2),
                        cast(array),
                        W::I32Const(0),
                    ]);
                    code.extend(get(class, ELEMENTS));
                    code.extend([
                        cast(array),
                        W::I32Const(0),
                        W::LocalGet(1),
                        W::ArrayCopy {
                            array_type_index_dst: array,
                            array_type_index_src: array,
                        },
                        W::LocalGet(2),
                    ]);
                    locals.extend([ValType::I32, PAYLOAD]);
                } else {
                    code.extend(get(class, ELEMENTS));
                    code.push(W::Call(linker.array_helper(ArrayHelper::Clone)));
                }
            }
            Self::TypedArray => {
                super::super::documents::nonnull(1, linker, &mut code);
                code.extend(get(class, ELEMENTS));
                locals = super::list::reverse::array::finish_typed_array(false, linker, &mut code)?;
            }
            Self::Iterator(indexed) => {
                if indexed {
                    code.push(W::LocalGet(1));
                    array_len(class, ELEMENTS, array, &mut code);
                    code.push(W::I32GtU);
                    throw_if(Builtin::IndexOutOfBoundsException, linker, &mut code);
                }
                code.extend(get(class, ELEMENTS));
                code.push(if indexed {
                    W::LocalGet(1)
                } else {
                    W::I32Const(0)
                });
                code.extend([
                    W::I32Const(if array_view { -1 } else { IMMUTABLE }),
                    W::StructNew(
                        linker.builtin_instance(Builtin::Collections(SingletonListIterator)),
                    ),
                ]);
            }
            Self::Unmodifiable => code.extend(exceptions::throw_new(
                linker.exception(Builtin::UnsupportedOperationException),
            )),
            Self::Has(previous) => {
                code.extend(get(class, CURSOR));
                if previous {
                    code.extend([W::I32Eqz, W::I32Eqz]);
                } else {
                    array_len(class, ITERATOR_ELEMENTS, array, &mut code);
                    code.push(W::I32LtU);
                }
            }
            Self::Next(previous) => {
                locals.push(ValType::I32);
                code.extend(get(class, CURSOR));
                if previous {
                    code.extend([W::I32Const(1), W::I32Sub]);
                }
                code.push(W::LocalTee(1));
                array_len(class, ITERATOR_ELEMENTS, array, &mut code);
                code.push(W::I32GeU);
                throw_if(Builtin::NoSuchElementException, linker, &mut code);
                code.extend([W::LocalGet(0), cast(class), W::LocalGet(1)]);
                if !previous {
                    code.extend([W::I32Const(1), W::I32Add]);
                }
                code.push(W::StructSet {
                    struct_type_index: class,
                    field_index: CURSOR,
                });
                code.extend(get(class, LAST));
                code.extend([
                    W::I32Const(IMMUTABLE),
                    W::I32Ne,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    super::list::set(class, LAST),
                    W::End,
                ]);
                code.extend(get(class, ITERATOR_ELEMENTS));
                code.extend([cast(array), W::LocalGet(1), W::ArrayGet(array)]);
            }
            Self::Cursor(previous) => {
                code.extend(get(class, CURSOR));
                if previous {
                    code.extend([W::I32Const(1), W::I32Sub]);
                }
            }
            Self::IteratorSet => {
                locals.push(ValType::I32);
                code.extend(get(class, LAST));
                code.extend([W::LocalTee(2), W::I32Const(IMMUTABLE), W::I32Eq]);
                throw_if(Builtin::UnsupportedOperationException, linker, &mut code);
                code.extend([W::LocalGet(2), W::I32Const(-1), W::I32Eq]);
                throw_if(Builtin::IllegalStateException, linker, &mut code);
                store(class, ITERATOR_ELEMENTS, 2, 1, array, linker, &mut code);
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn immutable_array<R: Read + Seek>(
    copy: bool,
    array: u32,
    object_array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use super::super::documents::nonnull;
    const SOURCE: u32 = 0;
    const LENGTH: u32 = 1;
    const TARGET: u32 = 2;
    const INDEX: u32 = 3;
    const ELEMENT: u32 = 4;

    let small = linker.builtin_instance(Builtin::Collections(List12));
    let general = linker.builtin_instance(Builtin::Collections(ListN));
    nonnull(SOURCE, linker, code);
    if copy {
        let to_array = dispatch(
            linker,
            Builtin::Collections(Collection),
            "toArray",
            "()[Ljava/lang/Object;",
            true,
        )?;
        code.extend([
            W::LocalGet(SOURCE),
            W::RefTestNonNull(HeapType::Concrete(small)),
            W::If(BlockType::Empty),
            W::LocalGet(SOURCE),
            W::Return,
            W::End,
            W::LocalGet(SOURCE),
            W::RefTestNonNull(HeapType::Concrete(general)),
            W::If(BlockType::Empty),
            W::LocalGet(SOURCE),
            cast(general),
            W::StructGet {
                struct_type_index: general,
                field_index: ALLOW_NULLS,
            },
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(SOURCE),
            W::Return,
            W::End,
            W::End,
            W::LocalGet(SOURCE),
            W::Call(to_array),
            W::LocalSet(SOURCE),
        ]);
        nonnull(SOURCE, linker, code);
    }
    code.extend([
        W::LocalGet(SOURCE),
        cast(array),
        W::ArrayLen,
        W::LocalTee(LENGTH),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    empty_list(false, linker, code);
    code.extend([
        W::Return,
        W::End,
        W::LocalGet(LENGTH),
        W::ArrayNewDefault(object_array),
        W::LocalSet(TARGET),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(SOURCE),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(ELEMENT),
    ]);
    nonnull(ELEMENT, linker, code);
    code.extend([
        W::LocalGet(TARGET),
        cast(array),
        W::LocalGet(INDEX),
        W::LocalGet(ELEMENT),
        W::ArraySet(array),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(LENGTH),
        W::I32Const(2),
        W::I32LeU,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    for kind in [List12, ListN] {
        immutable_list(kind, linker, code, |_, code| {
            code.push(W::LocalGet(TARGET));
            Ok(())
        })?;
        code.push(if kind == List12 { W::Else } else { W::End });
    }
    Ok(vec![ValType::I32, PAYLOAD, ValType::I32, PAYLOAD])
}

fn store<R: Read + Seek>(
    class: u32,
    field: u32,
    index: u32,
    element: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(get(class, field));
    code.extend([
        W::LocalGet(element),
        W::Call(linker.array_helper(ArrayHelper::Store)),
    ]);
    code.extend(get(class, field));
    code.extend([
        cast(array),
        W::LocalGet(index),
        W::LocalGet(element),
        W::ArraySet(array),
    ]);
}

fn equals<R: Read + Seek>(
    class: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let list = Builtin::Collections(List);
    let size = dispatch(linker, list, "size", "()I", true)?;
    let element = dispatch(linker, list, "get", "(I)Ljava/lang/Object;", true)?;
    let equals = dispatch(
        linker,
        Builtin::Object,
        "equals",
        "(Ljava/lang/Object;)Z",
        false,
    )?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::LocalGet(1),
    ]);
    let list_class = linker.classes.load_builtin(list);
    linker.type_test(list_class, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    array_len(class, ELEMENTS, array, code);
    code.extend([
        W::LocalTee(2),
        W::LocalGet(1),
        W::Call(size),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
        W::LocalGet(2),
        W::I32GeU,
        W::BrIf(1),
    ]);
    code.extend(get(class, ELEMENTS));
    code.extend([
        cast(array),
        W::LocalGet(3),
        W::ArrayGet(array),
        W::LocalSet(4),
        W::LocalGet(1),
        W::LocalGet(3),
        W::Call(element),
        W::LocalSet(5),
    ]);
    nullable_equals(4, 5, equals, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(3),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(3),
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(1),
    ]);
    Ok(())
}

pub(super) fn nullable_equals(left: u32, right: u32, equals: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(left),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(right),
        W::RefIsNull,
        W::Else,
        W::LocalGet(left),
        W::LocalGet(right),
        W::Call(equals),
        W::End,
    ]);
}

fn dispatch<R: Read + Seek>(
    linker: &mut Linker<R>,
    owner: Builtin,
    name: &str,
    descriptor: &str,
    interface: bool,
) -> Result<u32> {
    Ok(linker
        .virtual_call(
            OBJECT,
            &MethodRef {
                class: owner.name().into(),
                name: name.into(),
                descriptor: descriptor.into(),
            },
            interface,
        )?
        .0)
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn get(class: u32, field_index: u32) -> [W<'static>; 3] {
    [
        W::LocalGet(0),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]
}

fn array_len(class: u32, field: u32, array: u32, code: &mut Vec<W<'static>>) {
    code.extend(get(class, field));
    code.extend([cast(array), W::ArrayLen]);
}

fn throw_if<R: Read + Seek>(error: Builtin, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    code.extend(exceptions::throw_new(linker.exception(error)));
    code.push(W::End);
}
