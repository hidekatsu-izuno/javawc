//! Allocation, lookup, and structural updates for the binary search tree.

use crate::wasm::bytecode::{Signature, Value, sam::COMPARABLE};

use super::{super::tree_map::VALUE as MAP_VALUE, *};

#[derive(Clone, Copy, Eq, PartialEq, Hash)]
pub(in crate::wasm::bytecode) enum Search {
    Exact,
    Lower,
    Floor,
    Ceiling,
    Higher,
}

impl Search {
    pub(in crate::wasm::bytecode::collections) fn reversed(self) -> Self {
        match self {
            Self::Exact => Self::Exact,
            Self::Lower => Self::Higher,
            Self::Floor => Self::Ceiling,
            Self::Ceiling => Self::Floor,
            Self::Higher => Self::Lower,
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq, Hash)]
pub(in crate::wasm::bytecode) enum Helper {
    Compare,
    Find(Search),
    Insert,
    Erase,
    Build,
    Read,
    Extreme,
    Outside(bool),
    RangeMiss,
    ViewExtreme,
    ViewFind(Search),
    ViewSize,
    Fence,
    Step(bool),
    Balance,
    Rotate(bool),
    Replace,
}

impl Helper {
    pub fn emit<R: Read + Seek>(
        self,
        map: bool,
        linker: &mut Linker<R>,
    ) -> Result<(Signature, Body)> {
        if map && matches!(self, Self::Insert | Self::Build | Self::Read) {
            linker.builtin_instance(Builtin::Collections(TreeMapEntry));
        }
        let layout = Layout::for_nodes(map, linker);
        let state = Value::Ref(layout.state);
        let set = Value::Ref(layout.set);
        let node = Value::Ref(layout.node);
        let object = Value::Ref(0);
        let int = Value::Int;
        let mut code = Vec::new();
        let (params, result, locals) = match self {
            Self::Compare => (vec![object; 3], Some(int), compare(linker, &mut code)?),
            Self::Find(search) => (
                vec![state, object],
                Some(node),
                find(layout, search, linker, &mut code)?,
            ),
            Self::Insert => (
                if map {
                    vec![state, object, object]
                } else {
                    vec![state, object]
                },
                Some(if map { object } else { int }),
                insert(layout, linker, &mut code),
            ),
            Self::Erase => (vec![state, node], None, erase(layout, linker, &mut code)),
            Self::Build | Self::Read => (
                vec![object, int],
                Some(node),
                build(layout, self, linker, &mut code)?,
            ),
            Self::Extreme => (vec![node, int], Some(node), extreme(layout, &mut code)),
            Self::Outside(high) => (
                vec![set, object, int],
                Some(int),
                range::outside(layout, high, linker, &mut code),
            ),
            Self::RangeMiss => (
                vec![set, object, int],
                Some(int),
                range::miss_body(layout, linker, &mut code),
            ),
            Self::ViewExtreme => (
                vec![set, int],
                Some(node),
                range::extreme(layout, linker, &mut code),
            ),
            Self::ViewFind(search) => (
                vec![set, object],
                Some(node),
                range::find(layout, search, linker, &mut code),
            ),
            Self::ViewSize => (vec![set], Some(int), range::size(layout, linker, &mut code)),
            Self::Fence => (
                vec![set, int],
                Some(node),
                range::fence(layout, linker, &mut code),
            ),
            Self::Step(descending) => (
                vec![node],
                Some(node),
                step(layout, descending, linker, &mut code),
            ),
            Self::Balance => (
                vec![state, node],
                None,
                balance::rebalance(layout, linker, &mut code),
            ),
            Self::Rotate(left) => (
                vec![state, node],
                Some(node),
                balance::rotate(layout, left, linker, &mut code),
            ),
            Self::Replace => (
                vec![state, node, node],
                None,
                balance::replace(layout, &mut code),
            ),
        };
        code.push(W::End);
        Ok((Signature { params, result }, Body::new(locals, code)))
    }
}

fn compare<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let compare_to = virtual_call(
        Builtin::Sam(COMPARABLE),
        "compareTo",
        "(Ljava/lang/Object;)I",
        linker,
    )?;
    let compare = virtual_call(Builtin::Sam(COMPARATOR_SAM), "compare", COMPARE, linker)?;
    let comparable = linker.classes.load_builtin(Builtin::Sam(COMPARABLE));
    code.extend([
        W::LocalGet(0),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    let release = linker.classes.target_release();
    if release >= 17 {
        let parameter = if release == 17 { "<parameter1>" } else { "k1" };
        let message = format!(
            "Cannot invoke \"java.lang.Comparable.compareTo(Object)\" because \"{parameter}\" is null"
        );
        code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
        let exception = linker.exception(Builtin::NullPointerException);
        exceptions::throw_new_with_message(
            exception,
            W::Call(crate::wasm::bytecode::concat::word(&message, linker)),
            code,
        );
        code.push(W::End);
    } else {
        nonnull(1, linker, code);
    }
    code.push(W::LocalGet(1));
    linker.checked_cast(comparable, 1, code);
    code.extend([
        W::LocalGet(2),
        W::Call(compare_to),
        W::Else,
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(compare),
        W::End,
    ]);
    Ok(Vec::new())
}

fn find<R: Read + Seek>(
    layout: Layout,
    search: Search,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CURRENT: u32 = 2;
    const CANDIDATE: u32 = 3;
    const COMPARISON: u32 = 4;
    const EXPECTED: u32 = 5;
    if search == Search::Exact {
        code.extend(get(layout.state, ORDERING, 0));
        code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
        nonnull(1, linker, code);
        let comparable = linker.classes.load_builtin(Builtin::Sam(COMPARABLE));
        code.push(W::LocalGet(1));
        linker.checked_cast(comparable, 1, code);
        code.extend([W::Drop, W::End]);
    }
    code.extend(get(layout.state, VERSION, 0));
    code.push(W::LocalSet(EXPECTED));
    code.extend(get(layout.state, ROOT, 0));
    code.extend([
        W::LocalSet(CURRENT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURRENT),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    compare_current(layout, CURRENT, COMPARISON, EXPECTED, linker, code);
    code.extend([W::LocalGet(COMPARISON), W::I32Eqz, W::If(BlockType::Empty)]);
    match search {
        Search::Exact | Search::Floor | Search::Ceiling => {
            code.extend([W::LocalGet(CURRENT), W::Return]);
        }
        Search::Lower | Search::Higher => {
            let sign = if search == Search::Lower { -1 } else { 1 };
            code.extend([W::I32Const(sign), W::LocalSet(COMPARISON)]);
        }
    }
    code.extend([
        W::End,
        W::LocalGet(COMPARISON),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    if matches!(search, Search::Higher | Search::Ceiling) {
        code.extend([W::LocalGet(CURRENT), W::LocalSet(CANDIDATE)]);
    }
    code.extend(get(layout.node, LEFT, CURRENT));
    code.push(W::Else);
    if matches!(search, Search::Lower | Search::Floor) {
        code.extend([W::LocalGet(CURRENT), W::LocalSet(CANDIDATE)]);
    }
    code.extend(get(layout.node, RIGHT, CURRENT));
    code.extend([
        W::End,
        W::LocalSet(CURRENT),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(CANDIDATE),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
}

fn insert<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let current = 2 + u32::from(layout.map);
    locate(layout, current, linker, code);
    code.extend([
        W::LocalGet(current),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    if layout.map {
        code.extend(get(layout.node, MAP_VALUE, current));
        write(layout.node, MAP_VALUE, current, W::LocalGet(2), code);
    } else {
        code.push(W::I32Const(0));
    }
    code.extend([W::Return, W::End]);
    append(layout, current, 2, linker, code);
    code.push(if layout.map {
        W::RefNull(NULL_REF)
    } else {
        W::I32Const(1)
    });
    vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32]
}

// State and key occupy locals 0 and 1. Keep the last parent and comparison
// so a missing key can be attached without repeating user comparator calls.
pub(in crate::wasm::bytecode::collections) fn locate<R: Read + Seek>(
    layout: Layout,
    current: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let parent = current + 1;
    let comparison = current + 2;
    let expected = current + 3;
    code.extend(get(layout.state, VERSION, 0));
    code.push(W::LocalSet(expected));
    code.extend(get(layout.state, ROOT, 0));
    code.extend([
        W::LocalTee(current),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(get(layout.state, ORDERING, 0));
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    nonnull(1, linker, code);
    code.push(W::End);
    code.extend([
        W::Loop(BlockType::Empty),
        W::LocalGet(current),
        W::LocalSet(parent),
    ]);
    compare_current(layout, current, comparison, expected, linker, code);
    code.extend([W::LocalGet(comparison), W::I32Eqz, W::BrIf(1)]);
    code.extend([
        W::LocalGet(comparison),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    code.extend(get(layout.node, LEFT, current));
    code.push(W::Else);
    code.extend(get(layout.node, RIGHT, current));
    code.extend([
        W::End,
        W::LocalTee(current),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
        W::End,
        W::End,
    ]);
}

// Validate the first key only once a mapping is actually going to be added.
pub(in crate::wasm::bytecode::collections) fn append<R: Read + Seek>(
    layout: Layout,
    current: u32,
    value: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let parent = current + 1;
    let comparison = current + 2;
    let expected = current + 3;
    let compare = linker.tree_set_helper(Helper::Compare);
    code.extend([W::LocalGet(parent), W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(get(layout.state, ORDERING, 0));
    code.extend([W::LocalGet(1), W::LocalGet(1), W::Call(compare), W::Drop]);
    check_version(layout, 0, expected, linker, code);
    code.push(W::End);
    code.extend([
        W::LocalGet(1),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::LocalGet(parent),
        W::I32Const(1),
    ]);
    if layout.map {
        code.push(W::LocalGet(value));
    }
    code.extend([
        W::StructNew(layout.node),
        W::LocalSet(current),
        W::LocalGet(parent),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    write(layout.state, ROOT, 0, W::LocalGet(current), code);
    code.extend([
        W::Else,
        W::LocalGet(comparison),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    write(layout.node, LEFT, parent, W::LocalGet(current), code);
    code.push(W::Else);
    write(layout.node, RIGHT, parent, W::LocalGet(current), code);
    code.extend([
        W::End,
        W::LocalGet(0),
        W::LocalGet(parent),
        W::Call(layout.helper(Helper::Balance, linker)),
        W::End,
    ]);
    bump(layout.state, SIZE, 0, 1, code);
    bump(layout.state, VERSION, 0, 1, code);
}

fn compare_current<R: Read + Seek>(
    layout: Layout,
    node: u32,
    result: u32,
    version: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(get(layout.state, ORDERING, 0));
    code.push(W::LocalGet(1));
    code.extend(get(layout.node, KEY, node));
    code.extend([
        W::Call(linker.tree_set_helper(Helper::Compare)),
        W::LocalSet(result),
    ]);
    check_version(layout, 0, version, linker, code);
}

pub(in crate::wasm::bytecode::collections) fn check_version<R: Read + Seek>(
    layout: Layout,
    state: u32,
    version: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(get(layout.state, VERSION, state));
    code.extend([W::LocalGet(version), W::I32Ne, W::If(BlockType::Empty)]);
    throw(Builtin::ConcurrentModificationException, linker, code);
    code.push(W::End);
}

fn erase<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const LEFT_CHILD: u32 = 2;
    const RIGHT_CHILD: u32 = 3;
    const REPAIR: u32 = 4;
    const SUCCESSOR: u32 = 5;
    let replace = layout.helper(Helper::Replace, linker);
    code.extend(get(layout.node, LEFT, 1));
    code.extend([W::LocalTee(LEFT_CHILD), W::RefIsNull, W::I32Eqz]);
    code.extend(get(layout.node, RIGHT, 1));
    code.extend([
        W::LocalTee(RIGHT_CHILD),
        W::RefIsNull,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
    ]);

    // Move the successor node itself so active iterators retain stable node references.
    code.extend([
        W::LocalGet(RIGHT_CHILD),
        W::I32Const(0),
        W::Call(layout.helper(Helper::Extreme, linker)),
        W::LocalSet(SUCCESSOR),
    ]);
    code.extend(get(layout.node, PARENT, SUCCESSOR));
    code.extend([
        W::LocalTee(REPAIR),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(SUCCESSOR),
        W::LocalSet(REPAIR),
        W::Else,
        W::LocalGet(0),
        W::LocalGet(SUCCESSOR),
    ]);
    code.extend(get(layout.node, RIGHT, SUCCESSOR));
    code.push(W::Call(replace));
    balance::attach(layout, SUCCESSOR, RIGHT, RIGHT_CHILD, code);
    code.extend([
        W::End,
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(SUCCESSOR),
        W::Call(replace),
    ]);
    balance::attach(layout, SUCCESSOR, LEFT, LEFT_CHILD, code);

    code.push(W::Else);
    code.extend(get(layout.node, PARENT, 1));
    code.extend([
        W::LocalSet(REPAIR),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(LEFT_CHILD),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(RIGHT_CHILD),
        W::Else,
        W::LocalGet(LEFT_CHILD),
        W::End,
        W::Call(replace),
        W::End,
    ]);
    for field in [LEFT, RIGHT, PARENT] {
        write(layout.node, field, 1, W::RefNull(NULL_REF), code);
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(REPAIR),
        W::Call(layout.helper(Helper::Balance, linker)),
    ]);
    bump(layout.state, SIZE, 0, -1, code);
    bump(layout.state, VERSION, 0, 1, code);
    vec![PAYLOAD; 4]
}

fn build<R: Read + Seek>(
    layout: Layout,
    helper: Helper,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const HALF: u32 = 2;
    const LEFT_NODE: u32 = 3;
    const ROOT_NODE: u32 = 4;
    const RIGHT_NODE: u32 = 5;
    const ENTRY: u32 = 6;
    let read = helper == Helper::Read;
    let recurse = layout.helper(helper, linker);
    let next = if read {
        virtual_call(Builtin::ObjectInputStream, "readObject", NEXT, linker)?
    } else {
        invoke(Iterator, "next", NEXT, linker)?
    };
    code.extend([
        W::LocalGet(1),
        W::I32Const(0),
        W::I32LeS,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::LocalGet(1),
        W::I32Const(1),
        W::I32ShrU,
        W::LocalTee(HALF),
        W::Call(recurse),
        W::LocalSet(LEFT_NODE),
        W::LocalGet(0),
        W::Call(next),
    ]);
    if layout.map && !read {
        code.extend([
            W::LocalTee(ENTRY),
            W::Call(invoke(MapEntry, "getKey", NEXT, linker)?),
        ]);
    }
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::I32Const(1),
    ]);
    if layout.map {
        if read {
            code.extend([W::LocalGet(0), W::Call(next)]);
        } else {
            code.extend([
                W::LocalGet(ENTRY),
                W::Call(invoke(MapEntry, "getValue", NEXT, linker)?),
            ]);
        }
    }
    code.extend([
        W::StructNew(layout.node),
        W::LocalSet(ROOT_NODE),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(HALF),
        W::I32Sub,
        W::I32Const(1),
        W::I32Sub,
        W::Call(recurse),
        W::LocalSet(RIGHT_NODE),
    ]);
    balance::attach(layout, ROOT_NODE, LEFT, LEFT_NODE, code);
    balance::attach(layout, ROOT_NODE, RIGHT, RIGHT_NODE, code);
    balance::update_height(layout, ROOT_NODE, HALF, code);
    code.push(W::LocalGet(ROOT_NODE));
    Ok([ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD]
        .into_iter()
        .chain((layout.map && !read).then_some(PAYLOAD))
        .collect())
}

fn extreme(layout: Layout, code: &mut Vec<W<'static>>) -> Vec<ValType> {
    code.extend([
        W::LocalGet(0),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    code.extend(get(layout.node, RIGHT, 0));
    code.push(W::Else);
    code.extend(get(layout.node, LEFT, 0));
    code.extend([
        W::End,
        W::LocalTee(2),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(2),
        W::LocalSet(0),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
    ]);
    vec![PAYLOAD]
}

fn step<R: Read + Seek>(
    layout: Layout,
    descending: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let child = if descending { LEFT } else { RIGHT };
    code.extend(get(layout.node, child, 0));
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::I32Const(i32::from(descending)),
        W::Call(layout.helper(Helper::Extreme, linker)),
        W::Return,
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    code.extend(get(layout.node, PARENT, 0));
    code.extend([W::LocalTee(1), W::RefIsNull, W::BrIf(1), W::LocalGet(0)]);
    code.extend(get(layout.node, child, 1));
    code.extend([
        W::RefEq,
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalSet(0),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
    ]);
    vec![PAYLOAD]
}
