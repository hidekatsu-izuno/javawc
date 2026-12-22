//! Server-side window lifecycle. Modal setVisible enters the same Wasm
//! event loop as the launcher, keeping the caller's Java stack suspended.
use super::*;
use W::*;
const E: BlockType = BlockType::Empty;
const WIN: Builtin = Builtin::Desktop(Window);
pub(super) const FOCUS: u32 = OWNER + 9;
pub(super) const DISPLAYABLE: u32 = OWNER + 10;
pub(super) const BARE: u32 = OWNER + 11;
pub(super) const OPACITY: u32 = OWNER + 12;
const SHOW_WITH_OWNER: u32 = OWNER + 13;
pub(super) const ALWAYS_ON_TOP: u32 = OWNER + 14;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Filter {
    All,
    Frames,
    Owned,
    Ownerless,
}

pub(super) const OWNER: u32 = FIELDS.len() as u32;
pub(super) const LISTENERS: u32 = OWNER + 1;
pub(super) const FIXED: u32 = OWNER + 2;
const OPENED: u32 = OWNER + 3;
pub(super) const RANK: u32 = OWNER + 4;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Init(bool, bool),
    Pack,
    Decorate,
    Opacity,
    List(Filter),
    Order(bool),
    AlwaysOnTop,
    IsAlwaysOnTop,
    Active(bool),
    Focused,
    Visible,
    Dispose,
}

