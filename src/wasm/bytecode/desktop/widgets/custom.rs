//! Application-provided layouts run in the guest. The browser receives the
//! resulting child rectangles and reports changes to the available space.
use super::*;
use W::*;
const E: BlockType = BlockType::Empty;
const LM: Builtin = Builtin::Desktop(LayoutManager);
const LM2: Builtin = Builtin::Desktop(LayoutManager2);
const CONTAINER: Builtin = Builtin::Desktop(Container);

fn application<R: Read + Seek>(
    node: u32,
    manager: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let class = l.classes.load_builtin(COMPONENT);
    field(class, LAYOUT, node, c);
    c.extend([LocalTee(manager), RefIsNull, I32Eqz]);
    for kind in [
        FlowLayout,
        GridLayout,
        BorderLayout,
        CardLayout,
        GridBagLayout,
    ] {
        let ty = l.classes.load_builtin(Builtin::Desktop(kind));
        c.extend([
            LocalGet(manager),
            RefTestNonNull(HeapType::Concrete(ty)),
            I32Eqz,
            I32And,
        ]);
    }
}

pub(super) fn child<R: Read + Seek>(
    add: bool,
    moving: bool,
    child: u32,
    manager: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = l.classes.load_builtin(COMPONENT);
    put(class, 0, LAYOUT_VALID, I32Const(0), c);
    validation::if_valid(0, l, c)?;
    application(0, manager, l, c);
    c.push(If(E));
    if add {
        c.push(LocalGet(manager));
        let ty = l.classes.load_builtin(LM2);
        l.type_test(ty, c);
        c.extend([
            If(E),
            LocalGet(manager),
            LocalGet(child),
            LocalGet(2),
            Call(virtual_call(
                LM2,
                "addLayoutComponent",
                "(Ljava/awt/Component;Ljava/lang/Object;)V",
                l,
            )?),
            Else,
            LocalGet(2),
            RefTestNonNull(HeapType::Concrete(l.runtime_string())),
            I32Const(i32::from(moving)),
            I32Or,
            If(E),
            LocalGet(manager),
            LocalGet(2),
            LocalGet(child),
            Call(virtual_call(
                LM,
                "addLayoutComponent",
                "(Ljava/lang/String;Ljava/awt/Component;)V",
                l,
            )?),
            End,
            End,
        ]);
    } else {
        c.extend([
            LocalGet(manager),
            LocalGet(child),
            Call(virtual_call(
                LM,
                "removeLayoutComponent",
                "(Ljava/awt/Component;)V",
                l,
            )?),
        ]);
    }
    c.push(End);
    Ok(())
}

pub(super) fn invalidate<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let class = l.classes.load_builtin(COMPONENT);
    put(class, 0, LAYOUT_VALID, I32Const(0), c);
    put(class, 0, validation::STATE, I32Const(0), c);
    field(class, LAYOUT, 0, c);
    let ty = l.classes.load_builtin(LM2);
    l.type_test(ty, c);
    c.push(If(E));
    field(class, LAYOUT, 0, c);
    c.extend([
        LocalGet(0),
        Call(virtual_call(
            LM2,
            "invalidateLayout",
            "(Ljava/awt/Container;)V",
            l,
        )?),
        End,
    ]);
    Ok(())
}

pub(super) fn layout<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let class = l.classes.load_builtin(COMPONENT);
    field(class, LAYOUT, 0, c);
    c.extend([RefIsNull, I32Eqz, If(E)]);
    application(0, 1, l, c);
    c.push(If(E));
    put(class, 0, LAYOUT_VALID, I32Const(1), c);
    if l.browser.is_some() {
        c.push(Else);
        validation::in_layout(class, c);
        c.extend([If(E), Return, End]);
    }
    c.extend([
        End,
        LocalGet(1),
        LocalGet(0),
        Call(virtual_call(
            LM,
            "layoutContainer",
            "(Ljava/awt/Container;)V",
            l,
        )?),
        Return,
        End,
    ]);
    Ok(())
}

pub(super) fn render<R: Read + Seek>(
    node: u32,
    manager: u32,
    tracking: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = l.classes.load_builtin(COMPONENT);
    application(node, manager, l, c);
    c.extend([If(E), I32Const(1), LocalSet(tracking)]);
    field(class, LAYOUT_VALID, node, c);
    c.extend([I32Eqz, If(E)]);
    put(class, node, LAYOUT_VALID, I32Const(1), c);
    c.extend([
        LocalGet(node),
        Call(virtual_call(CONTAINER, "doLayout", "()V", l)?),
        End,
        End,
    ]);
    Ok(())
}
