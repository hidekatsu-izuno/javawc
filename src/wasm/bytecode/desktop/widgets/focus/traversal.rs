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

const ORDER: Builtin = Builtin::Desktop(ContainerOrderFocusTraversalPolicy);

pub(super) fn accept<R: Read + Seek>(
    default: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = l.classes.load_builtin(COMPONENT);
    let window = l.classes.load_builtin(Builtin::Desktop(Window));
    for method in ["isVisible", "isDisplayable", "isEnabled"] {
        c.extend([
            LocalGet(1),
            Call(virtual_call(COMPONENT, method, "()Z", l)?),
            I32Eqz,
            If(E),
            I32Const(0),
            Return,
            End,
        ]);
    }
    // Disabled lightweight parents do not disable their children.
    c.extend([
        LocalGet(1),
        LocalSet(2),
        Block(E),
        Loop(E),
        LocalGet(2),
        RefTestNonNull(HeapType::Concrete(window)),
        BrIf(1),
    ]);
    field(class, PARENT, 2, c);
    c.extend([
        LocalTee(2),
        RefIsNull,
        BrIf(1),
        LocalGet(2),
        Call(virtual_call(COMPONENT, "isEnabled", "()Z", l)?),
        BrIf(0),
        LocalGet(2),
        Call(virtual_call(COMPONENT, "isLightweight", "()Z", l)?),
        BrIf(0),
        I32Const(0),
        Return,
        End,
        End,
        LocalGet(1),
        Call(virtual_call(COMPONENT, "isFocusable", "()Z", l)?),
    ]);
    if default {
        if l.browser.is_some() {
            candidate(class, 1, l, c);
        } else {
            field(class, MODE, 1, c);
            c.extend([I32Const(1), I32Eq]);
        }
        c.push(I32And);
    }
    Ok(vec![PAYLOAD])
}

fn accepted<R: Read + Seek>(node: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        LocalGet(0),
        LocalGet(node),
        Call(virtual_call_from(
            l.classes.load_builtin(ORDER),
            ORDER,
            "accept",
            "(Ljava/awt/Component;)Z",
            l,
        )?),
        If(E),
        LocalGet(node),
        Return,
        End,
    ]);
    Ok(())
}

fn edge<R: Read + Seek>(
    node: u32,
    last: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        LocalGet(node),
        Call(virtual_call(
            CONTAINER,
            "getFocusTraversalPolicy",
            GET_POLICY,
            l,
        )?),
        LocalGet(node),
        Call(virtual_call(
            POLICY_TYPE,
            if last {
                "getLastComponent"
            } else {
                "getDefaultComponent"
            },
            EDGE,
            l,
        )?),
    ]);
    Ok(())
}

#[derive(Clone, Copy)]
enum Entry {
    Current,
    Forward,
    Backward,
    Last,
}

fn descend<R: Read + Seek>(
    node: u32,
    tmp: u32,
    entry: Entry,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = l.classes.load_builtin(COMPONENT);
    let container = l.classes.load_builtin(CONTAINER);
    let window = l.classes.load_builtin(Builtin::Desktop(Window));
    c.extend([
        Block(E),
        LocalGet(node),
        RefTestNonNull(HeapType::Concrete(container)),
        I32Eqz,
        BrIf(0),
    ]);
    if matches!(entry, Entry::Last) {
        field(class, PROVIDER, node, c);
        c.extend([I32Eqz, BrIf(0)]);
        edge(node, true, l, c)?;
    } else {
        // Nested roots enter at their default in both directions. Only a
        // provider enters at its last component when stepping backwards.
        root(class, node, window, c);
        c.extend([
            If(BlockType::Result(PAYLOAD)),
            LocalGet(0),
            Call(virtual_call(
                ORDER,
                "getImplicitDownCycleTraversal",
                "()Z",
                l,
            )?),
            I32Eqz,
            BrIf(1),
        ]);
        edge(node, false, l, c)?;
        c.push(Else);
        field(class, PROVIDER, node, c);
        c.extend([I32Eqz, BrIf(1)]);
        edge(node, matches!(entry, Entry::Backward), l, c)?;
        c.push(End);
    }
    c.extend([LocalTee(tmp), RefIsNull, BrIf(0)]);
    if matches!(entry, Entry::Current) {
        c.extend([LocalGet(tmp), LocalGet(node), RefEq, BrIf(0)]);
    }
    c.extend([LocalGet(tmp), Return, End]);
    Ok(())
}

// Ask the outermost provider first. A null result resumes the enclosing
// cycle at the provider itself, even when providers are nested.
fn delegate<R: Read + Seek>(
    back: bool,
    node: u32,
    provider: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = l.classes.load_builtin(COMPONENT);
    if !back {
        descend(2, tmp, Entry::Current, l, c)?;
    }
    c.extend([LocalGet(2), LocalSet(node), Block(E), Loop(E)]);
    field(class, PARENT, node, c);
    c.extend([
        LocalTee(node),
        RefIsNull,
        BrIf(1),
        LocalGet(node),
        LocalGet(1),
        RefEq,
        BrIf(1),
    ]);
    field(class, PROVIDER, node, c);
    c.extend([
        If(E),
        LocalGet(node),
        LocalSet(provider),
        End,
        Br(0),
        End,
        End,
        LocalGet(node),
        RefIsNull,
        LocalGet(provider),
        RefIsNull,
        I32Or,
        I32Eqz,
        If(E),
        LocalGet(provider),
        Call(virtual_call(
            CONTAINER,
            "getFocusTraversalPolicy",
            GET_POLICY,
            l,
        )?),
        LocalGet(provider),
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
        LocalTee(tmp),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(tmp),
        Return,
        End,
        LocalGet(provider),
        LocalSet(2),
    ]);
    if back {
        accepted(2, l, c)?;
    }
    c.extend([End, NIL, LocalSet(provider)]);
    Ok(())
}