impl Operation {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::List(filter) => return list(filter, l, c),
            Self::IsAlwaysOnTop => field(class, ALWAYS_ON_TOP, 0, c),
            Self::AlwaysOnTop => {
                field(class, ALWAYS_ON_TOP, 0, c);
                c.extend([LocalGet(1), I32Ne, If(E)]);
                put(class, 0, ALWAYS_ON_TOP, LocalGet(1), c);
                field(class, HIDDEN, 0, c);
                c.extend([I32Eqz, If(E)]);
                let locals = order(Some(true), false, 2, l, c)?;
                c.extend([
                    End,
                    LocalGet(0),
                    literal("alwaysOnTop", l),
                    LocalGet(1),
                    I32Eqz,
                    LocalGet(1),
                    Call(virtual_call_from(
                        class,
                        COMPONENT,
                        "firePropertyChange",
                        property::BOOL,
                        l,
                    )?),
                    End,
                ]);
                // Reapply even if this owner was unchanged. A child can
                // independently have left the top group through toBack().
                owned(ChildAction::AlwaysOnTop, 2, l, c)?;
                return Ok(locals);
            }
            Self::Order(front) => {
                if !front {
                    field(class, ALWAYS_ON_TOP, 0, c);
                    c.extend([
                        If(E),
                        LocalGet(0),
                        I32Const(0),
                        Call(virtual_call(WIN, "setAlwaysOnTop", "(Z)V", l)?),
                        End,
                    ]);
                }
                field(class, HIDDEN, 0, c);
                c.extend([If(E), Return, End]);
                return order(Some(front), true, 1, l, c);
            }
            Self::Focused => {
                c.extend([
                    LocalGet(0),
                    Call(virtual_call(
                        WIN,
                        "getFocusOwner",
                        "()Ljava/awt/Component;",
                        l,
                    )?),
                    RefIsNull,
                    I32Eqz,
                ]);
            }
            Self::Active(manager) => {
                c.push(l.browser.map_or(NIL, |d| GlobalGet(d.active)));
                if !manager {
                    c.extend([LocalGet(0), RefEq]);
                }
            }
            Self::Decorate => {
                let dialog = class == l.classes.load_builtin(Builtin::Desktop(Dialog));
                field(class, DISPLAYABLE, 0, c);
                invalid_state(
                    if dialog {
                        "The dialog is displayable."
                    } else {
                        "The frame is displayable."
                    },
                    l,
                    c,
                );
                field(class, OPACITY, 0, c);
                c.extend([F32Const(1f32.into()), F32Lt, LocalGet(1), I32Eqz, I32And]);
                invalid_state(
                    if dialog {
                        "The dialog is not opaque"
                    } else {
                        "The frame is not opaque"
                    },
                    l,
                    c,
                );
                put(class, 0, BARE, LocalGet(1), c);
            }
            Self::Opacity => {
                field(class, BARE, 0, c);
                c.extend([I32Eqz, LocalGet(1), F32Const(1f32.into()), F32Lt, I32And]);
                invalid_state(
                    if class == l.classes.load_builtin(Builtin::Desktop(Dialog)) {
                        "The dialog is decorated"
                    } else {
                        "The frame is decorated"
                    },
                    l,
                    c,
                );
                c.extend([
                    LocalGet(1),
                    F32Const(0f32.into()),
                    F32Lt,
                    LocalGet(1),
                    F32Const(1f32.into()),
                    F32Gt,
                    I32Or,
                    If(E),
                ]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::IllegalArgumentException),
                    literal(
                        "The value of opacity should be in the range [0.0f .. 1.0f].",
                        l,
                    ),
                    c,
                );
                c.push(End);
                put(class, 0, OPACITY, LocalGet(1), c);
            }
            Self::Init(title, modal) => {
                Method::Init(false, false).emit(class, l, c)?;
                put(class, 0, OWNER, W::LocalGet(1), c);
                c.extend([
                    LocalGet(1),
                    RefIsNull,
                    I32Eqz,
                    If(E),
                    LocalGet(0),
                    cast(class),
                ]);
                field(l.classes.load_builtin(WIN), ALWAYS_ON_TOP, 1, c);
                c.extend([store(class, ALWAYS_ON_TOP), End]);
                put(class, 0, OPACITY, F32Const(1f32.into()), c);
                if class == l.classes.load_builtin(WIN) {
                    put(class, 0, BARE, I32Const(1), c);
                    put(class, 0, FIXED, I32Const(1), c);
                }
                if title {
                    put(class, 0, TEXT, W::LocalGet(2), c);
                }
                if modal {
                    put(class, 0, CHECKED, W::LocalGet(if title { 3 } else { 2 }), c);
                }
                put(class, 0, HIDDEN, W::I32Const(1), c);
                put(
                    class,
                    0,
                    LAYOUT,
                    W::StructNewDefault(l.builtin_instance(Builtin::Desktop(BorderLayout))),
                    c,
                );
                if let Some(d) = l.browser {
                    append(
                        d.roots,
                        l.classes.load_builtin(COMPONENT),
                        2 + u32::from(title) + u32::from(modal),
                        c,
                    );
                    return Ok(vec![PAYLOAD]);
                }
            }
            Self::Pack => {
                realize(1, l, c);
                // With no explicit size the HTML container uses its content size.
                for axis in [WIDTH, HEIGHT] {
                    put(class, 0, axis, W::I32Const(0), c);
                }
                return Ok(vec![PAYLOAD]);
            }
            Self::Visible => {
                c.extend([W::LocalGet(1), W::If(BlockType::Empty)]);
                field(class, HIDDEN, 0, c);
                c.extend([
                    I32Eqz,
                    If(E),
                    LocalGet(0),
                    Call(virtual_call(WIN, "toFront", "()V", l)?),
                    Return,
                    End,
                ]);
                realize(2, l, c);
                put(class, 0, HIDDEN, W::I32Const(0), c);
                let locals = order(Some(true), true, 2, l, c)?;
                owned(ChildAction::Restore, 2, l, c)?;
                field(class, OPENED, 0, c);
                c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                put(class, 0, OPENED, W::I32Const(1), c);
                dispatch(0, 2, 3, 200, l, c)?;
                c.push(W::End);
                if l.browser.is_some() {
                    field(class, CHECKED, 0, c);
                    field(class, HIDDEN, 0, c);
                    c.extend([
                        W::I32Eqz,
                        W::I32And,
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        W::I32Const(0),
                        W::Call(l.browser_loop()),
                        W::End,
                    ]);
                }
                c.push(Else);
                owned(ChildAction::Hide, 2, l, c)?;
                put(class, 0, HIDDEN, I32Const(1), c);
                order(None, true, 2, l, c)?;
                c.push(End);
                return Ok(locals);
            }
            Self::Dispose => {
                put(class, 0, SHOW_WITH_OWNER, I32Const(0), c);
                field(class, DISPLAYABLE, 0, c);
                c.extend([I32Eqz, If(E), Return, End]);
                put(class, 0, DISPLAYABLE, I32Const(0), c);
                owned(ChildAction::Dispose, 1, l, c)?;
                put(class, 0, HIDDEN, I32Const(1), c);
                let locals = order(None, true, 1, l, c)?;
                field(class, OPENED, 0, c);
                c.push(W::If(BlockType::Empty));
                put(class, 0, OPENED, W::I32Const(0), c);
                dispatch(0, 1, 2, 202, l, c)?;
                c.push(W::End);
                return Ok(locals);
            }
        }
        Ok(vec![])
    }
}

