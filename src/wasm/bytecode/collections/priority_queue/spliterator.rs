use crate::{
    java::classfile::{BRIDGE, FINAL, SYNTHETIC},
    wasm::bytecode::sam::CONSUMER,
};

use super::*;

const OWNER: u32 = 0;
const INDEX: u32 = 1;
const FENCE: u32 = 2;
const EXPECTED: u32 = 3;
const SPLIT: &str = "()Ljava/util/Spliterator;";
const CONCRETE_SPLIT: &str = "()Ljava/util/PriorityQueue$PriorityQueueSpliterator;";
const FLAGS: i32 = 0x40 | 0x100 | 0x4000; // SIZED, NONNULL, SUBSIZED

pub(in crate::wasm::bytecode::collections) const FIELDS: &[ValType] =
    &[PAYLOAD, ValType::I32, ValType::I32, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create,
    Advance,
    Each,
    Estimate,
    Split(bool),
    Characteristics,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (PriorityQueue, "spliterator", SPLIT) => Self::Create,
        (PriorityQueueSpliterator, "tryAdvance", "(Ljava/util/function/Consumer;)Z") => Self::Advance,
        (PriorityQueueSpliterator, "forEachRemaining", "(Ljava/util/function/Consumer;)V") => Self::Each,
        (PriorityQueueSpliterator, "estimateSize", "()J") => Self::Estimate,
        (PriorityQueueSpliterator, "trySplit", SPLIT | CONCRETE_SPLIT) => Self::Split(descriptor == SPLIT),
        (PriorityQueueSpliterator, "characteristics", "()I") => Self::Characteristics,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Create => PUBLIC | FINAL,
            Self::Split(true) => PUBLIC | BRIDGE | SYNTHETIC,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        layout: Layout,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let cursor = Cursor { layout, class };
        let locals = match self {
            Self::Create => {
                let class = linker.builtin_instance(Builtin::Collections(PriorityQueueSpliterator));
                code.extend([
                    W::LocalGet(0),
                    W::I32Const(0),
                    W::I32Const(-1),
                    W::I32Const(0),
                    W::StructNew(class),
                ]);
                Vec::new()
            }
            Self::Advance => advance(cursor, linker, code)?,
            Self::Each => each(cursor, linker, code)?,
            Self::Estimate => {
                cursor.bind(1, code);
                code.push(W::LocalGet(1));
                read(class, INDEX, 0, code);
                code.extend([W::I32Sub, W::I64ExtendI32S]);
                vec![ValType::I32]
            }
            Self::Split(_) => split(cursor, code),
            Self::Characteristics => {
                code.push(W::I32Const(FLAGS));
                Vec::new()
            }
        };
        Ok(locals)
    }
}

#[derive(Clone, Copy)]
struct Cursor {
    layout: Layout,
    class: u32,
}

impl Cursor {
    fn queue_field(self, field: u32, code: &mut Vec<W<'static>>) {
        read(self.class, OWNER, 0, code);
        code.extend([
            cast(self.layout.queue),
            W::StructGet {
                struct_type_index: self.layout.queue,
                field_index: field,
            },
        ]);
    }

