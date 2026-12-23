//! Accessible contexts refer back to the live component tree. Reparenting
//! and changes to labels or visibility must be observable via old contexts.
pub(in crate::wasm::bytecode) mod actions;
pub(in crate::wasm::bytecode) mod text;
use super::*;
use crate::wasm::bytecode::accessibility::Class as A;
use W::*;
const E: BlockType = BlockType::Empty;
pub(in crate::wasm::bytecode) const OWNER: u32 = 6;
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Query {
    Parent,
    Index,
    Child,
    Count,
    Name,
    Locale,
}

fn read<R: Read + Seek>(slot: u32, node: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let component = l.classes.load_builtin(COMPONENT);
    let menu = l.classes.load_builtin(MENU);
    let result = FIELDS[slot as usize];
    c.extend([
        LocalGet(node),
        RefTestNonNull(HeapType::Concrete(component)),
        If(BlockType::Result(result)),
    ]);
    field(component, slot, node, c);
    c.push(Else);
    field(menu, slot, node, c);
    c.push(End);
}

impl Query {
    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let obj = 1 + u32::from(matches!(self, Self::Child));
        let cur = obj + 1;
        let index = obj + 2;
        let accessible = l
            .classes
            .load_builtin(Builtin::Accessibility(A::Accessible));
        // Accessible is a Java interface, not a concrete Wasm supertype.
        let mirror = l.class_mirror(accessible).1;
        let instance = virtual_call(Builtin::Class, "isInstance", "(Ljava/lang/Object;)Z", l)?;
        field(class, OWNER, 0, c);
        c.push(LocalSet(obj));
        match self {
            Self::Locale => {
                let menu = l.classes.load_builtin(MENU);
                let owner = l.classes.load_builtin(COMPONENT);
                c.extend([LocalGet(obj), RefTestNonNull(HeapType::Concrete(menu)), If(E)]);
                field(menu, PARENT, obj, c);
                c.extend([LocalSet(obj), End,
                    LocalGet(obj), RefTestNonNull(HeapType::Concrete(owner)), If(BlockType::Result(PAYLOAD)),
                    LocalGet(obj), Call(virtual_call(COMPONENT, "getLocale", property::GET_LOCALE, l)?),
                    Else, property::default_locale(class, l)?, End]);
            }
            Self::Name => {
                field(class, 1, 0, c);
                c.extend([
                    LocalTee(cur),
                    RefIsNull,
                    I32Eqz,
                    If(E),
                    LocalGet(cur),
                    Return,
                    End,
                ]);
                // Text input contents are values, never accessible names.
                for kind in [Button, Label, Checkbox, MenuItem, Frame, Dialog] {
                    c.extend([
                        LocalGet(obj),
                        RefTestNonNull(HeapType::Concrete(
                            l.classes.load_builtin(Builtin::Desktop(kind)),
                        )),
                        If(E),
                    ]);
                    read(TEXT, obj, l, c);
                    c.extend([Return, End]);
                }
                c.push(NIL);
            }
            Self::Parent => {
                field(class, 0, 0, c);
                c.extend([
                    LocalTee(cur),
                    RefIsNull,
                    I32Eqz,
                    If(E),
                    LocalGet(cur),
                    Return,
                    End,
                ]);
                read(PARENT, obj, l, c);
                c.extend([
                    LocalTee(cur),
                    NIL,
                    Call(mirror),
                    LocalGet(cur),
                    Call(instance),
                    TypedSelect(PAYLOAD),
                ]);
            }
            Self::Child | Self::Count | Self::Index => {
                if matches!(self, Self::Index) {
                    read(PARENT, obj, l, c);
                    c.extend([LocalTee(cur), RefIsNull, If(E), I32Const(-1), Return, End]);
                    read(FIRST, cur, l, c);
                } else {
                    read(FIRST, obj, l, c);
                }
                c.extend([
                    LocalSet(cur),
                    Block(E),
                    Loop(E),
                    LocalGet(cur),
                    RefIsNull,
                    BrIf(1),
                    Call(mirror),
                    LocalGet(cur),
                    Call(instance),
                    If(E),
                ]);
                match self {
                    Self::Child => c.extend([
                        LocalGet(index),
                        LocalGet(1),
                        I32Eq,
                        If(E),
                        LocalGet(cur),
                        Return,
                        End,
                    ]),
                    Self::Index => c.extend([
                        LocalGet(cur),
                        LocalGet(obj),
                        RefEq,
                        If(E),
                        LocalGet(index),
                        Return,
                        End,
                    ]),
                    _ => {}
                }
                c.extend([LocalGet(index), I32Const(1), I32Add, LocalSet(index), End]);
                read(NEXT, cur, l, c);
                c.extend([LocalSet(cur), Br(0), End, End]);
                c.push(match self {
                    Self::Child => NIL,
                    Self::Count => LocalGet(index),
                    _ => I32Const(-1),
                });
            }
        }
        Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
    }
}