enum ChildAction {
    AlwaysOnTop,
    Hide,
    Restore,
    Dispose,
}

// Take a snapshot before invoking child callbacks. Children added from a
// listener are outside this pass. The temporaries are shared with order().
fn owned<R: Read + Seek>(
    action: ChildAction,
    base: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (list, node, index) = (base, base + 1, base + 5);
    let win = l.classes.load_builtin(WIN);
    let array = l.classes.load("[Ljava/awt/Window;")?;
    c.extend([
        LocalGet(0),
        Call(virtual_call(
            WIN,
            "getOwnedWindows",
            "()[Ljava/awt/Window;",
            l,
        )?),
        LocalSet(list),
        I32Const(0),
        LocalSet(index),
        Block(E),
        Loop(E),
        LocalGet(index),
        LocalGet(list),
        cast(array),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(list),
        cast(array),
        LocalGet(index),
        ArrayGet(array),
        LocalSet(node),
    ]);
    match action {
        ChildAction::AlwaysOnTop => c.extend([
            LocalGet(node),
            LocalGet(1),
            Call(virtual_call(WIN, "setAlwaysOnTop", "(Z)V", l)?),
        ]),
        ChildAction::Dispose => c.extend([
            LocalGet(node),
            Call(virtual_call(WIN, "dispose", "()V", l)?),
        ]),
        ChildAction::Hide | ChildAction::Restore => {
            let show = matches!(action, ChildAction::Restore);
            if show {
                field(win, SHOW_WITH_OWNER, node, c);
            } else {
                field(win, HIDDEN, node, c);
                c.push(I32Eqz);
            }
            c.push(If(E));
            put(win, node, SHOW_WITH_OWNER, I32Const(i32::from(!show)), c);
            c.extend([
                LocalGet(node),
                I32Const(i32::from(show)),
                Call(virtual_call(WIN, "setVisible", "(Z)V", l)?),
                End,
            ]);
        }
    }
    c.extend([
        LocalGet(index),
        I32Const(1),
        I32Add,
        LocalSet(index),
        Br(0),
        End,
        End,
    ]);
    Ok(())
}

fn invalid_state<R: Read + Seek>(message: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(If(E));
    exceptions::throw_new_with_message(
        l.exception(Builtin::Desktop(IllegalComponentStateException)),
        literal(message, l),
        c,
    );
    c.push(End);
}

// Creating a peer also makes the chain of owner windows displayable.
// Visibility remains independent, including after setVisible(false).
fn realize<R: Read + Seek>(tmp: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let win = l.classes.load_builtin(WIN);
    c.extend([LocalGet(0), LocalSet(tmp), Loop(E)]);
    put(win, tmp, DISPLAYABLE, I32Const(1), c);
    field(win, OWNER, tmp, c);
    c.extend([LocalTee(tmp), RefIsNull, I32Eqz, BrIf(0), End]);
}

// Keep creation order independent of stacking and peer lifetime.
pub(super) fn append(roots: u32, class: u32, tmp: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::GlobalGet(roots),
        W::LocalTee(tmp),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::GlobalSet(roots),
        W::Else,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    field(class, NEXT, tmp, c);
    c.extend([W::RefIsNull, W::BrIf(1)]);
    field(class, NEXT, tmp, c);
    c.extend([W::LocalSet(tmp), W::Br(0), W::End, W::End]);
    put(class, tmp, NEXT, W::LocalGet(0), c);
    c.push(W::End);
}

