//! Late-binding traversal and bounded splitting of a live queue.

use super::*;
use crate::{java::classfile::MethodRef, wasm::bytecode::sam};

const CURSOR: u32 = 1;
const EXHAUSTED: u32 = 2;
const BATCH: u32 = 3;
const FLAGS: i32 = 0x10 | 0x100 | 0x1000;
const MAX_BATCH: i32 = 1 << 25;
pub(in crate::wasm::bytecode) const FIELDS: &[ValType] =
    &[PAYLOAD, PAYLOAD, ValType::I32, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct Source {
    pub queue: u32,
    pub node: u32,
    pub successor: u32,
    pub deque: bool,
    pub spliterator: Builtin,
}

impl From<Layout> for Source {
    fn from(layout: Layout) -> Self {
        Self {
            queue: layout.queue,
            node: layout.node,
            successor: SUCCESSOR,
            deque: false,
            spliterator: Builtin::Collections(ConcurrentLinkedQueueSpliterator),
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create,
    Advance(bool),
    Split,
    Size,
    Characteristics,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, _descriptor => Self;
        (ConcurrentLinkedQueue, "spliterator", "()Ljava/util/Spliterator;") => Self::Create,
        (ConcurrentLinkedQueueSpliterator, "trySplit", "()Ljava/util/Spliterator;") => Self::Split,
        (ConcurrentLinkedQueueSpliterator, "tryAdvance", "(Ljava/util/function/Consumer;)Z") => Self::Advance(false),
        (ConcurrentLinkedQueueSpliterator, "forEachRemaining", "(Ljava/util/function/Consumer;)V") => Self::Advance(true),
        (ConcurrentLinkedQueueSpliterator, "estimateSize", "()J") => Self::Size,
        (ConcurrentLinkedQueueSpliterator, "characteristics", "()I") => Self::Characteristics,
    }

    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        class: u32,
        source: Source,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Create => {
                let cursor = linker.builtin_instance(source.spliterator);
                code.extend([
                    W::LocalGet(0),
                    null(),
                    W::I32Const(0),
                    W::I32Const(0),
                    W::StructNew(cursor),
                ]);
            }
            Self::Size => code.push(W::I64Const(i64::MAX)),
            Self::Characteristics => code.push(W::I32Const(FLAGS)),
            Self::Advance(all) => return advance(class, source, all, linker, code),
            Self::Split => return split(class, source, linker, code),
        }
        Ok(vec![])
    }
}

