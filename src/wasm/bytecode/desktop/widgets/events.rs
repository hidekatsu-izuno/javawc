//! Component events use a snapshot so callbacks may edit the listener list.
use super::*;
use W::*;
const BOUNDS_OP: u32 = 84;
const E: BlockType = BlockType::Empty;
pub(super) const COMPONENTS: u32 = 42;
pub(super) const PENDING: u32 = 43;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Remove(u32),
    List(u32, &'static str),
    New,
    Hierarchy(bool),
    Item,
    Adjustment(bool),
    PartialBounds(u32),
    Reshape,
    ObjectBounds(u32, u32),
    Visible(bool),
    Show,
    Delegate(&'static str, &'static str, u32),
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
            Self::New | Self::Item | Self::Hierarchy(_) | Self::Adjustment(_) => {
                c.extend([LocalGet(1), RefIsNull, If(E)]);
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::IllegalArgumentException),
                ));
                c.push(End);
                put(class, 0, 0, LocalGet(1), c);
                put(class, 0, 1, LocalGet(2), c);
                match self {
                    Self::Hierarchy(flags) => {
                        put(class, 0, 2, LocalGet(3), c);
                        put(class, 0, 3, LocalGet(4), c);
                        if flags {
                            put(class, 0, 4, LocalGet(5), c);
                        }
                    }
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
            Self::PartialBounds(slot) => {
                // Virtual setBounds/reshape overrides must observe the whole rectangle.
                // Keep a size-only change from pinning a child in its HTML layout.
                field(class, BOUNDS_OP, 0, c);
                c.push(LocalSet(3));
                put(class, 0, BOUNDS_OP, I32Const(slot as i32), c);
                exceptions::open_catch(c);
                c.push(LocalGet(0));
                for axis in X..=HEIGHT {
                    if (slot..slot + 2).contains(&axis) {
                        c.push(LocalGet(1 + axis - slot));
                    } else {
                        geometry::value(0, axis, l, c);
                    }
                }
                c.push(Call(virtual_call(COMPONENT, "setBounds", "(IIII)V", l)?));
                put(class, 0, BOUNDS_OP, LocalGet(3), c);
                c.push(Return);
                exceptions::close_catch(c);
                put(class, 0, BOUNDS_OP, LocalGet(3), c);
                c.push(Throw(exceptions::TAG));
                return Ok(vec![ValType::I32]);
            }
            Self::Reshape => {
                let flags = 5;
                changed(0, X, 4, |i, c| c.push(LocalGet(i + 1)), l, c);
                c.extend([LocalTee(flags), I32Const(1), I32And, If(E)]);
                put(class, 0, LAYOUT_VALID, I32Const(0), c);
                c.push(End);
                put(class, 0, MEASURED, NIL, c);
                let window = l.classes.load_builtin(Builtin::Desktop(Window));
                field(class, BOUNDS_OP, 0, c);
                c.extend([
                    I32Const(WIDTH as i32),
                    I32Ne,
                    LocalGet(flags),
                    I32Const(2),
                    I32And,
                    I32Or,
                    If(E),
                    LocalGet(0),
                    RefTestNonNull(HeapType::Concrete(window)),
                    If(E),
                ]);
                put(window, 0, window::PLATFORM, I32Const(0), c);
                put(window, 0, frame::RELATIVE, I32Const(0), c);
                c.push(End);
                put(class, 0, POSITIONED, I32Const(1), c);
                c.push(End);
                put(class, 0, BOUNDS_OP, I32Const(0), c);
                for i in 0..4 {
                    put(class, 0, X + i, LocalGet(i + 1), c);
                }
                field(class, hierarchy::PEER, 0, c);
                c.extend([
                    LocalGet(flags),
                    I32Eqz,
                    I32Eqz,
                    I32And,
                    If(E),
                    LocalGet(flags),
                    I32Const(1),
                    I32And,
                    If(E),
                    LocalGet(0),
                    Call(virtual_call(COMPONENT, "invalidate", "()V", l)?),
                    Else,
                ]);
                validation::parent(l, c)?;
                c.extend([End, End]);
                dispatch(0, flags, l, c)?;
                return Ok(vec![ValType::I32]);
            }
            Self::Delegate(method, desc, args) => {
                c.extend((0..=args).map(LocalGet));
                c.push(Call(virtual_call(COMPONENT, method, desc, l)?));
            }
            Self::Show => {
                c.extend([
                    LocalGet(1),
                    If(E),
                    LocalGet(0),
                    Call(virtual_call(COMPONENT, "show", "()V", l)?),
                    Else,
                    LocalGet(0),
                    Call(virtual_call(COMPONENT, "hide", "()V", l)?),
                    End,
                ]);
            }
            Self::Visible(show) => {
                field(class, HIDDEN, 0, c);
                c.extend([I32Const(i32::from(show)), I32Eq, If(E)]);
                put(class, 0, HIDDEN, I32Const(i32::from(!show)), c);
                visibility(show, l, c)?;
                validation::parent(l, c)?;
                c.push(End);
            }
        }
        Ok(vec![])
    }
}

pub(super) fn visibility<R: Read + Seek>(
    show: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    hierarchy::showing(l, c)?;
    routing::enabled(l.classes.load_builtin(COMPONENT), 0, COMPONENTS, l, c);
    c.extend([
        If(E),
        LocalGet(0),
        LocalGet(0),
        I32Const(if show { 102 } else { 103 }),
        StructNew(l.builtin_instance(Builtin::Desktop(ComponentEvent))),
        Call(routing::send(l)?),
        End,
    ]);
    Ok(())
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
    routing::enabled(class, node, COMPONENTS, l, c);
    // A moved Frame or Dialog can receive WINDOW_MOVED without a listener.
    let window = l.classes.load_builtin(Builtin::Desktop(Window));
    c.extend([
        LocalGet(node),
        RefTestNonNull(HeapType::Concrete(window)),
        I32Or,
        If(E),
    ]);
    for (mask, id) in [(1, 101), (2, 100)] {
        c.extend([
            LocalGet(flags),
            I32Const(mask),
            I32And,
            If(E),
            LocalGet(node),
            LocalGet(node),
            I32Const(id),
            StructNew(l.builtin_instance(Builtin::Desktop(ComponentEvent))),
            Call(routing::send(l)?),
            End,
        ]);
    }
    c.push(End);
    hierarchy::bounds_changed(node, flags, l, c)
}
