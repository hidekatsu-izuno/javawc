//! The array generator runs before traversal for fixed sizes and after it otherwise.

use super::*;
use crate::wasm::bytecode::{arrays::Helper as ArrayHelper, concat, instant::static_call};

const SIZE: u32 = 2;
const OUTPUT: u32 = 3;
const CAPACITY: u32 = 4;
const INDEX: u32 = 5;
const ELEMENT: u32 = 6;
const LIST: u32 = 7;
const DETAIL: u32 = 8;
const MAX_ARRAY_SIZE: i64 = i32::MAX as i64 - 8;

pub(super) fn emit<R: Read + Seek>(
    traversal: &Traversal,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let storage = linker
        .classes
        .reference_array()
        .context("reference array storage")?;
    let exact = linker.stream_helper(Helper::ExactSize);
    let generator = call(
        "java/util/function/IntFunction",
        "apply",
        "(I)Ljava/lang/Object;",
        linker,
    )?;
    let state = Builtin::IllegalStateException;
    let format_number = static_call(
        traversal.stream,
        Builtin::String,
        "valueOf",
        "(J)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::Call(exact),
        W::LocalTee(SIZE),
        W::I64Const(MAX_ARRAY_SIZE),
        W::I64LtU,
        W::If(BlockType::Empty),
    ]);
    allocate(array, generator, linker, code);
    // The source can report a different size after the generator runs.
    code.extend([W::LocalGet(0), W::Call(exact), W::LocalSet(SIZE)]);
    prepare_source(traversal.stream, true, linker, code)?;
    capacity(storage, linker, code);
    code.extend([
        W::LocalGet(SIZE),
        W::LocalGet(CAPACITY),
        W::I64ExtendI32U,
        W::I64Ne,
        W::If(BlockType::Empty),
        W::Call(concat::word("Begin size ", linker)),
        W::LocalGet(SIZE),
        W::Call(format_number),
        W::Call(concat::word(" is not equal to fixed size ", linker)),
        W::LocalGet(CAPACITY),
        W::I64ExtendI32U,
        W::Call(format_number),
        W::Call(linker.concatenate_strings(4)),
    ]);
    fail(state, linker, code);
    code.push(W::End);
    let fixed_store = store_element(storage, true, linker)?;
    traversal.each(code, |code| {
        code.extend([
            W::LocalGet(INDEX),
            W::LocalGet(CAPACITY),
            W::I32GeU,
            W::If(BlockType::Empty),
            W::Call(concat::word("Accept exceeded fixed size of ", linker)),
            W::LocalGet(CAPACITY),
            W::I64ExtendI32U,
            W::Call(format_number),
            W::Call(linker.concatenate_strings(2)),
        ]);
        fail(state, linker, code);
        code.push(W::End);
        traversal.element(code);
        code.extend(fixed_store.iter().cloned());
    });
    code.extend([
        W::LocalGet(INDEX),
        W::LocalGet(CAPACITY),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::Call(concat::word("End size ", linker)),
        W::LocalGet(INDEX),
        W::I64ExtendI32U,
        W::Call(format_number),
        W::Call(concat::word(" is less than fixed size ", linker)),
        W::LocalGet(CAPACITY),
        W::I64ExtendI32U,
        W::Call(format_number),
        W::Call(linker.concatenate_strings(4)),
    ]);
    fail(state, linker, code);
    code.extend([W::End, W::LocalGet(OUTPUT), W::Return, W::End]);

    prepare_source(traversal.stream, false, linker, code)?;
    let direct = collect_list(traversal, LIST, DETAIL + 1, linker, code)?;
    let size = call("java/util/ArrayList", "size", "()I", linker)?;
    let get = call(
        "java/util/ArrayList",
        "get",
        "(I)Ljava/lang/Object;",
        linker,
    )?;
    code.extend([
        W::LocalGet(LIST),
        W::Call(size),
        W::I64ExtendI32U,
        W::LocalSet(SIZE),
    ]);
    allocate(array, generator, linker, code);
    capacity(storage, linker, code);
    code.extend([
        W::LocalGet(CAPACITY),
        W::I64ExtendI32U,
        W::LocalGet(SIZE),
        W::I64LtU,
        W::If(BlockType::Empty),
        W::Call(concat::word("does not fit", linker)),
    ]);
    fail(Builtin::IndexOutOfBoundsException, linker, code);
    code.extend([
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::I64ExtendI32U,
        W::LocalGet(SIZE),
        W::I64GeU,
        W::BrIf(1),
        W::LocalGet(LIST),
        W::LocalGet(INDEX),
        W::Call(get),
    ]);
    code.extend(store_element(storage, false, linker)?);
    code.extend([W::Br(0), W::End, W::End, W::LocalGet(OUTPUT)]);
    let mut locals = vec![
        ValType::I64,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ];
    locals.extend(direct);
    Ok(locals)
}

