//! Late-binding snapshots for PriorityBlockingQueue traversal.

use super::*;
use crate::wasm::bytecode::{documents::nonnull, link::NULL_REF, sam};

pub(in crate::wasm::bytecode::concurrent) const FIELDS: &[ValType] =
    &[PAYLOAD, PAYLOAD, ValType::I32, ValType::I32];

const OWNER: u32 = 0;
const STORAGE: u32 = 1;
const POSITION: u32 = 2;
const LIMIT: u32 = 3;

pub(super) const SPLIT: &str = "()Ljava/util/Spliterator;";
pub(super) const COVARIANT_SPLIT: &str =
    "()Ljava/util/concurrent/PriorityBlockingQueue$PBQSpliterator;";
pub(super) const ADVANCE: &str = "(Ljava/util/function/Consumer;)Z";
pub(super) const EACH: &str = "(Ljava/util/function/Consumer;)V";
const SPLITERATOR: Builtin = Builtin::Concurrent(Class::PriorityBlockingSpliterator);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::concurrent) enum Method {
    Create,
    Split,
    Estimate,
    Characteristics,
    Advance(bool),
}

pub(super) fn emit<R: Read + Seek>(
    operation: Method,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match operation {
        Method::Create => {
            code.extend([
                W::LocalGet(0),
                W::RefNull(NULL_REF),
                W::I32Const(0),
                W::I32Const(0),
                W::StructNew(linker.builtin_instance(SPLITERATOR)),
            ]);
            return Ok(vec![]);
        }
        Method::Characteristics => {
            code.push(W::I32Const(0x0100 | 0x0040 | 0x4000)); // NONNULL | SIZED | SUBSIZED
            return Ok(vec![]);
        }
        Method::Advance(_) => nonnull(1, linker, code),
        _ => {}
    }

    let first = if matches!(operation, Method::Advance(_)) {
        2
    } else {
        1
    };
    let (snapshot, index, fence) = (first, first + 1, first + 2);
    let array = reference_array(linker)?;
    field(class, STORAGE, 0, code);
    code.extend([W::LocalTee(snapshot), W::RefIsNull, W::If(BlockType::Empty)]);
    field(class, OWNER, 0, code);
    code.extend([
        W::Call(virtual_call(QUEUE, "toArray", ARRAY_RESULT, linker)?),
        W::LocalSet(snapshot),
    ]);
    nonnull(snapshot, linker, code);
    put(class, STORAGE, [W::LocalGet(snapshot)], code);
    put(
        class,
        LIMIT,
        [W::LocalGet(snapshot), cast(array), W::ArrayLen],
        code,
    );
    code.push(W::End);

    field(class, POSITION, 0, code);
    code.push(W::LocalSet(index));
    field(class, LIMIT, 0, code);
    code.push(W::LocalSet(fence));
    match operation {
        Method::Estimate => code.extend([
            W::LocalGet(fence),
            W::LocalGet(index),
            W::I32Sub,
            W::I64ExtendI32S,
        ]),
        Method::Split => {
            code.extend([
                W::LocalGet(index),
                W::LocalGet(fence),
                W::I32Add,
                W::I32Const(1),
                W::I32ShrU,
                W::LocalTee(fence),
                W::LocalGet(index),
                W::I32LeS,
                W::If(BlockType::Empty),
                W::RefNull(NULL_REF),
                W::Return,
                W::End,
            ]);
            put(class, POSITION, [W::LocalGet(fence)], code);
            field(class, OWNER, 0, code);
            code.extend([
                W::LocalGet(snapshot),
                W::LocalGet(index),
                W::LocalGet(fence),
                W::StructNew(linker.builtin_instance(SPLITERATOR)),
            ]);
        }
        Method::Advance(all) => {
            code.extend([
                W::LocalGet(index),
                W::LocalGet(fence),
                W::I32GeU,
                W::If(BlockType::Empty),
            ]);
            if !all {
                code.push(W::I32Const(0));
            }
            code.extend([W::Return, W::End]);

            if all {
                put(class, POSITION, [W::LocalGet(fence)], code);
                consume(array, snapshot, index, fence, linker, code)?;
            } else {
                put(
                    class,
                    POSITION,
                    [W::LocalGet(index), W::I32Const(1), W::I32Add],
                    code,
                );
                accept(array, snapshot, index, linker, code)?;
                code.push(W::I32Const(1));
            }
        }
        Method::Create | Method::Characteristics => unreachable!(),
    }
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32])
}

pub(super) fn iterator_remaining<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (snapshot, index, fence) = (2, 3, 4);
    let array = reference_array(linker)?;
    nonnull(1, linker, code);
    field(class, ARRAY, 0, code);
    code.push(W::LocalSet(snapshot));
    nonnull(snapshot, linker, code);
    field(class, CURSOR, 0, code);
    code.extend([
        W::LocalTee(index),
        W::LocalGet(snapshot),
        cast(array),
        W::ArrayLen,
        W::LocalTee(fence),
        W::I32GeU,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    put(class, LAST, [W::I32Const(-1)], code);
    put(class, CURSOR, [W::LocalGet(fence)], code);
    consume(array, snapshot, index, fence, linker, code)?;
    put(
        class,
        LAST,
        [W::LocalGet(fence), W::I32Const(1), W::I32Sub],
        code,
    );
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32])
}

fn consume<R: Read + Seek>(
    array: u32,
    snapshot: u32,
    index: u32,
    fence: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Loop(BlockType::Empty));
    accept(array, snapshot, index, linker, code)?;
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(index),
        W::LocalGet(fence),
        W::I32LtU,
        W::BrIf(0),
        W::End,
    ]);
    Ok(())
}

fn accept<R: Read + Seek>(
    array: u32,
    snapshot: u32,
    index: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(1),
        W::LocalGet(snapshot),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::Call(virtual_call(
            Builtin::Sam(sam::CONSUMER),
            "accept",
            IGNORE,
            linker,
        )?),
    ]);
    Ok(())
}

pub(super) fn reference_array<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    linker.classes.load("[Ljava/lang/Object;")?;
    Ok(linker
        .classes
        .reference_array()
        .expect("Object array storage"))
}

fn put(
    class: u32,
    member: u32,
    value: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(0), cast(class)]);
    code.extend(value);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: member,
    });
}