pub(super) fn dispatch<R: Read + Seek>(
    node: u32,
    listener: u32,
    event: u32,
    id: i32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = l.classes.load_builtin(Builtin::Desktop(Window));
    let link = l.classes.load_builtin(LINK);
    let name = match id {
        200 => "windowOpened",
        201 => "windowClosing",
        202 => "windowClosed",
        203 => "windowIconified",
        204 => "windowDeiconified",
        _ => unreachable!(),
    };
    let call = virtual_call(Builtin::Desktop(WindowListener), name, WINDOW_EVENT, l)?;
    field(class, LISTENERS, node, c);
    c.extend([W::LocalTee(listener), W::RefIsNull, W::If(BlockType::Empty)]);
    if id == 201 {
        let dispose = virtual_call(Builtin::Desktop(Window), "dispose", "()V", l)?;
        c.extend([W::LocalGet(node), W::Call(dispose)]);
    }
    c.extend([
        W::Else,
        W::LocalGet(node),
        W::I32Const(id),
        W::I32Const(0),
        W::I32Const(0),
        NIL,
        W::StructNew(l.builtin_instance(Builtin::Desktop(WindowEvent))),
        W::LocalSet(event),
        W::Loop(BlockType::Empty),
    ]);
    field(link, 0, listener, c);
    field(link, 1, listener, c);
    c.extend([
        W::LocalSet(listener),
        W::LocalGet(event),
        W::Call(call),
        W::LocalGet(listener),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn list<R: Read + Seek>(
    filter: Filter,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let frames = matches!(filter, Filter::Frames);
    let ty = l.classes.load(if frames {
        "[Ljava/awt/Frame;"
    } else {
        "[Ljava/awt/Window;"
    })?;
    let Some(d) = l.browser else {
        c.extend([I32Const(0), ArrayNewDefault(ty)]);
        return Ok(vec![]);
    };
    let win = l.classes.load_builtin(WIN);
    let kind = if frames {
        l.classes.load_builtin(Builtin::Desktop(Frame))
    } else {
        win
    };
    let component = l.classes.load_builtin(COMPONENT);
    let node = u32::from(matches!(filter, Filter::Owned));
    let (index, array) = (node + 1, node + 2);
    for fill in [false, true] {
        if fill {
            c.extend([
                LocalGet(index),
                ArrayNewDefault(ty),
                LocalSet(array),
                I32Const(0),
                LocalSet(index),
            ]);
        }
        c.extend([
            GlobalGet(d.roots),
            LocalSet(node),
            Block(E),
            Loop(E),
            LocalGet(node),
            RefIsNull,
            BrIf(1),
            LocalGet(node),
            RefTestNonNull(HeapType::Concrete(kind)),
            If(E),
        ]);
        let owner = matches!(filter, Filter::Owned | Filter::Ownerless);
        if owner {
            field(win, OWNER, node, c);
            if matches!(filter, Filter::Owned) {
                c.extend([LocalGet(0), RefEq]);
            } else {
                c.push(RefIsNull);
            }
            c.push(If(E));
        }
        if fill {
            c.extend([
                LocalGet(array),
                cast(ty),
                LocalGet(index),
                LocalGet(node),
                ArraySet(ty),
            ]);
        }
        c.extend([LocalGet(index), I32Const(1), I32Add, LocalSet(index)]);
        if owner {
            c.push(End);
        }
        c.push(End);
        field(component, NEXT, node, c);
        c.extend([LocalSet(node), Br(0), End, End]);
    }
    c.push(LocalGet(array));
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
}

// Ranks are contiguous: hidden (zero), ordinary windows, always-on-top
// windows. Raising an ordinary window activates it below the top group.
// Changing groups alone does not transfer keyboard activation.
fn order<R: Read + Seek>(
    front: Option<bool>,
    activate: bool,
    base: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let locals = vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ];
    let Some(d) = l.browser else {
        return Ok(locals);
    };
    let win = l.classes.load_builtin(WIN);
    let component = l.classes.load_builtin(COMPONENT);
    let insert = base + 7;
    let [listener, event, node, old, top, rank, max] = [0, 1, 2, 3, 4, 5, 6].map(|i| base + i);
    c.extend([
        GlobalGet(d.active),
        LocalSet(old),
        NIL,
        LocalSet(top),
        I32Const(0),
        LocalSet(max),
        I32Const(1),
        LocalSet(insert),
    ]);
    field(win, RANK, 0, c);
    c.push(LocalSet(rank));
    put(win, 0, RANK, I32Const(0), c);
    c.extend([
        GlobalGet(d.roots),
        LocalSet(node),
        Block(E),
        Loop(E),
        LocalGet(node),
        RefIsNull,
        BrIf(1),
        LocalGet(node),
        RefTestNonNull(HeapType::Concrete(win)),
        If(E),
    ]);
    field(win, RANK, node, c);
    c.extend([If(E), LocalGet(node), cast(win)]);
    field(win, RANK, node, c);
    field(win, RANK, node, c);
    c.extend([
        LocalGet(rank),
        I32GtU,
        LocalGet(rank),
        I32Eqz,
        I32Eqz,
        I32And,
        I32Sub,
    ]);
    if front == Some(true) {
        // Keep pinned peers above a normal insertion. Count all other
        // visible peers below the new position while compacting ranks.
        field(win, ALWAYS_ON_TOP, node, c);
        field(win, ALWAYS_ON_TOP, 0, c);
        c.extend([
            I32GtU,
            If(BlockType::Result(ValType::I32)),
            I32Const(1),
            Else,
            LocalGet(insert),
            I32Const(1),
            I32Add,
            LocalSet(insert),
            I32Const(0),
            End,
            I32Add,
        ]);
    } else if front == Some(false) {
        c.extend([I32Const(1), I32Add]);
    }
    c.push(store(win, RANK));
    field(win, RANK, node, c);
    c.extend([LocalGet(max), I32GtU, If(E)]);
    field(win, RANK, node, c);
    c.extend([LocalSet(max), LocalGet(node), LocalSet(top), End, End, End]);
    field(component, NEXT, node, c);
    c.extend([LocalSet(node), Br(0), End, End]);
    match front {
        Some(true) => c.extend([
            LocalGet(0),
            cast(win),
            LocalGet(insert),
            store(win, RANK),
            LocalGet(0),
            LocalSet(top),
        ]),
        Some(false) => {
            put(win, 0, RANK, I32Const(1), c);
            c.extend([
                LocalGet(top),
                RefIsNull,
                If(E),
                LocalGet(0),
                LocalSet(top),
                End,
            ]);
        }
        None => {
            // Closing an inactive palette must leave the active editor alone.
            c.extend([
                LocalGet(old),
                RefIsNull,
                I32Eqz,
                LocalGet(old),
                LocalGet(0),
                RefEq,
                I32Eqz,
                I32And,
                If(E),
                LocalGet(old),
                LocalSet(top),
                End,
            ]);
            for global in [d.focus, d.request_focus] {
                root(component, global, node, c);
                c.extend([
                    LocalGet(node),
                    LocalGet(0),
                    RefEq,
                    If(E),
                    NIL,
                    GlobalSet(global),
                    End,
                ]);
            }
        }
    }
    if !activate {
        return Ok(locals);
    }
    c.extend([
        LocalGet(old),
        LocalGet(top),
        RefEq,
        I32Eqz,
        If(E),
        LocalGet(top),
        GlobalSet(d.active),
    ]);
    for (target, other, id) in [(old, top, 206), (top, old, 205)] {
        c.extend([
            LocalGet(target),
            RefIsNull,
            I32Eqz,
            GlobalGet(d.active),
            LocalGet(top),
            RefEq,
            I32And,
            If(E),
        ]);
        change(target, other, id, listener, event, l, c)?;
        c.push(End);
    }
    c.push(End);
    Ok(locals)
}
fn root(component: u32, global: u32, node: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        GlobalGet(global),
        LocalTee(node),
        RefIsNull,
        I32Eqz,
        If(E),
        Block(E),
        Loop(E),
    ]);
    field(component, PARENT, node, c);
    c.extend([RefIsNull, BrIf(1)]);
    field(component, PARENT, node, c);
    c.extend([LocalSet(node), Br(0), End, End, End]);
}
pub(super) fn change<R: Read + Seek>(
    node: u32,
    other: u32,
    id: i32,
    listener: u32,
    event: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (slot, kind, name) = match id {
        205 => (LISTENERS, WindowListener, "windowActivated"),
        206 => (LISTENERS, WindowListener, "windowDeactivated"),
        207 => (FOCUS, WindowFocusListener, "windowGainedFocus"),
        208 => (FOCUS, WindowFocusListener, "windowLostFocus"),
        _ => unreachable!(),
    };
    let link = l.classes.load_builtin(LINK);
    field(l.classes.load_builtin(WIN), slot, node, c);
    c.extend([
        LocalTee(listener),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(node),
        I32Const(id),
        I32Const(0),
        I32Const(0),
        LocalGet(other),
        StructNew(l.builtin_instance(Builtin::Desktop(WindowEvent))),
        LocalSet(event),
        Loop(E),
    ]);
    field(link, 0, listener, c);
    field(link, 1, listener, c);
    c.extend([
        LocalSet(listener),
        LocalGet(event),
        Call(virtual_call(Builtin::Desktop(kind), name, WINDOW_EVENT, l)?),
        LocalGet(listener),
        RefIsNull,
        I32Eqz,
        BrIf(0),
        End,
        End,
    ]);
    Ok(())
}
