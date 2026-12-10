//! Bulk heap edits apply Java callbacks before compacting and restoring order.

use crate::wasm::bytecode::sam::CONSUMER;

use super::{super::removal_marks::RemovalMarks, *};

const INDEX: u32 = 2;
const END: u32 = 3;
const VERSION: u32 = 4;
const STORAGE: u32 = 5;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Each,
    Predicate,
    Membership { retain: bool },
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (PriorityQueue, "forEach", "(Ljava/util/function/Consumer;)V") => Self::Each,
        (PriorityQueue, "removeIf", "(Ljava/util/function/Predicate;)Z") => Self::Predicate,
        (PriorityQueue, "removeAll" | "retainAll", "(Ljava/util/Collection;)Z") => Self::Membership { retain: name == "retainAll" },
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        layout: Layout,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        nonnull(1, linker, code);
        if !matches!(self, Self::Each) {
            // Starting a bulk edit invalidates existing iterators even if no
            // elements are removed or a callback throws.
            increment(layout.queue, MOD_COUNT, 0, code);
        }
        read(layout.queue, MOD_COUNT, 0, code);
        code.push(W::LocalSet(VERSION));
        read(layout.queue, SIZE, 0, code);
        code.push(W::LocalSet(END));
        read(layout.queue, ELEMENTS, 0, code);
        code.push(W::LocalSet(STORAGE));

        match self {
            Self::Each => {
                let accept = virtual_call(
                    Builtin::Sam(CONSUMER),
                    CONSUMER.method,
                    CONSUMER.descriptor,
                    linker,
                )?;
                start_loop(code);
                code.push(W::LocalGet(1));
                element(layout.array, STORAGE, INDEX, code);
                code.push(W::Call(accept));
                finish_loop(code);
                check_version(layout, linker, code);
                Ok(vec![ValType::I32, ValType::I32, ValType::I32, PAYLOAD])
            }
            Self::Predicate => {
                let predicate = MethodRef {
                    class: "java/util/function/Predicate".into(),
                    name: "test".into(),
                    descriptor: INSERT.into(),
                };
                let test = linker.virtual_call(layout.queue, &predicate, true)?.0;
                remove(layout, test, false, linker, code)
            }
            Self::Membership { retain } => {
                let contains =
                    virtual_call(Builtin::Collections(Collection), "contains", INSERT, linker)?;
                remove(layout, contains, retain, linker, code)
            }
        }
    }
}

fn remove<R: Read + Seek>(
    layout: Layout,
    test: u32,
    invert: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FIRST: u32 = 6;
    const BITS: u32 = 7;
    const OFFSET: u32 = 8;
    const WORD: u32 = 9;
    const WRITE: u32 = 10;
    let marks = RemovalMarks {
        array: linker.classes.load("[J")?,
        first: FIRST,
        bits: BITS,
        offset: OFFSET,
        word: WORD,
    };

    start_loop(code);
    code.push(W::LocalGet(1));
    element(layout.array, STORAGE, INDEX, code);
    code.push(W::Call(test));
    if invert {
        code.push(W::I32Eqz);
    }
    code.push(W::If(BlockType::Empty));
    marks.mark(INDEX, END, code);
    code.push(W::End);
    finish_loop(code);
    check_version(layout, linker, code);
    code.extend([
        W::LocalGet(BITS),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(FIRST),
        W::LocalTee(INDEX),
        W::LocalSet(WRITE),
    ]);

    start_loop(code);
    marks.is_clear(INDEX, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(STORAGE),
        cast(layout.array),
        W::LocalGet(WRITE),
    ]);
    element(layout.array, STORAGE, INDEX, code);
    code.push(W::ArraySet(layout.array));
    advance(WRITE, code);
    code.push(W::End);
    finish_loop(code);
    put(layout.queue, SIZE, 0, W::LocalGet(WRITE), code);
    code.extend([
        W::LocalGet(STORAGE),
        cast(layout.array),
        W::LocalGet(WRITE),
        W::RefNull(NULL_REF),
        W::LocalGet(END),
        W::LocalGet(WRITE),
        W::I32Sub,
        W::ArrayFill(layout.array),
    ]);
    let sift_down = layout.internal(linker, "siftDown", SIFT)?;
    heapify(layout, 0, STORAGE, WRITE, INDEX, sift_down, code);
    code.push(W::I32Const(1));
    Ok(vec![
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

fn check_version<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    read(layout.queue, MOD_COUNT, 0, code);
    code.extend([W::LocalGet(VERSION), W::I32Ne, W::If(BlockType::Empty)]);
    throw(Builtin::ConcurrentModificationException, linker, code);
    code.push(W::End);
}

fn start_loop(code: &mut Vec<W<'static>>) {
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(END),
        W::I32GeU,
        W::BrIf(1),
    ]);
}

fn finish_loop(code: &mut Vec<W<'static>>) {
    advance(INDEX, code);
    code.extend([W::Br(0), W::End, W::End]);
}

fn advance(local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(local),
    ]);
}
