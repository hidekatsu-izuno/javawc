use super::*;

pub(in crate::wasm::bytecode::desktop::widgets) fn render<R: Read + Seek>(
    node: u32,
    mask: u32,
    scratch: u32,
    number: u32,
    to_chars: u32,
    exchange: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let d = l.browser.unwrap();
    let class = l.classes.load_builtin(COMPONENT);
    field(class, WHEEL, node, c);
    c.extend([RefIsNull, I32Eqz, I32Const(1536), I32Mul, LocalSet(mask)]);
    for (slot, bit) in [
        (super::super::input::MOUSE, 1 | 2048),
        (super::super::input::MOTION, 2 | 2048),
        (super::super::input::KEYS, 4 | 2048),
    ] {
        field(class, slot, node, c);
        c.extend([
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(mask),
            I32Const(bit),
            I32Or,
            LocalSet(mask),
            End,
        ]);
    }
    field(class, MODE, node, c);
    c.extend([
        I32Const(2),
        I32Eq,
        If(E),
        LocalGet(mask),
        I32Const(32),
        I32Or,
        LocalSet(mask),
        Else,
        GlobalGet(d.track_focus),
        If(E),
    ]);
    traversal::candidate(class, node, l, c);
    field(class, LISTENERS, node, c);
    c.extend([
        RefIsNull,
        I32Eqz,
        I32Or,
        If(E),
        LocalGet(mask),
        I32Const(64 | 128),
        I32Const(64),
        GlobalGet(d.custom_order),
        GlobalGet(d.custom_keys),
        I32Or,
        Select,
        I32Or,
        LocalSet(mask),
        End,
        End,
        End,
        LocalGet(mask),
        If(E),
        literal("input\t", l),
    ]);
    field(class, ID, node, c);
    c.extend([
        Call(number),
        literal("\t", l),
        LocalGet(mask),
        Call(number),
        Call(l.concatenate_strings(4)),
        GlobalGet(d.custom_keys),
        LocalGet(mask),
        I32Const(128),
        I32And,
        I32Eqz,
        I32Eqz,
        I32And,
        If(BlockType::Result(PAYLOAD)),
        literal("\t", l),
    ]);
    keys::bindings(node, scratch, l, c)?;
    c.extend([
        Call(l.concatenate_strings(2)),
        Else,
        literal("", l),
        End,
        Call(l.concatenate_strings(2)),
    ]);
    display::send(to_chars, exchange, c);
    c.extend([
        End,
        GlobalGet(d.request_focus),
        LocalGet(node),
        RefEq,
        If(E),
        NIL,
        GlobalSet(d.request_focus),
        literal("focus\t", l),
    ]);
    field(class, ID, node, c);
    c.extend([Call(number), Call(l.concatenate_strings(2))]);
    display::send(to_chars, exchange, c);
    c.push(End);
    Ok(())
}

