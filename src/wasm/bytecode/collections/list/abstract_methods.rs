//! The iterator-based methods inherited from AbstractCollection and AbstractList.

use super::*;
use crate::wasm::bytecode::documents::{nonnull, virtual_call};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Contains(bool),
    Bulk(Bulk),
    Equals,
    Hash,
    Text,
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
            Self::Equals => equals(linker, code),
            Self::Hash => hash(linker, code),
            Self::Text => text(class, linker, code),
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
