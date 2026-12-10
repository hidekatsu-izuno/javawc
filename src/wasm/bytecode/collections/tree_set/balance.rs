//! AVL rotations maintain both subtree heights and iterator parent links.

use super::*;

pub(super) fn attach(
    layout: Layout,
    parent: u32,
    field: u32,
    child: u32,
    code: &mut Vec<W<'static>>,
) {
    write(layout.node, field, parent, W::LocalGet(child), code);
    code.extend([
        W::LocalGet(child),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    write(layout.node, PARENT, child, W::LocalGet(parent), code);
    code.push(W::End);
}

pub(super) fn replace(layout: Layout, code: &mut Vec<W<'static>>) -> Vec<ValType> {
    const PARENT_LOCAL: u32 = 3;
    code.extend(get(layout.node, PARENT, 1));
    code.extend([
        W::LocalTee(PARENT_LOCAL),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    write(layout.state, ROOT, 0, W::LocalGet(2), code);
    code.extend([
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    write(layout.node, PARENT, 2, W::RefNull(NULL_REF), code);
    code.extend([W::End, W::Else]);
    code.extend(get(layout.node, LEFT, PARENT_LOCAL));
    code.extend([W::LocalGet(1), W::RefEq, W::If(BlockType::Empty)]);
    attach(layout, PARENT_LOCAL, LEFT, 2, code);
    code.push(W::Else);
    attach(layout, PARENT_LOCAL, RIGHT, 2, code);
    code.extend([W::End, W::End]);
    vec![PAYLOAD]
}

pub(super) fn rotate<R: Read + Seek>(
    layout: Layout,
    left: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const PIVOT: u32 = 2;
    const INNER: u32 = 3;
    const HEIGHT_LOCAL: u32 = 4;
    let (out, inside) = if left { (RIGHT, LEFT) } else { (LEFT, RIGHT) };
    code.extend(get(layout.node, out, 1));
    code.push(W::LocalSet(PIVOT));
    code.extend(get(layout.node, inside, PIVOT));
    code.push(W::LocalSet(INNER));
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(PIVOT),
        W::Call(layout.helper(Helper::Replace, linker)),
    ]);
    attach(layout, 1, out, INNER, code);
    attach(layout, PIVOT, inside, 1, code);
    update_height(layout, 1, HEIGHT_LOCAL, code);
    update_height(layout, PIVOT, HEIGHT_LOCAL, code);
    code.push(W::LocalGet(PIVOT));
    vec![PAYLOAD, PAYLOAD, ValType::I32]
}

pub(super) fn rebalance<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const HEIGHT_LOCAL: u32 = 2;
    const BALANCE: u32 = 3;
    const CHILD: u32 = 4;
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    update_height(layout, 1, HEIGHT_LOCAL, code);
    child_height(layout, 1, LEFT, code);
    child_height(layout, 1, RIGHT, code);
    code.extend([W::I32Sub, W::LocalSet(BALANCE)]);
    for left_heavy in [true, false] {
        let (outer, inner) = if left_heavy {
            (LEFT, RIGHT)
        } else {
            (RIGHT, LEFT)
        };
        code.extend([
            W::LocalGet(BALANCE),
            W::I32Const(if left_heavy { 1 } else { -1 }),
            if left_heavy { W::I32GtS } else { W::I32LtS },
            W::If(BlockType::Empty),
        ]);
        code.extend(get(layout.node, outer, 1));
        code.push(W::LocalSet(CHILD));
        child_height(layout, CHILD, inner, code);
        child_height(layout, CHILD, outer, code);
        code.extend([
            W::I32GtS,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(CHILD),
            W::Call(layout.helper(Helper::Rotate(left_heavy), linker)),
            W::Drop,
            W::End,
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(layout.helper(Helper::Rotate(!left_heavy), linker)),
            W::LocalSet(1),
            W::End,
        ]);
    }
    code.extend(get(layout.node, PARENT, 1));
    code.extend([W::LocalSet(1), W::Br(0), W::End, W::End]);
    vec![ValType::I32, ValType::I32, PAYLOAD]
}

pub(super) fn update_height(layout: Layout, owner: u32, scratch: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(owner), cast(layout.node)]);
    child_height(layout, owner, LEFT, code);
    code.push(W::LocalTee(scratch));
    child_height(layout, owner, RIGHT, code);
    child_height(layout, owner, RIGHT, code);
    code.extend([
        W::LocalGet(scratch),
        W::I32LeS,
        W::Select,
        W::I32Const(1),
        W::I32Add,
        set(layout.node, HEIGHT),
    ]);
}

fn child_height(layout: Layout, parent: u32, field: u32, code: &mut Vec<W<'static>>) {
    code.extend(get(layout.node, field, parent));
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
    ]);
    code.extend(get(layout.node, field, parent));
    code.extend([
        cast(layout.node),
        W::StructGet {
            struct_type_index: layout.node,
            field_index: HEIGHT,
        },
        W::End,
    ]);
}
