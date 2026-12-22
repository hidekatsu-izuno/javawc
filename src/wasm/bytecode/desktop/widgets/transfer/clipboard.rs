use super::*;
const TASK: Builtin = Builtin::Desktop(ClipboardNotification);
const CALLBACK: &str = "(Ljava/awt/datatransfer/Clipboard;Ljava/awt/datatransfer/Transferable;)V";
const LIST: &str = "[Ljava/awt/datatransfer/FlavorListener;";

pub(super) fn notify<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, 3, 0, c);
    c.push(If(E));
    field(class, 0, 0, c);
    field(class, 1, 0, c);
    c.extend([
        StructNew(l.builtin_instance(Builtin::Desktop(FlavorEvent))),
        Call(virtual_call(
            Builtin::Desktop(FlavorListener),
            "flavorsChanged",
            "(Ljava/awt/datatransfer/FlavorEvent;)V",
            l,
        )?),
        Else,
    ]);
    for slot in 0..3 {
        field(class, slot, 0, c);
    }
    c.extend([
        Call(virtual_call(
            Builtin::Desktop(ClipboardOwner),
            "lostOwnership",
            CALLBACK,
            l,
        )?),
        End,
    ]);
    Ok(())
}
fn post<R: Read + Seek>(
    class: u32,
    flavor: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        LocalGet(0),
        LocalGet(3),
        I32Const(flavor as i32),
        StructNew(l.builtin_instance(TASK)),
    ]);
    if l.browser.is_some() {
        c.push(Call(static_call(
            class,
            Builtin::Desktop(EventQueue),
            "invokeLater",
            "(Ljava/lang/Runnable;)V",
            l,
        )?));
    } else {
        c.push(Call(virtual_call(TASK, "run", "()V", l)?));
    }
    Ok(())
}

// Use sets for comparison. Reordering a Transferable's preferences or
// changing the text without changing its flavors must not fire an event.
pub(super) fn replace<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (old, owner, before, after, items, i) = (3, 4, 5, 6, 7, 8);
    let array = l.classes.load(FLAVORS)?;
    let listeners = l.classes.load(LIST)?;
    let hash = Builtin::Collections(collections::Class::HashSet);
    let (ty, new) = collections::constructor(class, hash, "()V", l)?;
    field(class, 1, 0, c);
    c.push(LocalSet(old));
    field(class, 2, 0, c);
    c.push(LocalSet(owner));
    put(class, 0, 1, LocalGet(1), c);
    put(class, 0, 2, LocalGet(2), c);
    c.extend([
        LocalGet(owner),
        RefIsNull,
        I32Eqz,
        LocalGet(owner),
        LocalGet(2),
        RefEq,
        I32Eqz,
        I32And,
        If(E),
        LocalGet(owner),
    ]);
    post(class, false, l, c)?;
    c.push(End);
    field(class, 3, 0, c);
    c.extend([RefIsNull, If(E), Return, End]);
    for (source, set) in [(old, before), (1, after)] {
        c.extend([
            StructNewDefault(ty),
            LocalTee(set),
            Call(new),
            LocalGet(source),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(source),
            Call(virtual_call(
                DATA,
                "getTransferDataFlavors",
                "()[Ljava/awt/datatransfer/DataFlavor;",
                l,
            )?),
            LocalSet(items),
            I32Const(0),
            LocalSet(i),
            Block(E),
            Loop(E),
            LocalGet(i),
            LocalGet(items),
            cast(array),
            ArrayLen,
            I32GeU,
            BrIf(1),
            LocalGet(set),
            LocalGet(items),
            cast(array),
            LocalGet(i),
            ArrayGet(array),
            Call(virtual_call(hash, "add", "(Ljava/lang/Object;)Z", l)?),
            Drop,
            LocalGet(i),
            I32Const(1),
            I32Add,
            LocalSet(i),
            Br(0),
            End,
            End,
            End,
        ]);
    }
    c.extend([
        LocalGet(before),
        LocalGet(after),
        Call(virtual_call(hash, "equals", "(Ljava/lang/Object;)Z", l)?),
        If(E),
        Return,
        End,
        LocalGet(0),
        Call(virtual_call(
            BOARD,
            "getFlavorListeners",
            "()[Ljava/awt/datatransfer/FlavorListener;",
            l,
        )?),
        LocalSet(items),
        I32Const(0),
        LocalSet(i),
        Block(E),
        Loop(E),
        LocalGet(i),
        LocalGet(items),
        cast(listeners),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(items),
        cast(listeners),
        LocalGet(i),
        ArrayGet(listeners),
    ]);
    post(class, true, l, c)?;
    c.extend([
        LocalGet(i),
        I32Const(1),
        I32Add,
        LocalSet(i),
        Br(0),
        End,
        End,
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, I])
}