fn allocate<R: Read + Seek>(
    array: u32,
    generator: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(SIZE),
        W::I32WrapI64,
        W::Call(generator),
    ]);
    linker.checked_cast(array, OUTPUT, code);
    code.push(W::LocalSet(OUTPUT));
}

fn capacity<R: Read + Seek>(storage: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    nonnull(OUTPUT, linker, code);
    code.extend([
        W::LocalGet(OUTPUT),
        cast(storage),
        W::ArrayLen,
        W::LocalSet(CAPACITY),
    ]);
}

fn prepare_source<R: Read + Seek>(
    stream: u32,
    fixed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(0),
        W::LocalSet(LIST),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    code.extend(field(stream, LIST, pipeline::KIND));
    if fixed {
        // A blocking sort finishes collecting before the downstream builder begins.
        // HasNext retains the first sorted element for the ordinary traversal.
        code.push(W::LocalSet(CAPACITY));
        pipeline::any_stage(
            CAPACITY,
            &[
                Stage::Sort,
                Stage::SortNatural,
                Stage::IntSort,
                Stage::LongSort,
                Stage::DoubleSort,
            ],
            code,
        );
        code.extend([
            W::LocalGet(LIST),
            W::Call(linker.stream_helper(Helper::HasNext)),
        ]);
    } else {
        // Even if the output size is unknown, the source is queried before traversal.
        let exact = call(
            "java/util/Spliterator",
            "getExactSizeIfKnown",
            "()J",
            linker,
        )?;
        code.extend([
            W::I32Const(Stage::ReferenceSpliterator as i32),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        spliterator::reference_source(stream, LIST, linker, code);
        code.push(W::Call(exact));
    }
    code.extend([W::Drop, W::Br(2), W::End]);
    code.extend(field(stream, LIST, pipeline::PARENT));
    code.extend([
        W::LocalTee(LIST),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn store_element<R: Read + Seek>(
    storage: u32,
    fixed: bool,
    linker: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    let mut code = vec![
        W::LocalSet(ELEMENT),
        W::LocalGet(OUTPUT),
        W::LocalGet(ELEMENT),
    ];
    if !fixed && linker.classes.target_release() == 8 {
        code.push(W::Call(linker.array_helper(ArrayHelper::Store)));
    } else {
        let class_of = linker.object_class_function();
        let name = call("java/lang/Class", "getName", "()Ljava/lang/String;", linker)?;
        code.extend([
            W::Call(linker.array_helper(ArrayHelper::StoreFits)),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        if fixed {
            code.extend([W::LocalGet(ELEMENT), W::Call(class_of), W::Call(name)]);
        } else {
            let component = call(
                "java/lang/Class",
                "getComponentType",
                "()Ljava/lang/Class;",
                linker,
            )?;
            let reason = concat::word(
                "arraycopy: element type mismatch: can not cast one of the elements of java.lang.Object[] to the type of the destination array, ",
                linker,
            );
            code.extend([
                W::Call(reason),
                W::LocalGet(OUTPUT),
                W::Call(class_of),
                W::Call(component),
                W::Call(name),
                W::Call(linker.concatenate_strings(2)),
            ]);
        }
        fail(Builtin::ArrayStoreException, linker, &mut code);
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(OUTPUT),
        cast(storage),
        W::LocalGet(INDEX),
        W::LocalGet(ELEMENT),
        W::ArraySet(storage),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
    ]);
    Ok(code)
}

fn fail<R: Read + Seek>(kind: Builtin, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::LocalSet(DETAIL));
    exceptions::throw_new_with_message(linker.exception(kind), W::LocalGet(DETAIL), code);
}