fn start(
    class: u32,
    source: Source,
    node: u32,
    owner: u32,
    bind_empty: bool,
    code: &mut Vec<W<'static>>,
) {
    field(class, EXHAUSTED, 0, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    field(class, CURSOR, 0, code);
    code.extend([W::LocalTee(node), W::RefIsNull, W::If(BlockType::Empty)]);
    field(class, OWNER, 0, code);
    code.push(W::LocalSet(owner));
    field(source.queue, HEAD, owner, code);
    code.extend([
        W::LocalTee(node),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(source.node, ITEM, node, code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        null(),
        W::LocalSet(node),
        W::End,
        W::End,
    ]);
    if bind_empty {
        set_current(class, node, code);
    }
    code.extend([W::End, W::End]);
}

fn step(class: u32, source: Source, node: u32, owner: u32, code: &mut Vec<W<'static>>) {
    field(source.node, source.successor, node, code);
    if source.deque {
        code.extend([W::LocalGet(node), W::RefEq, W::If(BlockType::Empty)]);
        field(class, OWNER, 0, code);
        code.push(W::LocalSet(owner));
        field(source.queue, HEAD, owner, code);
        code.extend([W::LocalSet(node), W::Else]);
        field(source.node, source.successor, node, code);
        code.extend([W::LocalSet(node), W::End]);
    } else {
        code.push(W::LocalSet(node));
    }
}

fn set_current(class: u32, node: u32, code: &mut Vec<W<'static>>) {
    put(class, CURSOR, 0, [W::LocalGet(node)], code);
    put(class, EXHAUSTED, 0, [W::LocalGet(node), W::RefIsNull], code);
}

fn advance<R: Read + Seek>(
    class: u32,
    source: Source,
    all: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (node, owner, item) = (2, 3, 4);
    nonnull(1, linker, code);
    start(
        class,
        source,
        node,
        owner,
        source.deque || linker.classes.target_release() != 8,
        code,
    );
    code.extend([W::LocalGet(node), W::RefIsNull, W::If(BlockType::Empty)]);
    if !all {
        code.push(W::I32Const(0));
    }
    code.extend([W::Return, W::End]);
    let consumer = virtual_call(
        Builtin::Sam(sam::CONSUMER),
        "accept",
        "(Ljava/lang/Object;)V",
        linker,
    )?;
    if all {
        put(class, CURSOR, 0, [null()], code);
        put(class, EXHAUSTED, 0, [W::I32Const(1)], code);
    }
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    field(source.node, ITEM, node, code);
    code.push(W::LocalSet(item));
    if !all || !source.deque {
        step(class, source, node, owner, code);
    }
    if !all {
        set_current(class, node, code);
    }
    code.extend([
        W::LocalGet(item),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(item),
        W::Call(consumer),
    ]);
    if !all {
        code.extend([W::I32Const(1), W::Return]);
    }
    code.push(W::End);
    if all && source.deque {
        step(class, source, node, owner, code);
    }
    code.extend([
        W::LocalGet(node),
        W::RefIsNull,
        W::BrIf(1),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if !all {
        code.push(W::I32Const(0));
    }
    Ok(vec![PAYLOAD; 3])
}
fn split<R: Read + Seek>(
    class: u32,
    source: Source,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (node, owner, limit, count, elements, item) = (1, 2, 3, 4, 5, 6);
    let legacy = !source.deque && linker.classes.target_release() == 8;
    start(class, source, node, owner, !legacy && !source.deque, code);
    code.extend([
        W::LocalGet(node),
        W::RefIsNull,
        W::If(BlockType::Empty),
        null(),
        W::Return,
        W::End,
    ]);
    field(source.node, source.successor, node, code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        null(),
        W::Return,
        W::End,
    ]);
    field(class, BATCH, 0, code);
    code.extend([
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(limit),
        W::I32Const(MAX_BATCH),
        W::LocalGet(limit),
        W::I32Const(MAX_BATCH),
        W::I32LtU,
        W::Select,
        W::LocalSet(limit),
    ]);
    if !legacy {
        put(class, BATCH, 0, [W::LocalGet(limit)], code);
    }
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let storage = linker
        .classes
        .reference_array()
        .expect("allocated reference array storage");
    code.extend([
        W::LocalGet(limit),
        W::ArrayNewDefault(array),
        W::LocalSet(elements),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    field(source.node, ITEM, node, code);
    code.extend([
        W::LocalTee(item),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(elements),
        W::RefCastNonNull(wasm_encoder::HeapType::Concrete(storage)),
        W::LocalGet(count),
        W::LocalGet(item),
        W::ArraySet(storage),
        W::LocalGet(count),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(count),
        W::End,
    ]);
    step(class, source, node, owner, code);
    code.extend([W::LocalGet(node), W::RefIsNull, W::BrIf(1)]);
    if !legacy {
        field(source.node, source.successor, node, code);
        code.extend([W::RefIsNull, W::BrIf(1)]);
    }
    code.extend([
        W::LocalGet(count),
        W::LocalGet(limit),
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::End,
    ]);
    set_current(class, node, code);
    code.extend([
        W::LocalGet(count),
        W::I32Eqz,
        W::If(BlockType::Empty),
        null(),
        W::Return,
        W::End,
    ]);
    if legacy {
        put(class, BATCH, 0, [W::LocalGet(count)], code);
    }
    let factory = linker.call(
        class,
        &MethodRef {
            class: "java/util/Spliterators".into(),
            name: "spliterator".into(),
            descriptor: "([Ljava/lang/Object;III)Ljava/util/Spliterator;".into(),
        },
        false,
    )?;
    code.extend([
        W::LocalGet(elements),
        W::I32Const(0),
        W::LocalGet(count),
        W::I32Const(FLAGS),
        W::Call(factory),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
    ])
}
