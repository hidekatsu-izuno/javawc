//! ArrayList sublists keep a range of the same backing list.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::bytecode::{arrays::Helper as ArrayHelper, documents::nonnull};

use super::{
    ADD, ADD_ALL, ADD_ALL_AT, ADD_AT, ArrayList, ArrayListSubList, ArrayListSubListIterator, Body,
    Builtin, Class, Collection, GET, Helper, ITERATOR, LIST_ITERATOR_AT, Layout, Linker, MOD_COUNT,
    NULL_REF, PAYLOAD, QUERY, REMOVE_IF, REPLACE_ALL, SET, SORT, TO_ARRAY, TYPED_ARRAY,
    abstract_iterator, arraycopy, arrays, bulk, call, cast, concat, decimal, exceptions, get,
    increment, object_equals, set, throw_message,
};

pub(super) const SUB_LIST: &str = "(II)Ljava/util/List;";
pub(super) const ROOT: u32 = 1;
const PARENT: u32 = 2;
pub(super) const OFFSET: u32 = 3;
pub(super) const SIZE: u32 = 4;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create(bool),
    Size,
    Get,
    Set,
    Add,
    Remove,
    AddAll(bool),
    Equals,
    Clear,
    Bulk(bulk::Operation),
    RemoveIf,
    Membership(bool),
    Index(bool),
    ToArray(bool),
    Iterator(bool),
    Iterate(abstract_iterator::Operation),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (ArrayList, "subList", SUB_LIST) => Self::Create(false),
        (ArrayListSubList, "subList", SUB_LIST) => Self::Create(true),
        (ArrayListSubList, "equals", ADD) => Self::Equals,
        (ArrayListSubList, "size", "()I") => Self::Size,
        (ArrayListSubList, "get", GET) => Self::Get,
        (ArrayListSubList, "set", SET) => Self::Set,
        (ArrayListSubList, "add", ADD_AT) => Self::Add,
        (ArrayListSubList, "remove", GET) => Self::Remove,
        (ArrayListSubList, "addAll", ADD_ALL) => Self::AddAll(false),
        (ArrayListSubList, "addAll", ADD_ALL_AT) => Self::AddAll(true),
        (ArrayListSubList, "clear", "()V") => Self::Clear,
        (ArrayListSubList, "replaceAll", REPLACE_ALL) => Self::Bulk(bulk::Operation::ReplaceAll),
        (ArrayListSubList, "sort", SORT) => Self::Bulk(bulk::Operation::Sort),
        (ArrayListSubList, "removeIf", REMOVE_IF) => Self::RemoveIf,
        (ArrayListSubList, "removeAll", ADD_ALL) => Self::Membership(false),
        (ArrayListSubList, "retainAll", ADD_ALL) => Self::Membership(true),
        (ArrayListSubList, "indexOf", QUERY) => Self::Index(false),
        (ArrayListSubList, "lastIndexOf", QUERY) => Self::Index(true),
        (ArrayListSubList, "toArray", TO_ARRAY) => Self::ToArray(false),
        (ArrayListSubList, "toArray", TYPED_ARRAY) => Self::ToArray(true),
        (ArrayListSubList, "iterator", ITERATOR) => Self::Iterator(false),
        (ArrayListSubList, "listIterator", LIST_ITERATOR_AT) => Self::Iterator(true),
        (ArrayListSubListIterator, "hasNext", "()Z") => Self::Iterate(abstract_iterator::Operation::HasNext),
        (ArrayListSubListIterator, "hasPrevious", "()Z") => Self::Iterate(abstract_iterator::Operation::HasPrevious),
        (ArrayListSubListIterator, "nextIndex", "()I") => Self::Iterate(abstract_iterator::Operation::Index(false)),
        (ArrayListSubListIterator, "previousIndex", "()I") => Self::Iterate(abstract_iterator::Operation::Index(true)),
        (ArrayListSubListIterator, "next", "()Ljava/lang/Object;") => Self::Iterate(abstract_iterator::Operation::Read(false)),
        (ArrayListSubListIterator, "previous", "()Ljava/lang/Object;") => Self::Iterate(abstract_iterator::Operation::Read(true)),
        (ArrayListSubListIterator, "forEachRemaining", "(Ljava/util/function/Consumer;)V") => Self::Iterate(abstract_iterator::Operation::ForEach),
        (ArrayListSubListIterator, "remove", "()V") => Self::Iterate(abstract_iterator::Operation::Remove),
        (ArrayListSubListIterator, "set", "(Ljava/lang/Object;)V") => Self::Iterate(abstract_iterator::Operation::Set),
        (ArrayListSubListIterator, "add", "(Ljava/lang/Object;)V") => Self::Iterate(abstract_iterator::Operation::Add),
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::Bulk(bulk::Operation::Sort) => 25,
            Self::Bulk(bulk::Operation::ReplaceAll) | Self::RemoveIf | Self::Membership(_) => 11,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        if let Self::Iterate(operation) = self {
            return operation.emit(class, true, linker, code);
        }
        let backing = Layout {
            class: linker.classes.load_builtin(Builtin::Collections(ArrayList)),
            array: arrays(linker)?,
        };
        let locals = match self {
            Self::Create(nested) => create(class, nested, linker, &mut code)?,
            Self::Equals => {
                check_modification(class, backing.class, linker, &mut code);
                super::abstract_methods::Method::Equals
                    .emit_instructions(class, linker, &mut code)?
            }
            Self::Size => {
                check_modification(class, backing.class, linker, &mut code);
                code.extend(get(class, SIZE, 0));
                Vec::new()
            }
            Self::Get | Self::Set | Self::Add | Self::Remove => {
                self.indexed(class, backing, linker, &mut code)?
            }
            Self::AddAll(indexed) => {
                add_all(class, backing.class, ArrayList, indexed, linker, &mut code)?
            }
            Self::Clear => clear(class, backing, linker, &mut code),
            Self::Bulk(operation) => {
                check_modification(class, backing.class, linker, &mut code);
                emit_range_call(class, Helper::Range(operation), linker, &mut code);
                if operation == bulk::Operation::Sort {
                    update(class, backing.class, W::I32Const(0), 2, &mut code);
                    vec![PAYLOAD]
                } else {
                    Vec::new()
                }
            }
            Self::RemoveIf => {
                const DELTA: u32 = 2;
                const VIEW: u32 = 3;
                check_modification(class, backing.class, linker, &mut code);
                emit_range_call(class, Helper::RemoveIfRange, linker, &mut code);
                code.extend([W::LocalTee(DELTA), W::If(BlockType::Empty)]);
                update(class, backing.class, W::LocalGet(DELTA), VIEW, &mut code);
                code.extend([W::End, W::LocalGet(DELTA), W::I32Eqz, W::I32Eqz]);
                vec![ValType::I32, PAYLOAD]
            }
            Self::Membership(retain) => {
                const OLD_SIZE: u32 = 2;
                const VIEW: u32 = 3;
                check_modification(class, backing.class, linker, &mut code);
                root_field(class, backing.class, super::SIZE, &mut code);
                code.push(W::LocalSet(OLD_SIZE));
                emit_range_call(class, Helper::MembershipRange(retain), linker, &mut code);
                code.push(W::If(BlockType::Result(ValType::I32)));
                root_field(class, backing.class, super::SIZE, &mut code);
                code.extend([W::LocalGet(OLD_SIZE), W::I32Sub, W::LocalSet(OLD_SIZE)]);
                update(class, backing.class, W::LocalGet(OLD_SIZE), VIEW, &mut code);
                code.extend([W::I32Const(1), W::Else, W::I32Const(0), W::End]);
                vec![ValType::I32, PAYLOAD]
            }
            Self::Index(reverse) => search(class, backing, reverse, linker, &mut code)?,
            Self::ToArray(typed) => to_array(class, backing, typed, linker, &mut code)?,
            Self::Iterator(indexed) => {
                check_modification(class, backing.class, linker, &mut code);
                if indexed {
                    check_index(class, true, 1, 3, linker, &mut code)?;
                }
                code.extend([
                    W::LocalGet(0),
                    if indexed {
                        W::LocalGet(1)
                    } else {
                        W::I32Const(0)
                    },
                    W::I32Const(-1),
                ]);
                code.extend(get(class, MOD_COUNT, 0));
                code.push(W::StructNew(
                    linker.builtin_instance(Builtin::Collections(ArrayListSubListIterator)),
                ));
                if indexed {
                    vec![ValType::I32, PAYLOAD]
                } else {
                    Vec::new()
                }
            }
            Self::Iterate(_) => unreachable!(),
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }

    fn indexed<R: Read + Seek>(
        self,
        class: u32,
        root: Layout,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let (absolute, scratch) = if matches!(self, Self::Set | Self::Add) {
            (3, 4)
        } else {
            (2, 3)
        };
        check_index(class, matches!(self, Self::Add), 1, scratch, linker, code)?;
        check_modification(class, root.class, linker, code);
        absolute_index(class, W::LocalGet(1), code);
        code.push(W::LocalSet(absolute));
        if matches!(self, Self::Get | Self::Set) {
            storage(class, root, code);
            code.extend([W::LocalGet(absolute), W::ArrayGet(root.array)]);
            if matches!(self, Self::Set) {
                storage(class, root, code);
                code.extend([
                    W::LocalGet(absolute),
                    W::LocalGet(2),
                    W::ArraySet(root.array),
                ]);
            }
            return Ok(vec![ValType::I32, PAYLOAD]);
        }
        code.extend(get(class, ROOT, 0));
        code.push(W::LocalGet(absolute));
        if matches!(self, Self::Add) {
            code.extend([
                W::LocalGet(2),
                W::Call(call(linker, ArrayList, "add", ADD_AT)?),
            ]);
        } else {
            code.push(W::Call(call(linker, ArrayList, "remove", GET)?));
        }
        update(
            class,
            root.class,
            W::I32Const(if matches!(self, Self::Add) { 1 } else { -1 }),
            scratch,
            code,
        );
        Ok(vec![ValType::I32, PAYLOAD])
    }
}

