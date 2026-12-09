//! Bidirectional linked-list cursors and fail-fast structural checks.

use super::*;
use crate::wasm::bytecode::documents::nonnull;

const OWNER: u32 = 0;
const RETURNED: u32 = 1;
const CURSOR: u32 = 2;
const INDEX: u32 = 3;
const EXPECTED: u32 = 4;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Traversal {
    Has(bool),
    Index(bool),
    Read(bool),
    Remove,
    Set,
    Add,
    ForEach,
}

pub(super) fn create<R: Read + Seek>(
    layout: Layout,
    index: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let iterator = linker.builtin_instance(Builtin::Collections(LinkedListIterator));
    code.extend([W::LocalGet(0), W::RefNull(NULL_REF)]);
    successor(layout, index.clone(), linker, code);
    code.push(index);
    code.extend(get(layout.list, MOD_COUNT, 0));
    code.push(W::StructNew(iterator));
}

impl Traversal {
    pub(super) fn emit<R: Read + Seek>(
        self,
        layout: Layout,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let locals = match self {
            Self::Has(previous) => {
                has(layout, class, previous, code);
                Vec::new()
            }
            Self::Index(previous) => {
                code.extend(get(class, INDEX, 0));
                if previous {
                    code.extend([W::I32Const(1), W::I32Sub]);
                }
                Vec::new()
            }
            Self::Read(previous) => read(layout, class, previous, linker, code),
            Self::Remove => remove(layout, class, linker, code),
            Self::Set => {
                require_returned(class, linker, code);
                check_version(layout, class, linker, code);
                code.extend(get(class, RETURNED, 0));
                code.extend([cast(layout.node), W::LocalGet(1), set(layout.node, ITEM)]);
                Vec::new()
            }
            Self::Add => {
                check_version(layout, class, linker, code);
                put(class, 0, RETURNED, W::RefNull(NULL_REF), code);
                code.extend(get(class, OWNER, 0));
                code.push(W::LocalGet(1));
                code.extend(get(class, CURSOR, 0));
                code.push(W::Call(helper(Operation::Link, linker)));
                increment(class, INDEX, 0, code);
                increment(class, EXPECTED, 0, code);
                Vec::new()
            }
            Self::ForEach => for_each(layout, class, linker, code)?,
        };
        Ok(locals)
    }
}

fn from_owner(layout: Layout, class: u32, field_index: u32, code: &mut Vec<W<'static>>) {
    code.extend(get(class, OWNER, 0));
    code.extend([
        cast(layout.list),
        W::StructGet {
            struct_type_index: layout.list,
            field_index,
        },
    ]);
}

fn has(layout: Layout, class: u32, previous: bool, code: &mut Vec<W<'static>>) {
    code.extend(get(class, INDEX, 0));
    if previous {
        code.extend([W::I32Const(0), W::I32GtS]);
    } else {
        from_owner(layout, class, SIZE, code);
        code.push(W::I32LtS);
    }
}

fn unchanged(layout: Layout, class: u32, code: &mut Vec<W<'static>>) {
    from_owner(layout, class, MOD_COUNT, code);
    code.extend(get(class, EXPECTED, 0));
    code.push(W::I32Eq);
}

fn check_version<R: Read + Seek>(
    layout: Layout,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    unchanged(layout, class, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ConcurrentModificationException),
    ));
    code.push(W::End);
}

fn require_returned<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(get(class, RETURNED, 0));
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalStateException),
    ));
    code.push(W::End);
}

fn read<R: Read + Seek>(
    layout: Layout,
    class: u32,
    previous: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const ITEM_NODE: u32 = 1;
    check_version(layout, class, linker, code);
    has(layout, class, previous, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NoSuchElementException),
    ));
    code.push(W::End);
    code.extend(get(class, CURSOR, 0));
    if previous {
        code.extend([
            W::LocalTee(ITEM_NODE),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        from_owner(layout, class, LAST, code);
        code.push(W::Else);
        code.extend(get(layout.node, PREVIOUS, ITEM_NODE));
        code.push(W::End);
    }
    code.push(W::LocalSet(ITEM_NODE));
    finish_step(layout, class, ITEM_NODE, previous, code);
    code.extend(get(layout.node, ITEM, ITEM_NODE));
    vec![PAYLOAD]
}

fn finish_step(layout: Layout, class: u32, node: u32, previous: bool, code: &mut Vec<W<'static>>) {
    put(class, 0, RETURNED, W::LocalGet(node), code);
    code.extend([W::LocalGet(0), cast(class)]);
    if previous {
        code.push(W::LocalGet(node));
    } else {
        code.extend(get(layout.node, NEXT, node));
    }
    code.push(set(class, CURSOR));
    if previous {
        decrement_index(class, code);
    } else {
        increment(class, INDEX, 0, code);
    }
}

fn decrement_index(class: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), cast(class)]);
    code.extend(get(class, INDEX, 0));
    code.extend([W::I32Const(1), W::I32Sub, set(class, INDEX)]);
}

fn remove<R: Read + Seek>(
    layout: Layout,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const LAST_RETURNED: u32 = 1;
    const SUCCESSOR: u32 = 2;
    check_version(layout, class, linker, code);
    require_returned(class, linker, code);
    code.extend(get(class, RETURNED, 0));
    code.push(W::LocalSet(LAST_RETURNED));
    code.extend(get(layout.node, NEXT, LAST_RETURNED));
    code.push(W::LocalSet(SUCCESSOR));
    code.extend(get(class, OWNER, 0));
    code.extend([
        W::LocalGet(LAST_RETURNED),
        W::Call(helper(Operation::Unlink, linker)),
        W::Drop,
    ]);
    code.extend(get(class, CURSOR, 0));
    code.extend([
        W::LocalGet(LAST_RETURNED),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    put(class, 0, CURSOR, W::LocalGet(SUCCESSOR), code);
    code.push(W::Else);
    decrement_index(class, code);
    code.push(W::End);
    put(class, 0, RETURNED, W::RefNull(NULL_REF), code);
    increment(class, EXPECTED, 0, code);
    vec![PAYLOAD; 2]
}

fn for_each<R: Read + Seek>(
    layout: Layout,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const NODE: u32 = 2;
    nonnull(1, linker, code);
    let accept = consumer(linker)?;
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    unchanged(layout, class, code);
    code.extend([W::I32Eqz, W::BrIf(1)]);
    has(layout, class, false, code);
    code.extend([W::I32Eqz, W::BrIf(1), W::LocalGet(1)]);
    code.extend(get(class, CURSOR, 0));
    code.extend([W::LocalSet(NODE)]);
    code.extend(get(layout.node, ITEM, NODE));
    code.push(W::Call(accept));
    code.extend(get(class, CURSOR, 0));
    code.push(W::LocalSet(NODE));
    finish_step(layout, class, NODE, false, code);
    code.extend([W::Br(0), W::End, W::End]);
    check_version(layout, class, linker, code);
    Ok(vec![PAYLOAD])
}
