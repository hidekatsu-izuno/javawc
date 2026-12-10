//! The iterator-based methods inherited from AbstractCollection and AbstractList.

pub(in crate::wasm::bytecode::collections) mod array;

use super::*;
use crate::wasm::bytecode::documents::{nonnull, virtual_call};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Contains(bool),
    Bulk(Bulk),
    Clear,
    Equals,
    Hash,
    Text,
    ToArray(bool),
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Bulk {
    Contains,
    Add,
    Remove,
    Retain,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = self.emit_instructions(class, linker, &mut code)?;
        code.push(W::End);
        Ok(Body::new(locals, code))
    }

    pub(in crate::wasm::bytecode::collections) fn emit_instructions<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Contains(remove) => contains(remove, linker, code),
            Self::Bulk(operation) => bulk(operation, linker, code),
            Self::Clear => clear_collection(linker, code),
            Self::Equals => equals(linker, code),
            Self::Hash => hash(linker, code),
            Self::Text => text(class, linker, code),
            Self::ToArray(typed) => array::to_array(typed, linker, code),
        }
    }
}

struct IteratorCalls {
    create: u32,
    has_next: u32,
    next: u32,
}

impl IteratorCalls {
    fn collection<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        Ok(Self {
            create: call(linker, Collection, "iterator", ITERATOR)?,
            has_next: call(linker, Iterator, "hasNext", "()Z")?,
            next: call(linker, Iterator, "next", ELEMENT)?,
        })
    }

    fn create(&self, owner: u32, iterator: u32, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(owner),
            W::Call(self.create),
            W::LocalSet(iterator),
        ]);
    }

    fn has_next(&self, iterator: u32, code: &mut Vec<W<'static>>) {
        code.extend([W::LocalGet(iterator), W::Call(self.has_next)]);
    }

    fn next(&self, iterator: u32, code: &mut Vec<W<'static>>) {
        code.extend([W::LocalGet(iterator), W::Call(self.next)]);
    }

    fn open_loop(&self, iterator: u32, code: &mut Vec<W<'static>>) {
        code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
        self.has_next(iterator, code);
        code.extend([W::I32Eqz, W::BrIf(1)]);
    }
}

