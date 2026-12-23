//! Accessible actions and values use the same control operations as the
//! application. Button activation is queued to avoid reentrant callbacks.
use super::*;
use crate::wasm::bytecode::boxing::Primitive;
const INTEGER: Builtin = Builtin::Wrapper(Primitive::Int);
const BAR: Builtin = Builtin::Desktop(Scrollbar);
const LIST: Builtin = Builtin::Desktop(AwtList);
const ITEM_CONTEXT: Builtin = Builtin::Beans(beans::Class::AccessibleListItem);
const STATE: Builtin = Builtin::Accessibility(A::AccessibleState);
const STATE_SET: Builtin = Builtin::Accessibility(A::AccessibleStateSet);
const SELECTED: &str = "()[I";
const ITEM_INDEX: u32 = 7;
const I: ValType = ValType::I32;
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    This,
    Constant(i32),
    Description,
    Click,
    Dispatch,
    MenuFont(bool),
    ZeroValue,
    Value(&'static str),
    SetValue,
    Count(bool),
    Child(bool),
    IsSelected,
    Select(bool),
    All(bool),
    Index,
    Parent,
    Name,
    ItemStates,
}

fn boxed<R: Read + Seek>(class: u32, l: &mut Linker<R>) -> Result<W<'static>> {
    Ok(Call(static_call(
        class,
        INTEGER,
        "valueOf",
        "(I)Ljava/lang/Integer;",
        l,
    )?))
}

