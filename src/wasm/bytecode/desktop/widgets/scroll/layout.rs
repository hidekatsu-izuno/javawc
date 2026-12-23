//! ScrollPane has a single child. Its Java position includes the scroll
//! displacement even before the browser reports the next layout.
use super::*;

const G: Builtin = Builtin::Desktop(Graphics);
const DIM: &str = "()Ljava/awt/Dimension;";

fn child<R: Read + Seek>(local: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        LocalGet(0),
        Call(virtual_call(PANE, "getComponentCount", "()I", l)?),
        I32Eqz,
        If(E),
        Return,
        End,
        LocalGet(0),
        I32Const(0),
        Call(virtual_call(
            PANE,
            "getComponent",
            "(I)Ljava/awt/Component;",
            l,
        )?),
        LocalSet(local),
    ]);
    Ok(())
}

pub(super) fn print<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CHILD: u32 = 2;
    const LOCATION: u32 = 3;
    const SIZE: u32 = 4;
    const BORDER: u32 = 5;
    const COPY: u32 = 6;
    child(CHILD, l, c)?;
    c.extend([
        LocalGet(CHILD),
        Call(virtual_call(
            COMPONENT,
            "getLocation",
            "()Ljava/awt/Point;",
            l,
        )?),
        LocalSet(LOCATION),
        LocalGet(0),
        Call(virtual_call(PANE, "getViewportSize", DIM, l)?),
        LocalSet(SIZE),
        LocalGet(0),
        Call(virtual_call(PANE, "getInsets", "()Ljava/awt/Insets;", l)?),
        LocalSet(BORDER),
        LocalGet(1),
        Call(virtual_call(G, "create", "()Ljava/awt/Graphics;", l)?),
        LocalSet(COPY),
        Block(E),
    ]);
    exceptions::open_catch(c);
    let insets = l.classes.load_builtin(point::INSETS);
    let dim = l.classes.load_builtin(point::DIMENSION);
    let point = l.classes.load_builtin(point::OWNER);
    c.push(LocalGet(COPY));
    for i in [1, 0] {
        field(insets, i, BORDER, c);
    }
    for i in 0..2 {
        field(dim, i, SIZE, c);
    }
    c.extend([
        Call(virtual_call(G, "clipRect", "(IIII)V", l)?),
        LocalGet(COPY),
    ]);
    for i in 0..2 {
        field(point, i, LOCATION, c);
    }
    c.extend([
        Call(virtual_call(G, "translate", "(II)V", l)?),
        LocalGet(CHILD),
        LocalGet(COPY),
        Call(virtual_call(
            COMPONENT,
            "printAll",
            "(Ljava/awt/Graphics;)V",
            l,
        )?),
        Br(2),
    ]);
    let dispose = virtual_call(G, "dispose", "()V", l)?;
    exceptions::close_catch(c);
    c.extend([
        LocalGet(COPY),
        Call(dispose),
        Throw(exceptions::TAG),
        End,
        LocalGet(COPY),
        Call(dispose),
    ]);
    Ok(vec![PAYLOAD; 5])
}

pub(super) fn arrange<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CHILD: u32 = 1;
    const OFFSET: u32 = 2;
    const VIEW: u32 = 3;
    const PREF: u32 = 4;
    const SIZE: u32 = 5;
    const SPAN: u32 = 7;
    const ADJ: u32 = 8;
    let pane = l.classes.load_builtin(PANE);
    let axis = l.classes.load_builtin(AXIS);
    let dim = l.classes.load_builtin(point::DIMENSION);
    let point = l.classes.load_builtin(point::OWNER);
    child(CHILD, l, c)?;
    c.extend([
        LocalGet(0),
        Call(virtual_call(
            PANE,
            "getScrollPosition",
            "()Ljava/awt/Point;",
            l,
        )?),
        LocalSet(OFFSET),
        LocalGet(0),
        Call(virtual_call(PANE, "getViewportSize", DIM, l)?),
        LocalSet(VIEW),
        LocalGet(CHILD),
        Call(virtual_call(COMPONENT, "getPreferredSize", DIM, l)?),
        LocalSet(PREF),
    ]);
    // A small child fills the viewport. Keep the preferred Dimension immutable.
    for i in 0..2 {
        field(dim, i, PREF, c);
        field(dim, i, VIEW, c);
        c.extend([I32GtS, If(BlockType::Result(INT))]);
        field(dim, i, PREF, c);
        c.push(Else);
        field(dim, i, VIEW, c);
        c.extend([End, LocalSet(SIZE + i)]);
    }
    c.push(LocalGet(CHILD));
    for i in 0..2 {
        c.push(I32Const(0));
        field(point, i, OFFSET, c);
        c.push(I32Sub);
    }
    c.extend([
        LocalGet(SIZE),
        LocalGet(SIZE + 1),
        Call(virtual_call(COMPONENT, "reshape", "(IIII)V", l)?),
    ]);
    for i in 0..2 {
        field(pane, H + i, 0, c);
        c.push(LocalSet(ADJ));
        field(dim, i, VIEW, c);
        c.extend([
            LocalTee(SPAN),
            I32Const(1),
            I32LtS,
            If(E),
            I32Const(1),
            LocalSet(SPAN),
            End,
            LocalGet(SIZE + i),
            I32Const(1),
            I32LtS,
            If(E),
            I32Const(1),
            LocalSet(SIZE + i),
            End,
        ]);
        put(axis, ADJ, MAX, LocalGet(SIZE + i), c);
        put(axis, ADJ, EXTENT, LocalGet(SPAN), c);
        // Reapply the old position through the normal clamping and event path.
        c.push(LocalGet(ADJ));
        field(axis, 2, ADJ, c);
        c.push(Call(virtual_call(AXIS, "setValue", "(I)V", l)?));
    }
    Ok(vec![
        PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT, INT, INT, PAYLOAD,
    ])
}

// Runs on a ScrollPaneAdjustable before its user listeners are called.
pub(super) fn move_child<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let axis = l.classes.load_builtin(AXIS);
    let pane = l.classes.load_builtin(PANE);
    field(axis, 0, 0, c);
    c.push(LocalSet(2));
    field(pane, FIRST, 2, c);
    c.extend([LocalTee(3), RefIsNull, I32Eqz, If(E), LocalGet(3)]);
    for slot in [H, V] {
        c.push(I32Const(0));
        position(pane, axis, 2, slot, c);
        c.push(I32Sub);
    }
    c.extend([
        Call(virtual_call(COMPONENT, "setLocation", "(II)V", l)?),
        End,
    ]);
    Ok(())
}