fn emit_range_call<R: Read + Seek>(
    class: u32,
    operation: Helper,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(get(class, ROOT, 0));
    code.push(W::LocalGet(1));
    code.extend(get(class, OFFSET, 0));
    code.extend(get(class, OFFSET, 0));
    code.extend(get(class, SIZE, 0));
    code.extend([W::I32Add, W::Call(linker.list_helper(operation))]);
}

fn create<R: Read + Seek>(
    class: u32,
    nested: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    check_range(
        get(class, if nested { SIZE } else { super::SIZE }, 0),
        linker,
        code,
    )?;
    if nested {
        let root = linker.classes.load_builtin(Builtin::Collections(ArrayList));
        check_modification(class, root, linker, code);
    }
    code.extend(get(class, MOD_COUNT, 0));
    if nested {
        code.extend(get(class, ROOT, 0));
        code.push(W::LocalGet(0));
        absolute_index(class, W::LocalGet(1), code);
    } else {
        code.extend([W::LocalGet(0), W::RefNull(NULL_REF), W::LocalGet(1)]);
    }
    code.extend([
        W::LocalGet(2),
        W::LocalGet(1),
        W::I32Sub,
        W::StructNew(linker.builtin_instance(Builtin::Collections(ArrayListSubList))),
    ]);
    Ok(vec![PAYLOAD])
}

