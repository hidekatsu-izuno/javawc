//! Walk the current sibling links, treating each policy provider as a
//! subcycle. A provider may return null at an edge to resume its parent.
use super::*;

pub(super) fn candidate<R: Read + Seek>(
    class: u32,
    node: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    field(class, MODE, node, c);
    c.extend([I32Const(1), I32Eq]);
    for kind in [
        Button,
        Checkbox,
        TextComponent,
        AwtList,
        Choice,
        Scrollbar,
        Canvas,
    ] {
        c.extend([
            LocalGet(node),
            RefTestNonNull(HeapType::Concrete(
                l.classes.load_builtin(Builtin::Desktop(kind)),
            )),
            I32Or,
        ]);
    }
    field(class, MODE, node, c);
    c.extend([I32Const(2), I32Ne, I32And]);
}

// Advance in preorder without recursing on the Wasm stack.
pub(super) fn advance(class: u32, node: u32, root: Option<u32>, c: &mut Vec<W<'static>>) {
    c.extend([Block(E), Loop(E)]);
    if let Some(stop) = root {
        c.extend([
            LocalGet(node),
            LocalGet(stop),
            RefEq,
            If(E),
            NIL,
            LocalSet(node),
            Br(2),
            End,
        ]);
    }
    field(class, NEXT, node, c);
    c.extend([RefIsNull, I32Eqz, If(E)]);
    field(class, NEXT, node, c);
    c.extend([LocalSet(node), Br(2), End]);
    field(class, PARENT, node, c);
    c.extend([LocalTee(node), RefIsNull, I32Eqz, BrIf(0), End, End]);
}

pub(super) fn emit<R: Read + Seek>(
    back: bool,
    step: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = l.classes.load_builtin(COMPONENT);
    let window = l.classes.load_builtin(Builtin::Desktop(Window));
    let node = if step { 3 } else { 2 };
    let [first, last, item, policy, found, skip] = [1, 2, 3, 4, 5, 6].map(|i| node + i);
    c.extend([LocalGet(1), RefIsNull]);
    if step {
        c.extend([LocalGet(2), RefIsNull, I32Or]);
    }
    require(l, c);
    if step {
        root(class, 1, window, c);
        field(class, PROVIDER, 1, c);
        c.extend([I32Or, I32Eqz]);
        require(l, c);
    }
    c.extend([
        LocalGet(1),
        Call(virtual_call(COMPONENT, "isShowing", "()Z", l)?),
        I32Eqz,
        If(E),
        NIL,
        Return,
        End,
    ]);
    field(class, FIRST, 1, c);
    c.extend([
        LocalSet(node),
        Block(E),
        Loop(E),
        LocalGet(node),
        RefIsNull,
        BrIf(1),
        I32Const(0),
        LocalSet(skip),
        NIL,
        LocalSet(item),
    ]);
    field(class, HIDDEN, node, c);
    field(class, DISABLED, node, c);
    c.extend([I32Or, If(E), I32Const(1), LocalSet(skip), Else]);
    field(class, PROVIDER, node, c);
    field(class, ROOT, node, c);
    c.extend([
        I32Or,
        If(E),
        I32Const(1),
        LocalSet(skip),
        LocalGet(node),
        Call(virtual_call(
            CONTAINER,
            "getFocusTraversalPolicy",
            GET_POLICY,
            l,
        )?),
        LocalSet(policy),
    ]);
    if step {
        c.extend([
            LocalGet(node),
            LocalGet(2),
            Call(virtual_call(
                CONTAINER,
                "isAncestorOf",
                "(Ljava/awt/Component;)Z",
                l,
            )?),
            If(E),
            LocalGet(policy),
            LocalGet(node),
            LocalGet(2),
            Call(virtual_call(
                POLICY_TYPE,
                if back {
                    "getComponentBefore"
                } else {
                    "getComponentAfter"
                },
                STEP,
                l,
            )?),
            LocalTee(item),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(item),
            Return,
            End,
            I32Const(1),
            LocalSet(found),
            End,
        ]);
    }
    c.extend([
        LocalGet(policy),
        LocalGet(node),
        Call(virtual_call(
            POLICY_TYPE,
            if back {
                "getLastComponent"
            } else {
                "getFirstComponent"
            },
            EDGE,
            l,
        )?),
        LocalSet(item),
        Else,
    ]);
    candidate(class, node, l, c);
    c.extend([If(E), LocalGet(node), LocalSet(item), End, End, End]);
    if step {
        c.extend([
            LocalGet(2),
            LocalGet(node),
            RefEq,
            LocalGet(found),
            I32Const(1),
            I32Eq,
            I32Or,
            If(E),
        ]);
        if back {
            c.extend([
                LocalGet(last),
                RefIsNull,
                I32Eqz,
                If(E),
                LocalGet(last),
                Return,
                End,
            ]);
        }
        c.extend([I32Const(2), LocalSet(found), Else]);
    }
    c.extend([LocalGet(item), RefIsNull, I32Eqz, If(E)]);
    if !back {
        if step {
            c.extend([LocalGet(found), If(E), LocalGet(item), Return, End]);
        } else {
            c.extend([LocalGet(item), Return]);
        }
    }
    c.push(End);
    if step {
        c.push(End);
    }
    c.extend([
        LocalGet(item),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(first),
        RefIsNull,
        If(E),
        LocalGet(item),
        LocalSet(first),
        End,
        LocalGet(item),
        LocalSet(last),
        End,
    ]);
    field(class, FIRST, node, c);
    c.extend([RefIsNull, LocalGet(skip), I32Or, I32Eqz, If(E)]);
    field(class, FIRST, node, c);
    c.extend([LocalSet(node), Br(1), End]);
    advance(class, node, Some(1), c);
    c.extend([Br(0), End, End]);
    if step {
        root(class, 1, window, c);
        c.extend([I32Eqz, If(E), NIL, Return, End]);
    }
    c.push(LocalGet(if back { last } else { first }));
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
