//! The collection's size hints at the result length, while its iterator determines the contents.

use crate::wasm::bytecode::arrays::Helper as ArrayHelper;

use super::*;

const TARGET: u32 = 1;
const CAPACITY: u32 = 2;
const OUTPUT: u32 = 3;
const INDEX: u32 = 4;
const ITERATOR_LOCAL: u32 = 5;
const TARGET_LENGTH: u32 = 6;
const NEW: u32 = 7;
const VALUE: u32 = 8;
const SOFT_MAX: i32 = i32::MAX - 8;

pub(in crate::wasm::bytecode::collections) fn to_array<R: Read + Seek>(
    typed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let object_array = linker.classes.load("[Ljava/lang/Object;")?;
    let storage = arrays(linker)?;
    let size = call(linker, Collection, "size", "()I")?;
    let iterator = IteratorCalls::collection(linker)?;
    code.extend([W::LocalGet(0), W::Call(size), W::LocalSet(CAPACITY)]);
    if typed {
        nonnull(TARGET, linker, code);
        code.extend([
            W::LocalGet(TARGET),
            cast(storage),
            W::ArrayLen,
            W::LocalTee(TARGET_LENGTH),
            W::LocalGet(CAPACITY),
            W::I32GeS,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(TARGET_LENGTH),
            W::LocalSet(CAPACITY),
            W::LocalGet(TARGET),
            W::Else,
            W::LocalGet(TARGET),
            W::LocalGet(CAPACITY),
            W::Call(linker.array_helper(ArrayHelper::NewLike)),
            W::End,
        ]);
    } else {
        code.extend([W::LocalGet(CAPACITY), W::I32Const(0), W::I32LtS]);
        throw_if(Builtin::NegativeArraySizeException, linker, code);
        code.extend([W::LocalGet(CAPACITY), W::ArrayNewDefault(object_array)]);
    }
    code.push(W::LocalSet(OUTPUT));
    iterator.create(0, ITERATOR_LOCAL, code);
    let array = Output {
        object_array,
        storage,
        new_like: typed.then(|| linker.array_helper(ArrayHelper::NewLike)),
        store_check: typed.then(|| linker.array_helper(ArrayHelper::Store)),
    };

    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    at_capacity(code);
    code.push(W::BrIf(1));
    iterator.has_next(ITERATOR_LOCAL, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    if typed {
        return_target_if_fits(storage, code);
    }
    array.resize(INDEX, INDEX, code);
    code.extend([W::LocalGet(OUTPUT), W::Return, W::End]);
    array.store_next(&iterator, code);
    code.extend([W::Br(0), W::End, W::End]);

    iterator.has_next(ITERATOR_LOCAL, code);
    code.push(W::If(BlockType::Empty));
    // The initial probe and the growth loop both call the iterator's hasNext.
    iterator.open_loop(ITERATOR_LOCAL, code);
    at_capacity(code);
    code.push(W::If(BlockType::Empty));
    grow(linker, code);
    array.resize(CAPACITY, INDEX, code);
    code.push(W::End);
    array.store_next(&iterator, code);
    code.extend([W::Br(0), W::End, W::End]);
    at_capacity(code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    array.resize(INDEX, INDEX, code);
    code.extend([W::End, W::End, W::LocalGet(OUTPUT)]);
    let mut locals = vec![
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
    ];
    if !typed {
        locals.insert(0, PAYLOAD);
    }
    Ok(locals)
}

struct Output {
    object_array: u32,
    storage: u32,
    new_like: Option<u32>,
    store_check: Option<u32>,
}

impl Output {
    fn resize(&self, length: u32, count: u32, code: &mut Vec<W<'static>>) {
        if let Some(new_like) = self.new_like {
            code.extend([W::LocalGet(OUTPUT), W::LocalGet(length), W::Call(new_like)]);
        } else {
            code.extend([W::LocalGet(length), W::ArrayNewDefault(self.object_array)]);
        }
        code.push(W::LocalSet(NEW));
        copy(self.storage, OUTPUT, NEW, count, code);
        code.extend([W::LocalGet(NEW), W::LocalSet(OUTPUT)]);
    }

    fn store_next(&self, iterator: &IteratorCalls, code: &mut Vec<W<'static>>) {
        code.extend([W::LocalGet(OUTPUT), cast(self.storage), W::LocalGet(INDEX)]);
        iterator.next(ITERATOR_LOCAL, code);
        if let Some(store_check) = self.store_check {
            code.extend([
                W::LocalTee(VALUE),
                W::LocalGet(OUTPUT),
                W::LocalGet(VALUE),
                W::Call(store_check),
            ]);
        }
        code.extend([
            W::ArraySet(self.storage),
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(INDEX),
        ]);
    }
}

fn at_capacity(code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(INDEX), W::LocalGet(CAPACITY), W::I32Eq]);
}

fn return_target_if_fits(storage: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(TARGET_LENGTH),
        W::LocalGet(INDEX),
        W::I32GeU,
        W::If(BlockType::Empty),
        W::LocalGet(TARGET),
        W::LocalGet(OUTPUT),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    copy(storage, OUTPUT, TARGET, INDEX, code);
    code.extend([
        W::End,
        W::LocalGet(TARGET_LENGTH),
        W::LocalGet(INDEX),
        W::I32GtU,
        W::If(BlockType::Empty),
        W::LocalGet(TARGET),
        cast(storage),
        W::LocalGet(INDEX),
        W::RefNull(NULL_REF),
        W::ArraySet(storage),
        W::End,
        W::LocalGet(TARGET),
        W::Return,
        W::End,
    ]);
}

fn copy(storage: u32, from: u32, to: u32, count: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(to),
        cast(storage),
        W::I32Const(0),
        W::LocalGet(from),
        cast(storage),
        W::I32Const(0),
        W::LocalGet(count),
        array_copy(storage),
    ]);
}

fn grow<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32ShrU,
        W::LocalGet(INDEX),
        W::I32Add,
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(CAPACITY),
        W::I32Const(SOFT_MAX),
        W::I32GtU,
        W::If(BlockType::Empty),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(CAPACITY),
        W::I32Const(0),
        W::I32LtS,
    ]);
    throw_if(Builtin::OutOfMemoryError, linker, code);
    code.extend([
        W::LocalGet(CAPACITY),
        W::I32Const(SOFT_MAX),
        W::I32GtU,
        W::If(BlockType::Result(ValType::I32)),
        if linker.classes.target_release() == 8 {
            W::I32Const(i32::MAX)
        } else {
            W::LocalGet(CAPACITY)
        },
        W::Else,
        W::I32Const(SOFT_MAX),
        W::End,
        W::LocalSet(CAPACITY),
        W::End,
    ]);
}

fn throw_if<R: Read + Seek>(
    exception: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    code.extend(exceptions::throw_new(linker.exception(exception)));
    code.push(W::End);
}
