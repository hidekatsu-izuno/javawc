//! MenuComponent has its own Java hierarchy. Its ordered child list is
//! independent of Container's children and never participates in layout.
use super::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Attach(u32),
    Show,
    Append,
    Separator,
    AddLabel,
    At,
    RemoveIndex,
    Detach,
    Remove,
    Clear,
    TearOff,
    ShortcutInit,
    Shortcut,
    DeleteShortcut,
}

fn invalid_if<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    c.extend(exceptions::throw_new(
        l.exception(Builtin::IllegalArgumentException),
    ));
    c.push(W::End);
}

impl Operation {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let menu = if class == l.classes.load_builtin(Builtin::Desktop(Container)) {
            l.classes.load_builtin(COMPONENT)
        } else {
            l.classes.load_builtin(MENU)
        };
        match self {
            Self::TearOff => {
                Method::Init(false, true).emit(class, l, c)?;
                put(menu, 0, CHECKED, W::LocalGet(2), c);
            }
            Self::ShortcutInit | Self::Shortcut | Self::DeleteShortcut => {
                if matches!(self, Self::DeleteShortcut) {
                    put(menu, 0, SHORTCUT, NIL, c);
                    put(menu, 0, COLUMNS, W::I32Const(0), c);
                    return Ok(vec![]);
                }
                let arg = if matches!(self, Self::ShortcutInit) {
                    Method::Init(false, true).emit(class, l, c)?;
                    2
                } else {
                    1
                };
                let key = l.classes.load_builtin(Builtin::Desktop(MenuShortcut));
                put(menu, 0, SHORTCUT, W::LocalGet(arg), c);
                // Negative codes represent Shift in the browser protocol.
                c.extend([
                    W::LocalGet(0),
                    cast(menu),
                    W::LocalGet(arg),
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(0),
                    W::Else,
                ]);
                field(key, 0, arg, c);
                c.push(W::I32Const(0));
                field(key, 0, arg, c);
                c.push(W::I32Sub);
                field(key, 1, arg, c);
                c.extend([W::I32Eqz, W::Select, W::End, store(menu, COLUMNS)]);
            }
            Self::Attach(slot) => {
                field(class, slot, 0, c);
                c.extend([
                    W::LocalTee(2),
                    W::LocalGet(1),
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                field(menu, PARENT, 1, c);
                c.extend([W::RefIsNull, W::I32Eqz]);
                invalid_if(l, c);
                put(menu, 1, PARENT, W::LocalGet(0), c);
                if slot == POPUP {
                    put(menu, 1, HIDDEN, W::I32Const(1), c);
                }
                c.extend([
                    W::End,
                    W::LocalGet(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                put(menu, 2, PARENT, NIL, c);
                c.push(W::End);
                put(class, 0, slot, W::LocalGet(1), c);
                return Ok(vec![PAYLOAD]);
            }
            Self::Show => {
                null_check(l, c);
                field(menu, PARENT, 0, c);
                c.extend([W::LocalGet(1), W::RefEq, W::I32Eqz]);
                invalid_if(l, c);
                put(menu, 0, X, W::LocalGet(2), c);
                put(menu, 0, Y, W::LocalGet(3), c);
                put(menu, 0, HIDDEN, W::I32Const(0), c);
            }
            Self::Append | Self::Separator | Self::AddLabel => {
                let mut locals = vec![PAYLOAD];
                if matches!(self, Self::Append) {
                    null_check(l, c);
                    // Check ancestry before modifying either list.
                    field(menu, PARENT, 1, c);
                    c.extend([W::RefIsNull, W::I32Eqz]);
                    invalid_if(l, c);
                    c.extend([
                        W::LocalGet(0),
                        W::LocalSet(2),
                        W::Loop(BlockType::Empty),
                        W::LocalGet(2),
                        W::LocalGet(1),
                        W::RefEq,
                    ]);
                    invalid_if(l, c);
                    field(menu, PARENT, 2, c);
                    c.extend([
                        W::LocalTee(2),
                        W::RefTestNonNull(HeapType::Concrete(menu)),
                        W::BrIf(0),
                        W::End,
                    ]);
                } else {
                    if matches!(self, Self::Separator) {
                        locals.push(PAYLOAD);
                    }
                    let item = l.builtin_instance(Builtin::Desktop(MenuItem));
                    c.extend([W::StructNewDefault(item), W::LocalSet(2)]);
                    let label = if matches!(self, Self::Separator) {
                        literal("-", l)
                    } else {
                        W::LocalGet(1)
                    };
                    put(menu, 2, TEXT, label, c);
                    c.extend([W::LocalGet(2), W::LocalSet(1)]);
                }
                put(menu, 1, PARENT, W::LocalGet(0), c);
                field(menu, LAST, 0, c);
                c.extend([W::LocalTee(2), W::RefIsNull, W::If(BlockType::Empty)]);
                put(menu, 0, FIRST, W::LocalGet(1), c);
                c.push(W::Else);
                put(menu, 2, NEXT, W::LocalGet(1), c);
                c.push(W::End);
                put(menu, 0, LAST, W::LocalGet(1), c);
                change_count(menu, 1, c);
                if matches!(self, Self::Append) {
                    c.push(W::LocalGet(1));
                }
                return Ok(locals);
            }
            Self::Clear => {
                field(menu, FIRST, 0, c);
                c.extend([
                    W::LocalSet(1),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::BrIf(1),
                ]);
                field(menu, NEXT, 1, c);
                put(menu, 1, NEXT, NIL, c);
                put(menu, 1, PARENT, NIL, c);
                c.extend([W::LocalSet(1), W::Br(0), W::End, W::End]);
                put(menu, 0, FIRST, NIL, c);
                put(menu, 0, LAST, NIL, c);
                put(menu, 0, COUNT, W::I32Const(0), c);
                return Ok(vec![PAYLOAD]);
            }
            Self::At | Self::Remove | Self::Detach | Self::RemoveIndex => {
                // Locals 2 and 3 hold the current and preceding entries.
                field(menu, FIRST, 0, c);
                c.extend([
                    W::LocalSet(2),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                if matches!(self, Self::Remove | Self::Detach) {
                    c.push(W::Return);
                } else {
                    c.extend(exceptions::throw_new(
                        l.exception(Builtin::ArrayIndexOutOfBoundsException),
                    ));
                }
                c.extend([W::End, W::LocalGet(1)]);
                if matches!(self, Self::Remove | Self::Detach) {
                    c.extend([W::LocalGet(2), W::RefEq, W::BrIf(1)]);
                } else {
                    c.extend([
                        W::I32Eqz,
                        W::BrIf(1),
                        W::LocalGet(1),
                        W::I32Const(1),
                        W::I32Sub,
                        W::LocalSet(1),
                    ]);
                }
                c.extend([W::LocalGet(2), W::LocalSet(3)]);
                field(menu, NEXT, 2, c);
                c.extend([W::LocalSet(2), W::Br(0), W::End, W::End]);
                if matches!(self, Self::At) {
                    c.push(W::LocalGet(2));
                } else {
                    if menu == l.classes.load_builtin(COMPONENT) {
                        if !matches!(self, Self::Detach) {
                            hierarchy::child_peer(2, false, l, c)?;
                        }
                        layout::register(false, 2, 4, l, c)?;
                        custom::child(false, false, 2, 4, l, c)?;
                    }
                    c.extend([W::LocalGet(3), W::RefIsNull, W::If(BlockType::Empty)]);
                    for (owner, slot) in [(0, FIRST), (3, NEXT)] {
                        if owner == 3 {
                            c.push(W::Else);
                        }
                        c.extend([W::LocalGet(owner), cast(menu)]);
                        field(menu, NEXT, 2, c);
                        c.push(store(menu, slot));
                    }
                    c.push(W::End);
                    field(menu, NEXT, 2, c);
                    c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                    put(menu, 0, LAST, W::LocalGet(3), c);
                    c.push(W::End);
                    put(menu, 2, PARENT, NIL, c);
                    put(menu, 2, NEXT, NIL, c);
                    change_count(menu, -1, c);
                    if menu == l.classes.load_builtin(COMPONENT) {
                        put(menu,2,MEASURED,NIL,c);
                        container::notify(false,2,l,c)?;
                        return Ok(vec![PAYLOAD,PAYLOAD,PAYLOAD,PAYLOAD,ValType::I32]);
                    }
                }
                return Ok(vec![PAYLOAD; 2]);
            }
        }
        Ok(vec![])
    }
}

fn change_count(menu: u32, delta: i32, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(0), cast(menu)]);
    field(menu, COUNT, 0, c);
    c.extend([W::I32Const(delta), W::I32Add, store(menu, COUNT)]);
}