pub(in crate::wasm::bytecode) fn states<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let state = Builtin::Accessibility(A::AccessibleState);
    let ty = l.classes.load_builtin(state);
    let add = virtual_call(
        Builtin::Accessibility(A::AccessibleStateSet),
        "add",
        "(Ljavax/accessibility/AccessibleState;)Z",
        l,
    )?;
    let emit = |key, l: &mut Linker<R>, c: &mut Vec<W<'static>>| {
        c.extend([
            If(E),
            LocalGet(1),
            GlobalGet(l.object_constant(state, key).index),
            Call(add),
            Drop,
            End,
        ]);
    };
    field(class, OWNER, 0, c);
    c.extend([LocalSet(2), Call(l.initialize(ty))]);
    for (slot, key) in [(DISABLED, "ENABLED"), (HIDDEN, "VISIBLE")] {
        read(slot, 2, l, c);
        c.push(I32Eqz);
        emit(key, l, c);
    }
    if let Some(d) = l.browser {
        c.extend([LocalGet(2), GlobalGet(d.focus), RefEq]);
        emit("FOCUSED", l, c);
    }
    c.extend([LocalGet(2), LocalSet(3), Block(E), Loop(E)]);
    read(HIDDEN, 3, l, c);
    c.push(BrIf(1));
    read(PARENT, 3, l, c);
    c.extend([LocalTee(4), RefIsNull, If(E)]);
    for root in [Builtin::Desktop(Window), APPLET] {
        c.extend([
            LocalGet(3),
            RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(root))),
        ]);
    }
    c.push(I32Or);
    emit("SHOWING", l, c);
    c.extend([Br(2), End, LocalGet(4), LocalSet(3), Br(0), End, End]);
    for (kind, key) in [(TextField, "SINGLE_LINE"), (TextArea, "MULTI_LINE")] {
        let ty = l.classes.load_builtin(Builtin::Desktop(kind));
        c.extend([LocalGet(2), RefTestNonNull(HeapType::Concrete(ty))]);
        emit(key, l, c);
    }
    let text = Builtin::Desktop(TextComponent);
    let ty = l.classes.load_builtin(text);
    c.extend([
        LocalGet(2),
        RefTestNonNull(HeapType::Concrete(ty)),
        If(E),
        LocalGet(2),
        Call(virtual_call(text, "isEditable", "()Z", l)?),
    ]);
    emit("EDITABLE", l, c);
    c.push(End);
    for (kind, slot, invert, key) in [
        (AwtList, BASE + 2, false, "MULTISELECTABLE"),
        (Scrollbar, BASE + 7, false, "BUSY"),
        (Scrollbar, BASE, true, "HORIZONTAL"),
        (Scrollbar, BASE, false, "VERTICAL"),
        (Window, window::FIXED, true, "RESIZABLE"),
        (Dialog, CHECKED, false, "MODAL"),
        (Checkbox, CHECKED, false, "CHECKED"),
        (CheckboxMenuItem, CHECKED, false, "CHECKED"),
    ] {
        let ty = l.classes.load_builtin(Builtin::Desktop(kind));
        c.extend([LocalGet(2), RefTestNonNull(HeapType::Concrete(ty)), If(E)]);
        field(ty, slot, 2, c);
        if invert {
            c.push(I32Eqz);
        }
        emit(key, l, c);
        c.push(End);
    }
    Ok(())
}