pub(in crate::wasm::bytecode::desktop::widgets) fn receive<R: Read + Seek>(
    d: display::Display,
    node: u32,
    op: u32,
    buffer: u32,
    length: u32,
    tmp: u32,
    window_tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = l.classes.load_builtin(COMPONENT);
    let chars = l.classes.load("[C")?;
    let array = l.classes.load("[Ljava/awt/event/FocusListener;")?;
    let [code, other, listeners, event, index, id] = [0, 1, 2, 3, 4, 5].map(|i| tmp + i);
    let word = |n| [LocalGet(buffer), cast(chars), I32Const(n), ArrayGetU(chars)];
    c.extend([
        Block(E),
        LocalGet(op),
        I32Const(6),
        I32Ne,
        BrIf(0),
        LocalGet(length),
        I32Const(3),
        I32LtU,
        BrIf(0),
    ]);
    field(class, MODE, node, c);
    c.extend([I32Const(2), I32Eq, BrIf(0)]);
    c.extend(word(2));
    c.extend([
        LocalTee(code),
        I32Const(9),
        I32Eq,
        If(E),
        LocalGet(length),
        I32Const(4),
        I32LtU,
        BrIf(1),
    ]);
    c.extend(word(3));
    c.extend([
        If(E),
        LocalGet(node),
        Call(virtual_call(COMPONENT, "transferFocusBackward", "()V", l)?),
        Else,
        LocalGet(node),
        Call(virtual_call(COMPONENT, "transferFocus", "()V", l)?),
        End,
        Br(1),
        End,
        LocalGet(code),
        I32Const(1004),
        I32Eq,
        If(E),
        LocalGet(node),
        GlobalSet(d.focus),
        Else,
        LocalGet(code),
        I32Const(1005),
        I32Ne,
        BrIf(1),
        GlobalGet(d.focus),
        LocalGet(node),
        RefEq,
        I32Eqz,
        BrIf(1),
        NIL,
        GlobalSet(d.focus),
        End,
    ]);
    c.extend([
        NIL,
        LocalSet(other),
        LocalGet(length),
        I32Const(5),
        I32GeU,
        If(E),
    ]);
    // The browser splits the related control's id into two bytes.
    c.extend(word(3));
    c.extend(word(4));
    c.extend([
        I32Const(8),
        I32Shl,
        I32Or,
        LocalTee(id),
        If(E),
        GlobalGet(d.roots),
        LocalSet(other),
        Block(E),
        Loop(E),
        LocalGet(other),
        RefIsNull,
        BrIf(1),
    ]);
    field(class, ID, other, c);
    c.extend([LocalGet(id), I32Eq, BrIf(1)]);
    field(class, FIRST, other, c);
    c.extend([RefIsNull, I32Eqz, If(E)]);
    field(class, FIRST, other, c);
    c.extend([LocalSet(other), Br(1), End]);
    traversal::advance(class, other, None, c);
    c.extend([Br(0), End, End, End, End]);
    // Focus transfers within a single window only notify the controls.
    let win = l.classes.load_builtin(Builtin::Desktop(Window));
    let current = window_tmp;
    let opposite = current + 1;
    for (source, root) in [(node, current), (other, opposite)] {
        c.extend([
            LocalGet(source),
            LocalSet(root),
            Block(E),
            Loop(E),
            LocalGet(root),
            RefIsNull,
            BrIf(1),
            LocalGet(root),
            RefTestNonNull(HeapType::Concrete(win)),
            BrIf(1),
        ]);
        field(class, PARENT, root, c);
        c.extend([LocalSet(root), Br(0), End, End]);
    }
    c.extend([
        LocalGet(current),
        RefIsNull,
        I32Eqz,
        LocalGet(current),
        LocalGet(opposite),
        RefEq,
        I32Eqz,
        I32And,
        If(E),
        LocalGet(code),
        I32Const(1004),
        I32Eq,
        If(E),
    ]);
    window::change(current, opposite, 207, listeners, event, l, c)?;
    c.push(Else);
    window::change(current, opposite, 208, listeners, event, l, c)?;
    c.extend([End, End]);
    field(class, LISTENERS, node, c);
    c.extend([
        RefIsNull,
        BrIf(0),
        LocalGet(node),
        Call(virtual_call(
            COMPONENT,
            "getFocusListeners",
            "()[Ljava/awt/event/FocusListener;",
            l,
        )?),
        LocalSet(listeners),
        LocalGet(node),
        LocalGet(code),
        I32Const(0),
        LocalGet(other),
        StructNew(l.builtin_instance(Builtin::Desktop(FocusEvent))),
        LocalSet(event),
        I32Const(0),
        LocalSet(index),
        Block(E),
        Loop(E),
        LocalGet(index),
        LocalGet(listeners),
        cast(array),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(code),
        I32Const(1004),
        I32Eq,
        If(E),
    ]);
    for name in ["focusGained", "focusLost"] {
        if name == "focusLost" {
            c.push(Else);
        }
        c.extend([
            LocalGet(listeners),
            cast(array),
            LocalGet(index),
            ArrayGet(array),
            LocalGet(event),
            Call(virtual_call(
                Builtin::Desktop(FocusListener),
                name,
                "(Ljava/awt/event/FocusEvent;)V",
                l,
            )?),
        ]);
    }
    c.extend([
        End,
        LocalGet(index),
        I32Const(1),
        I32Add,
        LocalSet(index),
        Br(0),
        End,
        End,
        End,
    ]);
    Ok(())
}