fn invalid<R: Read + Seek>(message: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(If(E));
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        literal(message, l),
        c,
    );
    c.push(End);
}

pub(super) fn emit<R: Read + Seek>(
    back: bool,
    step: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = l.classes.load_builtin(COMPONENT);
    let container = l.classes.load_builtin(CONTAINER);
    let window = l.classes.load_builtin(Builtin::Desktop(Window));
    let link = l.builtin_instance(LINK);
    let node = if step { 3 } else { 2 };
    let [head, tail, tmp, found] = [1, 2, 3, 4].map(|i| node + i);
    c.extend([LocalGet(1), RefIsNull]);
    if step {
        c.extend([LocalGet(2), RefIsNull, I32Or]);
    }
    invalid(
        if step {
            "aContainer and aComponent cannot be null"
        } else {
            "aContainer cannot be null"
        },
        l,
        c,
    );
    if step {
        root(class, 1, window, c);
        c.extend([
            If(E),
            LocalGet(2),
            LocalGet(1),
            Call(virtual_call(
                COMPONENT,
                "isFocusCycleRoot",
                "(Ljava/awt/Container;)Z",
                l,
            )?),
            I32Eqz,
        ]);
        invalid("aContainer is not a focus cycle root of aComponent", l, c);
        c.push(Else);
        field(class, PROVIDER, 1, c);
        c.push(I32Eqz);
        invalid(
            "aContainer should be focus cycle root or focus traversal policy provider",
            l,
            c,
        );
        c.push(End);
    }
    let visible = virtual_call(COMPONENT, "isVisible", "()Z", l)?;
    let displayable = virtual_call(COMPONENT, "isDisplayable", "()Z", l)?;
    c.extend([
        LocalGet(1),
        Call(visible),
        LocalGet(1),
        Call(displayable),
        I32And,
        I32Eqz,
        If(E),
        NIL,
        Return,
        End,
    ]);
    if step {
        delegate(back, node, tail, tmp, l, c)?;
    }
    // Snapshot the relevant part of the cycle before invoking application
    // callbacks. Prepending gives reverse traversal without recursive calls.
    c.extend([
        LocalGet(1),
        LocalSet(node),
        Block(E),
        Loop(E),
        LocalGet(node),
        RefIsNull,
        BrIf(1),
        Block(E),
        LocalGet(node),
        RefTestNonNull(HeapType::Concrete(container)),
        If(E),
    ]);
    field(class, ROOT, node, c);
    field(class, PROVIDER, node, c);
    c.extend([
        I32Or,
        I32Eqz,
        If(E),
        LocalGet(node),
        Call(visible),
        I32Eqz,
        BrIf(2),
        LocalGet(node),
        Call(displayable),
        I32Eqz,
        BrIf(2),
        End,
        End,
    ]);
    if step {
        c.extend([
            LocalGet(node),
            LocalGet(2),
            RefEq,
            If(E),
            I32Const(1),
            LocalSet(found),
        ]);
        if back {
            c.extend([Br(3), End]);
        } else {
            c.extend([Else, LocalGet(found), If(E)]);
        }
    }
    if back {
        c.extend([
            LocalGet(node),
            LocalGet(head),
            StructNew(link),
            LocalSet(head),
        ]);
    } else {
        c.extend([
            LocalGet(node),
            NIL,
            StructNew(link),
            LocalSet(tmp),
            LocalGet(tail),
            RefIsNull,
            If(E),
            LocalGet(tmp),
            LocalSet(head),
            Else,
        ]);
        put(link, tail, 1, LocalGet(tmp), c);
        c.extend([End, LocalGet(tmp), LocalSet(tail)]);
        if step {
            c.extend([End, End]);
        }
    }
    field(class, ROOT, node, c);
    field(class, PROVIDER, node, c);
    c.extend([I32Or, I32Eqz, LocalGet(node), LocalGet(1), RefEq, I32Or]);
    field(class, FIRST, node, c);
    c.extend([RefIsNull, I32Eqz, I32And, If(E)]);
    field(class, FIRST, node, c);
    c.extend([LocalSet(node), Br(2), End, End]);
    advance(class, node, Some(1), c);
    c.extend([Br(0), End, End]);
    if step && back {
        c.extend([LocalGet(found), I32Eqz, If(E), NIL, LocalSet(head), End]);
    }
    c.extend([Block(E), Loop(E), LocalGet(head), RefIsNull, BrIf(1)]);
    field(link, 0, head, c);
    c.push(LocalSet(node));
    if !back || !step {
        accepted(node, l, c)?;
    }
    c.extend([LocalGet(node), LocalGet(1), RefEq, I32Eqz, If(E)]);
    descend(
        node,
        tmp,
        if !back {
            Entry::Forward
        } else if step {
            Entry::Backward
        } else {
            Entry::Last
        },
        l,
        c,
    )?;
    c.push(End);
    if back && step {
        accepted(node, l, c)?;
    }
    field(link, 1, head, c);
    c.extend([LocalSet(head), Br(0), End, End]);
    if step {
        root(class, 1, window, c);
        c.extend([
            I32Eqz,
            LocalGet(found),
            I32And,
            If(E),
            NIL,
            Return,
            End,
            LocalGet(0),
            LocalGet(1),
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
        ]);
    } else {
        c.push(NIL);
    }
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}