    fn read_limit(self, fence: u32, code: &mut Vec<W<'static>>) {
        read(self.class, FENCE, 0, code);
        code.extend([
            W::LocalTee(fence),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
    }

    fn bind(self, fence: u32, code: &mut Vec<W<'static>>) {
        self.read_limit(fence, code);
        receiver(self.class, 0, code);
        self.queue_field(MOD_COUNT, code);
        code.push(set(self.class, EXPECTED));
        receiver(self.class, 0, code);
        self.queue_field(SIZE, code);
        code.extend([W::LocalTee(fence), set(self.class, FENCE), W::End]);
    }

    fn changed(self, expected_local: Option<u32>, code: &mut Vec<W<'static>>) {
        self.queue_field(MOD_COUNT, code);
        if let Some(local) = expected_local {
            code.push(W::LocalGet(local));
        } else {
            read(self.class, EXPECTED, 0, code);
        }
        code.push(W::I32Ne);
    }
}

fn split(cursor: Cursor, code: &mut Vec<W<'static>>) -> Vec<ValType> {
    const HIGH: u32 = 1;
    const LOW: u32 = 2;
    const MID: u32 = 3;
    let class = cursor.class;
    cursor.bind(HIGH, code);
    read(class, INDEX, 0, code);
    code.extend([
        W::LocalTee(LOW),
        W::LocalGet(HIGH),
        W::I32Add,
        W::I32Const(1),
        W::I32ShrU,
        W::LocalTee(MID),
        W::LocalGet(LOW),
        W::I32LeU,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
    ]);
    put(class, INDEX, 0, W::LocalGet(MID), code);
    read(class, OWNER, 0, code);
    code.extend([W::LocalGet(LOW), W::LocalGet(MID)]);
    read(class, EXPECTED, 0, code);
    code.extend([W::StructNew(class), W::End]);
    vec![ValType::I32; 3]
}

fn advance<R: Read + Seek>(
    cursor: Cursor,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const HIGH: u32 = 2;
    const POSITION: u32 = 3;
    const VALUE: u32 = 4;
    let consumer = virtual_call(
        Builtin::Sam(CONSUMER),
        CONSUMER.method,
        CONSUMER.descriptor,
        linker,
    )?;
    let legacy = linker.classes.target_release() == 8;
    nonnull(1, linker, code);
    cursor.bind(HIGH, code);
    read(cursor.class, INDEX, 0, code);
    code.extend([
        W::LocalTee(POSITION),
        W::LocalGet(HIGH),
        W::I32GeU,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    increment(cursor.class, INDEX, 0, code);
    cursor.queue_field(ELEMENTS, code);
    code.extend([
        cast(cursor.layout.array),
        W::LocalGet(POSITION),
        W::ArrayGet(cursor.layout.array),
        W::LocalTee(VALUE),
        W::RefIsNull,
    ]);
    if !legacy {
        cursor.changed(None, code);
        code.push(W::I32Or);
    }
    throw_if_changed(linker, code);
    code.extend([W::LocalGet(1), W::LocalGet(VALUE), W::Call(consumer)]);
    // Java 8 checks the queue generation after the consumer runs.
    if legacy {
        cursor.changed(None, code);
        throw_if_changed(linker, code);
    }
    code.push(W::I32Const(1));
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD])
}

fn each<R: Read + Seek>(
    cursor: Cursor,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const HIGH: u32 = 2;
    const POSITION: u32 = 3;
    const VERSION: u32 = 4;
    const STORAGE: u32 = 5;
    const VALUE: u32 = 6;
    let consumer = virtual_call(
        Builtin::Sam(CONSUMER),
        CONSUMER.method,
        CONSUMER.descriptor,
        linker,
    )?;
    let legacy = linker.classes.target_release() == 8;
    nonnull(1, linker, code);
    if legacy {
        // Java 8 snapshots an unbound range for bulk traversal.
        cursor.read_limit(HIGH, code);
        cursor.queue_field(SIZE, code);
        code.push(W::LocalSet(HIGH));
        cursor.queue_field(MOD_COUNT, code);
        code.extend([W::LocalSet(VERSION), W::Else]);
        read(cursor.class, EXPECTED, 0, code);
        code.extend([W::LocalSet(VERSION), W::End]);
    } else {
        cursor.bind(HIGH, code);
    }
    cursor.queue_field(ELEMENTS, code);
    code.push(W::LocalSet(STORAGE));
    read(cursor.class, INDEX, 0, code);
    code.push(W::LocalSet(POSITION));
    put(cursor.class, INDEX, 0, W::LocalGet(HIGH), code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(POSITION),
        W::LocalGet(HIGH),
        W::I32GeU,
        W::BrIf(1),
    ]);
    element(cursor.layout.array, STORAGE, POSITION, code);
    code.extend([W::LocalTee(VALUE), W::RefIsNull]);
    if legacy {
        throw_if_changed(linker, code);
    } else {
        code.push(W::BrIf(1));
    }
    code.extend([
        W::LocalGet(1),
        W::LocalGet(VALUE),
        W::Call(consumer),
        W::LocalGet(POSITION),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(POSITION),
        W::Br(0),
        W::End,
        W::End,
    ]);
    cursor.changed(legacy.then_some(VERSION), code);
    throw_if_changed(linker, code);
    Ok(vec![
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn throw_if_changed<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    throw(Builtin::ConcurrentModificationException, linker, code);
    code.push(W::End);
}
