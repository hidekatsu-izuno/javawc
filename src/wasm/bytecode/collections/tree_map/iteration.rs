//! Live entry, key, and value iteration over a versioned ordered map.

use super::*;

const TREE: u32 = 0;
const NEXT_ENTRY: u32 = 1;
const LAST: u32 = 2;
const EXPECTED: u32 = 3;
const FENCE: u32 = 4;
const DIRECTION: u32 = 5;

pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
    ValType::I32,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    HasNext,
    Next(Projection),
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
            Self::HasNext => {
                code.extend(get(class, NEXT_ENTRY, 0));
                code.extend([W::RefIsNull, W::I32Eqz]);
                code.extend(get(class, NEXT_ENTRY, 0));
                code.extend(get(class, FENCE, 0));
                code.extend([W::RefEq, W::I32Eqz, W::I32And]);
                Vec::new()
            }
            Self::Next(projection) => {
                const ENTRY_LOCAL: u32 = 1;
                code.extend(get(class, NEXT_ENTRY, 0));
                require_entry(ENTRY_LOCAL, Builtin::NoSuchElementException, linker, code);
                code.extend([W::LocalGet(ENTRY_LOCAL)]);
                code.extend(get(class, FENCE, 0));
                code.extend([W::RefEq, W::If(BlockType::Empty)]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::NoSuchElementException),
                ));
                code.push(W::End);
                check_version(layout, class, linker, code);
                code.extend([W::LocalGet(0), cast(class)]);
                code.extend(get(class, DIRECTION, 0));
                descending::step(ENTRY_LOCAL, linker, code);
                code.push(set(class, NEXT_ENTRY));
                write(class, LAST, 0, W::LocalGet(ENTRY_LOCAL), code);
                match projection {
                    Projection::Key => code.extend(get(layout.entry, KEY, ENTRY_LOCAL)),
                    Projection::Value => code.extend(get(layout.entry, VALUE, ENTRY_LOCAL)),
                    Projection::Entry => code.push(W::LocalGet(ENTRY_LOCAL)),
                }
                vec![PAYLOAD]
            }
            Self::Remove => {
                const ENTRY_LOCAL: u32 = 1;
                code.extend(get(class, LAST, 0));
                require_entry(ENTRY_LOCAL, Builtin::IllegalStateException, linker, code);
                check_version(layout, class, linker, code);
                code.extend(get(class, TREE, 0));
                code.extend([
                    W::LocalGet(ENTRY_LOCAL),
                    W::Call(linker.tree_map_helper(Helper::Erase)),
                ]);
                code.extend([W::LocalGet(0), cast(class)]);
                code.extend(get(class, TREE, 0));
                layout.state_field(VERSION, code);
                code.push(set(class, EXPECTED));
                write(class, LAST, 0, W::RefNull(NULL_REF), code);
                vec![PAYLOAD]
            }
        }
    }
}

pub(super) fn create<R: Read + Seek>(
    layout: Layout,
    view: u32,
    projection: Projection,
    reverse: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let iterator = match projection {
        Projection::Key if reverse => TreeMapDescendingIterator,
        Projection::Key => TreeMapKeyIterator,
        Projection::Value => TreeMapValueIterator,
        Projection::Entry => TreeMapEntryIterator,
    };
    const STATE: u32 = 1;
    const RANGE: u32 = 2;
    layout.view_range(view, code);
    code.push(W::LocalSet(RANGE));
    layout.view_state(view, code);
    code.push(W::LocalTee(STATE));
    start(layout, STATE, Some(RANGE), reverse, linker, code);
    code.extend([W::RefNull(NULL_REF), W::LocalGet(STATE)]);
    layout.state_field(VERSION, code);
    fence(layout, Some(RANGE), reverse, linker, code);
    descending::direction(layout, Some(RANGE), reverse, code);
    code.push(W::StructNew(
        linker.builtin_instance(Builtin::Collections(iterator)),
    ));
    vec![PAYLOAD; 2]
}

pub(super) fn start<R: Read + Seek>(
    layout: Layout,
    state: u32,
    range: Option<u32>,
    reverse: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if let Some(range) = range {
        code.extend([
            W::LocalGet(range),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(range),
        ]);
        code.extend(get(layout.range, tree_set::DESCENDING, range));
        code.extend([
            W::I32Const(i32::from(reverse)),
            W::I32Xor,
            W::Call(linker.tree_map_helper(Helper::ViewExtreme)),
            W::Else,
        ]);
    }
    code.push(W::LocalGet(state));
    layout.extreme(reverse, linker, code);
    if range.is_some() {
        code.push(W::End);
    }
}

pub(super) fn fence<R: Read + Seek>(
    layout: Layout,
    range: Option<u32>,
    reverse: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if let Some(range) = range {
        code.extend([
            W::LocalGet(range),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(range),
        ]);
        code.extend(get(layout.range, tree_set::DESCENDING, range));
        code.extend([
            W::I32Const(i32::from(reverse)),
            W::I32Xor,
            W::Call(linker.tree_map_helper(Helper::Fence)),
            W::Else,
            W::RefNull(NULL_REF),
            W::End,
        ]);
    } else {
        code.push(W::RefNull(NULL_REF));
    }
}

fn require_entry<R: Read + Seek>(
    node: u32,
    exception: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalTee(node), W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(linker.exception(exception)));
    code.push(W::End);
}

fn check_version<R: Read + Seek>(
    layout: Layout,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(get(class, TREE, 0));
    layout.state_field(VERSION, code);
    code.extend(get(class, EXPECTED, 0));
    code.extend([W::I32Ne, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ConcurrentModificationException),
    ));
    code.push(W::End);
}
