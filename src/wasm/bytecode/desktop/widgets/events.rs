//! Component events use a snapshot so callbacks may edit the listener list.
use super::*;
use W::*;
const E: BlockType = BlockType::Empty;
pub(super) const COMPONENTS: u32 = 42;
pub(super) const PENDING: u32 = 43;
const CALLBACK: &str = "(Ljava/awt/event/ComponentEvent;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Remove(u32),
    List(u32, &'static str),
    New,
    Item,
    Adjustment(bool),
    Bounds(u32, u32),
    ObjectBounds(u32, u32),
    Visible,
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let link = l.classes.load_builtin(LINK);
        match self {
            Self::New | Self::Item | Self::Adjustment(_) => {
                c.extend([LocalGet(1), RefIsNull, If(E)]);
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::IllegalArgumentException),
                ));
                c.push(End);
                put(class, 0, 0, LocalGet(1), c);
                put(class, 0, 1, LocalGet(2), c);
                match self {
                    Self::Item => {
                        put(class, 0, 2, LocalGet(3), c);
                        put(class, 0, 3, LocalGet(4), c);
                    }
                    Self::Adjustment(explicit) => {
                        put(class, 0, 2, LocalGet(4), c);
                        put(class, 0, 3, LocalGet(3), c);
                        if explicit {
                            put(class, 0, 4, LocalGet(5), c);
                        }
                    }
                    _ => {}
                }
            }
            Self::Remove(slot) => {
                field(class, slot, 0, c);
                c.extend([
                    LocalSet(2),
                    Block(E),
                    Loop(E),
                    LocalGet(2),
                    RefIsNull,
                    BrIf(1),
                ]);
                field(link, 0, 2, c);
                c.extend([LocalGet(1), RefEq, If(E)]);
                field(link, 1, 2, c);
                c.extend([LocalSet(4), LocalGet(3), RefIsNull, If(E)]);
                put(class, 0, slot, LocalGet(4), c);
                c.push(Else);
                put(link, 3, 1, LocalGet(4), c);
                c.extend([End, Return, End, LocalGet(2), LocalSet(3)]);
                field(link, 1, 2, c);
                c.extend([LocalSet(2), Br(0), End, End]);
                return Ok(vec![PAYLOAD; 3]);
            }
            Self::List(slot, name) => {
                let array = l.classes.load(name)?;
                for copy in [false, true] {
                    field(class, slot, 0, c);
                    c.extend([
                        LocalSet(1),
                        Block(E),
                        Loop(E),
                        LocalGet(1),
                        RefIsNull,
                        BrIf(1),
                    ]);
                    if copy {
                        c.extend([LocalGet(2), cast(array), LocalGet(3)]);
                        field(link, 0, 1, c);
                        c.push(ArraySet(array));
                    }
                    c.extend([LocalGet(3), I32Const(1), I32Add, LocalSet(3)]);
                    field(link, 1, 1, c);
                    c.extend([LocalSet(1), Br(0), End, End]);
                    if !copy {
                        c.extend([
                            LocalGet(3),
                            ArrayNewDefault(array),
                            LocalSet(2),
                            I32Const(0),
                            LocalSet(3),
                        ]);
                    }
                }
                c.push(LocalGet(2));
                return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32]);
            }
            Self::ObjectBounds(slot, count) => {
                null_check(l, c);
                let (ty, method, desc) = match (slot, count) {
                    (WIDTH, _) => (point::DIMENSION, "setSize", "(II)V"),
                    (_, 2) => (point::OWNER, "setLocation", "(II)V"),
                    _ => (rectangle::OWNER, "setBounds", "(IIII)V"),
                };
                let ty = l.classes.load_builtin(ty);
                c.push(LocalGet(0));
                for i in 0..count {
                    field(ty, i, 1, c);
                }
                c.push(Call(virtual_call(COMPONENT, method, desc, l)?));
            }
            Self::Bounds(slot, count) => {
                let flags = count + 1;
                changed(0, slot, count, |i, c| c.push(LocalGet(i + 1)), l, c);
                c.extend([LocalTee(flags), I32Const(1), I32And, If(E)]);
                put(class, 0, LAYOUT_VALID, I32Const(0), c);
                c.push(End);
                put(class, 0, MEASURED, NIL, c);
                if slot == X {
                    let window = l.classes.load_builtin(Builtin::Desktop(Window));
                    c.extend([
                        LocalGet(0),
                        RefTestNonNull(HeapType::Concrete(window)),
                        If(E),
                    ]);
                    put(window, 0, frame::RELATIVE, I32Const(0), c);
                    c.push(End);
                    put(class, 0, POSITIONED, I32Const(1), c);
                }
                for i in 0..count {
                    put(class, 0, slot + i, LocalGet(i + 1), c);
                }
                dispatch(0, flags, l, c)?;
                return Ok(vec![ValType::I32, PAYLOAD, PAYLOAD, ValType::I32]);
            }
            Self::Visible => {
                field(class, HIDDEN, 0, c);
                c.extend([
                    LocalGet(1),
                    I32Eqz,
                    I32Eq,
                    If(E),
                    Return,
                    End,
                    LocalGet(0),
                    cast(class),
                    LocalGet(1),
                    I32Eqz,
                    store(class, HIDDEN),
                    I32Const(4),
                    I32Const(8),
                    LocalGet(1),
                    Select,
                    LocalSet(2),
                ]);
                dispatch(0, 2, l, c)?;
                return Ok(vec![ValType::I32, PAYLOAD, PAYLOAD, ValType::I32]);
            }
        }
        Ok(vec![])
    }
}

// Keep separate bits for resizing and moving. Both see the final rectangle.
pub(super) fn changed<R: Read + Seek>(
    node: u32,
    slot: u32,
    count: u32,
    mut value: impl FnMut(u32, &mut Vec<W<'static>>),
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.push(I32Const(0));
    for i in 0..count {
        geometry::value(node, slot + i, l, c);
        value(i, c);
        c.push(I32Ne);
        if slot + i < WIDTH {
            c.extend([I32Const(1), I32Shl]);
        }
        c.push(I32Or);
    }
}

pub(super) fn dispatch<R: Read + Seek>(
    node: u32,
    flags: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = l.classes.load_builtin(COMPONENT);
    let array = l.classes.load("[Ljava/awt/event/ComponentListener;")?;
    let (listeners, event, index) = (flags + 1, flags + 2, flags + 3);
    field(class, COMPONENTS, node, c);
    c.extend([RefIsNull, I32Eqz, If(E)]);
    for (mask, id, name) in [
        (1, 101, "componentResized"),
        (2, 100, "componentMoved"),
        (4, 102, "componentShown"),
        (8, 103, "componentHidden"),
    ] {
        c.extend([
            LocalGet(flags),
            I32Const(mask),
            I32And,
            If(E),
            LocalGet(node),
            Call(virtual_call(
                COMPONENT,
                "getComponentListeners",
                "()[Ljava/awt/event/ComponentListener;",
                l,
            )?),
            LocalSet(listeners),
            LocalGet(node),
            I32Const(id),
            StructNew(l.builtin_instance(Builtin::Desktop(ComponentEvent))),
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
            LocalGet(listeners),
            cast(array),
            LocalGet(index),
            ArrayGet(array),
            LocalGet(event),
            Call(virtual_call(
                Builtin::Desktop(ComponentListener),
                name,
                CALLBACK,
                l,
            )?),
            LocalGet(index),
            I32Const(1),
            I32Add,
            LocalSet(index),
            Br(0),
            End,
            End,
            End,
        ]);
    }
    c.push(End);
    Ok(())
}