pub(super) fn check_range<R: Read + Seek>(
    size: impl IntoIterator<Item = W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    for (local, test, text) in [
        (1, [W::I32Const(0), W::I32LtS].to_vec(), "fromIndex = "),
        (
            2,
            size.into_iter().chain([W::I32GtS]).collect(),
            "toIndex = ",
        ),
    ] {
        code.push(W::LocalGet(local));
        code.extend(test);
        code.extend([W::If(BlockType::Empty), W::Call(concat::word(text, linker))]);
        decimal(local, linker, code)?;
        code.push(W::Call(linker.concatenate_strings(2)));
        throw_message(Builtin::IndexOutOfBoundsException, 3, linker, code);
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::I32GtS,
        W::If(BlockType::Empty),
        W::Call(concat::word("fromIndex(", linker)),
    ]);
    decimal(1, linker, code)?;
    code.push(W::Call(concat::word(") > toIndex(", linker)));
    decimal(2, linker, code)?;
    code.extend([
        W::Call(concat::word(")", linker)),
        W::Call(linker.concatenate_strings(5)),
    ]);
    throw_message(Builtin::IllegalArgumentException, 3, linker, code);
    code.push(W::End);
    Ok(())
}

pub(super) fn check_index<R: Read + Seek>(
    class: u32,
    insertion: bool,
    index: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::LocalGet(index));
    code.extend(get(class, SIZE, 0));
    if insertion || linker.classes.target_release() > 8 {
        code.push(W::Call(linker.list_helper(Helper::Bounds(insertion))));
    } else {
        code.extend([
            W::I32GeU,
            W::If(BlockType::Empty),
            W::Call(concat::word("Index: ", linker)),
        ]);
        decimal(index, linker, code)?;
        code.push(W::Call(concat::word(", Size: ", linker)));
        code.extend(get(class, SIZE, 0));
        code.extend([
            W::I64ExtendI32S,
            W::Call(linker.integral_chars()),
            cast(linker.classes.load("[C")?),
            W::StructNew(linker.runtime_string()),
            W::Call(linker.concatenate_strings(4)),
        ]);
        throw_message(Builtin::IndexOutOfBoundsException, scratch, linker, code);
        code.push(W::End);
    }
    Ok(())
}

