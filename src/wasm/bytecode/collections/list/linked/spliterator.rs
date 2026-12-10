//! Linked list traversal follows nodes and snapshots only the ranges split off.

use crate::wasm::bytecode::{
    collections::spliterators::{BATCH_UNIT, MAX_BATCH, ORDERED, SIZED},
    documents::nonnull,
};

use super::*;

const OWNER: u32 = 0;
const CURRENT: u32 = 1;
const REMAINING: u32 = 2;
const EXPECTED: u32 = 3;
const BATCH: u32 = 4;
const SPLIT: &str = "()Ljava/util/Spliterator;";

pub(in crate::wasm::bytecode::collections) const FIELDS: &[ValType] =
    &[PAYLOAD, PAYLOAD, ValType::I32, ValType::I32, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create,
    Estimate,
    Split,
    Advance,
    Each,
    Characteristics,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (LinkedList, "spliterator", SPLIT) => Self::Create,
        (LinkedListSpliterator, "estimateSize", "()J") => Self::Estimate,
        (LinkedListSpliterator, "trySplit", SPLIT) => Self::Split,
        (LinkedListSpliterator, "tryAdvance", "(Ljava/util/function/Consumer;)Z") => Self::Advance,
        (LinkedListSpliterator, "forEachRemaining", EACH) => Self::Each,
        (LinkedListSpliterator, "characteristics", "()I") => Self::Characteristics,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        layout: Layout,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let cursor = Cursor { class, layout };
        match self {
            Self::Create => {
                let instance = linker.builtin_instance(Builtin::Collections(LinkedListSpliterator));
                code.extend([
                    W::LocalGet(0),
                    W::RefNull(NULL_REF),
                    W::I32Const(-1),
                    W::I32Const(0),
                    W::I32Const(0),
                    W::StructNew(instance),
                ]);
                Ok(Vec::new())
            }
            Self::Estimate => {
                cursor.bind(1, code);
                code.extend([W::LocalGet(1), W::I64ExtendI32S]);
                Ok(vec![ValType::I32])
            }
            Self::Split => split(cursor, linker, code),
            Self::Advance => advance(cursor, linker, code),
            Self::Each => each(cursor, linker, code),
            Self::Characteristics => {
                code.push(W::I32Const(ORDERED | SIZED));
                Ok(Vec::new())
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Cursor {
    class: u32,
    layout: Layout,
}

impl Cursor {
    fn owner_field(self, index: u32, code: &mut Vec<W<'static>>) {
        code.extend(get(self.class, OWNER, 0));
        code.extend([
            cast(self.layout.list),
            W::StructGet {
                struct_type_index: self.layout.list,
                field_index: index,
            },
        ]);
    }

    fn bind(self, remaining: u32, code: &mut Vec<W<'static>>) {
        code.extend(get(self.class, REMAINING, 0));
        code.extend([
            W::LocalTee(remaining),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        for (cursor_field, list_field) in [(EXPECTED, MOD_COUNT), (CURRENT, FIRST)] {
            code.extend([W::LocalGet(0), cast(self.class)]);
            self.owner_field(list_field, code);
            code.push(set(self.class, cursor_field));
        }
        code.extend([W::LocalGet(0), cast(self.class)]);
        self.owner_field(SIZE, code);
        code.extend([W::LocalTee(remaining), set(self.class, REMAINING), W::End]);
    }

    // Leaves a boolean on the stack and the current node in a local.
    fn has_nodes(self, remaining: u32, minimum: i32, node: u32, code: &mut Vec<W<'static>>) {
        code.extend([W::LocalGet(remaining), W::I32Const(minimum), W::I32GeS]);
        code.extend(get(self.class, CURRENT, 0));
        code.extend([W::LocalTee(node), W::RefIsNull, W::I32Eqz, W::I32And]);
    }

    fn check_version<R: Read + Seek>(self, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
        self.owner_field(MOD_COUNT, code);
        code.extend(get(self.class, EXPECTED, 0));
        code.extend([W::I32Ne, W::If(BlockType::Empty)]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ConcurrentModificationException),
        ));
        code.push(W::End);
    }
}

fn split<R: Read + Seek>(
    cursor: Cursor,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const COUNT: u32 = 1;
    const NODE: u32 = 2;
    const LIMIT: u32 = 3;
    const SNAPSHOT: u32 = 4;
    const WRITTEN: u32 = 5;
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let storage = arrays(linker)?;
    let split = linker.call(
        cursor.class,
        &MethodRef {
            class: Spliterators.name().into(),
            name: "spliterator".into(),
            descriptor: "([Ljava/lang/Object;III)Ljava/util/Spliterator;".into(),
        },
        false,
    )?;

    cursor.bind(COUNT, code);
    cursor.has_nodes(COUNT, 2, NODE, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    code.extend(get(cursor.class, BATCH, 0));
    code.extend([
        W::I32Const(BATCH_UNIT),
        W::I32Add,
        W::LocalTee(LIMIT),
        W::I32Const(MAX_BATCH),
        W::LocalGet(LIMIT),
        W::I32Const(MAX_BATCH),
        W::I32LtU,
        W::Select,
        W::LocalTee(LIMIT),
        W::LocalGet(COUNT),
        W::LocalGet(LIMIT),
        W::LocalGet(COUNT),
        W::I32LtU,
        W::Select,
        W::LocalTee(LIMIT),
        W::ArrayNewDefault(array),
        W::LocalSet(SNAPSHOT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(SNAPSHOT),
        cast(storage),
        W::LocalGet(WRITTEN),
    ]);
    code.extend(get(cursor.layout.node, ITEM, NODE));
    code.push(W::ArraySet(storage));
    code.extend(get(cursor.layout.node, NEXT, NODE));
    code.extend([
        W::LocalTee(NODE),
        W::RefIsNull,
        W::LocalGet(WRITTEN),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(WRITTEN),
        W::LocalGet(LIMIT),
        W::I32GeU,
        W::I32Or,
        W::BrIf(1),
        W::Br(0),
        W::End,
        W::End,
    ]);
    put(cursor.class, 0, CURRENT, W::LocalGet(NODE), code);
    put(cursor.class, 0, BATCH, W::LocalGet(WRITTEN), code);
    code.extend([
        W::LocalGet(0),
        cast(cursor.class),
        W::LocalGet(COUNT),
        W::LocalGet(WRITTEN),
        W::I32Sub,
        set(cursor.class, REMAINING),
        W::LocalGet(SNAPSHOT),
        W::I32Const(0),
        W::LocalGet(WRITTEN),
        W::I32Const(ORDERED),
        W::Call(split),
    ]);
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
    ])
}

fn advance<R: Read + Seek>(
    cursor: Cursor,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const COUNT: u32 = 2;
    const NODE: u32 = 3;
    let accept = consumer(linker)?;
    nonnull(1, linker, code);
    cursor.bind(COUNT, code);
    cursor.has_nodes(COUNT, 1, NODE, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(0),
        cast(cursor.class),
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Sub,
        set(cursor.class, REMAINING),
        W::LocalGet(1),
    ]);
    code.extend(get(cursor.layout.node, ITEM, NODE));
    code.extend([W::LocalGet(0), cast(cursor.class)]);
    code.extend(get(cursor.layout.node, NEXT, NODE));
    code.extend([set(cursor.class, CURRENT), W::Call(accept)]);
    cursor.check_version(linker, code);
    code.push(W::I32Const(1));
    Ok(vec![ValType::I32, PAYLOAD])
}

fn each<R: Read + Seek>(
    cursor: Cursor,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const COUNT: u32 = 2;
    const NODE: u32 = 3;
    let accept = consumer(linker)?;
    nonnull(1, linker, code);
    cursor.bind(COUNT, code);
    cursor.has_nodes(COUNT, 1, NODE, code);
    code.push(W::If(BlockType::Empty));
    // Publish exhaustion before invoking user code, including reentrant callbacks.
    put(cursor.class, 0, CURRENT, W::RefNull(NULL_REF), code);
    put(cursor.class, 0, REMAINING, W::I32Const(0), code);
    code.extend([W::Loop(BlockType::Empty), W::LocalGet(1)]);
    code.extend(get(cursor.layout.node, ITEM, NODE));
    code.extend(get(cursor.layout.node, NEXT, NODE));
    code.extend([
        W::LocalSet(NODE),
        W::Call(accept),
        W::LocalGet(NODE),
        W::RefIsNull,
        W::I32Eqz,
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(COUNT),
        W::I32Eqz,
        W::I32Eqz,
        W::I32And,
        W::BrIf(0),
        W::End,
        W::End,
    ]);
    cursor.check_version(linker, code);
    Ok(vec![ValType::I32, PAYLOAD])
}