pub(in crate::wasm::bytecode::desktop::widgets) fn property<R: Read + Seek>(
    class: u32,
    node: u32,
    slot: u32,
    old: u32,
    state: Option<&'static str>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, CONTEXT, node, c);
    c.extend([RefIsNull, I32Eqz, LocalGet(old)]);
    field(class, slot, node, c);
    c.extend([I32Ne, I32And, If(E)]);
    field(class, CONTEXT, node, c);
    c.push(literal(
        if state.is_some() {
            "AccessibleState"
        } else {
            "AccessibleValue"
        },
        l,
    ));
    if let Some(key) = state {
        let ty = l.classes.load_builtin(STATE);
        c.push(Call(l.initialize(ty)));
        let value = l.object_constant(STATE, key).index;
        // A scrollbar always has one of the two orientation states.
        let off = if key == "VERTICAL" {
            GlobalGet(l.object_constant(STATE, "HORIZONTAL").index)
        } else {
            NIL
        };
        c.extend([
            GlobalGet(value),
            off.clone(),
            LocalGet(old),
            TypedSelect(PAYLOAD),
            GlobalGet(value),
            off,
        ]);
        field(class, slot, node, c);
        c.push(TypedSelect(PAYLOAD));
    } else {
        c.extend([LocalGet(old), boxed(class, l)?]);
        field(class, slot, node, c);
        c.push(boxed(class, l)?);
    }
    c.extend([
        Call(virtual_call(
            Builtin::Accessibility(A::AccessibleContext),
            "firePropertyChange",
            "(Ljava/lang/String;Ljava/lang/Object;Ljava/lang/Object;)V",
            l,
        )?),
        End,
    ]);
    Ok(())
}
impl Op {
    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::This => c.push(LocalGet(0)),
            Self::Constant(n) => c.push(I32Const(n)),
            Self::Description => c.extend([
                literal("click", l),
                NIL,
                LocalGet(1),
                I32Eqz,
                TypedSelect(PAYLOAD),
            ]),
            Self::Click => {
                c.extend([LocalGet(1), If(E), I32Const(0), Return, End]);
                field(class, OWNER, 0, c);
                c.extend([
                    StructNew(l.builtin_instance(Builtin::Desktop(AccessibleClick))),
                    Call(static_call(
                        class,
                        Builtin::Desktop(EventQueue),
                        "invokeLater",
                        "(Ljava/lang/Runnable;)V",
                        l,
                    )?),
                    I32Const(1),
                ]);
            }
            Self::Dispatch => {
                field(class, 0, 0, c);
                c.push(LocalSet(1));
                let component = l.classes.load_builtin(COMPONENT);
                let menu = l.classes.load_builtin(MENU);
                c.extend([LocalGet(1), RefTestNonNull(HeapType::Concrete(menu)), If(E)]);
                display::notify(menu, 1, false, l, c)?;
                c.push(Else);
                display::notify(component, 1, false, l, c)?;
                c.push(End);
                return Ok(vec![PAYLOAD]);
            }
            Self::MenuFont(write) => {
                field(class, OWNER, 0, c);
                if write {
                    c.extend([
                        LocalGet(1),
                        Call(virtual_call(MENU, "setFont", "(Ljava/awt/Font;)V", l)?),
                    ]);
                } else {
                    c.push(Call(virtual_call(MENU, "getFont", "()Ljava/awt/Font;", l)?));
                }
            }
            Self::ZeroValue => c.extend([I32Const(0), boxed(class, l)?]),
            Self::Value(name) => {
                field(class, OWNER, 0, c);
                c.extend([Call(virtual_call(BAR, name, "()I", l)?), boxed(class, l)?]);
            }
            Self::SetValue => {
                c.extend([
                    LocalGet(1),
                    RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(INTEGER))),
                    I32Eqz,
                    If(E),
                    I32Const(0),
                    Return,
                    End,
                ]);
                field(class, OWNER, 0, c);
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(INTEGER, "intValue", "()I", l)?),
                    Call(virtual_call(BAR, "setValue", "(I)V", l)?),
                    I32Const(1),
                ]);
            }
            Self::Count(selected) => {
                field(class, OWNER, 0, c);
                if selected {
                    c.extend([
                        Call(virtual_call(LIST, "getSelectedIndexes", SELECTED, l)?),
                        cast(l.classes.load("[I")?),
                        ArrayLen,
                    ]);
                } else {
                    c.push(Call(virtual_call(LIST, "getItemCount", "()I", l)?));
                }
            }
            Self::Child(selected) => {
                if selected {
                    let ints = l.classes.load("[I")?;
                    field(class, OWNER, 0, c);
                    c.extend([
                        Call(virtual_call(LIST, "getSelectedIndexes", SELECTED, l)?),
                        LocalSet(2),
                        LocalGet(1),
                        LocalGet(2),
                        cast(ints),
                        ArrayLen,
                        I32GeU,
                        If(E),
                        NIL,
                        Return,
                        End,
                        LocalGet(2),
                        cast(ints),
                        LocalGet(1),
                        ArrayGet(ints),
                        LocalSet(1),
                    ]);
                }
                c.push(LocalGet(1));
                field(class, OWNER, 0, c);
                c.extend([
                    Call(virtual_call(LIST, "getItemCount", "()I", l)?),
                    I32GeU,
                    If(E),
                    NIL,
                    Return,
                    End,
                ]);
                let ty = l.builtin_instance(ITEM_CONTEXT);
                let ctor = beans::accessibility_constructor(class, ITEM_CONTEXT, "()V", l)?;
                c.extend([
                    StructNewDefault(ty),
                    LocalTee(2),
                    Call(ctor),
                    LocalGet(2),
                    cast(ty),
                ]);
                field(class, OWNER, 0, c);
                c.push(store(ty, OWNER));
                put(ty, 2, ITEM_INDEX, LocalGet(1), c);
                let roles = Builtin::Accessibility(A::AccessibleRole);
                let role = l.classes.load_builtin(roles);
                c.push(Call(l.initialize(role)));
                put(
                    ty,
                    2,
                    5,
                    GlobalGet(l.object_constant(roles, "LIST_ITEM").index),
                    c,
                );
                c.push(LocalGet(2));
                return Ok(vec![PAYLOAD]);
            }
            Self::Select(_) | Self::IsSelected => {
                field(class, OWNER, 0, c);
                let (name, desc) = match self {
                    Self::Select(true) => ("select", "(I)V"),
                    Self::Select(false) => ("deselect", "(I)V"),
                    _ => ("isIndexSelected", "(I)Z"),
                };
                c.extend([LocalGet(1), Call(virtual_call(LIST, name, desc, l)?)]);
            }
            Self::All(select) => {
                field(class, OWNER, 0, c);
                c.push(LocalSet(1));
                if select {
                    c.extend([
                        LocalGet(1),
                        Call(virtual_call(LIST, "isMultipleMode", "()Z", l)?),
                        I32Eqz,
                        If(E),
                        Return,
                        End,
                    ]);
                }
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(LIST, "getItemCount", "()I", l)?),
                    LocalSet(2),
                    Block(E),
                    Loop(E),
                    LocalGet(2),
                    I32Eqz,
                    BrIf(1),
                    LocalGet(1),
                    LocalGet(2),
                    I32Const(1),
                    I32Sub,
                    LocalTee(2),
                    Call(virtual_call(
                        LIST,
                        if select { "select" } else { "deselect" },
                        "(I)V",
                        l,
                    )?),
                    Br(0),
                    End,
                    End,
                ]);
                return Ok(vec![PAYLOAD, I]);
            }
            Self::Index => field(class, ITEM_INDEX, 0, c),
            Self::Parent => field(class, OWNER, 0, c),
            Self::Name => {
                field(class, 1, 0, c);
                c.extend([
                    LocalTee(1),
                    RefIsNull,
                    I32Eqz,
                    If(E),
                    LocalGet(1),
                    Return,
                    End,
                ]);
                field(class, OWNER, 0, c);
                field(class, ITEM_INDEX, 0, c);
                c.push(Call(virtual_call(
                    LIST,
                    "getItem",
                    "(I)Ljava/lang/String;",
                    l,
                )?));
                return Ok(vec![PAYLOAD]);
            }
            Self::ItemStates => {
                let ty = l.builtin_instance(STATE_SET);
                let state = l.classes.load_builtin(STATE);
                c.extend([
                    StructNewDefault(ty),
                    LocalTee(1),
                    Call(beans::accessibility_constructor(
                        class, STATE_SET, "()V", l,
                    )?),
                    Call(l.initialize(state)),
                ]);
                field(class, OWNER, 0, c);
                field(class, ITEM_INDEX, 0, c);
                c.extend([
                    Call(virtual_call(LIST, "isIndexSelected", "(I)Z", l)?),
                    If(E),
                    LocalGet(1),
                    GlobalGet(l.object_constant(STATE, "SELECTED").index),
                    Call(virtual_call(
                        STATE_SET,
                        "add",
                        "(Ljavax/accessibility/AccessibleState;)Z",
                        l,
                    )?),
                    Drop,
                    End,
                    LocalGet(1),
                ]);
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(vec![])
    }
}