pub(super) fn absolute_index(class: u32, index: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend(get(class, OFFSET, 0));
    code.extend([index, W::I32Add]);
}

fn storage(class: u32, root: Layout, code: &mut Vec<W<'static>>) {
    root_field(class, root.class, super::ELEMENTS, code);
    code.push(cast(root.array));
}

pub(super) fn root_field(class: u32, root: u32, field: u32, code: &mut Vec<W<'static>>) {
    root_field_at(class, root, field, 0, code);
}

fn root_field_at(class: u32, root: u32, field: u32, receiver: u32, code: &mut Vec<W<'static>>) {
    code.extend(get(class, ROOT, receiver));
    code.extend([
        cast(root),
        W::StructGet {
            struct_type_index: root,
            field_index: field,
        },
    ]);
}

pub(super) fn check_modification<R: Read + Seek>(
    class: u32,
    root: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(get(class, MOD_COUNT, 0));
    root_field(class, root, MOD_COUNT, code);
    code.extend([W::I32Ne, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ConcurrentModificationException),
    ));
    code.push(W::End);
}

pub(super) fn update(
    class: u32,
    root: u32,
    delta: W<'static>,
    view: u32,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalGet(0));
    update_from_stack(class, root, delta, view, code);
}

pub(super) fn update_from_stack(
    class: u32,
    root: u32,
    delta: W<'static>,
    view: u32,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalSet(view));
    code.push(W::Loop(BlockType::Empty));
    code.extend([W::LocalGet(view), cast(class)]);
    code.extend(get(class, SIZE, view));
    code.extend([
        delta,
        W::I32Add,
        set(class, SIZE),
        W::LocalGet(view),
        cast(class),
    ]);
    root_field_at(class, root, MOD_COUNT, view, code);
    code.push(set(class, MOD_COUNT));
    code.extend(get(class, PARENT, view));
    code.extend([
        W::LocalTee(view),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
        W::End,
    ]);
}

