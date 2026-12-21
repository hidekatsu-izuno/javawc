//! Server-side window lifecycle. Modal setVisible enters the same Wasm
//! event loop as the launcher, keeping the caller's Java stack suspended.
use super::*;

pub(super) const OWNER: u32 = FIELDS.len() as u32;
pub(super) const LISTENERS: u32 = OWNER + 1;
pub(super) const FIXED: u32 = OWNER + 2;
const OPENED: u32 = OWNER + 3;
const REGISTERED: u32 = OWNER + 4;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Init(bool, bool),
    Pack,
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
            Self::Init(title, modal) => {
                Method::Init(false, false).emit(class, l, c)?;
                put(class, 0, OWNER, W::LocalGet(1), c);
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
            }
            Self::Pack => {
                // With no explicit size the HTML container uses its content size.
                for axis in [WIDTH, HEIGHT] {
                    put(class, 0, axis, W::I32Const(0), c);
                }
            }
            Self::Visible => {
                c.extend([W::LocalGet(1), W::If(BlockType::Empty)]);
                field(class, HIDDEN, 0, c);
                c.extend([W::I32Eqz, W::If(BlockType::Empty), W::Return, W::End]);
                if let Some(display) = l.browser {
                    let dialog = l.classes.load_builtin(Builtin::Desktop(Dialog));
                    c.extend([
                        W::LocalGet(0),
                        W::RefTestNonNull(HeapType::Concrete(dialog)),
                    ]);
                    field(class, REGISTERED, 0, c);
                    c.extend([W::I32Eqz, W::I32And, W::If(BlockType::Empty)]);
                    append(display.roots, l.classes.load_builtin(COMPONENT), 2, c);
                    put(class, 0, REGISTERED, W::I32Const(1), c);
                    c.push(W::End);
                }
                put(class, 0, HIDDEN, W::I32Const(0), c);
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
                c.push(W::Else);
                put(class, 0, HIDDEN, W::I32Const(1), c);
                c.push(W::End);
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Dispose => {
                put(class, 0, HIDDEN, W::I32Const(1), c);
                if let Some(display) = l.browser {
                    field(class, REGISTERED, 0, c);
                    c.push(W::If(BlockType::Empty));
                    detach(display.roots, l.classes.load_builtin(COMPONENT), 1, c);
                    put(class, 0, REGISTERED, W::I32Const(0), c);
                    c.push(W::End);
                }
                field(class, OPENED, 0, c);
                c.push(W::If(BlockType::Empty));
                put(class, 0, OPENED, W::I32Const(0), c);
                dispatch(0, 1, 2, 202, l, c)?;
                c.push(W::End);
                return Ok(vec![PAYLOAD; 2]);
            }
        }
        Ok(vec![])
    }
}

// Dialogs follow their owners in paint order. NEXT is shared with the
// component traversal, so the applet root is also a valid list head.
fn append(roots: u32, class: u32, tmp: u32, c: &mut Vec<W<'static>>) {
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

fn detach(roots: u32, class: u32, tmp: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::GlobalGet(roots),
        W::LocalTee(tmp),
        W::LocalGet(0),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    field(class, NEXT, 0, c);
    c.extend([
        W::GlobalSet(roots),
        W::Else,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(tmp),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    field(class, NEXT, tmp, c);
    c.extend([
        W::LocalGet(0),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(tmp),
        cast(class),
    ]);
    field(class, NEXT, 0, c);
    c.extend([store(class, NEXT), W::Br(2), W::End]);
    field(class, NEXT, tmp, c);
    c.extend([W::LocalSet(tmp), W::Br(0), W::End, W::End, W::End]);
    put(class, 0, NEXT, NIL, c);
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