fn clear_collection<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CURSOR: u32 = 1;
    let iterator = IteratorCalls::collection(linker)?;
    let remove = call(linker, Iterator, "remove", "()V")?;
    iterator.create(0, CURSOR, code);
    iterator.open_loop(CURSOR, code);
    iterator.next(CURSOR, code);
    code.extend([
        W::Drop,
        W::LocalGet(CURSOR),
        W::Call(remove),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

fn contains<R: Read + Seek>(
    remove: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITERATOR: u32 = 2;
    let iterator = IteratorCalls::collection(linker)?;
    iterator.create(0, ITERATOR, code);
    iterator.open_loop(ITERATOR, code);
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    iterator.next(ITERATOR, code);
    code.extend([W::RefIsNull, W::Else, W::LocalGet(1)]);
    iterator.next(ITERATOR, code);
    code.extend([
        W::Call(object_equals(linker)?),
        W::End,
        W::If(BlockType::Empty),
    ]);
    if remove {
        code.extend([
            W::LocalGet(ITERATOR),
            W::Call(call(linker, Iterator, "remove", "()V")?),
        ]);
    }
    code.extend([
        W::I32Const(1),
        W::Return,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(0),
    ]);
    Ok(vec![PAYLOAD])
}

pub(super) fn add_all_at<R: Read + Seek>(
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    const INDEX: u32 = 1;
    const SOURCE: u32 = 2;
    const CURSOR: u32 = 3;
    const CHANGED: u32 = 4;
    code.extend([W::LocalGet(INDEX), W::LocalGet(0)]);
    code.extend([
        W::Call(call(linker, List, "size", "()I")?),
        W::Call(linker.list_helper(Helper::Bounds(true))),
    ]);
    let iterator = IteratorCalls::collection(linker)?;
    iterator.create(SOURCE, CURSOR, &mut code);
    iterator.open_loop(CURSOR, &mut code);
    code.extend([W::LocalGet(0), W::LocalGet(INDEX)]);
    iterator.next(CURSOR, &mut code);
    code.extend([
        W::Call(call(linker, List, "add", ADD_AT)?),
        W::I32Const(1),
        W::LocalSet(CHANGED),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(CHANGED),
        W::End,
    ]);
    Ok(Body::new([PAYLOAD, ValType::I32], code))
}

pub(super) const REMOVE_RANGE: &str = "(II)V";

pub(super) fn range_method<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<u32> {
    let target = MethodRef {
        class: AbstractList.name().into(),
        name: "removeRange".into(),
        descriptor: REMOVE_RANGE.into(),
    };
    Ok(linker.virtual_call(class, &target, false)?.0)
}

pub(super) fn clear<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    code.extend([
        W::LocalGet(0),
        W::I32Const(0),
        W::LocalGet(0),
        W::Call(call(linker, List, "size", "()I")?),
        W::Call(range_method(class, linker)?),
        W::End,
    ]);
    Ok(Body::new([], code))
}

pub(super) fn remove_range<R: Read + Seek>(
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    const COUNT: u32 = 2;
    const CURSOR: u32 = 3;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(call(linker, List, "listIterator", LIST_ITERATOR_AT)?),
        W::LocalSet(CURSOR),
        W::LocalGet(COUNT),
        W::LocalGet(1),
        W::I32Sub,
        W::LocalSet(COUNT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(COUNT),
        W::I32Const(0),
        W::I32LeS,
        W::BrIf(1),
        W::LocalGet(CURSOR),
        W::Call(call(linker, Iterator, "next", ELEMENT)?),
        W::Drop,
        W::LocalGet(CURSOR),
        W::Call(call(linker, Iterator, "remove", "()V")?),
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(COUNT),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    Ok(Body::new([PAYLOAD], code))
}

pub(super) fn index<R: Read + Seek>(
    reverse: bool,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    const ITER: u32 = 2;
    const ITEM: u32 = 3;
    let (has, next, index) = if reverse {
        ("hasPrevious", "previous", "nextIndex")
    } else {
        ("hasNext", "next", "previousIndex")
    };
    code.push(W::LocalGet(0));
    if reverse {
        code.extend([W::LocalGet(0), W::Call(call(linker, List, "size", "()I")?)]);
    }
    let signature = if reverse {
        LIST_ITERATOR_AT
    } else {
        LIST_ITERATOR
    };
    code.extend([
        W::Call(call(linker, List, "listIterator", signature)?),
        W::LocalSet(ITER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(call(linker, ListIterator, has, "()Z")?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITER),
        W::Call(call(linker, ListIterator, next, ELEMENT)?),
        W::LocalSet(ITEM),
    ]);
    super::super::singleton::nullable_equals(1, ITEM, object_equals(linker)?, &mut code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(call(linker, ListIterator, index, "()I")?),
        W::Return,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(-1),
        W::End,
    ]);
    Ok(Body::new([PAYLOAD; 2], code))
}

fn bulk<R: Read + Seek>(
    operation: Bulk,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITERATOR: u32 = 2;
    const CHANGED: u32 = 3;
    let (source, target) = if matches!(operation, Bulk::Remove | Bulk::Retain) {
        (0, 1)
    } else {
        (1, 0)
    };
    nonnull(1, linker, code);
    let iterator = IteratorCalls::collection(linker)?;
    iterator.create(source, ITERATOR, code);
    iterator.open_loop(ITERATOR, code);
    code.push(W::LocalGet(target));
    iterator.next(ITERATOR, code);
    code.push(W::Call(call(
        linker,
        Collection,
        if matches!(operation, Bulk::Add) {
            "add"
        } else {
            "contains"
        },
        ADD,
    )?));
    match operation {
        Bulk::Contains => code.extend([
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]),
        Bulk::Add => code.extend([W::LocalGet(CHANGED), W::I32Or, W::LocalSet(CHANGED)]),
        Bulk::Remove | Bulk::Retain => {
            if matches!(operation, Bulk::Retain) {
                code.push(W::I32Eqz);
            }
            code.extend([
                W::If(BlockType::Empty),
                W::LocalGet(ITERATOR),
                W::Call(call(linker, Iterator, "remove", "()V")?),
                W::I32Const(1),
                W::LocalSet(CHANGED),
                W::End,
            ]);
        }
    }
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        if matches!(operation, Bulk::Contains) {
            W::I32Const(1)
        } else {
            W::LocalGet(CHANGED)
        },
    ]);
    Ok(vec![PAYLOAD, ValType::I32])
}

