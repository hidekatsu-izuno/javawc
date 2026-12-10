//! Ordered live cursors advance by parent links and remove stable nodes.

use super::*;

const OWNER: u32 = 0;
const CURRENT: u32 = 1;
const LAST: u32 = 2;
const EXPECTED: u32 = 3;
const FENCE: u32 = 4;
const COMPARATOR: u32 = 5;

pub(in crate::wasm::bytecode::collections) const FIELDS: &[ValType] =
    &[PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD];
pub(in crate::wasm::bytecode::collections) const RANGE_FIELDS: &[ValType] =
    &[PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create(bool),
    HasNext,
    Next(bool),
    Remove,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        layout: Layout,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Vec<ValType> {
        match self {
            Self::Create(reverse) => create(layout, reverse, linker, code),
            Self::HasNext => {
                has_next(class, code);
                Vec::new()
            }
            Self::Next(reverse) => next(layout, class, reverse, linker, code),
            Self::Remove => remove(layout, class, linker, code),
        }
    }
}

pub(super) fn create<R: Read + Seek>(
    layout: Layout,
    reverse: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const FIRST_NODE: u32 = 1;
    const END_NODE: u32 = 2;
    const DIRECTION: u32 = 3;
    layout.push_extreme(reverse, linker, code);
    code.extend([W::LocalSet(FIRST_NODE), W::LocalGet(0)]);
    code.extend(get(layout.set, DESCENDING, 0));
    code.extend([
        W::I32Const(i32::from(reverse)),
        W::I32Xor,
        W::LocalTee(DIRECTION),
        W::Call(linker.tree_set_helper(Helper::Fence)),
        W::LocalSet(END_NODE),
    ]);
    code.extend(get(layout.set, WHOLE_TREE, 0));
    code.extend(get(layout.set, DESCENDING, 0));
    code.extend([W::I32Eqz, W::I32And, W::If(BlockType::Result(PAYLOAD))]);
    for (forward, backward, range) in [
        (TreeSetIterator, TreeSetDescendingIterator, false),
        (TreeSetRangeIterator, TreeSetDescendingRangeIterator, true),
    ] {
        code.extend([W::LocalGet(DIRECTION), W::If(BlockType::Result(PAYLOAD))]);
        for (class, branch) in [(backward, W::Else), (forward, W::End)] {
            let class = linker.builtin_instance(Builtin::Collections(class));
            instance(layout, class, FIRST_NODE, END_NODE, range, code);
            code.push(branch);
        }
        if !range {
            code.push(W::Else);
        }
    }
    code.push(W::End);
    vec![PAYLOAD, PAYLOAD, ValType::I32]
}

fn instance(
    layout: Layout,
    instance: u32,
    first: u32,
    fence: u32,
    range: bool,
    code: &mut Vec<W<'static>>,
) {
    code.extend(get(layout.set, STATE, 0));
    code.extend([W::LocalGet(first), W::RefNull(NULL_REF)]);
    layout.owner_state_field(VERSION, code);
    code.push(W::LocalGet(fence));
    if range {
        code.extend(get(layout.set, ORDER, 0));
    }
    code.push(W::StructNew(instance));
}

pub(super) fn range_comparator(class: u32, code: &mut Vec<W<'static>>) {
    code.extend(get(class, COMPARATOR, 0));
}

pub(super) fn has_next(class: u32, code: &mut Vec<W<'static>>) {
    code.extend(get(class, CURRENT, 0));
    code.extend([W::RefIsNull, W::I32Eqz]);
}

fn next<R: Read + Seek>(
    layout: Layout,
    class: u32,
    reverse: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const ENTRY: u32 = 1;
    const STATE_LOCAL: u32 = 2;
    const VERSION_LOCAL: u32 = 3;
    const NEXT_NODE: u32 = 4;
    code.extend(get(class, CURRENT, 0));
    code.extend([W::LocalTee(ENTRY), W::RefIsNull, W::If(BlockType::Empty)]);
    throw(Builtin::NoSuchElementException, linker, code);
    code.push(W::End);
    version(layout, class, STATE_LOCAL, VERSION_LOCAL, linker, code);
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(ENTRY),
        W::Call(linker.tree_set_helper(Helper::Step(reverse))),
        W::LocalTee(NEXT_NODE),
    ]);
    code.extend(get(class, FENCE, 0));
    code.extend([
        W::RefEq,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(NEXT_NODE),
        W::End,
        set(class, CURRENT),
    ]);
    write(class, LAST, 0, W::LocalGet(ENTRY), code);
    code.extend(get(layout.node, KEY, ENTRY));
    vec![PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD]
}

fn remove<R: Read + Seek>(
    layout: Layout,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const ENTRY: u32 = 1;
    const STATE_LOCAL: u32 = 2;
    const VERSION_LOCAL: u32 = 3;
    code.extend(get(class, LAST, 0));
    code.extend([W::LocalTee(ENTRY), W::RefIsNull, W::If(BlockType::Empty)]);
    throw(Builtin::IllegalStateException, linker, code);
    code.push(W::End);
    version(layout, class, STATE_LOCAL, VERSION_LOCAL, linker, code);
    code.extend([
        W::LocalGet(STATE_LOCAL),
        W::LocalGet(ENTRY),
        W::Call(linker.tree_set_helper(Helper::Erase)),
        W::LocalGet(0),
        cast(class),
    ]);
    code.extend(get(layout.state, VERSION, STATE_LOCAL));
    code.push(set(class, EXPECTED));
    write(class, LAST, 0, W::RefNull(NULL_REF), code);
    vec![PAYLOAD, PAYLOAD, ValType::I32]
}

fn version<R: Read + Seek>(
    layout: Layout,
    class: u32,
    state: u32,
    version: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(get(class, OWNER, 0));
    code.push(W::LocalSet(state));
    code.extend(get(class, EXPECTED, 0));
    code.push(W::LocalSet(version));
    node::check_version(layout, state, version, linker, code);
}
