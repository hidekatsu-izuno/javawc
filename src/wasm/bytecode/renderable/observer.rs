//! ToolkitImage subscriptions are per image, even when images share a producer.
use super::*;
use W::*;

pub(super) const WATCH: &str = "$watch";
pub(super) const WATCH_DESC: &str = "(Ljava/awt/image/ImageObserver;)V";
pub(super) const UPDATE: &str = "$update";
pub(super) const UPDATE_DESC: &str = "(IIIII)V";
pub(super) const WATCHERS: u32 = 4;

pub(in crate::wasm::bytecode) fn register<T: Read + Seek>(
    image: u32,
    observer: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        LocalGet(observer),
        RefIsNull,
        I32Eqz,
        If(EMPTY),
        LocalGet(image),
        LocalGet(observer),
        call(B(ToolkitImage), WATCH, WATCH_DESC, l)?,
        End,
    ]);
    Ok(())
}

pub(super) fn watch<T: Read + Seek>(
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    field(class, 1, 0, c);
    c.extend([RefIsNull, I32Eqz, If(EMPTY)]);
    scale::streaming(class, 0, l, c);
    c.extend([I32Eqz, If(EMPTY), Return, End, End]);
    field(class, WATCHERS, 0, c);
    c.extend([LocalTee(2), RefIsNull, If(EMPTY)]);
    vector(class, 2, l, c)?;
    assign(class, WATCHERS, 2, c);
    // Repeated draws with the same observer must not multiply callbacks.
    c.extend([
        Else,
        Block(EMPTY),
        Loop(EMPTY),
        LocalGet(3),
        LocalGet(2),
        call(V, "size", "()I", l)?,
        I32GeU,
        BrIf(1),
        LocalGet(2),
        LocalGet(3),
        call(V, "elementAt", ELEMENT, l)?,
        LocalGet(1),
        RefEq,
        If(EMPTY),
        Return,
        End,
    ]);
    next(3, c);
    c.extend([
        End,
        LocalGet(2),
        LocalGet(1),
        call(V, "addElement", ADD, l)?,
    ]);
    Ok(vec![R, I])
}

pub(super) fn update<T: Read + Seek>(
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // Producer callbacks may query checkImage or the dimensions before
    // decode returns. Publish the state even when no observer is registered.
    field(class, scale::READER, 0, c);
    c.extend([
        RefIsNull,
        I32Eqz,
        If(EMPTY),
        LocalGet(1),
        I32Const(3),
        I32Eq,
        If(EMPTY),
    ]);
    assign(class, scale::LAST_WIDTH, 4, c);
    assign(class, scale::LAST_HEIGHT, 5, c);
    c.extend([End, LocalGet(0), cast(class)]);
    field(class, scale::STATUS, 0, c);
    // SOMEBITS describes an update region, not a persistent readiness bit.
    c.extend([
        LocalGet(1),
        I32Const(!8),
        I32And,
        I32Or,
        set(class, scale::STATUS),
        End,
    ]);
    // Keep the initial set stable if imageUpdate draws the image again.
    field(class, WATCHERS, 0, c);
    c.extend([
        LocalTee(6),
        RefIsNull,
        If(EMPTY),
        Return,
        End,
        LocalGet(1),
        I32Const(32 | 64 | 128),
        I32And,
        LocalTee(9),
        If(EMPTY),
        LocalGet(0),
        cast(class),
        NIL,
        set(class, WATCHERS),
        End,
        LocalGet(6),
        call(V, "size", "()I", l)?,
        LocalSet(7),
        Block(EMPTY),
        Loop(EMPTY),
        LocalGet(8),
        LocalGet(7),
        I32GeU,
        BrIf(1),
        LocalGet(6),
        LocalGet(8),
        call(V, "elementAt", ELEMENT, l)?,
        LocalGet(0),
    ]);
    c.extend((1..=5).map(LocalGet));
    c.extend([call(
        Builtin::Desktop(Desktop::ImageObserver),
        "imageUpdate",
        "(Ljava/awt/Image;IIIII)Z",
        l,
    )?]);
    // A callback can flush the image and dispatch a nested ABORT. Stop
    // the interrupted notification. Terminal lists are already detached.
    field(class, WATCHERS, 0, c);
    c.extend([
        LocalGet(6),
        RefEq,
        LocalGet(9),
        I32Or,
        I32Eqz,
        If(EMPTY),
        Return,
        End,
        LocalGet(9),
        I32Or,
        If(EMPTY),
        LocalGet(8),
        I32Const(1),
        I32Add,
        LocalSet(8),
        Else,
        LocalGet(6),
        LocalGet(8),
        call(V, "removeElementAt", "(I)V", l)?,
        LocalGet(7),
        I32Const(1),
        I32Sub,
        LocalSet(7),
        End,
        Br(0),
        End,
        End,
    ]);
    Ok(vec![R, I, I, I])
}