fn equals<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LEFT: u32 = 2;
    const RIGHT: u32 = 3;
    const ELEMENT: u32 = 4;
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
    let list = linker.classes.load_builtin(Builtin::Collections(List));
    linker.type_test(list, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    let iterator = IteratorCalls {
        create: call(linker, List, "listIterator", LIST_ITERATOR)?,
        ..IteratorCalls::collection(linker)?
    };
    iterator.create(0, LEFT, code);
    iterator.create(1, RIGHT, code);
    iterator.open_loop(LEFT, code);
    iterator.has_next(RIGHT, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    iterator.next(LEFT, code);
    code.push(W::LocalSet(ELEMENT));
    code.extend([
        W::LocalGet(ELEMENT),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    iterator.next(RIGHT, code);
    code.extend([W::RefIsNull, W::Else, W::LocalGet(ELEMENT)]);
    iterator.next(RIGHT, code);
    code.extend([
        W::Call(object_equals(linker)?),
        W::End,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::Br(0),
        W::End,
        W::End,
    ]);
    iterator.has_next(RIGHT, code);
    code.push(W::I32Eqz);
    Ok(vec![PAYLOAD; 3])
}

fn hash<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITERATOR: u32 = 1;
    const ELEMENT: u32 = 2;
    const HASH: u32 = 3;
    let iterator = IteratorCalls::collection(linker)?;
    iterator.create(0, ITERATOR, code);
    code.extend([W::I32Const(1), W::LocalSet(HASH)]);
    iterator.open_loop(ITERATOR, code);
    iterator.next(ITERATOR, code);
    code.extend([
        W::LocalSet(ELEMENT),
        W::LocalGet(HASH),
        W::I32Const(31),
        W::I32Mul,
    ]);
    super::super::map::raw_hash(ELEMENT, linker, code)?;
    code.extend([
        W::I32Add,
        W::LocalSet(HASH),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(HASH),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

fn text<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITERATOR: u32 = 1;
    const BUILDER: u32 = 2;
    const VALUE: u32 = 3;
    let iterator = IteratorCalls::collection(linker)?;
    iterator.create(0, ITERATOR, code);
    iterator.has_next(ITERATOR, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(concat::word("[]", linker)),
        W::Return,
        W::End,
    ]);
    let builder = linker.builtin_instance(Builtin::StringBuilder);
    let ctor = MethodRef {
        class: Builtin::StringBuilder.name().into(),
        name: "<init>".into(),
        descriptor: "()V".into(),
    };
    let ctor = linker
        .construct(class, &ctor, builder, builder)?
        .expect("StringBuilder constructor");
    let append = virtual_call(
        Builtin::StringBuilder,
        "append",
        "(Ljava/lang/Object;)Ljava/lang/StringBuilder;",
        linker,
    )?;
    let finish = virtual_call(
        Builtin::StringBuilder,
        "toString",
        "()Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::StructNewDefault(builder),
        W::LocalTee(BUILDER),
        W::Call(ctor),
        W::LocalGet(BUILDER),
        W::Call(concat::word("[", linker)),
        W::Call(append),
        W::Drop,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(BUILDER),
    ]);
    iterator.next(ITERATOR, code);
    code.extend([
        W::LocalTee(VALUE),
        W::LocalGet(0),
        W::RefEq,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("(this Collection)", linker)),
        W::Else,
        W::LocalGet(VALUE),
        W::End,
        W::Call(append),
        W::Drop,
    ]);
    iterator.has_next(ITERATOR, code);
    code.extend([
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(BUILDER),
        W::Call(concat::word(", ", linker)),
        W::Call(append),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(BUILDER),
        W::Call(concat::word("]", linker)),
        W::Call(append),
        W::Call(finish),
    ]);
    Ok(vec![PAYLOAD; 3])
}