pub(super) fn add_all<R: Read + Seek>(
    class: u32,
    root: u32,
    owner: Class,
    indexed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (argument, index, count, view) = if indexed { (2, 1, 3, 4) } else { (1, 2, 3, 4) };
    if indexed {
        check_index(class, true, index, view, linker, code)?;
    } else {
        code.extend(get(class, SIZE, 0));
        code.push(W::LocalSet(index));
    }
    check_modification(class, root, linker, code);
    code.extend([
        W::LocalGet(argument),
        W::Call(call(linker, Collection, "size", "()I")?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    // A concurrent source may change between size() and the root's addAll.
    // Update every enclosing view by the actual change in the root.
    let size = call(linker, owner, "size", "()I")?;
    code.extend(get(class, ROOT, 0));
    code.extend([W::Call(size), W::LocalSet(count)]);
    code.extend(get(class, ROOT, 0));
    absolute_index(class, W::LocalGet(index), code);
    code.extend([
        W::LocalGet(argument),
        W::Call(call(linker, owner, "addAll", ADD_ALL_AT)?),
    ]);
    code.extend(get(class, ROOT, 0));
    code.extend([
        W::Call(size),
        W::LocalGet(count),
        W::I32Sub,
        W::LocalSet(count),
    ]);
    update(class, root, W::LocalGet(count), view, code);
    let mut locals = vec![ValType::I32, PAYLOAD];
    if !indexed {
        locals.insert(0, ValType::I32);
    }
    Ok(locals)
}

fn clear<R: Read + Seek>(
    class: u32,
    root: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const BACKING: u32 = 1;
    const DELTA: u32 = 2;
    const VIEW: u32 = 3;
    check_modification(class, root.class, linker, code);
    code.extend(get(class, ROOT, 0));
    code.push(W::LocalSet(BACKING));
    increment(root.class, MOD_COUNT, BACKING, code);
    code.push(W::I32Const(0));
    code.extend(get(class, SIZE, 0));
    code.extend([W::I32Sub, W::LocalSet(DELTA)]);
    code.push(W::LocalGet(BACKING));
    code.extend(get(root.class, super::ELEMENTS, BACKING));
    code.extend(get(class, OFFSET, 0));
    code.extend(get(class, OFFSET, 0));
    code.extend([
        W::LocalGet(DELTA),
        W::I32Sub,
        W::Call(linker.list_helper(Helper::CloseGap)),
    ]);
    update(class, root.class, W::LocalGet(DELTA), VIEW, code);
    vec![PAYLOAD, ValType::I32, PAYLOAD]
}

fn search<R: Read + Seek>(
    class: u32,
    root: Layout,
    reverse: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const INDEX: u32 = 2;
    const ELEMENT: u32 = 3;
    check_modification(class, root.class, linker, code);
    if reverse {
        code.extend(get(class, SIZE, 0));
        code.extend([W::I32Const(1), W::I32Sub, W::LocalSet(INDEX)]);
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
    ]);
    code.extend(get(class, SIZE, 0));
    code.extend([W::I32GeU, W::BrIf(1)]);
    storage(class, root, code);
    absolute_index(class, W::LocalGet(INDEX), code);
    code.extend([
        W::ArrayGet(root.array),
        W::LocalSet(ELEMENT),
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    code.extend([
        W::LocalGet(ELEMENT),
        W::RefIsNull,
        W::Else,
        W::LocalGet(1),
        W::LocalGet(ELEMENT),
        W::Call(object_equals(linker)?),
    ]);
    check_modification(class, root.class, linker, code);
    code.extend([
        W::End,
        W::If(BlockType::Empty),
        W::LocalGet(INDEX),
        W::Return,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(if reverse { -1 } else { 1 }),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(-1),
    ]);
    Ok(vec![ValType::I32, PAYLOAD])
}

fn to_array<R: Read + Seek>(
    class: u32,
    root: Layout,
    typed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TARGET: u32 = 1;
    const COUNT: u32 = 2;
    const CAPACITY: u32 = 3;
    check_modification(class, root.class, linker, code);
    code.extend(get(class, SIZE, 0));
    code.push(W::LocalSet(COUNT));
    if typed {
        nonnull(TARGET, linker, code);
        code.extend([
            W::LocalGet(TARGET),
            cast(root.array),
            W::ArrayLen,
            W::LocalTee(CAPACITY),
            W::LocalGet(COUNT),
            W::I32LtU,
            W::If(BlockType::Empty),
            W::LocalGet(TARGET),
            W::LocalGet(COUNT),
            W::Call(linker.array_helper(ArrayHelper::NewLike)),
            W::LocalSet(TARGET),
            W::End,
        ]);
    } else {
        let object_array = linker.classes.load("[Ljava/lang/Object;")?;
        code.extend([
            W::LocalGet(COUNT),
            W::ArrayNewDefault(object_array),
            W::LocalSet(TARGET),
        ]);
    }
    code.extend([W::LocalGet(COUNT), W::If(BlockType::Empty)]);
    root_field(class, root.class, super::ELEMENTS, code);
    code.extend(get(class, OFFSET, 0));
    code.extend([
        W::LocalGet(TARGET),
        W::I32Const(0),
        W::LocalGet(COUNT),
        W::Call(arraycopy(linker)?),
        W::End,
    ]);
    if typed {
        code.extend([
            W::LocalGet(CAPACITY),
            W::LocalGet(COUNT),
            W::I32GtU,
            W::If(BlockType::Empty),
            W::LocalGet(TARGET),
            cast(root.array),
            W::LocalGet(COUNT),
            W::RefNull(NULL_REF),
            W::ArraySet(root.array),
            W::End,
        ]);
    }
    code.push(W::LocalGet(TARGET));
    Ok(if typed {
        vec![ValType::I32; 2]
    } else {
        vec![PAYLOAD, ValType::I32]
    })
}
