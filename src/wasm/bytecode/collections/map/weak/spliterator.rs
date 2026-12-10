//! Spliterators over live WeakHashMap buckets.

use super::*;

pub(in crate::wasm::bytecode::collections) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
];

const MAP_REF: u32 = 0;
const CURRENT: u32 = 1;
const INDEX: u32 = 2;
const FENCE: u32 = 3;
const ESTIMATE: u32 = 4;
const EXPECTED: u32 = 5;
const MAP_CLASS: Builtin = Builtin::Collections(WeakHashMap);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create(Projection),
    Split(bool),
    Estimate,
    Characteristics(Projection),
    Walk(Projection, bool),
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let locals = match self {
            Self::Create(project) => {
                let concrete = match project {
                    Projection::Key => WeakKeySpliterator,
                    Projection::Value => WeakValueSpliterator,
                    Projection::Entry => WeakEntrySpliterator,
                };
                read(class, view::OWNER, 0, code);
                code.extend([
                    W::RefNull(NULL_REF),
                    W::I32Const(0),
                    W::I32Const(-1),
                    W::I32Const(0),
                    W::I32Const(0),
                    W::StructNew(linker.builtin_instance(Builtin::Collections(concrete))),
                ]);
                vec![]
            }
            Self::Characteristics(project) => {
                code.push(W::I32Const(i32::from(project != Projection::Value))); // DISTINCT
                vec![]
            }
            Self::Estimate | Self::Split(_) => {
                let map = linker.classes.load_builtin(MAP_CLASS);
                let array = nodes(linker)?;
                read(class, MAP_REF, 0, code);
                code.push(W::LocalSet(1));
                bind(class, map, array, 1, None, linker, code)?;
                if matches!(self, Self::Estimate) {
                    read(class, ESTIMATE, 0, code);
                    code.push(W::I64ExtendI32S);
                    vec![PAYLOAD]
                } else {
                    split(class, code);
                    vec![PAYLOAD, ValType::I32, ValType::I32, ValType::I32]
                }
            }
            Self::Walk(project, all) => walk(class, project, all, linker, code)?,
        };
        Ok(locals)
    }
}

fn bind<R: Read + Seek>(
    class: u32,
    map: u32,
    array: u32,
    owner: u32,
    bulk_table: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    read(class, FENCE, 0, code);
    code.extend([W::I32Const(0), W::I32LtS, W::If(BlockType::Empty)]);
    if bulk_table.is_none() {
        receiver(class, 0, code);
        code.extend([
            W::LocalGet(owner),
            W::Call(virtual_call(MAP_CLASS, "size", "()I", linker)?),
            set(class, ESTIMATE),
        ]);
    }
    receiver(class, 0, code);
    read(map, MOD_COUNT, owner, code);
    code.push(set(class, EXPECTED));
    receiver(class, 0, code);
    if let Some(table) = bulk_table {
        code.push(W::LocalGet(table));
    } else {
        read(map, TABLE, owner, code);
    }
    code.extend([cast(array), W::ArrayLen, set(class, FENCE), W::End]);
    Ok(())
}

fn split(class: u32, code: &mut Vec<W<'static>>) {
    let (start, midpoint, estimate) = (2, 3, 4);
    read(class, INDEX, 0, code);
    code.push(W::LocalTee(start));
    read(class, FENCE, 0, code);
    code.extend([
        W::I32Add,
        W::I32Const(1),
        W::I32ShrU,
        W::LocalTee(midpoint),
        W::LocalGet(start),
        W::I32LeU,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    store(class, INDEX, W::LocalGet(midpoint), code);
    receiver(class, 0, code);
    read(class, ESTIMATE, 0, code);
    code.extend([
        W::I32Const(1),
        W::I32ShrU,
        W::LocalTee(estimate),
        set(class, ESTIMATE),
    ]);
    read(class, MAP_REF, 0, code);
    code.extend([
        W::RefNull(NULL_REF),
        W::LocalGet(start),
        W::LocalGet(midpoint),
        W::LocalGet(estimate),
    ]);
    read(class, EXPECTED, 0, code);
    code.push(W::StructNew(class));
}

fn walk<R: Read + Seek>(
    class: u32,
    project: Projection,
    all: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (owner, table, next, entry, key, index, fence) = (2, 3, 4, 5, 6, 7, 8);
    let map = linker.classes.load_builtin(MAP_CLASS);
    let weak_entry = linker.classes.load_builtin(Builtin::Collections(WeakEntry));
    let array = nodes(linker)?;
    nonnull(1, linker, code);
    read(class, MAP_REF, 0, code);
    code.push(W::LocalSet(owner));
    read(map, TABLE, owner, code);
    code.push(W::LocalSet(table));
    bind(class, map, array, owner, all.then_some(table), linker, code)?;
    read(class, INDEX, 0, code);
    code.push(W::LocalSet(index));
    read(class, FENCE, 0, code);
    code.extend([
        W::LocalTee(fence),
        W::LocalGet(table),
        cast(array),
        W::ArrayLen,
        W::I32LeU,
        W::If(BlockType::Empty),
    ]);
    read(class, CURRENT, 0, code);
    code.push(W::LocalSet(next));
    if all {
        store(class, INDEX, W::LocalGet(fence), code);
        store(class, CURRENT, W::RefNull(NULL_REF), code);
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(next),
        W::LocalTee(entry),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(fence),
        W::I32GeU,
        W::BrIf(2),
        W::LocalGet(table),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::LocalSet(next),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
    ]);
    if !all {
        store(class, INDEX, W::LocalGet(index), code);
        store(class, CURRENT, W::LocalGet(next), code);
    }
    code.extend([W::Br(1), W::End]);
    read(weak_entry, NEXT_ENTRY, entry, code);
    code.push(W::LocalSet(next));
    if !all {
        store(class, CURRENT, W::LocalGet(next), code);
    }
    references::referent(weak_entry, entry, linker, code);
    code.extend([W::LocalTee(key), W::RefIsNull]);
    read(weak_entry, NULL_KEY, entry, code);
    code.extend([W::I32Eqz, W::I32And, W::BrIf(0), W::LocalGet(1)]);
    match project {
        Projection::Key => code.push(W::LocalGet(key)),
        Projection::Value => read(weak_entry, VALUE, entry, code),
        Projection::Entry => {
            code.push(W::LocalGet(key));
            read(weak_entry, VALUE, entry, code);
            code.push(W::StructNew(
                linker.builtin_instance(Builtin::Collections(SimpleImmutableEntry)),
            ));
        }
    }
    code.push(W::Call(virtual_call(
        Builtin::Sam(crate::wasm::bytecode::sam::CONSUMER),
        "accept",
        "(Ljava/lang/Object;)V",
        linker,
    )?));
    if !all {
        check_version(class, map, owner, linker, code);
        code.extend([W::I32Const(1), W::Return]);
    }
    code.extend([W::Br(0), W::End, W::End, W::End]);
    if all {
        check_version(class, map, owner, linker, code);
    } else {
        code.push(W::I32Const(0));
    }
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
    ])
}

fn store(class: u32, member: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    receiver(class, 0, code);
    code.extend([value, set(class, member)]);
}

fn check_version<R: Read + Seek>(
    class: u32,
    map: u32,
    owner: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    read(map, MOD_COUNT, owner, code);
    read(class, EXPECTED, 0, code);
    code.extend([W::I32Ne, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ConcurrentModificationException),
    ));
    code.push(W::End);
}
