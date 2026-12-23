//! Menu shortcuts are values in either display mode. A menu bar enumerates
//! its leaf items in menu order, including disabled items and duplicates.
use super::*;
use crate::wasm::bytecode::collections;
use W::*;
const KEY: Builtin = Builtin::Desktop(MenuShortcut);
const E: BlockType = BlockType::Empty;
const EQ: &str = "(Ljava/awt/MenuShortcut;)Z";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Equal(bool),
    Hash,
    Describe(bool),
    List,
    Find,
    Delete,
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Equal(object) => {
                c.extend([
                    LocalGet(1),
                    RefTestNonNull(HeapType::Concrete(class)),
                    I32Eqz,
                    If(E),
                    I32Const(0),
                    Return,
                    End,
                ]);
                if object {
                    c.extend([
                        LocalGet(0),
                        LocalGet(1),
                        Call(virtual_call(KEY, "equals", EQ, l)?),
                    ]);
                } else {
                    field(class, 0, 0, c);
                    c.extend([
                        LocalGet(1),
                        Call(virtual_call(KEY, "getKey", "()I", l)?),
                        I32Ne,
                        If(E),
                        I32Const(0),
                        Return,
                        End,
                    ]);
                    field(class, 1, 0, c);
                    c.extend([
                        LocalGet(1),
                        Call(virtual_call(KEY, "usesShiftModifier", "()Z", l)?),
                        I32Eq,
                    ]);
                }
            }
            Self::Hash => {
                field(class, 0, 0, c);
                c.push(I32Const(0));
                field(class, 1, 0, c);
                c.extend([I32Sub, I32Xor]);
            }
            Self::Describe(param) => {
                let shift = virtual_call(KEY, "usesShiftModifier", "()Z", l)?;
                if param {
                    c.push(literal("key=", l));
                    field(class, 0, 0, c);
                    c.extend([
                        Call(static_call(
                            class,
                            Builtin::String,
                            "valueOf",
                            "(I)Ljava/lang/String;",
                            l,
                        )?),
                        literal(",usesShiftModifier", l),
                        literal("", l),
                        LocalGet(0),
                        Call(shift),
                        TypedSelect(PAYLOAD),
                        Call(l.concatenate_strings(3)),
                    ]);
                } else {
                    c.extend([
                        LocalGet(0),
                        Call(shift),
                        I32Const(64),
                        I32Mul,
                        I32Const(if l.browser.is_some() { 128 } else { 0 }),
                        I32Or,
                        Call(static_call(
                            class,
                            Builtin::Desktop(InputEvent),
                            "getModifiersExText",
                            "(I)Ljava/lang/String;",
                            l,
                        )?),
                        literal("+", l),
                    ]);
                    field(class, 0, 0, c);
                    c.extend([
                        Call(static_call(
                            class,
                            Builtin::Desktop(KeyEvent),
                            "getKeyText",
                            "(I)Ljava/lang/String;",
                            l,
                        )?),
                        Call(l.concatenate_strings(3)),
                    ]);
                }
            }
            _ => return self.walk(class, l, c),
        }
        Ok(vec![])
    }

    fn walk<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        const VECTOR: Builtin = Builtin::Collections(collections::Class::Vector);
        // Local 1 is the requested shortcut or the snapshot being built.
        let menu = l.classes.load_builtin(MENU);
        let submenu = l.classes.load_builtin(Builtin::Desktop(Menu));
        let (node, tmp) = (2, 3);
        if matches!(self, Self::List) {
            let (t, init) = collections::constructor(class, VECTOR, "()V", l)?;
            c.extend([StructNewDefault(t), LocalTee(1), Call(init)]);
        }
        field(menu, FIRST, 0, c);
        c.extend([
            LocalSet(node),
            Block(E),
            Loop(E),
            LocalGet(node),
            RefIsNull,
            BrIf(1),
            LocalGet(node),
            RefTestNonNull(HeapType::Concrete(submenu)),
            If(E),
        ]);
        field(menu, FIRST, node, c);
        c.extend([
            LocalTee(tmp),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(tmp),
            LocalSet(node),
            Br(2),
            End,
            Else,
        ]);
        if matches!(self, Self::List) {
            c.extend([
                LocalGet(node),
                Call(virtual_call(
                    Builtin::Desktop(MenuItem),
                    "getShortcut",
                    "()Ljava/awt/MenuShortcut;",
                    l,
                )?),
                LocalTee(tmp),
                RefIsNull,
                I32Eqz,
                If(E),
                LocalGet(1),
                LocalGet(tmp),
                Call(virtual_call(
                    VECTOR,
                    "addElement",
                    "(Ljava/lang/Object;)V",
                    l,
                )?),
                End,
            ]);
        } else {
            null_check(l, c);
            c.push(LocalGet(1));
            field(menu, SHORTCUT, node, c);
            c.extend([Call(virtual_call(KEY, "equals", EQ, l)?), If(E)]);
            if matches!(self, Self::Find) {
                c.extend([LocalGet(node), Return]);
            } else {
                put(menu, node, SHORTCUT, NIL, c);
                put(menu, node, COLUMNS, I32Const(0), c);
            }
            c.push(End);
        }
        // Climb to the first ancestor with a next sibling, stopping at the bar.
        c.extend([End, Loop(E)]);
        field(menu, NEXT, node, c);
        c.extend([
            LocalTee(tmp),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(tmp),
            LocalSet(node),
            Br(2),
            End,
        ]);
        field(menu, PARENT, node, c);
        c.extend([
            LocalTee(node),
            LocalGet(0),
            RefEq,
            BrIf(2),
            Br(0),
            End,
            End,
            End,
        ]);
        match self {
            Self::List => c.extend([
                LocalGet(1),
                Call(virtual_call(
                    VECTOR,
                    "elements",
                    "()Ljava/util/Enumeration;",
                    l,
                )?),
            ]),
            Self::Find => c.push(NIL),
            _ => {}
        }
        Ok(vec![
            PAYLOAD;
            if matches!(self, Self::List) { 3 } else { 2 }
        ])
    }
}
